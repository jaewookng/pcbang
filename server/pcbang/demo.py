"""A family made up for `--demo`, where it is always early evening."""

from __future__ import annotations

from datetime import datetime, timedelta, timezone
from random import Random
from zoneinfo import ZoneInfo

from . import days
from .auth import hash_password
from .house import House
from .hub import Hub

PASSWORD = "demo1234"
FOUND = {
    "Min": ["Overwatch", "Minecraft", "Counter-Strike 2", "Portal 2"],
    "Joon": ["Roblox", "Fortnite", "Rocket League"],
    "Hana": ["The Sims 4", "Stardew Valley", "Minecraft"],
    "Living room": ["Hades II", "Overwatch"],
}
IDS = {"Overwatch": "overwatch", "Counter-Strike 2": "cs2"}
OPEN = {"Min": ("Overwatch", 48), "Living room": ("Hades II", 21)}
USED = {"Min": 71, "Joon": 90, "Hana": 35}  # minutes of this day


class Nowhere:
    """Stands in for the connection to a PC."""

    def show(self, *_) -> None: ...
    def send(self, *_) -> None: ...
    def close(self, *_) -> None: ...


def _game(name: str) -> dict:
    return {"id": IDS.get(name, "demo-" + name.lower().replace(" ", "-")), "name": name}


def fill(house: House) -> None:
    luck, now = Random(7), house.now()
    offset = (18 - datetime.fromtimestamp(now, timezone.utc).hour + 11) % 24 - 11
    zone = f"Etc/GMT{-offset:+d}" if offset else "UTC"  # these names count the other way round
    mina = house.new_family("demo", hash_password(PASSWORD), "Demo", zone, "en", owner=True)
    house._add_adult(mina.family, "Sejin", hash_password(PASSWORD))
    today = days.day_of(now, ZoneInfo(zone))
    ago = lambda minutes: now - minutes * 60
    for name, games in FOUND.items():
        number = house.add_seat(mina, name)
        seat, _ = house.join(house.join_code(mina, number)["code"], f"DESKTOP-{number}{luck.randrange(16**4):04X}")
        house.set_found(seat, [_game(g) for g in games])
        house.db.execute("UPDATE seats SET version = '0.5.0', joined_at = ? WHERE id = ?", (ago(60 * 24 * 40), seat))
        if name == "Living room":
            house.set_limits(mina, number, False)
        else:
            for back in range(27, 0, -1):
                day = today - timedelta(days=back)
                allow = [60, 60, 60, 60, 120, 180, 120][day.weekday()] * 60
                share = luck.choice([0, 0.4, 0.7, 0.9, 1, 1, 1, 1.25])
                house.db.execute("INSERT INTO days VALUES (?, ?, ?, 0, ?)", (seat, day.isoformat(), int(allow * share), max(allow, int(allow * share))))
            week = [{"minutes": 90, "from": 15 * 60, "to": 21 * 60}] * 5 + [{"minutes": 180, "from": 10 * 60, "to": 22 * 60}] * 2
            house.set_week(mina, number, week)
            if name == "Min":
                house.give(mina, number, 30)
            house.used(seat, today.isoformat(), USED[name] * 60)
        house.db.execute("DELETE FROM events WHERE seat = ?", (seat,))
        _day(house, seat, name, ago)
    house.set_rule(mina, 8, "demo-fortnite", "never")
    for minutes in (30, 60):
        house.make_code(mina, 7, minutes)
    house.alerts.clear()


def _day(house: House, seat: int, name: str, ago) -> None:
    def span(kind: str, start: int, end: int, game: str = "") -> None:
        g = _game(game) if game else {"id": "", "name": ""}
        house.db.execute("INSERT INTO spans (seat, kind, game, name, started_at, ended_at) VALUES (?, ?, ?, ?, ?, ?)", (seat, kind, g["id"], g["name"], ago(start), ago(end)))

    span("on", 600, 540) if name != "Living room" else None
    if name in OPEN:
        span("on", 140, 0)
        span("game", OPEN[name][1], 0, OPEN[name][0])
    if name == "Min":
        span("game", 128, 105, "Counter-Strike 2")
        house.note(seat, "given", at=ago(61), minutes=30, by="demo")
        house.db.execute("INSERT INTO messages (seat, at, sender, kind, body, seen) VALUES (?, ?, 'demo', 'text', 'Dinner is at seven', 1)", (seat, ago(33)))
        house.say(seat, "One more match, then I am there")
        house.db.execute("UPDATE messages SET at = ? WHERE seat = ? AND sender = ''", (ago(4), seat))
        house.order(seat, {1: 1, 5: 1}, "")
        house.ask(seat, 30, "Ranked with Juno")
        house.db.execute("UPDATE asks SET at = ? WHERE seat = ?", (ago(2), seat))
    elif name == "Joon":
        span("on", 195, 0)
        span("game", 190, 135, "Roblox")
        span("game", 122, 87, "Rocket League")
        house.note(seat, "closed", at=ago(87), game=_game("Rocket League"), why="time")
        house.note(seat, "blocked", at=ago(44), game=_game("Roblox"), why="time")
        house.note(seat, "blocked", at=ago(12), game=_game("Fortnite"), why="never")
    elif name == "Hana":
        span("on", 170, 95)
        span("game", 160, 125, "Stardew Valley")
    house.db.execute("UPDATE events SET at = max(at - 180, 0) WHERE seat = ? AND kind IN ('order', 'ask')", (seat,))


def tick(house: House, hub: Hub) -> None:
    """Three of the four PCs are on."""
    now, luck = house.now(), Random(house.now())
    if now % 2:
        return
    for row in house._all("SELECT id, name, family FROM seats ORDER BY id"):
        if row["name"] == "Hana":
            if row["id"] not in hub.pcs:
                hub.arrive(row["id"], Nowhere(), "0.5.0")
                pc = hub.pcs[row["id"]]
                hub.bye(pc, "off")
                hub.leave(pc, pc.line)
                pc.heard_at = now - 95 * 60
            continue
        pc = hub.pcs.get(row["id"]) or hub.arrive(row["id"], Nowhere(), "0.5.0")
        game = OPEN.get(row["name"])
        since = pc.state["games"][0]["since"] if pc.state.get("games") else now - (game[1] * 60 if game else 0)
        busy = min(10, max(0, int(luck.gauss(6, 3)))) if game else int(luck.random() < 0.3)
        used = {}
        if row["name"] in USED:
            today = house.today(house.seat_of(row["id"]))["day"]
            used[today] = USED[row["name"]] * 60 + (now - since - game[1] * 60 if game else 0)
        while len(pc.trace) < 100:
            pc.trace.append(min(10, max(0, int(luck.gauss(6, 3)))) if game else int(luck.random() < 0.3))
        hub.heard(pc, {
            "idle": 0 if busy else luck.randrange(2, 40), "level": busy, "used": used, "closing": None, "admin": row["name"] == "Joon", "window": True, "locked": False,
            "games": [{**_game(game[0]), "since": since, "counts": row["name"] in USED}] if game else [],
            "cpu": luck.randrange(38, 61) if game else luck.randrange(3, 12), "memory": 62 if game else 41, "battery": None, "plugged": None,
        })
