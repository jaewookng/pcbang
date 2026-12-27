"""Who is connected right now, PCs and counters, and what they have to hear of."""

from __future__ import annotations

import asyncio
import json
import time
from collections import deque
from contextlib import suppress
from dataclasses import dataclass, field

from fastapi import WebSocket, WebSocketDisconnect

from .house import House

SILENT = 45  # seconds without a word, and the PC counts as offline. It says something every 15
WRITE = 15  # seconds of play between two notes of how much was used
TRACE = 150  # states to look back on, which is five minutes while a counter is open
BEAT = 10
AGAIN = 6 * 3600  # a plan goes to its PC again after this long, because it only reaches two weeks ahead


class Line:
    """One open WebSocket. Snapshots replace each other while the socket is busy, so a slow screen gets the newest
    state instead of a backlog. Everything else is queued and never merged."""

    def __init__(self, ws: WebSocket):
        self.ws = ws
        self.latest: dict[str, str] = {}
        self.queue: deque[str] = deque(maxlen=100)
        self.wake = asyncio.Event()
        self.over: int | None = None

    def show(self, kind: str, data: dict) -> None:
        self.latest[kind] = message(kind, data)
        self.wake.set()

    def send(self, kind: str, data: dict) -> None:
        self.queue.append(message(kind, data))
        self.wake.set()

    def close(self, code: int) -> None:
        """After everything that was said before."""
        self.over = code
        self.wake.set()

    async def run(self) -> None:
        with suppress(WebSocketDisconnect, RuntimeError):  # closed while we were sending
            while True:
                await self.wake.wait()
                self.wake.clear()
                while self.latest:
                    await self.ws.send_text(self.latest.pop(next(iter(self.latest))))
                while self.queue:
                    await self.ws.send_text(self.queue.popleft())
                if self.over is not None:
                    await self.ws.close(self.over)
                    return


def message(kind: str, data: dict) -> str:
    return json.dumps({"type": kind, "now": time.time(), **data}, ensure_ascii=False, separators=(",", ":"))


@dataclass
class Pc:
    """What a PC says about itself. It is not stored, apart from how much time was used."""

    seat: int
    family: int
    number: int
    line: Line | None = None
    heard_at: int = 0
    gone: str | None = None  # why it went, if it said so
    state: dict = field(default_factory=dict)
    trace: deque = field(default_factory=lambda: deque(maxlen=TRACE))
    written: dict = field(default_factory=dict)  # day -> seconds that are stored
    planned_at: int = 0


