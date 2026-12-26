import inspect
import mimetypes
import re
import time
from dataclasses import replace
from ipaddress import IPv4Address
from types import SimpleNamespace

import pytest
from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect

from pcbang import demo
from pcbang.web import counter_pin, create_app, set_staff_password


@pytest.fixture
def app(club, monkeypatch):
    monkeypatch.setattr("pcbang.web.CLOCK_JUMP", 10**9)  # these tests move the clock on purpose
    set_staff_password(club, "counter-pass")
    return create_app(club)


@pytest.fixture
def counter(app):
    with TestClient(app) as client:
        assert client.post("/api/counter/sign-in", json={"password": "counter-pass"}).status_code == 200
        yield client


@pytest.fixture
def pair(app, counter):
    def pair(seat):
        code = counter.post("/api/counter/pairing-code").json()["code"]
        client = TestClient(app)
        assert client.post("/api/seat/pair", json={"seat": seat, "code": code}).json() == {"seat": seat}
        return client

    return pair


def next_of(ws, kind):
    patience = time.monotonic() + 15  # at least a beat comes every ten seconds
    while time.monotonic() < patience:
        message = ws.receive_json()
        if message["type"] == kind:
            return message["data"]
    raise AssertionError(f"no {kind}")


def test_everything_at_the_counter_needs_staff(app):
    outsider = TestClient(app)
    routes = [(m, r.path) for r in app.routes if getattr(r, "path", "").startswith("/api/counter/") for m in r.methods - {"HEAD"}]
    assert len(routes) >= 20
    for method, path in routes:
        if path in ("/api/counter/sign-in", "/api/counter/sign-out"):
            continue
        url = re.sub(r"\{\w+\}", "1", path)
        assert outsider.request(method, url, json={}).status_code == 401, path


def test_nothing_touches_the_database_from_another_thread(app):
    """FastAPI runs plain functions on threads of their own. Two of them at once broke the connection, which looked
    as if somebody had been signed out."""

    def calls(dependant):
        yield dependant.call
        for other in dependant.dependencies:
            yield from calls(other)

    ours = {call for route in app.routes if hasattr(route, "dependant") for call in calls(route.dependant)}
    assert len(ours) > 40
    assert [call.__qualname__ for call in ours if not inspect.iscoroutinefunction(call)] == []


def test_everything_at_a_seat_needs_pairing(app):
    outsider = TestClient(app)
    open_routes = {"/api/seat/pair", "/api/seat/knock"}
    for path in (r.path for r in app.routes if getattr(r, "path", "").startswith("/api/seat/") and r.path not in open_routes):
        assert outsider.post(path, json={}, headers={"X-Seat": "1"}).status_code == 401, path
        assert outsider.post(path + "?as=1", json={}).status_code == 401, path


def test_sockets_need_the_right_cookie(app, pair):
    seat = pair(1)
    for client, path in ((TestClient(app), "/ws/seat?as=1"), (TestClient(app), "/ws/counter"), (seat, "/ws/counter")):
        with pytest.raises(WebSocketDisconnect) as e, client.websocket_connect(path) as ws:
            ws.receive_json()
        assert e.value.code == 4401


def test_other_sites_cannot_act_or_listen(app, counter, pair):
    evil = {"Origin": "http://evil.example"}
    assert counter.post("/api/counter/pairing-code", headers=evil).status_code == 403
    with pytest.raises(WebSocketDisconnect), counter.websocket_connect("/ws/counter", headers=evil) as ws:
        ws.receive_json()
    assert counter.post("/api/counter/pairing-code", headers={"Origin": "http://testserver"}).status_code == 200


def test_guessing_the_counter_password_is_slowed_down(app, clock):
    client = TestClient(app)
    for _ in range(5):
        assert client.post("/api/counter/sign-in", json={"password": "guess"}).status_code == 401
    locked = client.post("/api/counter/sign-in", json={"password": "counter-pass"})
    assert (locked.status_code, locked.json()["error"]) == (429, "too_many_tries")
    clock.forward(minutes=1)
    assert client.post("/api/counter/sign-in", json={"password": "counter-pass"}).status_code == 200


def test_guessing_codes_is_slowed_down(pair, club):
    seat, code = pair(1), club.sell_ticket(1, 60)
    for _ in range(5):
        assert seat.post("/api/seat/ticket", json={"ticket": "000000"}).status_code == 401
    assert seat.post("/api/seat/ticket", json={"ticket": code}).status_code == 429


