"""The rules of the venue: who sits where, how time runs, what is owed.

Remaining time is never counted down. It is worked out from when the clock was last started, so a
missed tick or a server restart cannot change what a customer has left.
"""

from __future__ import annotations

import secrets
import sqlite3
import time
from contextlib import contextmanager
from datetime import datetime, timedelta

from . import dummies
from .auth import check_password, hash_password
from .venue import Venue


class Refused(Exception):
    """Something the rules do not allow. The screens translate `code`."""

    def __init__(self, code: str, status: int = 409, **detail):
        super().__init__(code)
        self.code, self.status, self.detail = code, status, detail


class Club:
    def __init__(self, venue: Venue, db: sqlite3.Connection, now=lambda: int(time.time()), host: int | None = None):
        self.venue, self.db, self.now = venue, db, now
        self.host = host  # the seat of the PC that runs the server. Seats without a PC are then only for show
        self.online: set[int] = set()
        self.dirty: set[int] = set()  # seats whose screens need a fresh snapshot
        self.alerts: list[dict] = []  # announced once at the counter, with a sound
        self.floor_changed = False
        self.menu_changed = False
        self._depth = 0
        self._last_beat = 0
        self._minute = 0
        beat = self._one("SELECT value FROM settings WHERE key = 'beat'")
        gap = self.now() - int(beat["value"]) if beat else 0
        if not 0 <= gap <= 60:
            self.skip(gap)
        self.find_pcs()
        if host is not None:
            self._take_along(host)
        self._beat()

    # ---- plumbing -------------------------------------------------------------------------

    @contextmanager
    def _tx(self):
        """One transaction, however many rules call each other inside it."""
        if self._depth:
            yield
            return
        self.db.execute("BEGIN IMMEDIATE")
        self._depth = 1
        dirty, alerts = set(self.dirty), list(self.alerts)
        try:
            yield
        except BaseException:
            self.db.execute("ROLLBACK")
            self.dirty, self.alerts = dirty, alerts
            raise
        else:
            self.db.execute("COMMIT")
        finally:
            self._depth = 0

    def _one(self, sql: str, *args) -> sqlite3.Row | None:
        return self.db.execute(sql, args).fetchone()

    def _all(self, sql: str, *args) -> list[sqlite3.Row]:
        return self.db.execute(sql, args).fetchall()

    def _touch(self, seat: int, alert: str | None = None, **detail) -> None:
        self.dirty.add(seat)
        self.floor_changed = True
        if alert:
            self.alerts.append({"kind": alert, "seat": seat, **detail})

    def skip(self, seconds: int) -> None:
        """The clock moved, forward or back, without the venue running: the server was off or asleep,
        or somebody set the PC's clock. That time is on the house, and nobody gains any either."""
        with self._tx():
            self.db.execute("UPDATE sessions SET clock_from = clock_from + ? WHERE ended_at IS NULL AND clock_from IS NOT NULL", (seconds,))
            self.db.execute("UPDATE sessions SET expired_at = expired_at + ? WHERE ended_at IS NULL AND state = 'expired'", (seconds,))
            for s in self._all("SELECT seat FROM sessions WHERE ended_at IS NULL"):
                self._touch(s["seat"])

    def find_pcs(self) -> None:
        """Works out which seats are real: all of them, or the one that runs the server and those that joined it."""
        joined = {pc["seat"] for pc in self._all("SELECT seat FROM pcs")}
        self.real = set(self.venue.seats) & (set(self.venue.seats) if self.host is None else {self.host, *joined})
        self.floor_changed = True

    def _take_along(self, host: int) -> None:
        """The seat has another number than at the last start. Whoever was sitting there comes along."""
        with self._tx():
            for s in self._all("SELECT * FROM sessions WHERE ended_at IS NULL ORDER BY id DESC"):
                if s["seat"] not in self.real and not self.live(host):
                    self._move(s, host)

    def _beat(self) -> None:
        self.db.execute(
            "INSERT INTO settings VALUES ('beat', ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            (str(self.now()),),
        )
        self._last_beat = self.now()

    # ---- looking things up ----------------------------------------------------------------

    def check_seat(self, seat: int) -> int:
        if seat not in self.venue.seats:
            raise Refused("no_such_seat", 404)
        if seat not in self.real:
            raise Refused("for_show")
        return seat

    def live(self, seat: int) -> sqlite3.Row | None:
        return self._one("SELECT * FROM sessions WHERE seat = ? AND ended_at IS NULL", seat)

    def _need_live(self, seat: int) -> sqlite3.Row:
        session = self.live(self.check_seat(seat))
        if not session:
            raise Refused("seat_empty")
        return session

    def account(self, account_id: int) -> sqlite3.Row:
        row = self._one("SELECT * FROM accounts WHERE id = ?", account_id)
        if not row:
            raise Refused("no_such_account", 404)
        return row

    def _session_of(self, account_id: int) -> sqlite3.Row | None:
        return self._one("SELECT * FROM sessions WHERE account = ? AND ended_at IS NULL", account_id)

    def elapsed(self, s: sqlite3.Row) -> int:
        """Seconds played in this session."""
        return s["used"] + (max(0, self.now() - s["clock_from"]) if s["clock_from"] is not None else 0)

    def remaining(self, s: sqlite3.Row) -> int:
        """Prepaid seconds left."""
        running = max(0, self.now() - s["clock_from"]) if s["clock_from"] is not None else 0
        return max(0, self.account(s["account"])["balance"] - running)

    def play_charge(self, s: sqlite3.Row) -> int:
        """What a postpaid session costs so far. Every started block counts, and after a move to a
        dearer or cheaper zone each stretch is charged at the price of the seat it was played on."""
        if s["mode"] != "postpaid":
            return 0
        v, played = self.venue, self.elapsed(s)
        if not played:
            return v.postpaid_minimum
        value = s["value"] + (played - s["used"]) * s["per_hour"]  # seconds x price per hour
        billed = -(-played // v.postpaid_unit) * v.postpaid_unit
        exact = -(-billed * value // (played * 3600))
        return max(v.postpaid_minimum, -(-exact // v.postpaid_round) * v.postpaid_round)

    def _unpaid_food(self, s: sqlite3.Row) -> list[sqlite3.Row]:
        return self._all(
            "SELECT * FROM orders WHERE session = ? AND kind = 'food' AND paid_at IS NULL AND state != 'cancelled' ORDER BY id",
            s["id"],
        )

    def due(self, s: sqlite3.Row) -> int:
        return self.play_charge(s) + sum(o["total"] for o in self._unpaid_food(s))

    # ---- the clock ------------------------------------------------------------------------

    def _stop_clock(self, s: sqlite3.Row) -> None:
        """Turn the running clock into used time, and take it off a prepaid balance."""
        if s["clock_from"] is None:
            return
        ran = max(0, self.now() - s["clock_from"])
        if s["mode"] == "prepaid":
            balance = self.account(s["account"])["balance"]
            ran = min(ran, balance)  # nobody is charged for more than they had
            self.db.execute("UPDATE accounts SET balance = ? WHERE id = ?", (balance - ran, s["account"]))
        self.db.execute(
            "UPDATE sessions SET used = used + ?, value = value + ? * per_hour, clock_from = NULL WHERE id = ?",
            (ran, ran, s["id"]),
        )

    def _set(self, s: sqlite3.Row, **values) -> None:
        columns = ", ".join(f"{k} = ?" for k in values)
        self.db.execute(f"UPDATE sessions SET {columns} WHERE id = ?", (*values.values(), s["id"]))
        self._touch(s["seat"])

    def _fresh(self, s: sqlite3.Row) -> sqlite3.Row:
        return self._one("SELECT * FROM sessions WHERE id = ?", s["id"])

    def tick(self) -> None:
        """Runs every second: expire what has run out and free seats nobody topped up."""
        now = self.now()
        with self._tx():
            for s in self._all("SELECT * FROM sessions WHERE ended_at IS NULL AND state IN ('active', 'expired')"):
                if s["state"] == "active" and s["mode"] == "prepaid" and self.remaining(s) == 0:
                    self._stop_clock(s)
                    self._set(s, state="expired", expired_at=now, away=0)
                    self._touch(s["seat"], "expired")
                elif s["state"] == "expired" and now - s["expired_at"] >= self.venue.hold:
                    self._finish(s)
            if now - self._last_beat >= 10:
                self._beat()
        if self.host is not None and now // 60 != self._minute:  # made-up customers come and go on the minute
            self._minute, self.floor_changed = now // 60, True

    # ---- sitting down ---------------------------------------------------------------------

    def _check_member(self, login: str, password: str) -> sqlite3.Row:
        row = self._one("SELECT * FROM accounts WHERE kind = 'member' AND login = ?", login.strip().lower())
        if not check_password(password, row["secret"] if row else None):
            raise Refused("wrong_login", 401)
        return row

    def sign_in(self, seat: int, login: str, password: str, move: bool = False) -> None:
        self._sit(seat, self._check_member(login, password), move)

    @staticmethod
    def _code(seat: int, typed: str) -> str:
        """A ticket's code however it is typed: 7-4821, 74821 or, at seat 7 itself, just 4821."""
        digits = "".join(c for c in typed if c.isdecimal())
        return f"{seat}{digits}" if len(digits) == 4 else digits

    def use_ticket(self, seat: int, ticket: str, move: bool = False) -> None:
        row = self._one("SELECT * FROM accounts WHERE kind = 'guest' AND login = ?", self._code(seat, ticket))
        if not row:
            raise Refused("wrong_ticket", 401)
        self._sit(seat, row, move)

    def _sit(self, seat: int, account: sqlite3.Row, move: bool = False, mode: str = "prepaid") -> None:
        with self._tx():
            self.check_seat(seat)
            if self.live(seat):
                raise Refused("seat_taken")
            if elsewhere := self._session_of(account["id"]):
                if elsewhere["state"] == "settling":
                    raise Refused("owes", seat=elsewhere["seat"], due=self.due(elsewhere))
                if not move:
                    raise Refused("in_use_elsewhere", seat=elsewhere["seat"])
                self._move(elsewhere, seat)
                return
            if mode == "prepaid" and account["balance"] <= 0:
                raise Refused("no_time")
            self.db.execute(
                "INSERT INTO sessions (seat, account, mode, state, per_hour, started_at, clock_from) VALUES (?, ?, ?, 'active', ?, ?, ?)",
                (seat, account["id"], mode, self.venue.zone_of(seat).per_hour, self.now(), self.now()),
            )
            self._overtake(seat)

    def _overtake(self, seat: int) -> None:
        """Whoever asked for time at this sign-in screen has no more need to."""
        self.db.execute(
            "UPDATE orders SET state = 'cancelled' WHERE seat = ? AND kind = 'time' AND session IS NULL AND paid_at IS NULL AND state = 'new'",
            (seat,),
        )
        self._touch(seat)

    def join(self, login: str, password: str, name: str) -> int:
        """Create a member with no time on the account yet."""
        login, name = login.strip().lower(), name.strip()
        if not (3 <= len(login) <= 20 and login.isascii() and login.isalnum()) or login.isdecimal():
            raise Refused("bad_login_name", 422)  # digits only would look like a guest ticket
        if not 1 <= len(name) <= 30:
            raise Refused("bad_name", 422)
        self._check_new_password(password)
        try:
            with self._tx():
                return self.db.execute(
                    "INSERT INTO accounts (kind, login, name, secret, created_at) VALUES ('member', ?, ?, ?, ?)",
                    (login, name, hash_password(password), self.now()),
                ).lastrowid
        except sqlite3.IntegrityError:
            raise Refused("login_taken") from None

    def _check_new_password(self, password: str) -> None:
        if not 6 <= len(password) <= 200:
            raise Refused("short_password", 422)

    def set_password(self, account_id: int, password: str) -> None:
        self._check_new_password(password)
        if self.account(account_id)["kind"] != "member":
            raise Refused("no_such_account", 404)
        self.db.execute("UPDATE accounts SET secret = ? WHERE id = ?", (hash_password(password), account_id))

    def _new_guest(self, seat: int) -> sqlite3.Row:
        """A ticket's code starts with the seat that it is sold for. The four digits after it are different every time."""
        while True:
            code = f"{seat}{secrets.randbelow(10_000):04}"
            # There are only so many, so a code that is used up may go round again.
            self.db.execute(
                "UPDATE accounts SET login = login || '#' || id WHERE login = ? AND balance = 0 AND id NOT IN (SELECT account FROM sessions WHERE ended_at IS NULL)",
                (code,),
            )
            if not self._one("SELECT 1 FROM accounts WHERE login = ?", code):
                break
        row = self.db.execute("INSERT INTO accounts (kind, login, name, created_at) VALUES ('guest', ?, ?, ?)", (code, code, self.now()))
        return self.account(row.lastrowid)

    # ---- while seated ---------------------------------------------------------------------

    def step_away(self, seat: int) -> None:
        s = self._need_live(seat)
        if s["state"] not in ("active", "paused"):
            raise Refused("not_now")
        if s["mode"] == "postpaid" and self.account(s["account"])["kind"] == "guest":
            raise Refused("no_ticket")  # a walk-in never saw a ticket, so could not get back in
        self._set(s, away=1)

    def come_back(self, seat: int, secret: str) -> None:
        s = self._need_live(seat)
        account = self.account(s["account"])
        if account["kind"] == "guest" and self._code(seat, secret) != account["login"]:
            raise Refused("wrong_ticket", 401)
        if account["kind"] == "member" and not check_password(secret, account["secret"]):
            raise Refused("wrong_login", 401)
        self._set(s, away=0)

    def leave(self, seat: int) -> None:
        """The customer is done. Prepaid time stays on the account; anything owed goes to the counter."""
        with self._tx():
            s = self._need_live(seat)
            self._finish(s)

    def _finish(self, s: sqlite3.Row) -> None:
        self._stop_clock(s)
        s = self._fresh(s)
        self._drop_time_requests(s)
        if self.due(s):
            if s["state"] != "settling":
                self._set(s, state="settling", away=0)
                self._touch(s["seat"], "settling")
        else:
            self._close(s)

    def _drop_time_requests(self, s: sqlite3.Row) -> None:
        self.db.execute(
            "UPDATE orders SET state = 'cancelled' WHERE session = ? AND kind = 'time' AND paid_at IS NULL AND state = 'new'",
            (s["id"],),
        )

    def _close(self, s: sqlite3.Row) -> None:
        self._set(s, state="ended", ended_at=self.now(), away=0)
        self.db.execute("UPDATE messages SET seen = 1 WHERE seat = ? AND sender = 'seat'", (s["seat"],))

    # ---- orders ---------------------------------------------------------------------------

    def order_food(self, seat: int, wanted: dict[str, int], method: str, tender: int | None = None, note: str = "") -> int:
        with self._tx():
            s = self._need_live(seat)
            if s["state"] not in ("active", "paused"):
                raise Refused("not_now")
            if not wanted or len(wanted) > 30 or any(not 1 <= q <= 20 for q in wanted.values()):
                raise Refused("bad_order", 422)
            lines = []
            for item_id, qty in wanted.items():
                item = self.venue.item(item_id)
                if not item:
                    raise Refused("bad_order", 422)
                if self._one("SELECT 1 FROM sold_out WHERE item = ?", item_id):
                    raise Refused("sold_out", item=item["name"])
                lines.append((item, qty))
            total = sum(i["price"] * q for i, q in lines)
            if method != "cash" or (tender is not None and tender < total):
                tender = None
            order_id = self.db.execute(
                "INSERT INTO orders (kind, seat, account, session, state, method, tender, note, total, created_at) VALUES ('food', ?, ?, ?, 'new', ?, ?, ?, ?, ?)",
                (seat, s["account"], s["id"], method, tender, note.strip()[:100], total, self.now()),
            ).lastrowid
            self.db.executemany(
                "INSERT INTO order_lines VALUES (?, ?, ?, ?, ?, ?)",
                [(order_id, i["id"], i["name"]["en"], i["name"]["ko"], i["price"], q) for i, q in lines],
            )
            self._touch(seat, "order", order=order_id)
            return order_id

    def ask_for_time(self, seat: int, minutes: int, method: str, login: str = "", password: str = "") -> int:
        """Ask the counter to sell a package. Works from the lock screen too, for a member or a new guest."""
        with self._tx():
            self.check_seat(seat)
            package = self.venue.package(minutes)
            if not package:
                raise Refused("bad_order", 422)
            s = self.live(seat)
            if s and (s["mode"] == "postpaid" or s["state"] == "settling"):
                raise Refused("not_now")
            account = s["account"] if s else self._check_member(login, password)["id"] if login else None
            if self._one("SELECT 1 FROM orders WHERE seat = ? AND kind = 'time' AND state = 'new' AND paid_at IS NULL", seat):
                raise Refused("already_asked")
            order_id = self.db.execute(
                "INSERT INTO orders (kind, seat, account, session, state, method, total, minutes, created_at) VALUES ('time', ?, ?, ?, 'new', ?, ?, ?, ?)",
                (seat, account, s["id"] if s else None, method, package["price"], minutes, self.now()),
            ).lastrowid
            self._touch(seat, "time", order=order_id)
            return order_id

    def withdraw_time(self, seat: int) -> None:
        """The customer changed their mind about asking for time."""
        self.db.execute(
            "UPDATE orders SET state = 'cancelled' WHERE seat = ? AND kind = 'time' AND state = 'new' AND paid_at IS NULL", (seat,)
        )
        self._touch(seat)

    def _order(self, order_id: int) -> sqlite3.Row:
        row = self._one("SELECT * FROM orders WHERE id = ?", order_id)
        if not row:
            raise Refused("no_such_order", 404)
        if row["state"] == "cancelled":
            raise Refused("order_cancelled")
        return row

    def advance_order(self, order_id: int) -> None:
        """new -> preparing -> served"""
        o = self._order(order_id)
        if o["kind"] != "food" or o["state"] == "served":
            raise Refused("not_now")
        self._set_order(o, state="preparing" if o["state"] == "new" else "served")

    def _set_order(self, o: sqlite3.Row, **values) -> None:
        columns = ", ".join(f"{k} = ?" for k in values)
        self.db.execute(f"UPDATE orders SET {columns} WHERE id = ?", (*values.values(), o["id"]))
        self._touch(o["seat"])

    def pay_order(self, order_id: int, method: str) -> str | None:
        """Returns the code when this sells time to a guest."""
        with self._tx():
            o = self._order(order_id)
            if o["paid_at"] is not None:
                raise Refused("already_paid")
            self._set_order(o, paid_at=self.now())
            if o["kind"] == "food":
                self._take(o["seat"], o["account"], "food", method, o["total"], order_id=o["id"])
                self._after_payment(o)
                return None
            account = self.account(o["account"]) if o["account"] else self._new_guest(o["seat"])
            self._set_order(o, state="served", account=account["id"])
            self._take(o["seat"], account["id"], "time", method, o["total"], minutes=o["minutes"], order_id=o["id"])
            self._credit(account["id"], o["minutes"] * 60)
            if not self._session_of(account["id"]) and not self.live(o["seat"]):
                self._sit(o["seat"], self.account(account["id"]))  # they are waiting at this seat
            return account["login"] if account["kind"] == "guest" else None

    def _after_payment(self, o: sqlite3.Row) -> None:
        """Paying the last open bill of someone who already pressed End closes the seat."""
        s = self._one("SELECT * FROM sessions WHERE id = ? AND ended_at IS NULL", o["session"])
        if s and s["state"] == "settling" and not self.due(s):
            self._close(s)

    def cancel_order(self, order_id: int) -> None:
        with self._tx():
            o = self._order(order_id)
            if o["kind"] == "time" and o["paid_at"] is not None:
                raise Refused("not_now")  # void the payment instead: that also takes the time back
            self._set_order(o, state="cancelled")
            for p in self._all("SELECT id FROM payments WHERE order_id = ? AND voids IS NULL", o["id"]):
                if not self._one("SELECT 1 FROM payments WHERE voids = ?", p["id"]):
                    self.void(p["id"])
            self._after_payment(o)

    def set_sold_out(self, item_id: str, sold_out: bool) -> None:
        if not self.venue.item(item_id):
            raise Refused("no_such_item", 404)
        if sold_out:
            self.db.execute("INSERT OR IGNORE INTO sold_out VALUES (?)", (item_id,))
        else:
            self.db.execute("DELETE FROM sold_out WHERE item = ?", (item_id,))
        self.menu_changed = True

    # ---- the counter ----------------------------------------------------------------------

    def _take(self, seat, account, kind, method, amount, minutes=0, order_id=None) -> int:
        self.floor_changed = True
        return self.db.execute(
            "INSERT INTO payments (at, kind, method, amount, minutes, seat, account, order_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            (self.now(), kind, method, amount, minutes, seat, account, order_id),
        ).lastrowid

    def _credit(self, account_id: int, seconds: int) -> None:
        """Add (or, when negative, take back) prepaid time, also in the middle of a session."""
        s = self._session_of(account_id)
        running = s is not None and s["clock_from"] is not None
        if running:
            self._stop_clock(s)
        self.db.execute("UPDATE accounts SET balance = max(0, balance + ?) WHERE id = ?", (seconds, account_id))
        if not s:
            return
        if running:
            self._set(s, clock_from=self.now())
        elif s["state"] == "expired" and seconds > 0:
            self._set(s, state="active", clock_from=self.now(), expired_at=None)
        else:
            self._touch(s["seat"])

    def sell_ticket(self, seat: int, minutes: int, method: str = "cash") -> str:
        """Sell a package to a guest. Nothing starts yet: that is what the code is for, which this returns."""
        with self._tx():
            if self.live(self.check_seat(seat)):
                raise Refused("seat_taken")
            package = self.venue.package(minutes)
            if not package:
                raise Refused("bad_order", 422)
            guest = self._new_guest(seat)
            self._take(seat, guest["id"], "time", method, package["price"], minutes=minutes)
            self._credit(guest["id"], minutes * 60)
            self._overtake(seat)
            return guest["login"]

    def seat_guest(self, seat: int) -> None:
        """Start a walk-in who pays at the end, and so needs no ticket."""
        with self._tx():
            self._sit(seat, self._new_guest(seat), mode="postpaid")

    def seat_member(self, seat: int, account_id: int, postpaid: bool = False) -> None:
        """Somebody the counter knows, or a guest with a ticket, without a password or code."""
        self._sit(seat, self.account(account_id), mode="postpaid" if postpaid else "prepaid")

    def sell_time(self, account_id: int, minutes: int, method: str) -> None:
        with self._tx():
            package = self.venue.package(minutes)
            if not package:
                raise Refused("bad_order", 422)
            s = self._session_of(account_id)
            if s and s["mode"] == "postpaid":
                raise Refused("postpaid_session")
            self._take(s["seat"] if s else None, self.account(account_id)["id"], "time", method, package["price"], minutes=minutes)
            self._credit(account_id, minutes * 60)

    def give_time(self, account_id: int, minutes: int) -> None:
        """Free service time. It is recorded, so the owner can see how much was given away."""
        if not 1 <= minutes <= 600:
            raise Refused("bad_order", 422)
        with self._tx():
            s = self._session_of(account_id)
            if s and s["mode"] == "postpaid":
                raise Refused("postpaid_session")
            self._take(s["seat"] if s else None, self.account(account_id)["id"], "time", "free", 0, minutes=minutes)
            self._credit(account_id, minutes * 60)

    def pause(self, seat: int) -> None:
        with self._tx():
            s = self._need_live(seat)
            if s["state"] != "active":
                raise Refused("not_now")
            self._stop_clock(s)
            self._set(s, state="paused")

    def hold_clock(self, seat: int, since: int) -> None:
        """The PC has been silent since then: crashed, asleep or without a network. Its clock stands still until it is back."""
        s = self.live(seat)
        if not s or s["state"] != "active" or s["clock_from"] is None:
            return
        with self._tx():
            silent = self.now() - max(since, s["clock_from"])
            self.db.execute("UPDATE sessions SET clock_from = clock_from + ? WHERE id = ?", (silent, s["id"]))
            self._stop_clock(self._fresh(s))
            self._set(s, state="paused", held=1)

    def release_clock(self, seat: int) -> None:
        s = self.live(seat)
        if s and s["state"] == "paused" and s["held"]:
            self._set(s, state="active", clock_from=self.now(), held=0)

    def resume(self, seat: int) -> None:
        with self._tx():
            s = self._need_live(seat)
            if s["state"] == "settling" and s["mode"] == "prepaid" and not self.remaining(s):
                raise Refused("no_time")
            if s["state"] not in ("paused", "settling"):
                raise Refused("not_now")
            self._set(s, state="active", clock_from=self.now(), held=0)

    def move(self, seat: int, to: int) -> None:
        with self._tx():
            s = self._need_live(seat)
            if self.live(self.check_seat(to)):
                raise Refused("seat_taken")
            self._move(s, to)

    def _move(self, s: sqlite3.Row, to: int) -> None:
        self._stop_clock(s)  # so that time so far keeps the price of the old seat
        self._set(s, seat=to, away=0, per_hour=self.venue.zone_of(to).per_hour,
                  clock_from=self.now() if s["clock_from"] is not None else None)
        self.db.execute(
            "UPDATE orders SET seat = ? WHERE session = ? AND (state IN ('new', 'preparing') OR (state = 'served' AND paid_at IS NULL))",
            (to, s["id"]),
        )
        self.db.execute("UPDATE messages SET seat = ? WHERE session = ?", (to, s["id"]))
        self._touch(to)

    def settle(self, seat: int, method: str) -> int:
        """Take everything that is owed and end the session. Returns the amount taken."""
        with self._tx():
            s = self._need_live(seat)
            self._stop_clock(s)
            s = self._fresh(s)
            self._drop_time_requests(s)
            total = self.due(s)
            if charge := self.play_charge(s):
                self._take(seat, s["account"], "postpaid", method, charge, minutes=-(-self.elapsed(s) // 60))
            for o in self._unpaid_food(s):
                self._set_order(o, paid_at=self.now())
                self._take(seat, s["account"], "food", method, o["total"], order_id=o["id"])
            self._close(s)
            return total

    def void(self, payment_id: int) -> None:
        """Undo a payment: the money goes back, and so does prepaid time that is still unused."""
        with self._tx():
            p = self._one("SELECT * FROM payments WHERE id = ?", payment_id)
            if not p:
                raise Refused("no_such_payment", 404)
            if p["voids"] is not None or self._one("SELECT 1 FROM payments WHERE voids = ?", payment_id):
                raise Refused("already_void")
            self.db.execute(
                "INSERT INTO payments (at, kind, method, amount, minutes, seat, account, order_id, voids) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                (self.now(), p["kind"], p["method"], -p["amount"], -p["minutes"], p["seat"], p["account"], p["order_id"], p["id"]),
            )
            self.floor_changed = True
            if p["kind"] == "time":
                self._credit(p["account"], -p["minutes"] * 60)
            elif p["kind"] == "food":
                # The bill is open again: take the money another way, or cancel the order.
                self.db.execute("UPDATE orders SET paid_at = NULL WHERE id = ? AND state != 'cancelled'", (p["order_id"],))
                self._touch(p["seat"])

    # ---- messages -------------------------------------------------------------------------

    def say(self, seat: int, sender: str, body: str) -> None:
        body = body.strip()[:200]
        if not body:
            raise Refused("empty_message", 422)
        self._message(seat, sender, "text", body)

    def call_staff(self, seat: int) -> None:
        if not self._one("SELECT 1 FROM messages WHERE seat = ? AND kind = 'call' AND seen = 0", self.check_seat(seat)):
            self._message(seat, "seat", "call", "")

    def _message(self, seat: int, sender: str, kind: str, body: str) -> None:
        s = self.live(self.check_seat(seat))
        self.db.execute(
            "INSERT INTO messages (seat, session, at, sender, kind, body, seen) VALUES (?, ?, ?, ?, ?, ?, ?)",
            (seat, s["id"] if s else None, self.now(), sender, kind, body, int(sender == "counter")),
        )
        if sender == "seat":
            self._touch(seat, "call" if kind == "call" else "message", body=body)
        else:
            self._touch(seat)

    def mark_read(self, seat: int) -> None:
        self.db.execute("UPDATE messages SET seen = 1 WHERE seat = ? AND sender = 'seat'", (self.check_seat(seat),))
        self._touch(seat)

    # ---- snapshots for the screens --------------------------------------------------------

    def _session_view(self, s: sqlite3.Row) -> dict:
        account = self.account(s["account"])
        prepaid = s["mode"] == "prepaid"
        left = self.remaining(s) if prepaid else None
        return {
            "id": s["id"],
            "mode": s["mode"],
            "state": s["state"],
            "away": bool(s["away"]),
            "held": bool(s["held"]),
            "account": account["id"],
            "guest": account["kind"] == "guest",
            "name": account["name"],
            # A postpaid walk-in has nothing on the ticket, so there is no ticket to show.
            "ticket": account["login"] if account["kind"] == "guest" and prepaid else None,
            "started_at": s["started_at"],
            "clock_from": s["clock_from"],
            "used": s["used"],
            # Screens count towards ends_at while the clock runs, and show `left` while it is stopped.
            "ends_at": self.now() + left if prepaid and s["clock_from"] is not None else None,
            "left": left,
            "hold_until": s["expired_at"] + self.venue.hold if s["state"] == "expired" else None,
            "per_hour": s["per_hour"],
            "charge": self.play_charge(s),
            "due": self.due(s),
        }

    def _order_view(self, o: sqlite3.Row) -> dict:
        lines = self._all("SELECT * FROM order_lines WHERE order_id = ?", o["id"])
        return {
            **{k: o[k] for k in ("id", "kind", "seat", "state", "method", "tender", "note", "total", "minutes", "created_at")},
            "paid": o["paid_at"] is not None,
            "name": self.account(o["account"])["name"] if o["account"] and o["kind"] == "time" else None,
            "lines": [
                {"item": l["item"], "name": {"en": l["name_en"], "ko": l["name_ko"]}, "price": l["price"], "qty": l["qty"]}
                for l in lines
            ],
        }

    def seat_view(self, seat: int) -> dict:
        s = self.live(seat)
        orders = self._all(
            "SELECT * FROM orders WHERE session = ? ORDER BY id DESC LIMIT 20" if s
            else "SELECT * FROM orders WHERE seat = ? AND session IS NULL AND state = 'new' AND paid_at IS NULL",
            s["id"] if s else seat,
        )
        # Without a session only what the counter just said, so that it reaches whoever is there.
        messages = self._all(
            "SELECT * FROM messages WHERE session = ? ORDER BY id DESC LIMIT 30" if s
            else "SELECT * FROM messages WHERE seat = ? AND session IS NULL AND sender = 'counter' AND at > ? ORDER BY id DESC LIMIT 30",
            *((s["id"],) if s else (seat, self.now() - 600)),
        )
        return {
            "seat": seat,
            "session": self._session_view(s) if s else None,
            "orders": [self._order_view(o) for o in orders],
            "messages": [{k: m[k] for k in ("id", "at", "sender", "kind", "body")} for m in reversed(messages)],
        }

    def floor_view(self) -> dict:
        live = {s["seat"]: s for s in self._all("SELECT * FROM sessions WHERE ended_at IS NULL")}
        unread: dict[int, list] = {}
        for m in self._all("SELECT * FROM messages WHERE sender = 'seat' AND seen = 0 ORDER BY id"):
            unread.setdefault(m["seat"], []).append({k: m[k] for k in ("id", "at", "kind", "body")})
        tickets = {  # sold and not in use, by seat. The last one sold counts.
            a["login"][:-4]: {"code": a["login"], "account": a["id"], "left": a["balance"]}
            for a in self._all(
                "SELECT * FROM accounts WHERE kind = 'guest' AND balance > 0 AND id NOT IN (SELECT account FROM sessions WHERE ended_at IS NULL) ORDER BY id"
            )
        }
        orders = self._all(
            "SELECT * FROM orders WHERE state IN ('new', 'preparing') OR (state = 'served' AND paid_at IS NULL) ORDER BY id"
        )
        return {
            "seats": [
                dummies.seat(self.venue, n, self.now()) if n not in self.real else {
                    "id": n,
                    "online": n in self.online,
                    "session": self._session_view(live[n]) if n in live else None,
                    "ticket": tickets.get(str(n)) if n not in live else None,
                    "unread": unread.get(n, []),
                }
                for n in self.venue.seats
            ],
            "orders": [self._order_view(o) for o in orders],
            "today": self.totals(self.business_day()),
        }

    def conversation(self, seat: int) -> list[dict]:
        rows = self._all("SELECT * FROM messages WHERE seat = ? ORDER BY id DESC LIMIT 50", self.check_seat(seat))
        return [{k: m[k] for k in ("id", "at", "sender", "kind", "body")} for m in reversed(rows)]

    def sold_out(self) -> list[str]:
        return [r["item"] for r in self._all("SELECT item FROM sold_out ORDER BY item")]

    def members(self, query: str = "") -> list[dict]:
        like = "%" + query.strip().lower().replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_") + "%"
        rows = self._all(
            "SELECT * FROM accounts WHERE (kind = 'member' OR balance > 0) AND (login LIKE ? ESCAPE '\\' OR lower(name) LIKE ? ESCAPE '\\') ORDER BY kind DESC, login LIMIT 100",
            like, like,
        )
        out = []
        for a in rows:
            s = self._session_of(a["id"])
            left = self.remaining(s) if s and s["mode"] == "prepaid" else a["balance"]
            out.append({"id": a["id"], "guest": a["kind"] == "guest", "login": a["login"], "name": a["name"],
                        "left": left, "seat": s["seat"] if s else None, "since": a["created_at"]})
        return out

    # ---- sales ----------------------------------------------------------------------------

    def business_day(self, at: int | None = None) -> str:
        hour, minute = self.venue.day_starts_at
        local = datetime.fromtimestamp(self.now() if at is None else at)
        return (local - timedelta(hours=hour, minutes=minute)).date().isoformat()

    def _day_bounds(self, day: str) -> tuple[int, int]:
        try:
            start = datetime.strptime(day, "%Y-%m-%d").replace(hour=self.venue.day_starts_at[0], minute=self.venue.day_starts_at[1])
        except ValueError:
            raise Refused("bad_day", 422) from None
        return int(start.timestamp()), int((start + timedelta(days=1)).timestamp())

    def totals(self, day: str) -> dict:
        rows = self._all(
            "SELECT kind, method, SUM(amount) AS amount, SUM(minutes) AS minutes FROM payments WHERE at >= ? AND at < ? GROUP BY kind, method",
            *self._day_bounds(day),
        )
        money = lambda **want: sum(r["amount"] for r in rows if all(r[k] in v for k, v in want.items()))
        return {
            "day": day,
            "total": money(),
            "time": money(kind=("time", "postpaid")),
            "food": money(kind=("food",)),
            "cash": money(method=("cash",)),
            "card": money(method=("card",)),
            "free_minutes": sum(r["minutes"] for r in rows if r["method"] == "free"),
        }

    def sales(self, day: str) -> dict:
        rows = self._all(
            """SELECT p.*, a.name, a.kind AS who, EXISTS (SELECT 1 FROM payments v WHERE v.voids = p.id) AS voided
               FROM payments p LEFT JOIN accounts a ON a.id = p.account
               WHERE p.at >= ? AND p.at < ? ORDER BY p.id DESC""",
            *self._day_bounds(day),
        )
        return {
            "totals": self.totals(day),
            "rows": [
                {**{k: r[k] for k in ("id", "at", "kind", "method", "amount", "minutes", "seat", "voids")},
                 "name": r["name"], "guest": r["who"] == "guest", "voided": bool(r["voided"])}
                for r in rows
            ],
        }

    # ---- seat PCs -------------------------------------------------------------------------

    def set_online(self, seat: int, online: bool, quietly: bool = False) -> None:
        if online == (seat in self.online):
            return
        (self.online.add if online else self.online.discard)(seat)
        self.floor_changed = True
        # A PC that drops out mid-session may have been unplugged.
        if not online and not quietly and (s := self.live(seat)) and s["state"] in ("active", "paused"):
            self.alerts.append({"kind": "offline", "seat": seat})
