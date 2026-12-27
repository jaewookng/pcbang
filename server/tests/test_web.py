import json
import re
import threading
from contextlib import contextmanager

import pytest
from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect

from pcbang import PROTOCOL, __version__
from pcbang.web import create_app

from .conftest import ZONE

WORDS = "correct horse"


@pytest.fixture
def app(house):
    return create_app(house, "SETUP123")


@pytest.fixture
def page(app):
    """A browser that nobody has signed in with."""
    with TestClient(app) as client:
        yield client


def ok(response):
    assert response.status_code == 200, response.text
    return response.json()


def error(response):
    assert response.status_code >= 400
    return response.json()["error"]


@pytest.fixture
def mina(page):
    ok(page.post("/api/set-up", json={"code": "SETUP123", "login": "Mina", "password": WORDS, "family": "Home", "zone": ZONE, "language": "en"}))
    return page


@pytest.fixture
def noah(app, mina):
    """From another family, in another browser."""
    code = ok(mina.post("/api/invites", json={"kind": "family"}))["code"]
    client = TestClient(app)
    ok(client.post("/api/invite", json={"code": code, "login": "Noah", "password": WORDS, "family": "Elsewhere", "zone": ZONE}))
    return client


class Pc:
    """What the guard on a PC says and hears."""

    def __init__(self, ws):
        self.ws, self.key = ws, None
        self.door = self.hear("door")

    def say(self, kind, **data):
        self.ws.send_text(json.dumps({"type": kind, **data}))

    def hear(self, kind):
        """The next of this kind. What else comes is only news."""
        while True:
            message = self.ws.receive_json()
            if message["type"] == kind:
                return message

    def do(self, what, **data):
        self.say("do", id=1, what=what, **data)
        return {k: v for k, v in self.hear("done").items() if k not in ("type", "now", "id")}


class Counter:
    """An open page of an adult."""

    def __init__(self, ws):
        self.ws, self.last = ws, {}

    def wait(self, for_):
        """Until that is so. A page only ever keeps the newest of each kind."""
        while not self.last.keys() >= {"house", "live"} or not for_(self.last["house"]["seats"], self.last["live"]["pcs"]):
            message = self.ws.receive_json()
            self.last[message["type"]] = message
        return self.last["house"]["seats"], self.last["live"]["pcs"]


@contextmanager
def pc(client, code=None, key=None):
    with client.websocket_connect("/ws/pc") as ws:
        pc = Pc(ws)
        if code:
            pc.say("join", code=code, version="0.5.0", pc="DESKTOP-1")
            pc.key = pc.hear("joined")["key"]
        else:
            pc.say("hello", key=key, version="0.5.0", pc="DESKTOP-1")
        yield pc


def seat(client, name="Kid"):
    return ok(client.post("/api/seats", json={"name": name}))["code"]


# ---- coming in --------------------------------------------------------------------------


def test_the_first_adult_needs_the_code_of_the_server(page):
    assert ok(page.get("/api/ping")) == {"app": "pcbang", "version": __version__, "protocol": PROTOCOL, "home": False, "claimed": False, "demo": False}
    form = {"code": "nope", "login": "Mina", "password": WORDS, "family": "", "zone": ZONE, "language": "en"}
    assert error(page.post("/api/set-up", json=form)) == "wrong_code"
    assert error(page.post("/api/set-up", json={**form, "code": "SETUP123", "password": "short"})) == "password_too_short"
    ok(page.post("/api/set-up", json={**form, "code": " setup 123 "}))
    assert ok(page.get("/api/me"))["owner"] and ok(page.get("/api/ping"))["claimed"]
    assert error(page.post("/api/set-up", json={**form, "code": "SETUP123", "login": "Eve"})) == "claimed"


def test_signing_in_and_out(app, mina):
    other = TestClient(app)
    assert error(other.get("/api/me")) == "sign_in_first"
    assert error(other.post("/api/sign-in", json={"login": "Mina", "password": "wrong"})) == "wrong_password"
    assert error(other.post("/api/sign-in", json={"login": "Nobody", "password": WORDS})) == "wrong_password"
    ok(other.post("/api/sign-in", json={"login": "mina", "password": WORDS}))
    assert ok(other.get("/api/me"))["login"] == "Mina"
    ok(other.post("/api/sign-out"))
    assert error(other.get("/api/me")) == "sign_in_first"
    assert ok(mina.get("/api/me"))