def test_pairing_code_expires_and_repairing_replaces_the_old_pc(app, counter, pair, clock):
    old = pair(1)
    new = pair(1)
    assert old.post("/api/seat/call").status_code == 401
    assert new.post("/api/seat/call").status_code == 200
    code = counter.post("/api/counter/pairing-code").json()["code"]
    clock.forward(minutes=15)
    assert TestClient(app).post("/api/seat/pair", json={"seat": 2, "code": code}).json() == {"error": "wrong_code"}


def test_no_code_pairs_before_staff_ask_for_one(app):
    for code in ("", " ", "000000"):
        assert TestClient(app).post("/api/seat/pair", json={"seat": 1, "code": code}).status_code == 401


def test_staff_session_ends_after_the_shift(counter, clock):
    clock.forward(minutes=16 * 60)
    assert counter.get("/api/counter/members").status_code == 401


def test_new_staff_password_signs_everyone_out(counter, club):
    set_staff_password(club, "another-pass")
    assert counter.get("/api/counter/members").status_code == 401


def test_an_evening_end_to_end(counter, pair, club, clock):
    """Join, buy time at the sign-in screen, order ramen, get it, leave: both screens follow along."""
    seat = pair(3)
    with counter.websocket_connect("/ws/counter") as floor, seat.websocket_connect("/ws/seat") as screen:
        assert next_of(screen, "venue")["name"]["en"] == "Test"
        assert next_of(screen, "seat") == {"seat": 3, "session": None, "orders": [], "messages": []}
        assert seat.post("/api/seat/join", json={"login": "Mina", "password": "ramen123", "name": "Mina"}).status_code == 200
        no_time = seat.post("/api/seat/sign-in", json={"login": "mina", "password": "ramen123"})
        assert (no_time.status_code, no_time.json()) == (409, {"error": "no_time"})
        order = seat.post("/api/seat/time", json={"minutes": 60, "method": "cash", "login": "mina", "password": "ramen123"}).json()["order"]
        assert next_of(floor, "alert") == {"kind": "time", "seat": 3, "order": order}
        assert counter.post(f"/api/counter/orders/{order}/pay", json={"method": "cash"}).json() == {"ticket": None}
        while not (view := next_of(screen, "seat"))["session"]:
            pass
        assert (view["session"]["name"], view["session"]["left"]) == ("Mina", 3600)

        food = seat.post("/api/seat/food", json={"items": {"ramen": 1}, "method": "card"}).json()["order"]
        assert next_of(floor, "alert") == {"kind": "order", "seat": 3, "order": food}
        for step in ("advance", "advance", "pay"):
            assert counter.post(f"/api/counter/orders/{food}/{step}", json={"method": "card"}).status_code == 200
        while next_of(screen, "seat")["orders"][0]["state"] != "served":
            pass
        clock.forward(minutes=20)
        assert seat.post("/api/seat/leave").status_code == 200
        while next_of(screen, "seat")["session"]:
            pass
    assert counter.get("/api/counter/members?q=min").json()[0]["left"] == 40 * 60
    assert counter.get("/api/counter/sales").json()["totals"]["total"] == 5500


def test_refusals_carry_their_details(pair, club, mina):
    club.sign_in(1, "mina", "ramen123")
    answer = pair(2).post("/api/seat/sign-in", json={"login": "mina", "password": "ramen123"})
    assert (answer.status_code, answer.json()) == (409, {"error": "in_use_elsewhere", "seat": 1})


@pytest.mark.parametrize("body", [{}, {"items": {"ramen": "x"}, "method": "cash"}, {"items": {"ramen": 1}, "method": "bitcoin"}, {"items": {"ramen": 1}, "method": "cash", "tender": -5}])
def test_malformed_orders(pair, club, mina, body):
    club.sign_in(1, "mina", "ramen123")
    assert pair(1).post("/api/seat/food", json=body).status_code == 422


def test_sold_out_reaches_the_seats(counter, pair):
    with pair(1).websocket_connect("/ws/seat") as ws:
        assert next_of(ws, "sold_out") == []
        counter.post("/api/counter/menu/cola", json={"sold_out": True})
        assert next_of(ws, "sold_out") == ["cola"]


def test_pages_are_locked_down(app):
    response = TestClient(app).get("/api/ping")
    assert response.json()["app"] == "pcbang"
    assert "default-src 'self'" in response.headers["content-security-policy"]


def test_screens_load_where_windows_calls_scripts_plain_text(club):
    mimetypes.add_type("text/plain", ".js")  # what some programs leave in the registry
    client = TestClient(create_app(club))
    script = re.search(r'src="(/assets/[^"]+\.js)"', client.get("/counter").text)[1]
    assert client.get(script).headers["content-type"].startswith("text/javascript")


