"""Reads venue.toml and checks it, so a typo is reported at start-up and not mid-shift."""

from __future__ import annotations

import re
import tomllib
from dataclasses import dataclass
from ipaddress import IPv4Address
from pathlib import Path

FIXTURES = {"counter", "kitchen", "door", "wc", "smoking"}


class VenueError(Exception):
    pass


@dataclass(frozen=True)
class Zone:
    name: dict
    seats: tuple[int, ...]
    per_hour: int


@dataclass(frozen=True)
class Venue:
    name: dict
    language: str
    currency: str
    port: int
    day_starts_at: tuple[int, int]
    hold: int  # seconds a seat is held after its time runs out
    after: str
    postpaid_unit: int  # seconds
    postpaid_minimum: int
    postpaid_round: int  # charges are rounded up to a multiple of this
    packages: tuple[dict, ...]
    plan: tuple[dict, ...]
    first_seat_ip: IPv4Address | None
    columns: int
    rows: int
    zones: tuple[Zone, ...]
    notices: tuple[dict, ...]
    games: tuple[dict, ...]
    menu: tuple[dict, ...]

    @property
    def seats(self) -> list[int]:
        return sorted(c["seat"] for c in self.plan if "seat" in c)

    def zone_of(self, seat: int) -> Zone:
        return next(z for z in self.zones if seat in z.seats)

    def item(self, item_id: str) -> dict | None:
        return next((i for c in self.menu for i in c["items"] if i["id"] == item_id), None)

    def package(self, minutes: int) -> dict | None:
        return next((p for p in self.packages if p["minutes"] == minutes), None)

    def seat_at(self, ip: str) -> int | None:
        """The seat that owns an address, if the venue numbers its PCs that way."""
        if self.first_seat_ip is None:
            return None
        try:
            seat = int(IPv4Address(ip)) - int(self.first_seat_ip) + 1
        except ValueError:
            return None
        return seat if seat in self.seats else None

    def public(self) -> dict:
        """What every screen may know."""
        return {
            "name": self.name,
            "language": self.language,
            "currency": self.currency,
            "after": self.after,
            "hold": self.hold,
            "packages": self.packages,
            "plan": self.plan,
            "columns": self.columns,
            "rows": self.rows,
            "zones": [{"name": z.name, "seats": z.seats, "per_hour": z.per_hour} for z in self.zones],
            "notices": self.notices,
            "games": self.games,
            "menu": self.menu,
        }


def load(path: Path) -> Venue:
    try:
        # utf-8-sig: Notepad may save the file with a byte order mark, which TOML does not allow.
        raw = tomllib.loads(path.read_text("utf-8-sig"))
        return parse(raw)
    except FileNotFoundError:
        raise VenueError(f"{path} does not exist") from None
    except (tomllib.TOMLDecodeError, UnicodeDecodeError, VenueError) as e:
        raise VenueError(f"{path}: {e}") from None


def parse(raw: dict) -> Venue:
    plan, columns, rows = _plan(_get(raw, "floor", dict, {}).get("plan", ""))
    seats = {c["seat"] for c in plan if "seat" in c}

    zones, placed = [], {}
    for z in _tables(raw, "zones"):
        name = _text(z.get("name"), "a zone name")
        numbers = _seat_list(str(z.get("seats", "")), name["en"])
        for n in numbers:
            if n not in seats:
                raise VenueError(f"zone '{name['en']}' lists seat {n}, which is not on the floor plan")
            if n in placed:
                raise VenueError(f"seat {n} is in two zones: '{placed[n]}' and '{name['en']}'")
            placed[n] = name["en"]
        zones.append(Zone(name, numbers, _count(z, "per_hour", f"zone '{name['en']}'")))
    if missing := sorted(seats - placed.keys()):
        raise VenueError(f"seats without a zone: {', '.join(map(str, missing))}")

    packages = tuple(
        {"minutes": _count(p, "minutes", "a package", 1), "price": _count(p, "price", "a package")}
        for p in _tables(raw, "packages")
    )
    _unique([p["minutes"] for p in packages], "package minutes")

    games = tuple(
        {
            "id": _id(g.get("id"), "a game"),
            "name": _text(g.get("name"), f"the name of game '{g.get('id')}'"),
            "sign": _sign(g.get("sign", ["#2B2C2F", "#F2EDDF"]), g.get("id")),
            "shape": _one_of(g.get("shape", "plain"), ("plain", "wide", "tall"), f"game '{g.get('id')}': shape"),
            "kind": _one_of(g.get("kind", "game"), ("game", "app"), f"game '{g.get('id')}': kind"),
        }
        for g in raw.get("games", [])
    )
    _unique([g["id"] for g in games], "game id")

    menu = tuple(
        {
            "category": _text(c.get("category"), "a menu category"),
            "items": tuple(
                {
                    "id": _id(i.get("id"), "a menu item"),
                    "name": _text(i.get("name"), f"the name of menu item '{i.get('id')}'"),
                    "price": _count(i, "price", f"menu item '{i.get('id')}'"),
                }
                for i in c.get("items", [])
            ),
        }
        for c in raw.get("menu", [])
    )
    _unique([i["id"] for c in menu for i in c["items"]], "menu item id")

    currency = str(raw.get("currency", "KRW"))
    if not re.fullmatch(r"[A-Z]{3}", currency):
        raise VenueError('currency must be a three-letter code such as "KRW" or "USD"')
    session, postpaid = _get(raw, "session", dict, {}), _get(raw, "postpaid", dict, {})

    return Venue(
        name=_text(raw.get("name", "PC Bang"), "the venue name"),
        language=_one_of(raw.get("language", "en"), ("en", "ko"), "language"),
        currency=currency,
        port=_count({"port": raw.get("port", 8787)}, "port", "the venue", 1),
        day_starts_at=_clock(raw.get("day_starts_at", "06:00")),
        hold=60 * _count({"hold_minutes": session.get("hold_minutes", 3)}, "hold_minutes", "session"),
        after=_one_of(session.get("after", "lock"), ("lock", "restart"), "session.after"),
        postpaid_unit=60 * _count({"unit_minutes": postpaid.get("unit_minutes", 10)}, "unit_minutes", "postpaid", 1),
        postpaid_minimum=_count({"minimum": postpaid.get("minimum", 0)}, "minimum", "postpaid"),
        postpaid_round=_count({"round_to": postpaid.get("round_to", 1)}, "round_to", "postpaid", 1),
        packages=packages,
        plan=plan,
        first_seat_ip=_ip(raw.get("first_seat_ip")),
        columns=columns,
        rows=rows,
        zones=tuple(zones),
        notices=tuple(_text(n, "a notice") for n in raw.get("notices", [])),
        games=games,
        menu=menu,
    )