def test_whoever_guesses_does_not_lock_out_the_adult(app, mina, clock):
    stranger = TestClient(app)
    for _ in range(10):
        assert error(stranger.post("/api/sign-in", json={"login": "Mina", "password": "wrong"})) == "wrong_password"
    late = stranger.post("/api/sign-in", json={"login": "Mina", "password": WORDS})
    assert error(late) == "too_many_tries" and late.json()["wait"] == 60
    ok(mina.post("/api/sign-out"))
    ok(mina.post("/api/sign-in", json={"login": "Mina", "password": WORDS}))
    clock.forward(minutes=1)
    ok(stranger.post("/api/sign-in", json={"login": "Mina", "password": WORDS}))


def test_a_new_password(app, mina):
    other = TestClient(app)
    ok(other.post("/api/sign-in", json={"login": "Mina", "password": WORDS}))
    assert error(mina.post("/api/password", json={"old": "wrong", "new": "battery staple"})) == "wrong_password"
    ok(mina.post("/api/password", json={"old": WORDS, "new": "battery staple"}))
    assert ok(mina.get("/api/me")) and error(other.get("/api/me")) == "sign_in_first"


def test_an_invitation(app, mina, noah):
    assert ok(noah.get("/api/me")) == {"id": 2, "login": "Noah", "owner": False, "home": False}
    code = ok(noah.post("/api/invites", json={"kind": "adult"}))["code"]
    assert ok(TestClient(app).get("/api/invite", params={"code": code})) == {"kind": "adult", "family": "Elsewhere", "login": None}
    assert error(noah.post("/api/invites", json={"kind": "family"})) == "owner_only"
    assert [f["name"] for f in ok(mina.get("/api/families"))] == ["Home", "Elsewhere"]


def test_other_pages_cannot_do_anything(mina):
    assert error(mina.post("/api/seats", json={"name": "Kid"}, headers={"Origin": "https://evil.example"})) == "bad_origin"
    ok(mina.post("/api/seats", json={"name": "Kid"}, headers={"Origin": "http://testserver"}))
    assert mina.post("/api/seats", content=b"x" * 70_000).status_code == 413
    with pytest.raises(WebSocketDisconnect) as e, mina.websocket_connect("/ws/counter", headers={"Origin": "https://evil.example"}) as ws:
        ws.receive_json()
    assert e.value.code == 4401
    with pytest.raises(WebSocketDisconnect) as e, mina.websocket_connect("/ws/pc", headers={"Origin": "http://testserver"}) as ws:
        ws.receive_json()
    assert e.value.code == 4403


def test_cookies_are_kept_from_pages_and_from_plain_lines(app, house):
    client = TestClient(app, base_url="https://testserver")
    house.new_family("Mina", "x", "", ZONE, "en", owner=True)
    code = house.invite(house.secret_of("Mina")[0], "adult")["code"]
    response = client.post("/api/invite", json={"code": code, "login": "Ada", "password": WORDS})
    for cookie in response.headers.get_list("set-cookie"):
        assert "HttpOnly" in cookie and "Secure" in cookie and "SameSite=strict" in cookie
    assert "max-age" in response.headers["strict-transport-security"] and "default-src 'self'" in response.headers["content-security-policy"]


def test_nobody_gets_anywhere_without_signing_in(app, page):
    routes = [r for r in app.routes if getattr(r, "path", "").startswith("/api/")]
    free = {"/api/ping", "/api/set-up", "/api/sign-in", "/api/sign-out", "/api/invite"}
    assert len(routes) > 25
    for route in routes:
        if route.path not in free:
            for method in route.methods - {"HEAD"}:
                answer = page.request(method, re.sub(r"{\w+}", "1", route.path), json={} if method == "POST" else None)
                assert answer.status_code == 401 and answer.json()["error"] == "sign_in_first", (method, route.path, answer.text)


# ---- PCs --------------------------------------------------------------------------------