def test_demo_evening_is_plausible(club, clock):
    from pathlib import Path

    from pcbang import db
    from pcbang.club import Club
    from pcbang.venue import load

    busy = Club(load(Path(__file__).parent.parent / "venue.toml"), db.connect(":memory:"), clock)
    demo.fill(busy)
    floor = busy.floor_view()
    states = [s["session"]["state"] for s in floor["seats"] if s["session"]]
    assert len(states) >= 18 and {"active", "paused", "settling"} <= set(states)
    assert floor["today"]["total"] > 50_000 and len(floor["orders"]) >= 4
    with TestClient(create_app(busy, demo=True)) as client:
        assert client.post("/api/seat/sign-in", json={"login": "demo", "password": demo.PASSWORD}, headers={"X-Seat": "12"}).status_code == 200


def test_diskless_seats_are_known_by_address(club):
    club.venue = replace(club.venue, first_seat_ip=IPv4Address("192.168.0.101"))
    app = create_app(club)
    assert TestClient(app, client=("192.168.0.103", 50000)).post("/api/seat/call").status_code == 200
    assert club.floor_view()["seats"][2]["unread"]
    assert TestClient(app, client=("192.168.0.99", 50000)).post("/api/seat/call").status_code == 401


def test_a_seat_that_drops_out_is_noticed_and_a_reload_is_not(pair, club, app, mina, monkeypatch):
    club.sign_in(1, "mina", "ramen123")
    seat, hub, at = pair(1), app.state.hub, [1000.0]
    monkeypatch.setattr("pcbang.web.time", SimpleNamespace(time=time.time, monotonic=lambda: at[0]))
    with seat.websocket_connect("/ws/seat") as ws:
        next_of(ws, "seat")
    hub.sweep()
    assert 1 in club.online
    with seat.websocket_connect("/ws/seat") as ws:  # back within a moment
        next_of(ws, "seat")
        at[0] += 60
        hub.sweep()
        assert 1 in club.online
    club.alerts.clear()
    at[0] += 6
    hub.sweep()
    assert 1 not in club.online and club.alerts == [{"kind": "offline", "seat": 1}]


@pytest.mark.parametrize("minutes", [50, -50])
def test_setting_the_clock_of_the_server_costs_nobody_time(counter, club, clock, mina, monkeypatch, minutes):
    monkeypatch.setattr("pcbang.web.CLOCK_JUMP", 30)
    monkeypatch.setattr("pcbang.web.BEAT", 1)
    club.sign_in(1, "mina", "ramen123")
    with counter.websocket_connect("/ws/counter") as screen:
        next_of(screen, "beat")
        clock.forward(minutes=minutes)
        for _ in range(3):  # one may have been on its way already
            next_of(screen, "beat")
    assert club.seat_view(1)["session"]["left"] == 3600


def test_a_pc_in_use_stays_paired(pair, app):
    seat = pair(2)
    cookie = seat.get("/seat").headers["set-cookie"].lower()
    assert cookie.startswith(f"pcbang_seat={seat.cookies['pcbang_seat']};".lower())
    assert "max-age=34560000" in cookie and "httponly" in cookie and "samesite=strict" in cookie
    assert "set-cookie" not in seat.get("/counter").headers
    assert "set-cookie" not in TestClient(app).get("/seat").headers


@pytest.fixture
def alone(club, monkeypatch):
    """Seat 4 is real and runs the server. The others are only for show."""
    monkeypatch.setattr("pcbang.web.CLOCK_JUMP", 10**9)
    club.host = 4
    club.find_pcs()
    return create_app(club, address=lambda: "http://192.168.0.10:8787")


HERE = {"base_url": "http://127.0.0.1:8787", "client": ("127.0.0.1", 50000)}
IPAD = {"base_url": "http://192.168.0.10:8787", "client": ("192.168.0.55", 50000)}


def socket(client, path):
    """The test client would open every socket at its own made-up address."""
    return client.websocket_connect(f"ws://{client.base_url.netloc.decode()}{path}")


def test_the_pc_that_runs_the_server_is_a_seat(alone):
    with TestClient(alone, **HERE) as here:
        assert here.get("/api/ping").json()["host"] == 4, "the app tells its own server from any other by this"
        with socket(here, "/ws/seat") as ws:
            assert next_of(ws, "seat")["seat"] == 4
            assert next_of(ws, "beat") == "http://192.168.0.10:8787"
        assert here.post("/api/seat/call").status_code == 200


# The second one: a web page that points its own name at the PC, and so gets to it from the PC itself.
@pytest.mark.parametrize("who", [IPAD, {**HERE, "base_url": "http://evil.example:8787"}])
def test_nobody_else_is_the_seat_or_sees_the_pin(alone, who):
    other = TestClient(alone, **who)
    assert other.post("/api/seat/call").status_code == 401
    with pytest.raises(WebSocketDisconnect), socket(other, "/ws/seat") as ws:
        ws.receive_json()


