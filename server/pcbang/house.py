"""Families, their adults and their seats: every rule that the server keeps, and nothing about the network.

A seat is one PC and the kid who plays at it. Whatever an adult does takes that adult along, and finds seats, codes
and orders in their own family only. Whatever a PC says takes the seat that its key belongs to.
"""

from __future__ import annotations

import json
import secrets
import sqlite3
import time
from collections.abc import Callable
from contextlib import contextmanager
from dataclasses import dataclass
from datetime import date, timedelta
from zoneinfo import ZoneInfo

from . import days
from .auth import Brake, digits, hash_token, letters, new_token

FIRST_SEAT = 7
SEATS = 30  # in a family
CODES = 50  # that wait to be used at a seat
SNACKS = 40
JOIN_WINDOW = 3600
INVITE_WINDOW = 7 * 86400
SIGNED_IN = 400 * 86400  # the longest that browsers keep a cookie
KEEP = 30 * 86400
KEEP_CRASHES = 90 * 86400
KEEP_DAYS = 400
FRESH = 15 * 60  # a crash that a PC tells of this soon has only just happened
SEAM = 90  # seconds. A PC tells of a long evening in pieces, and they belong together if there is no more than this between them

LANGUAGES = ("en", "ko")
SNACKS_AT_FIRST = {
    "en": ("Ramen", "Toast", "Fruit", "Popcorn", "Water", "Juice"),
    "ko": ("라면", "토스트", "과일", "팝콘", "물", "주스"),
}


def _hours(minutes: int, start: int, end: int) -> dict:
    return {"minutes": minutes, "from": start * 60, "to": end * 60}


# Until somebody chooses: an hour on school days, more on the weekend, and from Monday on.
WEEK = [_hours(60, 15, 21)] * 4 + [_hours(120, 15, 22), _hours(180, 10, 22), _hours(120, 10, 21)]


class Refused(Exception):
    """`code` has a translation under the same name in the screens."""

    def __init__(self, code: str, status: int = 409, **detail):
        super().__init__(code)
        self.code, self.status, self.detail = code, status, detail


@dataclass(frozen=True)
class Adult:
    id: int
    family: int
    login: str
    owner: bool


def tidy(text: str, longest: int) -> str:
    return " ".join("".join(c if c.isprintable() else " " for c in text).split())[:longest]


