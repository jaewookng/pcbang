"""Other PCs that want to be seats. Each makes up a key and knocks with it. Once the counter lets it in, that key is
its seat, with nothing to type on either side."""

from __future__ import annotations

from itertools import count

from .auth import hash_token
from .club import Club, Refused

PATIENCE = 10  # seconds. A PC keeps knocking, so one that has stopped has given up
CROWD = 8


class Door:
    def __init__(self, club: Club):
        self.club = club
        self.knocks: dict[str, dict] = {}
        self.turned_away: set[str] = set()
        self.changed = True
        self._ids = count(1)

    def seat_of(self, key: str | None) -> int | None:
        row = self.club._one("SELECT seat FROM pcs WHERE hash = ?", hash_token(key)) if key else None
        return row["seat"] if row and row["seat"] in self.club.real else None

    def knock(self, key: str, name: str, again: bool = False) -> dict:
        """`again`: somebody at that PC asks once more after a no."""
        if seat := self.seat_of(key):
            return {"seat": seat, "declined": False}
        who = hash_token(key)
        if again:
            self.turned_away.discard(who)
        if who in self.turned_away:
            return {"seat": None, "declined": True}
        if who not in self.knocks:
            if len(self.knocks) >= CROWD:
                raise Refused("too_many_tries", 429, wait=PATIENCE)
            name = "".join(c for c in name if c.isprintable()).strip()[:40] or "PC"
            self.knocks[who] = {"id": next(self._ids), "name": name}
            self.club.alerts.append({"kind": "knock", "seat": 0, "name": name})
            self.changed = True
        self.knocks[who]["heard_at"] = self.club.now()
        return {"seat": None, "declined": False}

    def _find(self, knock_id: int) -> str:
        who = next((who for who, k in self.knocks.items() if k["id"] == knock_id), None)
        if who is None:
            raise Refused("nobody_knocks", 404)
        return who

    def let_in(self, knock_id: int, seat: int) -> None:
        who = self._find(knock_id)
        if seat not in self.choices(self.knocks[who]["name"]):
            raise Refused("seat_taken" if seat in self.club.venue.seats else "no_such_seat")
        self.club.db.execute(
            "INSERT OR REPLACE INTO pcs (seat, name, hash, since) VALUES (?, ?, ?, ?)", (seat, self.knocks.pop(who)["name"], who, self.club.now())
        )
        self.club.find_pcs()
        self.changed = True

    def turn_away(self, knock_id: int) -> None:
        who = self._find(knock_id)
        del self.knocks[who]
        self.turned_away.add(who)
        self.changed = True

    def let_go(self, seat: int, by_counter: bool = True) -> None:
        """This PC is no longer a seat. If that was the counter's wish, it has to be asked again before it knocks again."""
        club = self.club
        row = club._one("SELECT * FROM pcs WHERE seat = ?", seat)
        if not row:
            raise Refused("no_such_seat", 404)
        if club.live(seat):
            raise Refused("end_first")
        club.db.execute("DELETE FROM pcs WHERE seat = ?", (seat,))
        if by_counter:
            self.turned_away.add(row["hash"])
        club.find_pcs()
        self.changed = True

    def choices(self, name: str) -> list[int]:
        """The seats a PC can have, the best one first: its old one, if it was here before, or else the next one
        after the seat that runs the server."""
        club = self.club
        old = [r["seat"] for r in club._all("SELECT seat FROM pcs WHERE name = ? ORDER BY seat", name) if r["seat"] in club.real - club.online]
        free = [n for n in club.venue.seats if n not in club.real]
        return old + [n for n in free if n > (club.host or 0)] + [n for n in free if n < (club.host or 0)]

    def tick(self) -> None:
        for who, knock in list(self.knocks.items()):
            if self.club.now() - knock["heard_at"] > PATIENCE:
                del self.knocks[who]
                self.changed = True

    def view(self) -> list[dict]:
        return [{"id": k["id"], "name": k["name"], "seats": self.choices(k["name"])} for k in self.knocks.values()]