def test_a_pc_joins_and_comes_back(mina):
    with pc(mina, seat(mina, "Min")) as first:
        plan = first.hear("plan")
        assert (plan["seat"], plan["name"], plan["limits"], len(plan["days"])) == (7, "Min", True, 15)
        assert first.hear("view")["snacks"] and first.door["protocol"] == PROTOCOL
    with pc(mina, key=first.key) as again:
        assert again.hear("plan")["seat"] == 7


def test_who_may_not_join(mina):
    for words, code in (({"type": "join", "code": "NOPE", "version": "", "pc": ""}, "wrong_code"), ({"type": "hello", "key": "x", "version": "", "pc": ""}, "unknown_pc"),
                        ({"type": "state"}, "bad_request"), ({"type": "nonsense"}, "bad_request"),
                        ({"type": "claim", "secret": "SETUP123", "login": "Eve", "password": WORDS, "name": "Kid", "zone": ZONE, "language": "en", "version": "", "pc": ""}, "bad_request")):
        with mina.websocket_connect("/ws/pc") as ws:
            assert ws.receive_json()["type"] == "door"
            ws.send_text(json.dumps(words))
            assert ws.receive_json()["error"] == code
            with pytest.raises(WebSocketDisconnect):
                ws.receive_json()


def test_the_counter_follows_a_pc(mina, clock):
    code = seat(mina)
    with mina.websocket_connect("/ws/counter") as ws:
        counter = Counter(ws)
        counter.wait(lambda seats, pcs: seats[0]["joined_at"] is None and pcs == {})
        with pc(mina, code) as kid:
            counter.wait(lambda seats, pcs: seats[0]["joined_at"] == clock() and pcs.get("7", {}).get("online"))
            while not kid.hear("watch")["on"]:
                pass
            game = {"id": "cs2", "name": "Counter-Strike 2", "since": clock() - 60, "counts": True}
            kid.say("state", idle=3, level=7, games=[game], used={"2027-01-13": 60}, found=[{"id": "cs2", "name": "Counter-Strike 2"}])
            _, pcs = counter.wait(lambda seats, pcs: pcs["7"].get("games") == [game] and seats[0]["found"] and seats[0]["today"]["used"] == 60)
            assert pcs["7"]["trace"] == [7]
            kid.say("bye", why="asleep")
        _, pcs = counter.wait(lambda seats, pcs: not pcs["7"]["online"])
        assert pcs["7"]["gone"] == "asleep" and pcs["7"]["games"] == []


def test_what_a_kid_wants_and_what_comes_back(mina):
    with pc(mina, seat(mina)) as kid:
        kid.hear("plan")
        assert kid.do("ask", minutes=30, text="Please") == {}
        with mina.websocket_connect("/ws/counter") as ws:
            house = ws.receive_json()
        ask = house["asks"][0]["id"]
        ok(mina.post(f"/api/asks/{ask}", json={"minutes": 30}))
        assert kid.hear("plan")["days"][0]["allow"] == 90 * 60
        code = ok(mina.post("/api/seats/7/codes", json={"minutes": 20}))["code"]
        assert kid.do("code", code="abc") == {"error": "wrong_code"}
        assert kid.do("code", code=code) == {"minutes": 20}
        assert kid.do("order", items={house["snacks"][0]["id"]: 1}) == {} and kid.do("order", items={}) == {"error": "snack_gone"}
        assert kid.do("say", text="Hello") == {} and kid.do("call") == {}
        ok(mina.post("/api/seats/7/say", json={"text": "Dinner"}))
        assert kid.hear("say")["text"] == "Dinner"
        ok(mina.post("/api/seats/7/stop"))
        assert kid.hear("plan")["stopped_until"] > 0
    assert [e["kind"] for e in ok(mina.get("/api/seats/7/story", params={"day": "2027-01-13"}))["events"]] == ["joined", "ask", "given", "code", "order", "call", "stopped"]
    assert len(ok(mina.get("/api/seats/7/history"))) == 28


def test_events_are_confirmed(mina, clock):
    with pc(mina, seat(mina)) as kid:
        kid.say("events", events=[{"n": 1, "at": clock(), "kind": "blocked", "id": "x", "name": "X", "why": "time"}, {"n": 2, "at": clock(), "kind": "on", "since": clock()}])
        assert kid.hear("got")["n"] == 2
        kid.say("events", events=[{"n": 3, "at": clock(), "kind": "hacked"}])
        with pytest.raises(WebSocketDisconnect):
            kid.hear("got")