def test_the_counter_opens_with_the_pin_on_the_seats_screen(alone, club):
    set_staff_password(club, "from-an-older-version")
    with TestClient(alone, **HERE) as here, socket(here, "/ws/seat") as ws:
        pin = next_of(ws, "pin")
    assert re.fullmatch(r"\d{6}", pin)
    ipad = TestClient(alone, **IPAD)
    assert ipad.post("/api/counter/sign-in", json={"password": "from-an-older-version"}).json() == {"error": "wrong_pin"}
    assert ipad.post("/api/counter/sign-in", json={"password": pin}).status_code == 200
    assert counter_pin(club) == pin and ipad.get("/api/counter/members").status_code == 200, "it stays the same"
    set_staff_password(club, "something-else")
    assert counter_pin(club) != "something-else"
    assert ipad.post("/api/counter/sign-in", json={"password": counter_pin(club)}).status_code == 200


def test_the_pin_is_gone_while_a_counter_is_open(alone, club):
    pin = counter_pin(club)
    with TestClient(alone, **HERE) as here:
        here.post("/api/counter/sign-in", json={"password": pin})
        with socket(here, "/ws/seat") as seat:
            assert next_of(seat, "pin") == pin
            with socket(here, "/ws/counter"):
                assert next_of(seat, "pin") is None
                with socket(here, "/ws/counter"):
                    pass
                with socket(here, "/ws/seat") as reloaded:
                    assert next_of(reloaded, "pin") is None, "one counter is still open"
            while not (shown := next_of(seat, "pin")):
                pass
            assert shown == pin


def test_a_guest_from_the_sale_to_the_last_minute(alone, club, clock):
    """The counter sells an hour, the label says the code, and typing it in starts the clock."""
    with TestClient(alone, **HERE) as here:
        here.post("/api/counter/sign-in", json={"password": counter_pin(club)})
        with socket(here, "/ws/counter") as floor, socket(here, "/ws/seat") as screen:
            code = here.post("/api/counter/seats/4/guest", json={"minutes": 60, "method": "card"}).json()["ticket"]
            while not (ticket := next_of(floor, "floor")["seats"][3]["ticket"]):
                pass
            assert ticket == {"code": code, "account": ticket["account"], "left": 3600}
            assert here.post("/api/seat/ticket", json={"ticket": code[1:]}).status_code == 200
            while not (session := next_of(screen, "seat")["session"]):
                pass
            assert (session["ticket"], session["left"]) == (code, 3600)
            assert here.post("/api/counter/seats/4/guest", json={"minutes": 60}).json() == {"error": "seat_taken"}
        clock.forward(minutes=60)
        club.tick()
        clock.forward(minutes=3)
        club.tick()
        assert here.post("/api/seat/ticket", json={"ticket": code}).json() == {"error": "no_time"}
        assert here.post("/api/counter/seats/4/guest", json={"minutes": None}).json() == {}
        assert club.seat_view(4)["session"]["mode"] == "postpaid"


def test_many_seats_show_no_pin(pair):
    with pair(1).websocket_connect("/ws/seat") as ws:
        assert [ws.receive_json()["type"] for _ in range(3)] == ["venue", "sold_out", "seat"]


def test_seats_for_show_look_real_but_nothing_happens_there(alone, club, clock):
    with TestClient(alone, **IPAD) as ipad:
        ipad.post("/api/counter/sign-in", json={"password": counter_pin(club)})
        with socket(ipad, "/ws/counter") as ws:
            real, *show = sorted(next_of(ws, "floor")["seats"], key=lambda s: s["id"] != 4)
            assert real["id"] == 4 and "for_show" not in real and all(s["for_show"] for s in show)
        for path, body in [("guest", {"minutes": 60}), ("pause", None), ("say", {"body": "Hi"})]:
            assert ipad.post(f"/api/counter/seats/1/{path}", json=body).json() == {"error": "for_show"}
        assert ipad.post("/api/counter/seats/4/guest", json={"minutes": None}).status_code == 200
        assert ipad.post("/api/counter/seats/4/move", json={"to": 1}).json() == {"error": "for_show"}
        clock.forward(minutes=40 * 24 * 60)
        assert ipad.get("/api/counter/members").status_code == 200, "nobody types the PIN every evening at home"


def test_the_floor_moves_on_by_itself(alone, club, clock):
    club.tick()
    club.floor_changed = False
    club.tick()
    assert not club.floor_changed
    clock.forward(minutes=1)
    club.tick()
    assert club.floor_changed and not club.alerts
