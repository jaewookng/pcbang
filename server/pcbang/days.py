"""The days of a family. They go from five in the morning to five in the next, by the clock on the family's wall, so
an evening that ends after midnight is still the same day."""

from __future__ import annotations

from datetime import date, datetime, time, timedelta
from functools import lru_cache
from zoneinfo import ZoneInfo, available_timezones

TURN = 5 * 60  # minutes after midnight
AHEAD = 15  # days that a PC knows in advance, for when it cannot reach the counter


@lru_cache(maxsize=None)
def zones() -> frozenset[str]:
    return frozenset(available_timezones())


def moment(day: date, minutes: int, zone: ZoneInfo) -> int:
    """When it is this many minutes after midnight there. Python adds to the clock on the wall, whatever summer time does."""
    return int((datetime.combine(day, time(), zone) + timedelta(minutes=minutes)).timestamp())


def day_of(now: int, zone: ZoneInfo) -> date:
    return (datetime.fromtimestamp(now, zone) - timedelta(minutes=TURN)).date()


def bounds(day: date, zone: ZoneInfo) -> tuple[int, int]:
    return moment(day, TURN, zone), moment(day + timedelta(days=1), TURN, zone)


def ahead(now: int, zone: ZoneInfo, week: list[dict], extra: dict[str, int], used: dict[str, int]) -> list[dict]:
    """The next days as a PC needs them: with nothing left to know about time zones. All times are in seconds."""
    out = []
    for n in range(AHEAD):
        day = day_of(now, zone) + timedelta(days=n)
        start, end = bounds(day, zone)
        rule, name = week[day.weekday()], day.isoformat()
        out.append({
            "day": name, "start": start, "end": end,
            "from": moment(day, rule["from"], zone), "to": moment(day, rule["to"], zone),
            "allow": max(0, rule["minutes"] * 60 + extra.get(name, 0)), "used": used.get(name, 0),
        })
    return out
