import pytest
from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect

from pcbang import db
from pcbang.club import Club, Refused
from pcbang.door import Door
from pcbang.venue import parse

from .conftest import RAW, seat_with_code
from .test_web import HERE, IPAD, alone, counter_pin, next_of, socket  # noqa: F401

KEY, KEY2 = "k" * 40, "j" * 40


@pytest.fixture
def club(clock):
    return Club(parse(RAW), db.connect(":memory:"), clock, host=2)


@pytest.fixture
def door(club):
    return Door(club)


def test_a_pc_knocks_and_the_counter_lets_it_in(door, club):
    assert door.knock(KEY, "GAMING-PC") == {"seat": None, "declined": False}
    door.knock(KEY, "GAMING-PC")
    assert club.alerts == [{"kind": "knock", "seat": 0, "name": "GAMING-PC"}], "it knocks on and on, but rings once"
    [knock] = door.view()
    assert knock["name"] == "GAMING-PC" and knock["seats"] == [3, 4, 5, 1], "the next seat first, and never the server's"
    door.let_in(knock["id"], 3)
    assert door.view() == [] and door.knock(KEY, "GAMING-PC") == {"seat": 3, "declined": False}
    assert door.seat_of(KEY) == 3 and door.seat_of(KEY2) is None and door.seat_of(None) is None
    assert club.real == {2, 3} and [s["id"] for s in club.floor_view()["seats"] if "for_show" not in s] == [2, 3]
    seat_with_code(club, 3)


def test_whoever_stops_knocking_has_gone(door, clock):
    door.knock(KEY, "PC")
    clock.forward(seconds=10)
    door.tick()
    [knock] = door.view()
    clock.forward(seconds=1)
    door.tick()
    assert door.view() == []
    with pytest.raises(Refused, match="nobody_knocks"):
        door.let_in(knock["id"], 3)


def test_a_no_stays_a_no_until_somebody_asks_again(door):
    door.knock(KEY, "PC")
    door.turn_away(door.view()[0]["id"])
    assert door.knock(KEY, "PC") == {"seat": None, "declined": True} and door.view() == []
    assert door.knock(KEY, "PC", again=True) == {"seat": None, "declined": False} and len(door.view()) == 1


def test_a_crowd_at_the_door(door):
    for n in range(8):
        door.knock(f"{n}" * 40, "\u202ePC\n" * 40)
    assert {k["name"] for k in door.view()} == {("PC" * 40)[:40]}
    with pytest.raises(Refused, match="too_many_tries"):
        door.knock(KEY, "PC")


def test_the_same_pc_gets_its_seat_back(door, club):
    """Windows was set up anew, so it has another key. Its name is the same."""
    door.knock(KEY, "GAMING-PC")
    door.let_in(door.view()[0]["id"], 5)
    code = seat_with_code(club, 5)
    club.set_online(5, True)
    door.knock(KEY2, "GAMING-PC")
    assert 5 not in door.view()[0]["seats"], "somebody plays there"
    club.set_online(5, False)
    assert door.view()[0]["seats"][0] == 5
    door.let_in(door.view()[0]["id"], 5)
    assert door.seat_of(KEY) is None and door.seat_of(KEY2) == 5
    assert club.seat_view(5)["session"]["ticket"] == code, "and whoever sat there still does"


def test_a_seat_is_let_go(door, club):
    door.knock(KEY, "PC")
    door.let_in(door.view()[0]["id"], 3)
    seat_with_code(club, 3)
    with pytest.raises(Refused, match="end_first"):
        door.let_go(3)
    club.leave(3)
    door.let_go(3)
    assert club.real == {2} and door.knock(KEY, "PC")["declined"]
    with pytest.raises(Refused, match="no_such_seat"):
        door.let_go(2)


HELLO = {"name": "GAMING-PC", "version": "0.4.0", "up": 100, "crashes": []}
OTHER = {"base_url": "http://127.0.0.1:8787", "client": ("192.168.0.77", 50000)}  # through the app on that PC


