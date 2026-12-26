"""The baby monitor: what the PCs at the seats tell about themselves, and when that has to ring at the counter.

The app on a PC sends a pulse every two seconds: which games are open, how busy mouse and keyboard are, and how
the PC is doing. It never says what is typed, what is on the screen or which other programs run.
"""

from __future__ import annotations

import json
from collections import deque
from dataclasses import dataclass, field

from .club import Club

SILENT = 10  # seconds without a pulse, and the seat counts as offline
HELD = 30  # and its clock stands still from the last pulse on
STILL = 3 * 60  # nobody touches mouse or keyboard
BREAK = 5 * 60  # and this counts as a break
TRACE = 150  # pulses to look back on, which is five minutes
WRITE = 10  # seconds between two notes of what is still going on
FRESH = 15 * 60  # a crash that Windows tells of this soon has only just happened
KEEP = 14 * 86400
KEEP_CRASHES = 90 * 86400
VITALS = ("cpu", "memory", "battery", "plugged", "delay")

# Games only through PC Bang, and the minutes after which a seat without anybody, a player without a break and
# one without food ring at the counter. 0 is never.
RULES = {"games": True, "away": 15, "long": 120, "food": 180}


@dataclass
class Pc:
    name: str = ""
    version: str = ""
    booted_at: int | None = None
    heard_at: int = 0
    idle: int = 0  # seconds since somebody used it, at the last pulse
    trace: deque = field(default_factory=lambda: deque(maxlen=TRACE))  # how busy they were in each pulse, 0 to 10
    games: list[dict] = field(default_factory=list)
    closing_at: int | None = None  # they end then, because the time is up
    vitals: dict = field(default_factory=dict)
    spans: dict = field(default_factory=dict)  # what is going on: (kind, game) -> the row about it and its start
    playing_from: int | None = None  # without a break since then
    busy_at: int = 0
    rung: dict = field(default_factory=dict)  # how often each reminder was due by now
    stopped: dict = field(default_factory=dict)  # when the counter last heard of each game that may not run
    silent: bool = True
    gone: str | None = None  # why it went silent, if it said so