class Hub:
    def __init__(self, house: House, addresses=None):
        self.house = house
        self.addresses = addresses  # where the counter opens, if this server runs on one of the PCs
        self.known: list[str] = []
        self.pcs: dict[int, Pc] = {}
        self.homes: dict[int, dict[int, Pc]] = {}  # the same ones by family, so that nobody looks through all of them
        self.counters: dict[int, set[Line]] = {}
        self.lively: set[int] = set()  # families in which a PC has said something
        self.looks: dict[int, tuple[int, asyncio.Future]] = {}  # which seat was asked for its programs
        self._day: dict[int, str] = {}
        self._round = 0

    # ---- PCs ------------------------------------------------------------------------------

    def arrive(self, seat: int, line: Line, version: str) -> Pc:
        row = self.house.seat_of(seat)
        pc = self.pcs.setdefault(seat, Pc(seat, row["family"], row["number"]))
        self.homes.setdefault(pc.family, {})[seat] = pc
        if pc.line:
            pc.line.close(4409)  # the same PC, over a connection that is dead by now
        pc.line, pc.gone, pc.heard_at = line, None, self.house.now()
        self.house.seen(seat, version)
        self.house.changed.add(pc.family)
        self.lively.add(pc.family)
        self.house.plans.add(seat)
        self.house.views.add(seat)
        line.send("watch", {"on": bool(self.counters.get(pc.family))})
        return pc

    def leave(self, pc: Pc, line: Line) -> None:
        if pc.line is line:
            self._hush(pc)

    def _hush(self, pc: Pc) -> None:
        pc.line = None
        if self.pcs.get(pc.seat) is pc:
            self._write(pc)
            self.house.seen(pc.seat)
            self.house.changed.add(pc.family)
        pc.state = {**pc.state, "games": [], "closing": None}
        self.lively.add(pc.family)

    def bye(self, pc: Pc, why: str) -> None:
        pc.gone = why
        self.lively.add(pc.family)

    def let_go(self, seat: int) -> None:
        pc = self.pcs.pop(seat, None)
        if pc:
            self.homes[pc.family].pop(seat, None)
        if pc and pc.line:
            pc.line.send("let_go", {})
            pc.line.close(4410)

    def heard(self, pc: Pc, state: dict) -> None:
        found = state.pop("found", None)
        if found is not None:
            self.house.set_found(pc.seat, found)
        ended = {g["id"] for g in pc.state.get("games", [])} - {g["id"] for g in state["games"]}
        pc.state, pc.heard_at = state, self.house.now()
        pc.trace.append(state["level"])
        self._write(pc, WRITE if not ended else 1)
        self.lively.add(pc.family)

    def _write(self, pc: Pc, step: int = 1) -> None:
        """Every few seconds that somebody plays, and not with every word of every PC."""
        for day, seconds in pc.state.get("used", {}).items():
            if seconds >= pc.written.get(day, 0) + step:
                self.house.used(pc.seat, day, seconds)
                pc.written[day] = seconds
                self.house.changed.add(pc.family)

    async def look(self, seat: int) -> list[dict] | None:
        """Asks a PC which programs are open. It tells whoever sits there that somebody has asked."""
        pc = self.pcs.get(seat)
        if not pc or not pc.line:
            return None
        id, answer = max(self.looks, default=0) + 1, asyncio.get_running_loop().create_future()
        self.looks[id] = seat, answer
        pc.line.send("look", {"id": id})
        try:
            return await asyncio.wait_for(answer, 10)
        except TimeoutError:
            return None
        finally:
            del self.looks[id]

    def looked(self, pc: Pc, id: int, programs: list[dict]) -> None:
        seat, answer = self.looks.get(id, (None, None))
        if seat == pc.seat and not answer.done():
            answer.set_result(programs)

    # ---- counters -------------------------------------------------------------------------

    def open(self, family: int, line: Line) -> None:
        lines = self.counters.setdefault(family, set())
        lines.add(line)
        line.show("house", self.view(family))
        line.show("live", self.live(family))
        if len(lines) == 1:
            self._watch(family, True)

    def shut(self, family: int, line: Line) -> None:
        lines = self.counters.get(family, set())
        lines.discard(line)
        if not lines:
            self.counters.pop(family, None)
            self._watch(family, False)

    def _watch(self, family: int, on: bool) -> None:
        """With a counter open, a PC tells how things are every two seconds, and otherwise now and then."""
        for pc in self.homes.get(family, {}).values():
            if pc.line:
                pc.line.send("watch", {"on": on})

    def sign_out(self, family: int) -> None:
        """Every page of a family has to show once more who it is."""
        for line in self.counters.get(family, ()):
            line.close(4401)

    def view(self, family: int) -> dict:
        return {**self.house.view(family), "addresses": self.known}

    def live(self, family: int) -> dict:
        out = {}
        for pc in self.homes.get(family, {}).values():
            state = {k: v for k, v in pc.state.items() if k != "type"}
            out[pc.number] = {**state, "online": pc.line is not None, "gone": pc.gone, "heard_at": pc.heard_at, "trace": list(pc.trace)}
        return {"pcs": out}

    # ---- telling them ---------------------------------------------------------------------

    def flush(self) -> None:
        """Whatever has changed goes to whom it concerns."""
        house = self.house
        plans, house.plans = house.plans, set()
        views, house.views = house.views, set()
        spoken, house.spoken = house.spoken, []
        changed, house.changed = house.changed, set()
        alerts, house.alerts = house.alerts, []
        for seat in plans:
            if (pc := self.pcs.get(seat)) and pc.line:
                pc.planned_at = house.now()
                pc.line.show("plan", house.plan(seat))
        for seat in views:
            if (pc := self.pcs.get(seat)) and pc.line:
                pc.line.show("view", {**house.seat_view(seat), "addresses": self.known})
        for seat, text in spoken:
            if (pc := self.pcs.get(seat)) and pc.line:
                pc.line.send("say", {"text": text})
        for family in changed & self.counters.keys():
            view = self.view(family)
            for line in self.counters[family]:
                line.show("house", view)
        for family, alert in alerts:
            for line in self.counters.get(family, ()):
                line.send("alert", alert)

    async def tick(self) -> None:
        """Every second."""
        house, now = self.house, self.house.now()
        self._round += 1
        for pc in list(self.pcs.values()):
            if pc.line and now - pc.heard_at > SILENT:
                line = pc.line
                self._hush(pc)
                line.close(4408)
            elif pc.line and now - pc.planned_at > AGAIN:
                house.plans.add(pc.seat)
        for family in self.lively & self.counters.keys():
            live = self.live(family)
            for line in self.counters[family]:
                line.show("live", live)
        self.lively.clear()
        if self._round % BEAT == 1:
            if self.addresses:
                known = await asyncio.to_thread(self.addresses)
                if known != self.known:
                    self.known = known
                    house.views |= self.pcs.keys()
                    house.changed |= self.counters.keys()
            for lines in self.counters.values():
                for line in lines:
                    line.show("beat", {})
            for pc in self.pcs.values():
                if pc.line:
                    pc.line.show("beat", {})
        if self._round % 60 == 0:
            for family in self.counters:  # a new day has begun there
                day = house.view(family)["day"]
                if self._day.setdefault(family, day) != day:
                    house.changed.add(family)
                self._day[family] = day
        if self._round % 3600 == 1:
            house.forget()
        self.flush()