def _plan(text: str) -> tuple[tuple[dict, ...], int, int]:
    lines = [line.split() for line in text.strip().splitlines() if line.strip()]
    cells: list[dict] = []
    seen: set[int] = set()
    for y, line in enumerate(lines):
        for x, word in enumerate(line):
            if word == ".":
                continue
            if word.isdecimal():
                seat = int(word)
                if seat in seen:
                    raise VenueError(f"seat {seat} is on the floor plan twice")
                seen.add(seat)
                cells.append({"x": x, "y": y, "w": 1, "seat": seat})
            elif word in FIXTURES:
                last = cells[-1] if cells else None
                if last and last.get("fixture") == word and last["y"] == y and last["x"] + last["w"] == x:
                    last["w"] += 1
                else:
                    cells.append({"x": x, "y": y, "w": 1, "fixture": word})
            else:
                raise VenueError(f"'{word}' on the floor plan is not a seat number, a dot or one of {', '.join(sorted(FIXTURES))}")
    if not seen:
        raise VenueError("the floor plan has no seats")
    return tuple(cells), max(len(line) for line in lines), len(lines)


def _seat_list(text: str, zone: str) -> tuple[int, ...]:
    out: list[int] = []
    for part in filter(None, (p.strip() for p in text.split(","))):
        m = re.fullmatch(r"(\d+)(?:\s*-\s*(\d+))?", part)
        if not m:
            raise VenueError(f"zone '{zone}': cannot read seats '{part}' (write 1-20 or 1, 2, 5)")
        a, b = int(m[1]), int(m[2] or m[1])
        out.extend(range(min(a, b), max(a, b) + 1))
    return tuple(out)


def _tables(raw: dict, key: str) -> list[dict]:
    value = raw.get(key)
    if not isinstance(value, list) or not value:
        raise VenueError(f"add at least one [[{key}]]")
    return value


def _get(raw: dict, key: str, kind: type, default):
    value = raw.get(key, default)
    if not isinstance(value, kind):
        raise VenueError(f"[{key}] has the wrong shape")
    return value


def _text(value, what: str) -> dict:
    if isinstance(value, str) and value:
        return {"en": value, "ko": value}
    if isinstance(value, dict) and (value.get("en") or value.get("ko")):
        return {"en": value.get("en") or value["ko"], "ko": value.get("ko") or value["en"]}
    raise VenueError(f"{what} is missing")


def _count(table: dict, key: str, where: str, least: int = 0) -> int:
    value = table.get(key)
    if type(value) is not int or value < least:
        raise VenueError(f"{where}: {key} must be a whole number, {least} or more")
    return value


def _ip(value) -> IPv4Address | None:
    try:
        return None if value is None else IPv4Address(value)
    except ValueError:
        raise VenueError(f"first_seat_ip must be an address like 192.168.0.101, not {value!r}") from None


def _one_of(value, choices: tuple[str, ...], what: str) -> str:
    if value not in choices:
        raise VenueError(f"{what} must be one of {', '.join(choices)}, not {value!r}")
    return value


def _id(value, what: str) -> str:
    if not isinstance(value, str) or not re.fullmatch(r"[a-z0-9-]{1,40}", value):
        raise VenueError(f"{what} needs an id made of a-z, 0-9 and dashes, not {value!r}")
    return value


def _sign(value, game) -> list[str]:
    if not (isinstance(value, list) and len(value) == 2 and all(re.fullmatch(r"#[0-9A-Fa-f]{6}", str(c)) for c in value)):
        raise VenueError(f"game '{game}': sign must be two colours such as [\"#1D4E9E\", \"#FFFFFF\"]")
    return value


def _clock(value) -> tuple[int, int]:
    m = re.fullmatch(r"(\d{1,2}):(\d{2})", str(value))
    if not m or int(m[1]) > 23 or int(m[2]) > 59:
        raise VenueError('day_starts_at must look like "06:00"')
    return int(m[1]), int(m[2])


def _unique(values: list, what: str) -> None:
    twice = {v for v in values if values.count(v) > 1}
    if twice:
        raise VenueError(f"{what} used twice: {', '.join(map(str, sorted(twice)))}")
