import json

import pytest

from pcbang import db
from pcbang.club import Club
from pcbang.monitor import Monitor
from pcbang.venue import parse

from .conftest import RAW, seat_with_code

OVERWATCH = {"id": "overwatch", "name": "Overwatch"}


@pytest.fixture
def club(clock):
    club = Club(parse(RAW), db.connect(":memory:"), clock, host=4)
    club.db.execute("INSERT INTO pcs VALUES (5, 'OTHER-PC', 'x', 0)")
    club.find_pcs()
    return club


@pytest.fixture
def monitor(club):
    return Monitor(club)


class Seat:
    """A PC at a seat, which sends a pulse every two seconds."""

    def __init__(self, monitor, clock, seat):
        self.monitor, self.clock, self.seat = monitor, clock, seat
        self.games, self.idle, self.crashes, self.answer = {}, 0, [], {"hello": True}

    def pulse(self, *events, seconds=0, minutes=0, **said):
        for _ in range((seconds + minutes * 60) // 2 or 1):
            self.clock.forward(seconds=2)
            self.idle += 2
            self.games = {k: v + 2 for k, v in self.games.items()}
            self.say(*events, **said)
            events = ()
            self.monitor.club.tick()
            self.monitor.tick()
        return self.answer

    def say(self, *events, **said):
        hello = {"name": f"PC-{self.seat}", "version": "0.4.0", "up": 60, "crashes": self.crashes}
        self.answer = self.monitor.pulse(self.seat, {
            "idle": self.idle, "level": 0 if self.idle else 5, "closing": None, "cpu": 20, "memory": 50, "battery": None, "plugged": None, "delay": 12,
            "games": [{"id": k, "name": k.title(), "open": v} for k, v in self.games.items()],
            "events": list(events), "hello": hello if self.answer["hello"] else None, **said,
        })


@pytest.fixture
def pc(monitor, clock):
    return Seat(monitor, clock, 4)


@pytest.fixture
def other(monitor, clock):
    return Seat(monitor, clock, 5)


def seen(monitor, seat=4):
    return next(pc for pc in monitor.view()["pcs"] if pc["seat"] == seat)


def told(monitor, seat=4, day=None):
    return next(s for s in monitor.story(day or monitor.club.business_day())["seats"] if s["seat"] == seat)


def alerts(club, *kinds):
    out, club.alerts = club.alerts, []
    return [a for a in out if a["kind"] in kinds or not kinds]


def test_a_pulse_shows_the_pc_as_it_is(monitor, club, pc, clock):
    assert not seen(monitor)["online"] and seen(monitor, 5)["name"] == "OTHER-PC", "both are listed before they say anything"
    pc.games = {"overwatch": 598}
    pc.idle = 28
    pc.pulse()
    now = seen(monitor)
    assert now["online"] and now["host"] and (now["name"], now["cpu"], now["delay"]) == ("PC-4", 20, 12)
    assert now["games"] == [{"id": "overwatch", "name": "Overwatch", "since": clock() - 600}]
    assert now["used_at"] == clock() - 30 and now["booted_at"] == clock() - 60
    pc.pulse(seconds=600)
    assert len(seen(monitor)["trace"]) == 150, "five minutes"


def test_the_app_learns_whether_games_may_run(monitor, club, pc):
    assert pc.pulse() == {"seat": 4, "through": True, "session": None, "hello": False}
    seat_with_code(club, 4)
    session = pc.pulse()["session"]
    assert session == club.live(4)["id"]
    club.pause(4)
    assert pc.pulse()["session"] == session, "the counter gave them a break, and the game stays open"
    club.resume(4)
    pc.pulse(minutes=60)
    assert club.live(4)["state"] == "expired" and pc.answer["session"] == session, "three more minutes to buy more"
    pc.pulse(minutes=3)
    assert pc.answer["session"] is None
    monitor.set_rules(games=False)
    assert pc.pulse()["through"] is False


def test_a_restarted_server_asks_who_is_there(monitor, pc, club):
    pc.pulse()
    assert pc.answer["hello"] is False
    pc.monitor = Monitor(club)
    assert pc.pulse()["hello"] is True
    assert pc.pulse()["hello"] is False and seen(pc.monitor)["name"] == "PC-4"


def test_the_clock_of_a_silent_pc_stands_still(monitor, club, pc, clock):
    seat_with_code(club, 4)
    pc.pulse(minutes=10)
    alerts(club)
    for _ in range(300):
        clock.forward(seconds=1)
        club.tick()
        monitor.tick()
        if clock() - seen(monitor)["heard_at"] == 11:
            assert alerts(club) == [{"kind": "offline", "seat": 4}], "it rings after ten seconds"
    s = club.seat_view(4)["session"]
    assert (s["state"], s["held"], s["left"]) == ("paused", True, 50 * 60) and alerts(club) == []
    assert [e["kind"] for e in told(monitor)["events"]] == ["sat", "gone"]
    pc.pulse(minutes=1)
    s = club.seat_view(4)["session"]
    assert (s["state"], s["held"]) == ("active", False) and s["left"] == 49 * 60 + 2, "the pulse that starts it again is free"
    assert [e["kind"] for e in told(monitor)["events"]] == ["sat", "gone", "back"]


def test_a_break_from_the_counter_does_not_end_by_itself(monitor, club, pc, clock):
    seat_with_code(club, 4)
    pc.pulse()
    club.pause(4)
    clock.forward(minutes=5)
    monitor.tick()
    pc.pulse()
    assert club.live(4)["state"] == "paused"


def test_an_idle_pc_that_falls_asleep_does_not_ring(monitor, club, pc, clock):
    pc.pulse()
    alerts(club)
    clock.forward(minutes=1)
    monitor.tick()
    assert alerts(club) == [] and not seen(monitor)["online"]


def test_saying_goodbye_is_not_an_alarm(monitor, club, pc, clock):
    seat_with_code(club, 4)
    pc.games = {"overwatch": 0}
    pc.pulse(minutes=1)
    alerts(club)
    monitor.bye(4, "asleep")
    monitor.bye(4, "asleep")
    assert alerts(club) == [{"kind": "bye", "seat": 4, "why": "asleep"}]
    assert club.live(4)["held"] and not seen(monitor)["online"] and seen(monitor)["games"] == []
    clock.forward(minutes=60)
    monitor.tick()
    assert alerts(club) == []
    pc.pulse()
    assert club.live(4)["state"] == "active" and club.seat_view(4)["session"]["left"] == 59 * 60


def test_a_pc_that_went_away_while_the_server_was_off(club, clock):
    seat_with_code(club, 5)
    seat_with_code(club, 4)
    monitor = Monitor(club)
    clock.forward(seconds=31)
    monitor.tick()
    assert club.live(5)["held"] and not club.live(4)["held"], "the server itself runs at seat 4"


def test_what_went_on_becomes_a_story(monitor, club, pc, clock):
    pc.pulse(minutes=10)
    start = clock()
    pc.games = {"overwatch": 0}
    pc.idle = 0
    pc.pulse(minutes=4)
    pc.idle = 0
    touched = clock()
    pc.pulse(minutes=6)
    pc.idle = 0
    pc.pulse()
    back = clock()
    pc.games = {}
    pc.pulse(minutes=1)
    spans = {s["kind"]: s for s in told(monitor)["spans"] if s["kind"] != "still"}
    assert spans["on"]["to"] is None and spans["game"]["name"] == "Overwatch"
    assert abs(spans["game"]["from"] - start) <= 2 and abs(spans["game"]["to"] - back) <= 2
    still = [s for s in told(monitor)["spans"] if s["kind"] == "still"]
    assert abs(still[-1]["from"] - touched) <= 2 and abs(still[-1]["to"] - back) <= 2
    assert told(monitor, 5) == {"seat": 5, "spans": [], "events": [], "crashes": []}


def test_a_restart_of_the_server_does_not_tear_the_story_apart(club, monitor, pc, clock):
    pc.games = {"overwatch": 0}
    pc.pulse(minutes=5)
    before = [(s["kind"], s["from"]) for s in told(monitor)["spans"]]
    pc.monitor = Monitor(club)
    clock.forward(seconds=8)
    pc.pulse(minutes=5)
    assert [(s["kind"], s["from"]) for s in told(pc.monitor)["spans"] if s["kind"] != "still"] == [b for b in before if b[0] != "still"]


def test_a_clock_that_moves_does_not_change_when_a_silent_pc_was_heard_last(monitor, pc, clock):
    pc.pulse(minutes=1)
    monitor.bye(4, "off")
    last = clock()
    clock.forward(minutes=60)
    monitor.skip(3600)
    assert seen(monitor)["heard_at"] == last and seen(monitor)["gone"] == "off"
    pc.pulse()
    assert seen(monitor)["gone"] is None
    assert [e["since"] for e in told(monitor)["events"] if e["kind"] == "back"] == [last]


def test_the_night_is_not_part_of_the_story(club, monitor, pc, clock):
    pc.games = {"overwatch": 0}
    pc.pulse(minutes=5)
    asleep = clock()
    clock.forward(minutes=8 * 60)
    monitor.skip(8 * 60 * 60)
    monitor.tick()
    pc.idle = 0
    pc.pulse(minutes=2)
    games = [s for s in told(monitor, day=club.business_day(asleep))["spans"] if s["kind"] == "game"]
    games += [s for s in told(monitor)["spans"] if s["kind"] == "game" and s not in games]
    assert len(games) == 2 and games[0]["to"] == asleep and games[1]["from"] > asleep + 7 * 3600
    assert "gone" not in [e["kind"] for e in told(monitor)["events"]]


def test_the_story_has_food_calls_and_who_sat_there(monitor, club, pc, clock):
    seat_with_code(club, 4)
    pc.pulse(minutes=1)
    club.order_food(4, {"ramen": 2}, "card")
    club.call_staff(4)
    club.leave(4)
    story = told(monitor)
    assert [e["kind"] for e in story["events"]] == ["sat", "order", "call"], "they still have to pay for the ramen"
    assert story["events"][1]["items"] == [{"name": {"en": "Ramen", "ko": "라면"}, "qty": 2}]
    club.settle(4, "cash")
    assert told(monitor)["events"][-1]["kind"] == "left"
    session = next(s for s in told(monitor)["spans"] if s["kind"] == "session")
    assert session["to"] == clock()
    assert told(monitor, day="2020-01-01")["events"] == []


def test_a_game_that_was_stopped_rings_once_a_minute(monitor, club, pc):
    stopped = {"kind": "stopped", **OVERWATCH, "why": "no_code"}
    pc.pulse(stopped, stopped)
    assert alerts(club) == [{"kind": "stopped", "seat": 4, "game": OVERWATCH, "why": "no_code"}]
    pc.pulse(stopped, seconds=30)
    assert alerts(club) == [] and [e["kind"] for e in told(monitor)["events"]] == ["stopped"] * 3
    pc.pulse(seconds=30)
    pc.pulse(stopped, {"kind": "closed", **OVERWATCH, "why": "time"})
    assert [a["kind"] for a in alerts(club)] == ["stopped"]
    assert told(monitor)["events"][-1] == {"at": monitor.club.now(), "kind": "closed", "game": OVERWATCH, "why": "time"}


def test_crashes_are_told_once_and_ring_only_when_fresh(monitor, club, pc, clock):
    old, new = {"at": clock() - 86400, "code": 0x133, "driver": "nvlddmkm.sys"}, {"at": clock() - 60, "code": 0x50, "driver": ""}
    pc.crashes = [old, new]
    pc.pulse()
    assert alerts(club) == [{"kind": "crash", "seat": 4, "code": 0x50}]
    pc.monitor = monitor = Monitor(club)
    pc.pulse(seconds=6)
    assert alerts(club) == []
    assert told(monitor)["crashes"] == [new, old], "the newest first, and older ones are not forgotten"
    assert [e["code"] for e in told(monitor)["events"] if e["kind"] == "crash"] == [0x50]


def test_the_driver_of_a_crash_can_be_named_later(monitor, club, pc, clock):
    crash = {"at": clock() - 60, "code": 0x133, "driver": ""}
    pc.crashes = [crash]
    pc.pulse()
    alerts(club)
    page = monitor.page
    pc.answer["hello"], pc.crashes = True, [{**crash, "driver": "rt640x64"}]
    pc.pulse()
    assert told(monitor)["crashes"] == pc.crashes and monitor.page > page
    assert alerts(club) == []
    pc.answer["hello"], pc.crashes = True, [crash]  # Windows has thrown the report away, but nobody forgets it here
    pc.pulse()
    assert told(monitor)["crashes"] == [{**crash, "driver": "rt640x64"}]


def test_reminders(monitor, club, pc):
    monitor.set_rules(away=10, long=30, food=45)
    seat_with_code(club, 4, 180)
    pc.games = {"overwatch": 0}
    pc.pulse()
    alerts(club)

    def play(minutes):
        for _ in range(minutes):
            pc.idle = 0
            pc.pulse(minutes=1)

    play(29)
    assert alerts(club) == []
    play(2)
    assert alerts(club) == [{"kind": "long", "seat": 4, "minutes": 30}]
    play(15)
    assert alerts(club) == [{"kind": "food", "seat": 4, "minutes": 45}]
    club.order_food(4, {"ramen": 1}, "card")
    alerts(club)
    pc.pulse(minutes=5)  # nobody is there, and that counts as a break from the game
    play(29)
    assert alerts(club) == []
    play(3)
    assert alerts(club) == [{"kind": "long", "seat": 4, "minutes": 30}]
    pc.pulse(minutes=30)
    assert alerts(club, "away") == [{"kind": "away", "seat": 4, "minutes": 10}], "an empty chair rings once"
    assert {"away", "long", "food"} <= {e["kind"] for e in told(monitor)["events"]}


def test_reminders_can_be_turned_off_and_need_somebody_who_sits_there(monitor, club, pc):
    monitor.set_rules(away=0, long=0, food=0)
    seat_with_code(club, 4, 180)
    pc.games = {"overwatch": 0}
    pc.pulse(minutes=170)
    assert alerts(club) == []
    monitor.set_rules(away=5)
    pc.pulse()
    assert alerts(club) == [], "it does not ring for what has long been so"
    assert Monitor(club).rules == {"games": True, "away": 5, "long": 0, "food": 0}
    club.leave(4)
    pc.idle, pc.games = 0, {}
    pc.pulse(minutes=30)
    assert alerts(club) == []


def test_old_stories_are_forgotten(monitor, club, pc, clock):
    pc.crashes = [{"at": clock() - 86400, "code": 1, "driver": ""}]
    pc.pulse({"kind": "stopped", **OVERWATCH, "why": "elsewhere"}, minutes=1)
    count = lambda table: club._one(f"SELECT count(*) AS n FROM {table}")["n"]
    assert count("spans") == 1 and count("events") == 2
    clock.forward(minutes=15 * 24 * 60)
    Monitor(club)
    assert count("spans") == 0 and json.loads(club._one("SELECT detail FROM events")["detail"])["code"] == 1


def test_a_seat_with_another_pc_starts_over(monitor, club, other):
    other.games = {"overwatch": 10}
    other.pulse()
    monitor.forget(5)
    assert not seen(monitor, 5)["online"] and seen(monitor, 5)["games"] == [] and 5 not in club.online
    assert told(monitor, 5)["spans"][0]["to"] is not None