class Monitor:
    def __init__(self, club: Club):
        self.club, self.db = club, club.db
        self.pcs: dict[int, Pc] = {}
        self.changed = True
        self.page = 0  # goes up whenever there is something new to tell in story()
        self._written = 0
        saved = club._one("SELECT value FROM settings WHERE key = 'monitor'")
        self.rules = {**RULES, **(json.loads(saved["value"]) if saved else {})}
        for row in club._all("SELECT seat FROM pcs"):  # one that does not come back now has gone while nobody listened
            if club.host is not None and club.live(row["seat"]):
                self.pcs[row["seat"]] = Pc(heard_at=club.now(), silent=False)
        self._forget()

    def set_rules(self, **rules) -> None:
        self.rules.update({k: v for k, v in rules.items() if k in RULES and v is not None})
        self.db.execute(
            "INSERT INTO settings VALUES ('monitor', ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            (json.dumps(self.rules),),
        )
        for pc in self.pcs.values():
            pc.rung.clear()
        self.changed = True

    def _forget(self) -> None:
        now = self.club.now()
        self.db.execute("DELETE FROM spans WHERE ended_at < ?", (now - KEEP,))
        self.db.execute("DELETE FROM events WHERE at < ? AND (kind != 'crash' OR at < ?)", (now - KEEP, now - KEEP_CRASHES))

    # ---- what the PCs say -----------------------------------------------------------------

    def pulse(self, seat: int, said: dict) -> dict:
        """Takes one in, and answers with what the app has to know: may games be open, and for whom."""
        now, hello = self.club.now(), said["hello"]
        pc = self.pcs.setdefault(seat, Pc())
        if hello:
            pc.name, pc.version, pc.booted_at = hello["name"], hello["version"], now - hello["up"]
            self._crashes(seat, hello["crashes"])
        if pc.silent:
            pc.silent = False
            pc.gone = None
            if pc.heard_at:
                self.note(seat, "back", since=pc.heard_at)
        pc.heard_at, pc.idle = now, said["idle"]
        pc.trace.append(said["level"])
        pc.vitals = {k: said[k] for k in VITALS}
        pc.games = [{"id": g["id"], "name": g["name"], "since": now - g["open"]} for g in said["games"]]
        pc.closing_at = None if said["closing"] is None else now + said["closing"]
        for event in said["events"]:
            game = {"id": event["id"], "name": event["name"]}
            self.note(seat, event["kind"], game=game, why=event["why"])
            if event["kind"] != "closed" and now - pc.stopped.get(event["id"], 0) >= 60:  # some start themselves again and again
                pc.stopped[event["id"]] = now
                self.club.alerts.append({"kind": event["kind"], "seat": seat, "game": game, "why": event["why"]})
        self._follow(seat, pc)
        self.club.set_online(seat, True)
        self.club.release_clock(seat)
        self.changed = True
        s = self.club.live(seat)
        playing = s and s["state"] in ("active", "paused", "expired")
        return {"seat": seat, "through": self.rules["games"], "session": s["id"] if playing else None, "hello": not pc.name}

    def bye(self, seat: int, why: str) -> None:
        """PC Bang was closed there, or the PC goes to sleep or turns off. That is no reason to worry."""
        pc = self.pcs.get(seat)
        if pc and not pc.silent:
            self._hush(seat, pc)
            pc.gone = why
            self.note(seat, "bye", why=why)
            self.club.alerts.append({"kind": "bye", "seat": seat, "why": why})

    def _hush(self, seat: int, pc: Pc) -> None:
        for span, _ in pc.spans.values():
            self._write(span, pc.heard_at)
        pc.silent, pc.games, pc.closing_at, pc.spans, pc.playing_from = True, [], None, {}, None
        self.club.hold_clock(seat, pc.heard_at)
        self.club.set_online(seat, False, quietly=True)
        self.changed = True

    def hears(self, seat: int) -> bool:
        pc = self.pcs.get(seat)
        return pc is not None and not pc.silent and self.club.now() - pc.heard_at <= SILENT

    def _crashes(self, seat: int, crashes: list[dict]) -> None:
        known = {e["at"]: e for e in self.club._all("SELECT id, at, detail FROM events WHERE seat = ? AND kind = 'crash'", seat)}
        for crash in crashes:
            if event := known.get(crash["at"]):
                before = json.loads(event["detail"])
                now = {k: crash[k] or before[k] for k in ("code", "driver")}
                if now != before:  # Windows may take a day to name the driver
                    self.db.execute("UPDATE events SET detail = ? WHERE id = ?", (json.dumps(now), event["id"]))
                    self.page += 1
                continue
            self.note(seat, "crash", at=crash["at"], code=crash["code"], driver=crash["driver"])
            if self.club.now() - crash["at"] < FRESH:
                self.club.alerts.append({"kind": "crash", "seat": seat, "code": crash["code"]})

    def _follow(self, seat: int, pc: Pc) -> None:
        """Turns single pulses into what lasts: the PC is on, a game is open, nobody is there."""
        now, touched = pc.heard_at, pc.heard_at - pc.idle
        on = self._span(seat, pc, "on", "", "", now)
        going = {("on", "")}
        for game in pc.games:
            self._span(seat, pc, "game", game["id"], game["name"], max(on, game["since"]))
            going.add(("game", game["id"]))
        if pc.idle >= STILL:
            self._span(seat, pc, "still", "", "", max(on, touched))
            going.add(("still", ""))
        for key in pc.spans.keys() - going:
            self._write(pc.spans.pop(key)[0], touched if key[0] == "still" else now)
        if pc.games and pc.idle < BREAK:
            pc.playing_from, pc.busy_at = pc.playing_from or now, touched
        elif now - pc.busy_at >= BREAK:
            pc.playing_from = None

    def _span(self, seat: int, pc: Pc, kind: str, game: str, name: str, since: int) -> int:
        """Something is going on. Returns since when, because it may have been before the server's last start."""
        if (kind, game) not in pc.spans:
            row = self.club._one(
                "SELECT id, started_at FROM spans WHERE seat = ? AND kind = ? AND game = ? AND ended_at >= ? AND started_at >= ? ORDER BY ended_at DESC LIMIT 1",
                seat, kind, game, since - HELD, since - WRITE if kind == "still" else 0,  # one touch of the mouse ends a stillness
            )
            if not row:
                sql = "INSERT INTO spans (seat, kind, game, name, started_at, ended_at) VALUES (?, ?, ?, ?, ?, ?) RETURNING id, started_at"
                row = self.db.execute(sql, (seat, kind, game, name, since, pc.heard_at)).fetchone()
            pc.spans[kind, game] = row["id"], row["started_at"]
            self.page += 1
        return pc.spans[kind, game][1]

    def _write(self, span: int, until: int) -> None:
        self.db.execute("UPDATE spans SET ended_at = max(started_at, ?) WHERE id = ?", (until, span))
        self.page += 1

    def note(self, seat: int, kind: str, at: int | None = None, **detail) -> None:
        self.db.execute(
            "INSERT INTO events (seat, at, kind, detail) VALUES (?, ?, ?, ?)",
            (seat, self.club.now() if at is None else at, kind, json.dumps(detail, ensure_ascii=False)),
        )
        self.page += 1

    # ---- the clock ------------------------------------------------------------------------

    def skip(self, seconds: int) -> None:
        """The clock moved while the server slept. Nobody was silent then, but nothing went on either."""
        for pc in self.pcs.values():
            for span, _ in pc.spans.values():
                self._write(span, pc.heard_at)
            pc.spans, pc.playing_from = {}, None
            if not pc.silent:
                pc.heard_at += seconds

    def tick(self) -> None:
        now = self.club.now()
        for seat, pc in self.pcs.items():
            if pc.silent:
                continue
            silence = now - pc.heard_at
            if silence > SILENT and seat in self.club.online:
                self.club.set_online(seat, False, quietly=True)
                if self.club.live(seat) or pc.games:  # and not when a PC that nobody uses falls asleep
                    self.club.alerts.append({"kind": "offline", "seat": seat})
                self.changed = True
            if silence > HELD:
                self._hush(seat, pc)
                self.note(seat, "gone", at=pc.heard_at)
            elif silence <= SILENT:
                self._ring(seat, pc, now)
        if now - self._written >= WRITE or now < self._written:
            for pc in self.pcs.values():
                for span, _ in pc.spans.values():
                    self.db.execute("UPDATE spans SET ended_at = ? WHERE id = ? AND ended_at < ?", (pc.heard_at, span, pc.heard_at))
            if now // 3600 != self._written // 3600:
                self._forget()
            self._written = now

    def _ring(self, seat: int, pc: Pc, now: int) -> None:
        """Each time that the minutes somebody chose have passed. An empty chair rings only once."""
        s = self.club.live(seat)
        active = s and s["state"] == "active"
        since = {"away": pc.heard_at - pc.idle if active else None, "long": pc.playing_from, "food": self.fed_at(s) if active else None}
        for kind, start in since.items():
            minutes = self.rules[kind]
            rounds = (now - start) // (minutes * 60) if minutes and start is not None else 0
            if kind == "away":
                rounds = min(rounds, 1)
            if rounds > pc.rung.get(kind, rounds):
                self.note(seat, kind, minutes=rounds * minutes)
                self.club.alerts.append({"kind": kind, "seat": seat, "minutes": rounds * minutes})
            pc.rung[kind] = rounds

    def fed_at(self, s) -> int:
        """The last time that somebody at this seat ordered food, or else when they sat down."""
        row = self.club._one("SELECT max(created_at) AS at FROM orders WHERE session = ? AND kind = 'food' AND state != 'cancelled'", s["id"])
        return row["at"] or s["started_at"]

    # ---- for the counter ------------------------------------------------------------------

    def forget(self, seat: int) -> None:
        """This seat has another PC now, or none."""
        if pc := self.pcs.pop(seat, None):
            self._hush(seat, pc)
        self.changed = True

    def view(self) -> dict:
        """What goes on right now."""
        names = {row["seat"]: row["name"] for row in self.club._all("SELECT seat, name FROM pcs")}
        out = []
        for seat in sorted(self.club.real) if self.club.host is not None else sorted(self.pcs):
            pc, s = self.pcs.get(seat) or Pc(), self.club.live(seat)
            out.append({
                "seat": seat,
                "name": pc.name or names.get(seat, ""),
                "host": seat == self.club.host,
                "online": seat in self.club.online,
                "gone": pc.gone,
                "version": pc.version,
                "booted_at": pc.booted_at,
                "heard_at": pc.heard_at or None,
                "used_at": pc.heard_at - pc.idle if pc.heard_at else None,
                "trace": list(pc.trace),
                "games": pc.games,
                "closing_at": pc.closing_at,
                "playing_from": pc.playing_from,
                "fed_at": self.fed_at(s) if s else None,
                **{k: pc.vitals.get(k) for k in VITALS},
            })
        return {"pcs": out, "rules": self.rules, "page": self.page}

    def story(self, day: str) -> dict:
        """What happened on a day at the seats that are real: what went on, and what it was interrupted by."""
        club = self.club
        start, end = club._day_bounds(day)
        out = {seat: {"seat": seat, "spans": [], "events": [], "crashes": []} for seat in sorted(club.real)}
        going = {span for pc in self.pcs.values() for span, _ in pc.spans.values()}

        def add(seat, at, kind, **detail):
            if seat in out:
                out[seat]["events"].append({"at": at, "kind": kind, **detail})

        for r in club._all("SELECT * FROM spans WHERE ended_at >= ? AND started_at < ? ORDER BY started_at", start, end):
            if r["seat"] in out:
                out[r["seat"]]["spans"].append({
                    "kind": r["kind"], "game": r["game"], "name": r["name"], "from": max(start, r["started_at"]),
                    "to": None if r["id"] in going else min(end, r["ended_at"]),
                })
        for r in club._all("SELECT * FROM events WHERE at >= ? AND at < ?", start, end):
            add(r["seat"], r["at"], r["kind"], **json.loads(r["detail"]))
        for r in club._all("SELECT * FROM sessions WHERE started_at < ? AND (ended_at IS NULL OR ended_at >= ?)", end, start):
            if r["seat"] in out:
                out[r["seat"]]["spans"].append({
                    "kind": "session", "game": "", "name": "", "from": max(start, r["started_at"]), "to": r["ended_at"] and min(end, r["ended_at"]),
                })
            if r["started_at"] >= start:
                add(r["seat"], r["started_at"], "sat")
            if r["ended_at"] and r["ended_at"] < end:
                add(r["seat"], r["ended_at"], "left")
        for o in club._all("SELECT * FROM orders WHERE kind = 'food' AND state != 'cancelled' AND created_at >= ? AND created_at < ?", start, end):
            add(o["seat"], o["created_at"], "order", items=[
                {"name": {"en": l["name_en"], "ko": l["name_ko"]}, "qty": l["qty"]}
                for l in club._all("SELECT * FROM order_lines WHERE order_id = ?", o["id"])
            ])
        for m in club._all("SELECT * FROM messages WHERE kind = 'call' AND at >= ? AND at < ?", start, end):
            add(m["seat"], m["at"], "call")
        for seat in out.values():
            seat["events"].sort(key=lambda e: (e["at"], e["kind"] == "left"))
        for r in club._all("SELECT * FROM events WHERE kind = 'crash' ORDER BY at DESC LIMIT 50"):
            if r["seat"] in out:
                out[r["seat"]]["crashes"].append({"at": r["at"], **json.loads(r["detail"])})
        return {"day": day, "start": start, "end": end, "seats": list(out.values())}