class House:
    def __init__(self, db: sqlite3.Connection, now: Callable[[], int] | None = None):
        self.db, self.now = db, now or (lambda: int(time.time()))
        self.guesses = Brake(self.now)
        self.changed: set[int] = set()  # families whose counters have to hear of it
        self.plans: set[int] = set()  # and seats whose PC has to
        self.views: set[int] = set()
        self.alerts: list[tuple[int, dict]] = []  # for the counters of a family
        self.spoken: list[tuple[int, str]] = []  # for a seat, to be read out there
        self.pages: dict[int, int] = {}  # goes up whenever a family's story has something new
        self._blocked: dict[tuple[int, str], int] = {}  # when the counter last heard of a game that may not run
        self._wishes: dict[int, list[int]] = {}

    def _one(self, sql: str, *values) -> sqlite3.Row | None:
        return self.db.execute(sql, values).fetchone()

    def _all(self, sql: str, *values) -> list[sqlite3.Row]:
        return self.db.execute(sql, values).fetchall()

    @contextmanager
    def _together(self):
        """All of it or nothing."""
        self.db.execute("BEGIN IMMEDIATE")
        try:
            yield
        except BaseException:
            self.db.execute("ROLLBACK")
            raise
        self.db.execute("COMMIT")

    def setting(self, key: str, first: Callable[[], str]) -> str:
        """What this server made up once and keeps."""
        self.db.execute("INSERT OR IGNORE INTO settings VALUES (?, ?)", (key, first()))
        return self._one("SELECT value FROM settings WHERE key = ?", key)["value"]

    # ---- adults ---------------------------------------------------------------------------

    @property
    def claimed(self) -> bool:
        return self._one("SELECT 1 FROM adults LIMIT 1") is not None

    def _adult(self, row: sqlite3.Row) -> Adult:
        return Adult(row["id"], row["family"], row["login"], bool(row["owner"]))

    def _add_adult(self, family: int, login: str, secret: str, owner: bool = False) -> Adult:
        login = tidy(login, 40)
        if len(login) < 2:
            raise Refused("name_too_short")
        try:
            sql = "INSERT INTO adults (family, login, secret, owner, created_at, seen_at) VALUES (?, ?, ?, ?, ?, ?) RETURNING *"
            row = self.db.execute(sql, (family, login, secret, owner, self.now(), self.now())).fetchone()
        except sqlite3.IntegrityError:
            raise Refused("name_taken") from None
        self.changed.add(family)
        return self._adult(row)

    def new_family(self, login: str, secret: str, name: str, zone: str, language: str, owner: bool = False) -> Adult:
        if zone not in days.zones():
            raise Refused("no_such_zone")
        language = language if language in LANGUAGES else "en"
        with self._together():
            if owner and self.claimed:
                raise Refused("claimed")
            sql = "INSERT INTO families (name, zone, language, created_at) VALUES (?, ?, ?, ?) RETURNING id"
            family = self.db.execute(sql, (tidy(name, 40) or tidy(login, 40), zone, language, self.now())).fetchone()["id"]
            self.db.executemany("INSERT INTO snacks (family, name) VALUES (?, ?)", [(family, snack) for snack in SNACKS_AT_FIRST[language]])
            return self._add_adult(family, login, secret, owner)

    def secret_of(self, login: str) -> tuple[Adult | None, str | None]:
        row = self._one("SELECT * FROM adults WHERE login = ?", tidy(login, 40))
        return (self._adult(row), row["secret"]) if row else (None, None)

    def sign_in(self, who: Adult) -> str:
        """The token that a browser shows from now on."""
        token, hashed = new_token()
        now = self.now()
        self.db.execute("DELETE FROM tokens WHERE expires_at <= ?", (now,))
        self.db.execute("INSERT INTO tokens VALUES (?, ?, ?)", (hashed, who.id, now + SIGNED_IN))
        self.db.execute("UPDATE adults SET seen_at = ? WHERE id = ?", (now, who.id))
        return token

    def signed_in(self, token: str | None) -> Adult | None:
        if not token:
            return None
        sql = "SELECT adults.* FROM tokens JOIN adults ON adults.id = tokens.adult WHERE hash = ? AND expires_at > ?"
        row = self._one(sql, hash_token(token), self.now())
        return self._adult(row) if row else None

    def sign_out(self, token: str) -> None:
        self.db.execute("DELETE FROM tokens WHERE hash = ?", (hash_token(token),))

    def set_password(self, adult: int, secret: str) -> None:
        with self._together():
            self.db.execute("UPDATE adults SET secret = ? WHERE id = ?", (secret, adult))
            self.db.execute("DELETE FROM tokens WHERE adult = ?", (adult,))  # everywhere else has to sign in again

    def remove_adult(self, who: Adult, adult: int) -> None:
        row = self._one("SELECT * FROM adults WHERE id = ? AND family = ?", adult, who.family)
        if not row:
            raise Refused("nobody", 404)
        if row["owner"] or row["id"] == who.id:
            raise Refused("has_to_stay")
        self.db.execute("DELETE FROM adults WHERE id = ?", (adult,))
        self.changed.add(who.family)

    def invite(self, who: Adult, kind: str, adult: int | None = None) -> dict:
        """A link that somebody opens once: to join this family, to start one of their own, or to choose a new password."""
        if kind == "family" and not who.owner:
            raise Refused("owner_only", 403)
        if kind == "password":
            row = self._one("SELECT family FROM adults WHERE id = ?", adult)
            if not row or (row["family"] != who.family and not who.owner):
                raise Refused("nobody", 404)
        token, hashed = new_token()
        until = self.now() + INVITE_WINDOW
        family = who.family if kind == "adult" else None
        self.db.execute("DELETE FROM invites WHERE expires_at <= ?", (self.now(),))
        self.db.execute("INSERT INTO invites VALUES (?, ?, ?, ?, ?)", (hashed, kind, family, adult if kind == "password" else None, until))
        return {"code": token, "until": until}

    def invited(self, code: str) -> dict:
        """What an invitation is for."""
        row = self._one("SELECT * FROM invites WHERE hash = ? AND expires_at > ?", hash_token(code), self.now())
        if not row:
            raise Refused("invite_over", 404)
        family = self._one("SELECT name FROM families WHERE id = ?", row["family"])
        login = self._one("SELECT login FROM adults WHERE id = ?", row["adult"])
        return {"kind": row["kind"], "family": family and family["name"], "login": login and login["login"], "adult": row["adult"], "to": row["family"]}

    def accept(self, code: str, login: str, secret: str, family: str, zone: str, language: str) -> Adult:
        invite = self.invited(code)
        if invite["kind"] == "password":
            self.set_password(invite["adult"], secret)
            who = self._adult(self._one("SELECT * FROM adults WHERE id = ?", invite["adult"]))
        elif invite["kind"] == "adult":
            who = self._add_adult(invite["to"], login, secret)
        else:
            who = self.new_family(login, secret, family, zone, language)
        self.db.execute("DELETE FROM invites WHERE hash = ?", (hash_token(code),))
        return who

    # ---- families -------------------------------------------------------------------------

    def family(self, family: int) -> sqlite3.Row:
        return self._one("SELECT * FROM families WHERE id = ?", family)

    def set_family(self, who: Adult, name: str | None = None, zone: str | None = None, language: str | None = None) -> None:
        old = self.family(who.family)
        if zone is not None and zone not in days.zones():
            raise Refused("no_such_zone")
        new = (tidy(name or "", 40) or old["name"], zone or old["zone"], language if language in LANGUAGES else old["language"])
        self.db.execute("UPDATE families SET name = ?, zone = ?, language = ? WHERE id = ?", (*new, who.family))
        self._everybody(who.family)

    def _everybody(self, family: int) -> None:
        seats = {row["id"] for row in self._all("SELECT id FROM seats WHERE family = ?", family)}
        self.changed.add(family)
        self.plans |= seats
        self.views |= seats

    def families(self, who: Adult) -> list[dict]:
        """For whoever runs the server: who is here, and nothing about what they do."""
        if not who.owner:
            raise Refused("owner_only", 403)
        adults: dict[int, list] = {}
        for row in self._all("SELECT id, family, login, seen_at FROM adults ORDER BY id"):
            adults.setdefault(row["family"], []).append({"id": row["id"], "login": row["login"], "seen_at": row["seen_at"]})
        sql = "SELECT family, count(*) AS seats, max(seen_at) AS seen_at FROM seats GROUP BY family"
        seats = {row["family"]: row for row in self._all(sql)}
        return [{
            "id": f["id"], "name": f["name"], "mine": f["id"] == who.family, "since": f["created_at"], "adults": adults.get(f["id"], []),
            "seats": seats[f["id"]]["seats"] if f["id"] in seats else 0, "seen_at": seats[f["id"]]["seen_at"] if f["id"] in seats else None,
        } for f in self._all("SELECT * FROM families ORDER BY id")]

    def remove_family(self, who: Adult, family: int) -> list[int]:
        """With all that is known about it. Its PCs are free again. Returns their seats."""
        if family != who.family and not who.owner:
            raise Refused("owner_only", 403)
        if self._one("SELECT 1 FROM adults WHERE family = ? AND owner", family):
            raise Refused("has_to_stay")
        seats = self._all("SELECT id, key FROM seats WHERE family = ?", family)
        with self._together():
            self._remember_keys(seats)
            self.db.execute("DELETE FROM families WHERE id = ?", (family,))
        return [row["id"] for row in seats]

    def _remember_keys(self, seats: list[sqlite3.Row]) -> None:
        self.db.executemany("INSERT OR IGNORE INTO let_go VALUES (?, ?)", [(row["key"], self.now()) for row in seats if row["key"]])

    def add_snack(self, who: Adult, name: str) -> None:
        name = tidy(name, 40)
        if not name:
            raise Refused("name_too_short")
        before = next((s for s in self._snacks(who.family) if s["name"].casefold() == name.casefold()), None)
        if before:  # there is some again
            return self.set_snack(who, before["id"], False)
        if self._one("SELECT count(*) AS n FROM snacks WHERE family = ?", who.family)["n"] >= SNACKS:
            raise Refused("too_many")
        self.db.execute("INSERT INTO snacks (family, name) VALUES (?, ?)", (who.family, name))
        self._everybody(who.family)

    def set_snack(self, who: Adult, snack: int, gone: bool) -> None:
        self.db.execute("UPDATE snacks SET gone = ? WHERE id = ? AND family = ?", (gone, snack, who.family))
        self._everybody(who.family)

    def drop_snack(self, who: Adult, snack: int) -> None:
        self.db.execute("DELETE FROM snacks WHERE id = ? AND family = ?", (snack, who.family))
        self._everybody(who.family)

    # ---- seats ----------------------------------------------------------------------------

    def seat(self, who: Adult, number: int) -> sqlite3.Row:
        row = self._one("SELECT * FROM seats WHERE family = ? AND number = ?", who.family, number)
        if not row:
            raise Refused("no_such_seat", 404)
        return row

    def seat_of(self, seat: int) -> sqlite3.Row:
        row = self._one("SELECT * FROM seats WHERE id = ?", seat)
        if not row:
            raise Refused("no_such_seat", 404)
        return row

    def _set(self, seat: sqlite3.Row, **values) -> None:
        names = ", ".join(f"{name} = ?" for name in values)
        self.db.execute(f"UPDATE seats SET {names} WHERE id = ?", (*values.values(), seat["id"]))
        self.changed.add(seat["family"])
        self.plans.add(seat["id"])

    def add_seat(self, who: Adult, name: str) -> int:
        """The first is number 7, because somebody has to be lucky."""
        name = tidy(name, 40)
        if not name:
            raise Refused("name_too_short")
        taken = {row["number"] for row in self._all("SELECT number FROM seats WHERE family = ?", who.family)}
        if len(taken) >= SEATS:
            raise Refused("too_many")
        number = next(n for n in range(FIRST_SEAT, FIRST_SEAT + SEATS) if n not in taken)
        sql = "INSERT INTO seats (family, number, name, week, release) VALUES (?, ?, ?, ?, ?)"
        self.db.execute(sql, (who.family, number, name, json.dumps(WEEK), digits(6)))
        self.changed.add(who.family)
        return number

    def join_code(self, who: Adult, number: int) -> dict:
        """What to type into PC Bang on the PC that belongs to this seat."""
        seat = self.seat(who, number)
        while True:
            code, until = letters(8), self.now() + JOIN_WINDOW
            try:
                self.db.execute("UPDATE seats SET code = ?, code_until = ? WHERE id = ?", (hash_token(code), until, seat["id"]))
                return {"code": code, "until": until}
            except sqlite3.IntegrityError:  # another family has just the same
                continue

    def join(self, code: str, pc: str) -> tuple[int, str]:
        """A PC is a seat from now on. Returns which, and the key that the PC shows from then on."""
        code = "".join(c for c in code.upper() if c.isalnum())
        row = self._one("SELECT * FROM seats WHERE code = ? AND code_until > ?", hash_token(code), self.now())
        if not row:
            raise Refused("wrong_code", 401)
        key, hashed = new_token()
        with self._together():
            self._remember_keys([row])  # another PC may have had this seat before
            self._set(row, key=hashed, pc=tidy(pc, 40), joined_at=self.now(), seen_at=self.now(), heard=0, code=None, code_until=None)
        self.views.add(row["id"])
        self.note(row["id"], "joined", pc=tidy(pc, 40))
        return row["id"], key

    def seat_by_key(self, key: str) -> int | None:
        row = self._one("SELECT id FROM seats WHERE key = ?", hash_token(key))
        return row["id"] if row else None

    def was_let_go(self, key: str) -> bool:
        return self._one("SELECT 1 FROM let_go WHERE key = ?", hash_token(key)) is not None

    def let_go(self, who: Adult, number: int) -> int:
        """The PC is free again, and what is known about the seat is deleted."""
        seat = self.seat(who, number)
        with self._together():
            self._remember_keys([seat])
            self.db.execute("DELETE FROM seats WHERE id = ?", (seat["id"],))
        self.changed.add(who.family)
        return seat["id"]

    def released(self, seat: int) -> None:
        """An adult has typed the seat's release code at the PC, which is nobody's now. The seat waits for the next one."""
        row = self.seat_of(seat)
        self._set(row, key=None, joined_at=None, release=digits(6))  # whoever saw the old one cannot use it again
        self.note(seat, "released")
        self.alert(row, "released")

    def rename(self, who: Adult, number: int, name: str) -> None:
        self._set(self.seat(who, number), name=tidy(name, 40) or self.seat(who, number)["name"])

    def seen(self, seat: int, version: str | None = None) -> None:
        self.db.execute("UPDATE seats SET seen_at = ?, version = coalesce(?, version) WHERE id = ?", (self.now(), version, seat))

    def set_found(self, seat: int, found: list[dict]) -> None:
        row, new = self.seat_of(seat), json.dumps(found, ensure_ascii=False)
        if row["found"] != new:
            self.db.execute("UPDATE seats SET found = ? WHERE id = ?", (new, seat))
            self.changed.add(row["family"])

    # ---- time -----------------------------------------------------------------------------

    def _zone(self, family: int) -> ZoneInfo:
        return ZoneInfo(self.family(family)["zone"])

    def today(self, seat: sqlite3.Row) -> dict:
        """How this day is for a seat, as its PC knows it."""
        return self._days(seat)[0]

    def _days(self, seat: sqlite3.Row) -> list[dict]:
        rows = self._all("SELECT day, used, extra FROM days WHERE seat = ? ORDER BY day DESC LIMIT 20", seat["id"])
        extra, used = {r["day"]: r["extra"] for r in rows}, {r["day"]: r["used"] for r in rows}
        return days.ahead(self.now(), self._zone(seat["family"]), json.loads(seat["week"]), extra, used)

    def _more(self, seat: sqlite3.Row, minutes: int) -> None:
        """Changes this day's time. More always is that much more to play, and less never takes what was already used."""
        day = self.today(seat)
        allow = max(day["allow"], day["used"]) + minutes * 60 if minutes > 0 else max(day["used"], day["allow"] + minutes * 60)
        sql = "INSERT INTO days (seat, day, extra, allow) VALUES (?, ?, ?, ?) ON CONFLICT DO UPDATE SET extra = extra + excluded.extra, allow = excluded.allow"
        self.db.execute(sql, (seat["id"], day["day"], allow - day["allow"], allow))
        self.changed.add(seat["family"])
        self.plans.add(seat["id"])

    def give(self, who: Adult, number: int, minutes: int) -> None:
        """Time from an adult counts at once, whatever the hours are, and ends a stop."""
        self._give(self.seat(who, number), minutes, who.login)

    def _give(self, seat: sqlite3.Row, minutes: int, by: str) -> None:
        self._more(seat, minutes)
        if minutes > 0:
            self._set(seat, stopped_until=0, late_until=max(seat["late_until"], self.now() + minutes * 60))
        self.note(seat["id"], "given", minutes=minutes, by=by)

    def stop(self, who: Adult, number: int) -> None:
        """No more games for this day."""
        seat = self.seat(who, number)
        self._set(seat, stopped_until=self.today(seat)["end"], late_until=0)
        self.note(seat["id"], "stopped", by=who.login)

    def resume(self, who: Adult, number: int) -> None:
        seat = self.seat(who, number)
        self._set(seat, stopped_until=0)
        self.note(seat["id"], "resumed", by=who.login)

    def set_week(self, who: Adult, number: int, week: list[dict]) -> None:
        for day in week:
            if not (0 <= day["minutes"] <= 24 * 60 and 0 <= day["from"] <= day["to"] <= 24 * 60 + days.TURN):
                raise Refused("bad_request", 422)
        if len(week) != 7:
            raise Refused("bad_request", 422)
        self._set(self.seat(who, number), week=json.dumps(week))

    def set_limits(self, who: Adult, number: int, on: bool) -> None:
        seat = self.seat(who, number)
        if bool(seat["limits"]) != on:
            self._set(seat, limits=on)
            self.note(seat["id"], "limits", on=on, by=who.login)

    def set_rule(self, who: Adult, number: int, game: str, rule: str) -> None:
        """time: it counts, as every game does. free: always allowed. never: not at all."""
        seat = self.seat(who, number)
        rules = {**json.loads(seat["rules"]), game: rule}
        if rule == "time":
            del rules[game]
        if len(rules) > 500:
            raise Refused("too_many")
        self._set(seat, rules=json.dumps(rules, ensure_ascii=False))

    def set_own(self, who: Adult, number: int, file: str, name: str, game: bool) -> None:
        """A program that PC Bang did not take for a game, although it is one."""
        seat = self.seat(who, number)
        own = [o for o in json.loads(seat["own"]) if o["file"].lower() != file.lower()]
        if game:
            own.append({"file": file, "name": tidy(name, 60) or file})
        if len(own) > 200:
            raise Refused("too_many")
        self._set(seat, own=json.dumps(own, ensure_ascii=False))

    def used(self, seat: int, day: str, seconds: int) -> bool:
        """What the PC has counted. It only ever goes up. Returns whether that was new."""
        row = self._one("SELECT used FROM days WHERE seat = ? AND day = ?", seat, day)
        if seconds <= (row["used"] if row else 0):
            return False
        known = next((d["allow"] for d in self._days(self.seat_of(seat))[:1] if d["day"] == day), None)
        sql = "INSERT INTO days (seat, day, used, allow) VALUES (?, ?, ?, ?) ON CONFLICT DO UPDATE SET used = excluded.used, allow = coalesce(excluded.allow, allow)"
        self.db.execute(sql, (seat, day, seconds, known))
        return True

    # ---- codes ----------------------------------------------------------------------------

    def make_code(self, who: Adult, number: int, minutes: int) -> dict:
        """Four digits that are worth time at this seat, for a label or a slip of paper."""
        seat = self.seat(who, number)
        if self._one("SELECT count(*) AS n FROM codes WHERE seat = ?", seat["id"])["n"] >= CODES:
            raise Refused("too_many")
        while True:
            code = digits(4)
            try:
                sql = "INSERT INTO codes (seat, code, minutes, created_at) VALUES (?, ?, ?, ?) RETURNING id"
                made = self.db.execute(sql, (seat["id"], code, minutes, self.now())).fetchone()["id"]
            except sqlite3.IntegrityError:
                continue
            self.changed.add(who.family)
            return {"id": made, "seat": number, "name": seat["name"], "code": code, "minutes": minutes}

    def drop_code(self, who: Adult, code: int) -> None:
        self.db.execute("DELETE FROM codes WHERE id = ? AND seat IN (SELECT id FROM seats WHERE family = ?)", (code, who.family))
        self.changed.add(who.family)

    def use_code(self, seat: int, code: str) -> int:
        """Somebody types it in at the seat. It keeps for another day if this one is over. Returns the minutes."""
        row, who = self.seat_of(seat), f"code {seat}"
        if wait := self.guesses.wait(who):
            raise Refused("too_many_tries", 429, wait=wait)
        code = "".join(c for c in code if c.isdigit())
        found = self._one("SELECT * FROM codes WHERE seat = ? AND code = ?", seat, code)
        if not found:
            if self.guesses.miss(who) == 10:
                self.note(seat, "guessing")
                self.alert(row, "guessing")
            raise Refused("wrong_code", 401)
        self.guesses.clear(who)
        now, day = self.now(), self.today(row)
        if not row["limits"]:
            raise Refused("no_limits")
        if row["stopped_until"] > now:
            raise Refused("stopped")
        if now >= max(day["to"], row["late_until"]):
            raise Refused("day_over")
        with self._together():
            self.db.execute("DELETE FROM codes WHERE id = ?", (found["id"],))
            self._more(row, found["minutes"])
        self.note(seat, "code", minutes=found["minutes"])
        self.alert(row, "code", minutes=found["minutes"])
        return found["minutes"]

    # ---- what a seat asks for -------------------------------------------------------------

    def ask(self, seat: int, minutes: int, note: str) -> None:
        """One wish at a time: another one takes its place."""
        row = self.seat_of(seat)
        if not row["limits"]:
            raise Refused("no_limits")
        self._not_too_often(seat)
        self.db.execute("DELETE FROM asks WHERE seat = ? AND answer IS NULL", (seat,))
        self.db.execute("INSERT INTO asks (seat, minutes, note, at) VALUES (?, ?, ?, ?)", (seat, minutes, tidy(note, 200), self.now()))
        self.note(seat, "ask", minutes=minutes)
        self.alert(row, "ask", minutes=minutes, note=tidy(note, 200))
        self._both(row)

    def withdraw(self, seat: int) -> None:
        self.db.execute("DELETE FROM asks WHERE seat = ? AND answer IS NULL", (seat,))
        self._both(self.seat_of(seat))

    def answer(self, who: Adult, ask: int, minutes: int) -> None:
        sql = "SELECT asks.*, seats.number FROM asks JOIN seats ON seats.id = asks.seat WHERE asks.id = ? AND family = ? AND answer IS NULL"
        row = self._one(sql, ask, who.family)
        if not row:
            raise Refused("ask_gone", 404)
        self.db.execute("UPDATE asks SET answer = ?, answered_at = ? WHERE id = ?", (minutes, self.now(), ask))
        seat = self.seat_of(row["seat"])
        if minutes:
            self._give(seat, minutes, who.login)
        else:
            self.note(seat["id"], "declined", by=who.login)
        self._both(seat)

    def order(self, seat: int, items: dict[int, int], note: str) -> None:
        row = self.seat_of(seat)
        names = {s["id"]: s["name"] for s in self._all("SELECT id, name FROM snacks WHERE family = ? AND NOT gone", row["family"])}
        wanted = [{"name": names[snack], "count": n} for snack, n in items.items() if n > 0 and snack in names]
        if not wanted or len(wanted) < sum(1 for n in items.values() if n > 0):
            raise Refused("snack_gone")
        if self._one("SELECT count(*) AS n FROM orders WHERE seat = ? AND state IN ('new', 'coming')", seat)["n"] >= 3:
            raise Refused("too_many")
        self._not_too_often(seat)
        sql = "INSERT INTO orders (seat, state, items, note, at) VALUES (?, 'new', ?, ?, ?)"
        self.db.execute(sql, (seat, json.dumps(wanted, ensure_ascii=False), tidy(note, 200), self.now()))
        self.note(seat, "order", items=wanted)
        self.alert(row, "order", items=wanted)
        self._both(row)

    def advance(self, who: Adult, order: int, to: str) -> None:
        sql = "SELECT orders.seat FROM orders JOIN seats ON seats.id = orders.seat WHERE orders.id = ? AND family = ? AND state IN ('new', 'coming')"
        row = self._one(sql, order, who.family)
        if not row:
            raise Refused("order_gone", 404)
        self.db.execute("UPDATE orders SET state = ? WHERE id = ?", (to, order))
        self._both(self.seat_of(row["seat"]))

    def cancel_order(self, seat: int, order: int) -> None:
        """As long as nobody has started on it."""
        if not self.db.execute("UPDATE orders SET state = 'cancelled' WHERE id = ? AND seat = ? AND state = 'new'", (order, seat)).rowcount:
            raise Refused("order_gone", 404)
        self._both(self.seat_of(seat))

    def say(self, seat: int, body: str, call: bool = False) -> None:
        row, body = self.seat_of(seat), tidy(body, 500)
        if not body and not call:
            raise Refused("nothing_said")
        self._not_too_often(seat)
        sql = "INSERT INTO messages (seat, at, sender, kind, body) VALUES (?, ?, '', ?, ?)"
        self.db.execute(sql, (seat, self.now(), "call" if call else "text", body))
        self.alert(row, "call" if call else "message", body=body)
        if call:
            self.note(seat, "call")
        self._both(row)

    def reply(self, who: Adult, number: int, body: str) -> None:
        seat, body = self.seat(who, number), tidy(body, 500)
        if not body:
            raise Refused("nothing_said")
        self.db.execute("INSERT INTO messages (seat, at, sender, kind, body) VALUES (?, ?, ?, 'text', ?)", (seat["id"], self.now(), who.login, body))
        self.db.execute("UPDATE messages SET seen = 1 WHERE seat = ? AND sender = ''", (seat["id"],))
        self.spoken.append((seat["id"], body))
        self._both(seat)

    def read(self, who: Adult, number: int) -> None:
        seat = self.seat(who, number)
        if self.db.execute("UPDATE messages SET seen = 1 WHERE seat = ? AND sender = '' AND NOT seen", (seat["id"],)).rowcount:
            self.changed.add(who.family)

    def read_at_seat(self, seat: int) -> None:
        if self.db.execute("UPDATE messages SET seen = 1 WHERE seat = ? AND sender != '' AND NOT seen", (seat,)).rowcount:
            self.views.add(seat)

    def _not_too_often(self, seat: int) -> None:
        """Each wish rings at the counter."""
        now = self.now()
        recent = [at for at in self._wishes.get(seat, ()) if now - at < 60]
        if len(recent) >= 10:
            raise Refused("too_many_tries", 429, wait=60 - (now - recent[0]))
        self._wishes[seat] = [*recent, now]

    def _both(self, seat: sqlite3.Row) -> None:
        self.changed.add(seat["family"])
        self.views.add(seat["id"])

    # ---- what happened --------------------------------------------------------------------

    def note(self, seat: int, kind: str, at: int | None = None, **detail) -> None:
        sql = "INSERT INTO events (seat, at, kind, detail) VALUES (?, ?, ?, ?)"
        self.db.execute(sql, (seat, self.now() if at is None else at, kind, json.dumps(detail, ensure_ascii=False)))
        self.turn_page(self.seat_of(seat)["family"])

    def turn_page(self, family: int) -> None:
        self.pages[family] = self.pages.get(family, 0) + 1
        self.changed.add(family)

    def alert(self, seat: sqlite3.Row, kind: str, **detail) -> None:
        self.alerts.append((seat["family"], {"kind": kind, "seat": seat["number"], "name": seat["name"], **detail}))

    def heard(self, seat: int, events: list[dict]) -> int:
        """What a PC has to tell, perhaps from hours without a connection. It numbers its events, and says them again
        until it knows that they have arrived. Returns the number up to which they have."""
        row, now = self.seat_of(seat), self.now()
        last = row["heard"]
        for event in events:
            if event["n"] <= last:
                continue
            last = event["n"]
            at, kind = min(event["at"], now), event["kind"]
            game = {"id": event["id"], "name": event["name"]}
            if kind in ("on", "game"):
                self._span(seat, kind, game, min(event["since"] or at, at), at)
                self.turn_page(row["family"])
            elif kind == "crash":
                self._crash(row, at, event["code"], event["driver"])
            elif kind == "gap":
                self.note(seat, "gap", at=at, since=min(event["since"] or at, at))
                self.alert(row, "gap", since=event["since"], until=at)
            else:
                self.note(seat, kind, at=at, game=game, why=event["why"])
                again = now - self._blocked.get((seat, game["id"]), 0) < 60  # some games start themselves again and again
                if kind in ("blocked", "stuck") and now - at < 120 and not again:
                    self._blocked[seat, game["id"]] = now
                    self.alert(row, kind, game=game, why=event["why"])
        if last != row["heard"]:
            self.db.execute("UPDATE seats SET heard = ? WHERE id = ?", (last, seat))
        return last

    def _span(self, seat: int, kind: str, game: dict, start: int, end: int) -> None:
        sql = "SELECT id FROM spans WHERE seat = ? AND kind = ? AND game = ? AND started_at <= ? AND ended_at BETWEEN ? AND ? ORDER BY ended_at DESC LIMIT 1"
        if before := self._one(sql, seat, kind, game["id"], start, start - SEAM, end):
            self.db.execute("UPDATE spans SET ended_at = ? WHERE id = ?", (end, before["id"]))
        else:
            sql = "INSERT INTO spans (seat, kind, game, name, started_at, ended_at) VALUES (?, ?, ?, ?, ?, ?)"
            self.db.execute(sql, (seat, kind, game["id"], game["name"], start, end))

    def _crash(self, seat: sqlite3.Row, at: int, code: int, driver: str) -> None:
        known = self._one("SELECT id FROM events WHERE seat = ? AND kind = 'crash' AND at = ?", seat["id"], at)
        if known:  # Windows may take a day to name the driver
            self.db.execute("UPDATE events SET detail = ? WHERE id = ?", (json.dumps({"code": code, "driver": driver}), known["id"]))
            self.turn_page(seat["family"])
            return
        self.note(seat["id"], "crash", at=at, code=code, driver=driver)
        if self.now() - at < FRESH:
            self.alert(seat, "crash", code=code)

    def forget(self) -> None:
        now = self.now()
        with self._together():
            for table, column in (("spans", "ended_at"), ("messages", "at"), ("orders", "at"), ("asks", "at")):
                self.db.execute(f"DELETE FROM {table} WHERE {column} < ?", (now - KEEP,))
            self.db.execute("DELETE FROM events WHERE at < ? AND (kind != 'crash' OR at < ?)", (now - KEEP, now - KEEP_CRASHES))
            self.db.execute("DELETE FROM days WHERE day < ?", ((date.fromtimestamp(now) - timedelta(days=KEEP_DAYS)).isoformat(),))
            self.db.execute("DELETE FROM let_go WHERE at < ?", (now - KEEP_DAYS * 86400,))
        self._blocked = {k: at for k, at in self._blocked.items() if now - at < 60}
        self._wishes.clear()

    # ---- what the screens show ------------------------------------------------------------

    def plan(self, seat: int) -> dict:
        """All that a PC needs to keep to the rules by itself for the next two weeks."""
        row = self.seat_of(seat)
        family = self.family(row["family"])
        return {
            "seat": row["number"], "name": row["name"], "family": family["name"], "language": family["language"], "release": row["release"],
            "limits": bool(row["limits"]), "stopped_until": row["stopped_until"], "late_until": row["late_until"],
            "days": self._days(row), "rules": json.loads(row["rules"]), "own": json.loads(row["own"]),
        }

    def _orders(self, where: str, *values) -> list[dict]:
        sql = f"SELECT orders.*, seats.number FROM orders JOIN seats ON seats.id = orders.seat WHERE {where} ORDER BY orders.id"
        return [{
            "id": r["id"], "seat": r["number"], "state": r["state"], "items": json.loads(r["items"]), "note": r["note"], "at": r["at"],
        } for r in self._all(sql, *values)]

    def _messages(self, seat: int) -> list[dict]:
        rows = self._all("SELECT * FROM messages WHERE seat = ? ORDER BY id DESC LIMIT 50", seat)
        return [{"id": m["id"], "at": m["at"], "sender": m["sender"], "kind": m["kind"], "body": m["body"], "seen": bool(m["seen"])} for m in reversed(rows)]

    def _snacks(self, family: int) -> list[dict]:
        return [{"id": s["id"], "name": s["name"], "gone": bool(s["gone"])} for s in self._all("SELECT * FROM snacks WHERE family = ? ORDER BY id", family)]

    def seat_view(self, seat: int) -> dict:
        """What the window at the seat shows beside the time."""
        row, now = self.seat_of(seat), self.now()
        ask = self._one("SELECT * FROM asks WHERE seat = ? AND (answer IS NULL OR answered_at > ?) ORDER BY id DESC LIMIT 1", seat, now - 600)
        return {
            "snacks": self._snacks(row["family"]),
            "ask": ask and {"id": ask["id"], "minutes": ask["minutes"], "at": ask["at"], "answer": ask["answer"], "answered_at": ask["answered_at"]},
            "orders": self._orders("orders.seat = ? AND (state IN ('new', 'coming') OR (state = 'served' AND at > ?))", seat, now - 1800),
            "messages": self._messages(seat),
        }

    def view(self, family: int) -> dict:
        """What the counter of a family shows, apart from what goes on at the PCs right now."""
        f, now = self.family(family), self.now()
        today = days.day_of(now, ZoneInfo(f["zone"]))
        start, end = days.bounds(today, ZoneInfo(f["zone"]))
        sql = "SELECT asks.*, seats.number FROM asks JOIN seats ON seats.id = asks.seat WHERE family = ? AND answer IS NULL ORDER BY asks.id"
        return {
            "family": {"name": f["name"], "zone": f["zone"], "language": f["language"]},
            "adults": [{"id": a["id"], "login": a["login"], "owner": bool(a["owner"])} for a in self._all("SELECT * FROM adults WHERE family = ? ORDER BY id", family)],
            "snacks": self._snacks(family),
            "day": today.isoformat(), "start": start, "end": end,
            "seats": [self._seat(row) for row in self._all("SELECT * FROM seats WHERE family = ? ORDER BY number", family)],
            "asks": [{"id": a["id"], "seat": a["number"], "minutes": a["minutes"], "note": a["note"], "at": a["at"]} for a in self._all(sql, family)],
            "orders": self._orders("family = ? AND state IN ('new', 'coming')", family),
            "page": self.pages.get(family, 0),
        }

    def _seat(self, row: sqlite3.Row) -> dict:
        codes = self._all("SELECT * FROM codes WHERE seat = ? ORDER BY id", row["id"])
        messages = self._messages(row["id"])
        return {
            "number": row["number"], "name": row["name"], "pc": row["pc"], "version": row["version"], "joined_at": row["joined_at"], "seen_at": row["seen_at"],
            "limits": bool(row["limits"]), "week": json.loads(row["week"]), "stopped_until": row["stopped_until"], "late_until": row["late_until"],
            "today": self.today(row), "rules": json.loads(row["rules"]), "own": json.loads(row["own"]), "found": json.loads(row["found"]),
            "codes": [{"id": c["id"], "code": c["code"], "minutes": c["minutes"], "at": c["created_at"]} for c in codes],
            "messages": messages, "unread": sum(1 for m in messages if not m["sender"] and not m["seen"]), "release": row["release"],
        }

    def story(self, who: Adult, number: int, day: str) -> dict:
        """What happened at a seat on a day."""
        seat, zone = self.seat(who, number), self._zone(who.family)
        start, end = days.bounds(_date(day), zone)
        spans = self._all("SELECT * FROM spans WHERE seat = ? AND ended_at >= ? AND started_at < ? ORDER BY started_at", seat["id"], start, end)
        events = self._all("SELECT * FROM events WHERE seat = ? AND at >= ? AND at < ? ORDER BY at, id", seat["id"], start, end)
        crashes = self._all("SELECT * FROM events WHERE seat = ? AND kind = 'crash' ORDER BY at DESC LIMIT 50", seat["id"])
        row = self._one("SELECT used, allow FROM days WHERE seat = ? AND day = ?", seat["id"], day)
        return {
            "day": day, "start": start, "end": end, "used": row["used"] if row else 0,
            "spans": [{"kind": s["kind"], "id": s["game"], "name": s["name"], "from": max(start, s["started_at"]), "to": min(end, s["ended_at"])} for s in spans],
            "events": [{"at": e["at"], "kind": e["kind"], **json.loads(e["detail"])} for e in events if e["kind"] != "crash"],
            "crashes": [{"at": c["at"], **json.loads(c["detail"])} for c in crashes],
        }

    def history(self, who: Adult, number: int) -> list[dict]:
        """How long each of the last four weeks' days was, the oldest first."""
        seat, zone = self.seat(who, number), self._zone(who.family)
        rows = {r["day"]: r for r in self._all("SELECT * FROM days WHERE seat = ? ORDER BY day DESC LIMIT 40", seat["id"])}
        today = days.day_of(self.now(), zone)
        out = []
        for back in range(27, -1, -1):
            day = (today - timedelta(days=back)).isoformat()
            row = rows.get(day)
            out.append({"day": day, "used": row["used"] if row else 0, "allow": row["allow"] if row else None})
        out[-1]["allow"] = self.today(seat)["allow"]
        return out


def _date(text: str) -> date:
    try:
        return date.fromisoformat(text)
    except ValueError:
        raise Refused("bad_request", 422) from None