def test_a_second_pc_from_the_knock_to_the_game(alone, club, monkeypatch):  # noqa: F811
    """What the app of another PC does, over the wire."""
    with TestClient(alone, **HERE) as here, TestClient(alone, **OTHER) as other:
        here.post("/api/counter/sign-in", json={"password": counter_pin(club)})
        with socket(here, "/ws/counter") as floor:
            assert next_of(floor, "monitor")["pcs"][0]["host"]
            assert other.post("/api/seat/knock", json={"key": KEY, "name": "GAMING-PC"}).json()["seat"] is None
            assert other.get("/seat", params={"key": KEY}, follow_redirects=False).headers.get("set-cookie") is None
            assert other.post("/api/seat/pulse", json={"idle": 0, "level": 1, "games": []}).status_code == 401
            while not (knocks := next_of(floor, "floor")["knocks"]):
                pass
            assert here.post(f"/api/counter/knocks/{knocks[0]['id']}/let-in", json={"seat": 1}).json() == {}
            assert next_of(floor, "alert")["kind"] == "knock"
        assert other.post("/api/seat/knock", json={"key": KEY, "name": "GAMING-PC"}).json()["seat"] == 1
        page = other.get("/seat", params={"key": KEY}, follow_redirects=False)
        assert (page.status_code, page.headers["location"]) == (303, "/seat") and "httponly" in page.headers["set-cookie"].lower()
        with socket(other, "/ws/seat") as ws:
            assert [ws.receive_json()["type"] for _ in range(3)] == ["venue", "sold_out", "seat"], "and no PIN: that is for the PC that runs the counter"
            pulse = {"idle": 3, "level": 2, "games": [{"id": "lol", "name": "League of Legends", "open": 60}], "hello": HELLO}
            assert other.post("/api/seat/pulse", json=pulse).json() == {"seat": 1, "through": True, "session": None, "hello": False}
            while not (watched := next_of(ws, "watched"))["pc"]["games"]:
                pass
            assert watched["pc"]["name"] == "GAMING-PC" and watched["rules"]["games"]
            assert here.post("/api/counter/seats/1/say", json={"body": "Dinner"}).status_code == 200
            while not (said := next_of(ws, "seat")["messages"]):
                pass
            assert said[0]["body"] == "Dinner", "nobody has to sit down first to hear the counter"
            assert here.post("/api/counter/seats/1/let-go").json() == {}
            with pytest.raises(WebSocketDisconnect) as e:
                while True:
                    ws.receive_json()
            assert e.value.code == 4401
        assert other.post("/api/seat/pulse", json=pulse).status_code == 401
        assert other.post("/api/seat/knock", json={"key": KEY, "name": "GAMING-PC"}).json()["declined"]


def test_a_pc_leaves_by_itself(alone, club):  # noqa: F811
    with TestClient(alone, **OTHER) as other:
        other.post("/api/seat/knock", json={"key": KEY, "name": "PC"})
        alone.state.hub.door.let_in(1, 5)
        other.cookies.set("pcbang_seat", KEY)
        assert other.post("/api/seat/let-go").status_code == 200
        assert other.post("/api/seat/knock", json={"key": KEY, "name": "PC"}).json() == {"seat": None, "declined": False}


def test_only_a_server_for_one_pc_has_a_door(club, clock):
    from pcbang.web import create_app

    many = Club(parse(RAW), db.connect(":memory:"), clock)
    assert TestClient(create_app(many)).post("/api/seat/knock", json={"key": KEY, "name": "PC"}).json() == {"error": "not_here"}


def test_the_counter_reads_the_story_and_sets_the_rules(alone, club):  # noqa: F811
    with TestClient(alone, **HERE) as here:
        here.post("/api/counter/sign-in", json={"password": counter_pin(club)})
        here.post("/api/seat/pulse", json={"idle": 0, "level": 9, "games": [], "hello": HELLO})
        story = here.get("/api/counter/story").json()
        assert [s["seat"] for s in story["seats"]] == [4] and story["seats"][0]["spans"][0]["kind"] == "on"
        assert here.get("/api/counter/story", params={"day": "x"}).status_code == 422
        assert here.post("/api/counter/rules", json={"away": 5, "games": False}).json() == {}
        with socket(here, "/ws/counter") as ws:
            assert next_of(ws, "monitor")["rules"] == {"games": False, "away": 5, "long": 120, "food": 180}
        assert here.post("/api/counter/rules", json={"away": -1}).status_code == 422
        assert here.post("/api/seat/bye", json={"why": "closed"}).json() == {}


def test_a_crash_waits_for_the_counter(alone, club, clock):  # noqa: F811
    """The PC that crashed may be the one that the counter runs on."""
    with TestClient(alone, **HERE) as here:
        here.post("/api/counter/sign-in", json={"password": counter_pin(club)})
        crash = {"at": clock() - 60, "code": 0x133, "driver": ""}
        here.post("/api/seat/pulse", json={"idle": 0, "level": 0, "games": [], "hello": {**HELLO, "crashes": [crash]}})
        here.post("/api/seat/call")
        with socket(here, "/ws/counter") as ws:
            assert next_of(ws, "alert") == {"kind": "crash", "seat": 4, "code": 0x133}