def test_somebody_asks_which_programs_are_open(mina, noah):
    code = seat(mina)
    assert error(mina.get("/api/seats/7/programs")) == "pc_away"
    with pc(mina, code) as kid, pc(noah, seat(noah)) as other:
        answer = {}
        asking = threading.Thread(target=lambda: answer.update(got=mina.get("/api/seats/7/programs")))
        asking.start()
        look = kid.hear("look")["id"]
        other.say("programs", id=look, programs=[{"file": "fake.exe", "name": "", "game": False}])
        assert other.do("read") == {}
        kid.say("programs", id=look, programs=[{"file": "odd.exe", "name": "Odd", "game": False}])
        asking.join(5)
        assert ok(answer["got"]) == [{"file": "odd.exe", "name": "Odd", "game": False}]


def test_letting_a_pc_go(mina):
    code = seat(mina)
    with pc(mina, code) as kid:
        kid.hear("plan")
        ok(mina.post("/api/seats/7/let-go"))
        kid.hear("let_go")
        with pytest.raises(WebSocketDisconnect):
            kid.hear("plan")
    with mina.websocket_connect("/ws/pc") as ws:
        ws.receive_json()
        ws.send_text(json.dumps({"type": "hello", "key": kid.key, "version": "", "pc": ""}))
        assert ws.receive_json()["type"] == "let_go", "also if it was away then"


def test_an_adult_releases_a_pc_that_stands_in_front_of_them(mina):
    with mina.websocket_connect("/ws/counter") as ws:
        with pc(mina, seat(mina)) as kid:
            kid.hear("plan")
            key = kid.key
            kid.say("bye", why="released")
        while (words := ws.receive_json())["type"] != "alert":
            pass
        assert words["kind"] == "released"
    with mina.websocket_connect("/ws/pc") as ws:
        ws.receive_json()
        ws.send_json({"type": "hello", "key": key, "version": "1", "pc": "x"})
        assert ws.receive_json()["error"] == "unknown_pc"


def test_a_removed_family_has_to_leave(mina, noah):
    with pc(noah, seat(noah)) as kid:
        kid.hear("plan")
        family = ok(mina.get("/api/families"))[1]["id"]
        ok(mina.post(f"/api/families/{family}/remove"))
        kid.hear("let_go")
    assert error(noah.get("/api/me")) == "sign_in_first"


# ---- a counter that runs on a PC --------------------------------------------------------


def test_the_first_pc_at_home_brings_the_family(house):
    with TestClient(create_app(house, "from a file", home=True, addresses=lambda: ["http://192.0.2.7:8787"])) as page:
        claim = {"login": "Mina", "password": WORDS, "name": "Min", "zone": ZONE, "language": "ko", "version": "0.5.0", "pc": "DESKTOP-1"}
        with page.websocket_connect("/ws/pc") as ws:
            kid = Pc(ws)
            kid.say("claim", secret="guessed", **claim)
            assert kid.hear("refused")["error"] == "wrong_code"
        with page.websocket_connect("/ws/pc") as ws:
            kid = Pc(ws)
            kid.say("claim", secret="from a file", **claim)
            assert kid.hear("joined")["key"] and kid.hear("plan")["seat"] == 7
            assert kid.hear("view")["snacks"][0]["name"] == "라면"
        with page.websocket_connect("/ws/pc") as ws:
            kid = Pc(ws)
            kid.say("claim", secret="from a file", **{**claim, "login": "Eve"})
            assert kid.hear("refused")["error"] == "claimed"
        ok(page.post("/api/sign-in", json={"login": "Mina", "password": WORDS}))
        with page.websocket_connect("/ws/counter") as ws:
            assert ws.receive_json()["addresses"] == ["http://192.0.2.7:8787"]


def test_the_page_itself(page, monkeypatch, tmp_path):
    (tmp_path / "assets").mkdir()
    (tmp_path / "index.html").write_text("<p>Hello</p>")
    monkeypatch.setattr("pcbang.web.WEB", tmp_path)
    assert page.get("/").text == "<p>Hello</p>" and page.get("/counter", follow_redirects=False).headers["location"] == "/"
    assert page.get("/").headers["cache-control"] == "no-store"
