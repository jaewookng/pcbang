from pathlib import Path

from pcbang import dummies
from pcbang.venue import load

from .conftest import seat_with_code

VENUE = load(Path(__file__).parent.parent / "venue.toml")
START = 1_800_000_000


def test_they_have_everything_a_real_seat_has(club):
    seat_with_code(club, 1)
    real = club.floor_view()["seats"][0]
    show = next(s for s in (dummies.seat(VENUE, n, START) for n in VENUE.seats) if s["session"])
    assert set(show) == {*real, "for_show"} and set(show["session"]) == set(real["session"])


def test_the_room_is_never_empty_or_full_and_time_only_runs_down():
    before = {}
    for minute in range(0, 3 * 24 * 60, 7):
        now = START + minute * 60 + 13
        sessions = {n: s for n in VENUE.seats if (s := dummies.seat(VENUE, n, now)["session"])}
        assert 10 <= len(sessions) <= 34, minute
        names = [s["name"] for s in sessions.values()]
        assert len(names) == len(set(names)), "one person sits in two places"
        for n, s in sessions.items():
            assert 0 < s["left"] == s["ends_at"] - now and s["started_at"] <= now and s["due"] == 0
            if n in before and before[n]["id"] == s["id"]:
                assert s == {**before[n], "left": before[n]["left"] - 7 * 60}
        before = sessions


def test_they_come_and_go():
    seen = {dummies.seat(VENUE, 1, START + hour * 3600)["session"] is None for hour in range(48)}
    assert seen == {True, False}
