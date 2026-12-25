"""Made-up customers for the seats that are only for show, when a single PC is real.

Who sits where follows from the clock alone. Nothing is stored, the room never empties, and none of
these customers orders, calls or has to pay, so whatever rings at the counter comes from the real seat.
"""

from __future__ import annotations

from random import Random

from .venue import Venue

REGULARS = [
    "Minjun", "Seoyeon", "Jiho", "Hayoon", "Doyun", "Sua", "Eunwoo", "Yuna", "Siwoo", "Chaewon", "Hyunwoo", "Nari", "Taeyang", "Gaeun",
    "Junseo", "Hana", "Woojin", "Soyul", "Kyungmin", "Dahye", "Seungho", "Minseo", "Yejun", "Bora", "Jaemin", "Eunji", "Hojin", "Sumin",
    "Donghae", "Yerin", "Seojun", "Haeun", "Inho", "Mirae", "Sangwoo", "Jisoo", "Beomseok", "Nayeon", "Gunwoo", "Dasom",
]
TURN = 6 * 60  # one customer per seat in this many minutes, so a bit more than half of the seats are in use


def seat(venue: Venue, n: int, now: int) -> dict:
    """What the counter's floor shows for this seat, in the form of a real one."""
    off = n % 16 == 8
    return {
        "id": n,
        "online": not off,
        "can_wake": False,
        "runs_server": False,
        "session": None if off else _session(venue, n, now),
        "unread": [],
        "for_show": True,
    }


def _session(venue: Venue, n: int, now: int) -> dict | None:
    turn, minute = divmod(now // 60 + n * 61, TURN)
    luck = Random(n * 1_000_003 + turn)
    lengths = sorted(p["minutes"] for p in venue.packages if p["minutes"] < TURN) or [60]
    bought = luck.choice(lengths + lengths[1:])  # short stays are rarer
    arrived = luck.randrange(TURN - bought)
    member, ticket, away = luck.random() < 0.6, str(luck.randrange(100_000, 1_000_000)), luck.random() < 0.08
    if not arrived <= minute < arrived + bought:
        return None
    started = (now // 60 - (minute - arrived)) * 60
    ends = started + bought * 60
    return {
        "id": -turn,
        "mode": "prepaid",
        "state": "active",
        "away": away,
        "account": 0,
        "guest": not member,
        "name": REGULARS[(n - 1) % len(REGULARS)] if member else ticket,
        "ticket": None if member else ticket,
        "started_at": started,
        "clock_from": started,
        "used": 0,
        "ends_at": ends,
        "left": ends - now,
        "hold_until": None,
        "per_hour": venue.zone_of(n).per_hour,
        "charge": 0,
        "due": 0,
    }
