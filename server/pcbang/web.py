"""HTTP for actions, WebSockets for what the screens show."""

import asyncio
import json
import logging
import mimetypes
import secrets
import time
from collections import deque
from collections.abc import Callable
from contextlib import asynccontextmanager, suppress
from pathlib import Path
from typing import Annotated, Literal
from urllib.parse import urlsplit

from fastapi import Depends, FastAPI, Request, Response, WebSocket, WebSocketDisconnect
from fastapi.exceptions import RequestValidationError
from fastapi.responses import FileResponse, HTMLResponse, JSONResponse, RedirectResponse
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel, Field
from starlette.requests import HTTPConnection

from . import __version__
from .auth import Brake, check_password, hash_password, hash_token, new_token
from .club import Club, Refused
from .door import Door
from .monitor import Monitor

log = logging.getLogger("pcbang")
WEB = Path(__file__).parent / "web"
STAFF_SHIFT = 16 * 3600
PAIRING_WINDOW = 15 * 60
COOKIE_LIFE = 400 * 86400  # the longest that browsers accept
GRACE = 5
BEAT = 10
CLOCK_JUMP = 30
FILE_TYPES = {".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2"}
CSP = (
    "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; "
    "connect-src 'self' ws: ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; frame-ancestors 'none'"
)

Method = Literal["cash", "card"]
Short = Annotated[str, Field(max_length=200)]
Minutes = Annotated[int, Field(ge=1, le=10_000)]


class SignIn(BaseModel):
    login: Short
    password: Short
    move: bool = False


class Ticket(BaseModel):
    ticket: Short
    move: bool = False


class Join(BaseModel):
    login: Short
    password: Short
    name: Short


class Secret(BaseModel):
    password: Short


class FoodOrder(BaseModel):
    items: dict[Short, int]
    method: Method
    tender: Annotated[int, Field(ge=0, le=10**9)] | None = None
    note: Short = ""


class TimeRequest(BaseModel):
    minutes: Minutes
    method: Method
    login: Short = ""
    password: Short = ""


class Text(BaseModel):
    body: Annotated[str, Field(max_length=1000)]


class Pair(BaseModel):
    seat: int
    code: Short


class SeatGuest(BaseModel):
    minutes: Minutes | None = None  # None: postpaid
    method: Method = "cash"


class SeatMember(BaseModel):
    account: int
    postpaid: bool = False


class Sale(BaseModel):
    minutes: Minutes
    method: Method | Literal["free"]


class Payment(BaseModel):
    method: Method


class Move(BaseModel):
    to: int


class SoldOut(BaseModel):
    sold_out: bool


class Knock(BaseModel):
    key: Annotated[str, Field(min_length=32, max_length=200)]
    name: Short
    again: bool = False


class LetIn(BaseModel):
    seat: int


class Rules(BaseModel):
    games: bool | None = None
    away: Annotated[int, Field(ge=0, le=1440)] | None = None
    long: Annotated[int, Field(ge=0, le=1440)] | None = None
    food: Annotated[int, Field(ge=0, le=1440)] | None = None


Seconds = Annotated[int, Field(ge=0, le=10**9)]
Percent = Annotated[int, Field(ge=0, le=100)]


class Running(BaseModel):
    id: Short
    name: Short
    open: Seconds  # for how long


class Happened(BaseModel):
    kind: Literal["stopped", "stuck", "closed"]  # stuck: it could not be stopped
    id: Short
    name: Short
    why: Literal["no_code", "elsewhere", "time"]  # nobody signed in, not opened in PC Bang, the time is up


class Crash(BaseModel):
    at: Annotated[int, Field(ge=0, lt=2**40)]
    code: Annotated[int, Field(ge=0, lt=2**32)]  # 0 if the PC went off without a blue screen
    driver: Short = ""


class Hello(BaseModel):
    name: Short
    version: Short
    up: Seconds
    crashes: Annotated[list[Crash], Field(max_length=50)]


class Pulse(BaseModel):
    """All that a PC tells. There is no more than this."""

    idle: Seconds
    level: Annotated[int, Field(ge=0, le=10)]
    games: Annotated[list[Running], Field(max_length=20)]
    closing: Seconds | None = None
    cpu: Percent | None = None
    memory: Percent | None = None
    battery: Percent | None = None
    plugged: bool | None = None
    delay: Seconds | None = None  # milliseconds to the server and back
    events: Annotated[list[Happened], Field(max_length=20)] = []
    hello: Hello | None = None


class Bye(BaseModel):
    why: Literal["closed", "asleep", "off"]


class Line:
    """One open WebSocket. Snapshots replace each other while the socket is busy, so a slow screen
    gets the newest state instead of a backlog. Alerts are queued and never merged."""

    def __init__(self, ws: WebSocket):
        self.ws = ws
        self.latest: dict[str, str] = {}
        self.queue: deque[str] = deque(maxlen=100)
        self.wake = asyncio.Event()
        self.over = False

    def show(self, kind: str, data) -> None:
        self.latest[kind] = _message(kind, data)
        self.wake.set()

    def send(self, kind: str, data) -> None:
        self.queue.append(_message(kind, data))
        self.wake.set()

    async def run(self) -> None:
        with suppress(WebSocketDisconnect, RuntimeError):  # closed while we were sending
            while True:
                await self.wake.wait()
                self.wake.clear()
                while self.latest:
                    await self.ws.send_text(self.latest.pop(next(iter(self.latest))))
                while self.queue:
                    await self.ws.send_text(self.queue.popleft())
                if self.over:
                    await self.ws.close(4401)


def _message(kind: str, data) -> str:
    return json.dumps({"type": kind, "now": time.time(), "data": data}, ensure_ascii=False, separators=(",", ":"))


class Hub:
    """Knows which screens are connected and sends them what changed."""

    def __init__(self, club: Club, monitor: Monitor, door: Door):
        self.club, self.monitor, self.door = club, monitor, door
        self.seats: dict[int, set[Line]] = {}
        self.counters: set[Line] = set()
        self.left: dict[int, float] = {}
        self.address: str | None = None  # where the counter opens, for the seat's screen

    def sweep(self) -> None:
        """A seat is offline once it has been gone for a few seconds. A page reload is faster than that."""
        for seat, since in list(self.left.items()):
            if self.seats.get(seat) or self.monitor.hears(seat):  # the app speaks up without a screen, too
                del self.left[seat]
            elif time.monotonic() - since > GRACE:
                del self.left[seat]
                self.club.set_online(seat, False)

    def beat(self) -> None:
        """Keeps every screen's clock in step and lets it notice a dead line."""
        for line in self.counters.union(*self.seats.values()):
            line.show("beat", self.address)

    def flush(self) -> None:
        club = self.club
        dirty, club.dirty = club.dirty, set()
        for seat in dirty:
            for line in self.seats.get(seat, ()):
                line.show("seat", club.seat_view(seat))
        if club.menu_changed:
            club.menu_changed = False
            sold_out = club.sold_out()
            for line in self.counters.union(*self.seats.values()):
                line.show("sold_out", sold_out)
        if club.floor_changed or self.door.changed:
            club.floor_changed = self.door.changed = False
            if self.counters:
                floor = self.floor()
                for line in self.counters:
                    line.show("floor", floor)
        if self.monitor.changed:
            self.monitor.changed = False
            view = self.monitor.view()
            for line in self.counters:
                line.show("monitor", view)
            for pc in view["pcs"]:  # whoever sits there sees the same as the counter
                for line in self.seats.get(pc["seat"], ()):
                    line.show("watched", {"pc": pc, "rules": view["rules"]})
        alerts, club.alerts = club.alerts, []
        if not self.counters:  # a crash may well take the counter down with it, so that waits
            club.alerts = [a for a in alerts if a["kind"] == "crash"]
        for alert in alerts:
            for line in self.counters:
                line.send("alert", alert)

    def floor(self) -> dict:
        return {**self.club.floor_view(), "knocks": self.door.view()}

    def let_go(self, seat: int) -> None:
        for line in self.seats.get(seat, ()):
            line.over = True
            line.wake.set()

    async def serve(self, ws: WebSocket, lines: set[Line], greet) -> None:
        line = Line(ws)
        lines.add(line)
        greet(line)
        writer = asyncio.create_task(line.run())
        try:
            # Screens never speak here. This only notices them leaving.
            while (await ws.receive())["type"] != "websocket.disconnect":
                pass
        finally:
            lines.discard(line)
            writer.cancel()


def staff_password_is_set(club: Club) -> bool:
    return club._one("SELECT 1 FROM settings WHERE key = 'staff_password'") is not None


def set_staff_password(club: Club, password: str) -> None:
    club.db.execute(
        "INSERT INTO settings VALUES ('staff_password', ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        (hash_password(password),),
    )
    club.db.execute("DELETE FROM tokens WHERE kind = 'staff'")  # everyone signs in again
    club.db.execute("DELETE FROM settings WHERE key = 'counter_pin'")  # it would show one that no longer works


def counter_pin(club: Club) -> str:
    """With one real seat the counter's password is made up here and shown on the seat's screen, so there
    is nothing to set up or to forget. It stays the same from then on."""
    row = club._one("SELECT value FROM settings WHERE key = 'counter_pin'")
    if row:
        return row["value"]
    pin = f"{secrets.randbelow(10**6):06}"
    set_staff_password(club, pin)
    club.db.execute("INSERT INTO settings VALUES ('counter_pin', ?)", (pin,))
    return pin


def create_app(
    club: Club, demo: bool = False, address: Callable[[], str | None] | None = None, stay_awake: Callable[[bool], None] | None = None
) -> FastAPI:
    """`address` tells where the counter opens. It is asked again and again, because a PC can change networks.
    `stay_awake` is told when somebody plays at another PC, which this one must not fall asleep under."""
    monitor, door = Monitor(club), Door(club)
    hub = Hub(club, monitor, door)
    brake = Brake(club.now)
    pairing = {"code": "", "until": 0}

    async def ticker():
        last, round_, awake = club.now(), 0, False
        while True:
            try:
                now = club.now()
                if not -1 <= now - last <= CLOCK_JUMP:  # this runs every second
                    log.warning("the clock moved by %d seconds, sessions are kept as they were", now - last)
                    club.skip(now - last)
                    monitor.skip(now - last)
                last = now
                club.tick()
                monitor.tick()
                door.tick()
                hub.sweep()
                hub.flush()
                if stay_awake and awake != (needed := any(club.live(n) for n in club.online & club.real - {club.host})):
                    awake = needed
                    stay_awake(awake)
                if round_ % BEAT == 0:
                    if address:
                        hub.address = await asyncio.to_thread(address)
                    hub.beat()
            except Exception:
                log.exception("tick failed")
            round_ += 1
            await asyncio.sleep(1)

    @asynccontextmanager
    async def lifespan(_):
        task = asyncio.create_task(ticker())
        yield
        task.cancel()

    app = FastAPI(title="PC bang", version=__version__, lifespan=lifespan, docs_url=None, redoc_url=None, openapi_url=None)
    app.state.hub = hub

    # ---- who is asking --------------------------------------------------------------------

    def token_row(token: str | None, kind: str):
        if not token:
            return None
        row = club._one("SELECT * FROM tokens WHERE hash = ? AND kind = ?", hash_token(token), kind)
        return row if row and (row["expires_at"] is None or row["expires_at"] > club.now()) else None

    def grant(response: Response, kind: str, seat: int | None, lasts: int | None) -> None:
        token, hashed = new_token()
        club.db.execute("DELETE FROM tokens WHERE expires_at <= ?", (club.now(),))
        club.db.execute("INSERT INTO tokens VALUES (?, ?, ?, ?)", (hashed, kind, seat, club.now() + lasts if lasts else None))
        remember(response, kind, token, lasts or COOKIE_LIFE)

    def remember(response: Response, kind: str, token: str, lasts: int) -> None:
        response.set_cookie(f"pcbang_{kind}", token, max_age=lasts, httponly=True, samesite="strict")

    def seat_of(conn: HTTPConnection) -> int | None:
        if demo and (named := conn.headers.get("x-seat") or conn.query_params.get("as")):
            return int(named) if named.isdecimal() and int(named) in club.venue.seats else None
        if club.host is not None:
            # The PC that this server runs on. The name is checked too, or a web page could point its own name at
            # this PC and read the PIN.
            here = conn.client.host == "127.0.0.1" and conn.url.hostname in ("127.0.0.1", "localhost")
            return club.host if here else door.seat_of(conn.cookies.get("pcbang_seat"))
        row = token_row(conn.cookies.get("pcbang_seat"), "seat")
        if row and row["seat"] in club.venue.seats:
            return row["seat"]
        return club.venue.seat_at(conn.client.host)

    def is_staff(conn: HTTPConnection) -> bool:
        return token_row(conn.cookies.get("pcbang_staff"), "staff") is not None

    # Both are async although they never wait: FastAPI runs others on a thread of their own, and there is only one
    # connection to the database.
    async def this_seat(request: Request) -> int:
        seat = seat_of(request)
        if seat is None:
            raise Refused("not_paired", 401)
        return seat

    async def staff_only(request: Request) -> None:
        if not is_staff(request):
            raise Refused("staff_only", 401)

    def same_origin(conn: HTTPConnection) -> bool:
        origin = conn.headers.get("origin")
        return origin is None or urlsplit(origin).netloc == conn.headers.get("host")

    def guarded(who: str, attempt):
        """Run a check that involves a secret, and slow down whoever keeps getting it wrong."""
        if wait := brake.wait(who):
            raise Refused("too_many_tries", 429, wait=wait)
        try:
            result = attempt()
        except Refused as e:
            if e.status == 401:
                brake.miss(who)
            raise
        brake.clear(who)
        return result

    def check_staff_password(password: str) -> None:
        row = club._one("SELECT value FROM settings WHERE key = 'staff_password'")
        if not check_password(password, row["value"] if row else None):
            raise Refused("wrong_password" if club.host is None else "wrong_pin", 401)

    Seat = Annotated[int, Depends(this_seat)]

    # ---- plumbing -------------------------------------------------------------------------

    @app.exception_handler(Refused)
    async def refused(_, e: Refused):
        return JSONResponse({"error": e.code, **e.detail}, e.status)

    @app.exception_handler(RequestValidationError)
    async def invalid(_, __):
        return JSONResponse({"error": "bad_request"}, 422)

    @app.middleware("http")
    async def around(request: Request, call_next):
        if request.method not in ("GET", "HEAD") and not same_origin(request):
            return JSONResponse({"error": "bad_origin"}, 403)
        response = await call_next(request)
        hub.flush()
        response.headers["Content-Security-Policy"] = CSP
        response.headers["X-Content-Type-Options"] = "nosniff"
        response.headers["Referrer-Policy"] = "no-referrer"
        response.headers["Cache-Control"] = (
            "public, max-age=31536000, immutable" if request.url.path.startswith("/assets/") and response.status_code == 200 else "no-store"
        )
        return response

    @app.get("/api/ping")
    async def ping():
        return {"app": "pcbang", "version": __version__, "name": club.venue.name, "language": club.venue.language, "demo": demo, "host": club.host}

    # ---- seats ----------------------------------------------------------------------------

    @app.post("/api/seat/pair")
    async def pair(body: Pair, request: Request, response: Response):
        def attempt():
            if club.now() >= pairing["until"] or not secrets.compare_digest(body.code.strip().encode(), pairing["code"].encode()):
                raise Refused("wrong_code", 401)

        guarded(f"pair {request.client.host}", attempt)
        club.check_seat(body.seat)
        club.db.execute("DELETE FROM tokens WHERE kind = 'seat' AND seat = ?", (body.seat,))
        grant(response, "seat", body.seat, None)
        return {"seat": body.seat}

    @app.post("/api/seat/sign-in")
    async def seat_sign_in(body: SignIn, seat: Seat):
        guarded(f"seat {seat}", lambda: club.sign_in(seat, body.login, body.password, body.move))
        return {}

    @app.post("/api/seat/ticket")
    async def seat_ticket(body: Ticket, seat: Seat):
        guarded(f"seat {seat}", lambda: club.use_ticket(seat, body.ticket, body.move))
        return {}

    @app.post("/api/seat/join")
    async def seat_join(body: Join, seat: Seat):
        club.join(body.login, body.password, body.name)
        return {}

    @app.post("/api/seat/away")
    async def seat_away(seat: Seat):
        club.step_away(seat)
        return {}

    @app.post("/api/seat/back")
    async def seat_back(body: Secret, seat: Seat):
        guarded(f"seat {seat}", lambda: club.come_back(seat, body.password))
        return {}

    @app.post("/api/seat/leave")
    async def seat_leave(seat: Seat):
        club.leave(seat)
        return {}

    @app.post("/api/seat/food")
    async def seat_food(body: FoodOrder, seat: Seat):
        return {"order": club.order_food(seat, body.items, body.method, body.tender, body.note)}

    @app.post("/api/seat/time")
    async def seat_time(body: TimeRequest, seat: Seat):
        ask = lambda: club.ask_for_time(seat, body.minutes, body.method, body.login, body.password)
        return {"order": guarded(f"seat {seat}", ask)}

    @app.post("/api/seat/time/withdraw")
    async def seat_time_withdraw(seat: Seat):
        club.withdraw_time(seat)
        return {}

    @app.post("/api/seat/say")
    async def seat_say(body: Text, seat: Seat):
        club.say(seat, "seat", body.body)
        return {}

    @app.post("/api/seat/call")
    async def seat_call(seat: Seat):
        club.call_staff(seat)
        return {}

    # ---- the app on a seat's PC -----------------------------------------------------------

    @app.post("/api/seat/knock")
    async def knock(body: Knock):
        """Another PC would like to be a seat."""
        if club.host is None:
            raise Refused("not_here", 404)
        return door.knock(body.key, body.name, body.again)

    @app.post("/api/seat/pulse")
    async def pulse(body: Pulse, seat: Seat):
        return monitor.pulse(seat, body.model_dump())

    @app.post("/api/seat/bye")
    async def bye(body: Bye, seat: Seat):
        monitor.bye(seat, body.why)
        return {}

    @app.post("/api/seat/let-go")
    async def leave_for_good(seat: Seat):
        """This PC no longer wants to be a seat here."""
        door.let_go(seat, by_counter=False)
        monitor.forget(seat)
        hub.let_go(seat)
        return {}

    def show_pin(everyone: bool = False, lines=()) -> None:
        """The way into the counter is on the screen of the PC that runs it, for as long as no counter is open."""
        if club.host is not None:
            for line in hub.seats.get(club.host, ()) if everyone else lines:
                line.show("pin", None if hub.counters else counter_pin(club))

    @app.websocket("/ws/seat")
    async def seat_socket(ws: WebSocket):
        await ws.accept()
        seat = seat_of(ws)
        if seat is None or not same_origin(ws):
            await ws.close(4401)
            return

        def greet(line: Line):
            line.show("venue", club.venue.public())
            line.show("sold_out", club.sold_out())
            if seat == club.host:
                show_pin(lines=[line])
            line.show("seat", club.seat_view(seat))
            monitor.changed = True
            if hub.address:
                line.show("beat", hub.address)

        club.set_online(seat, True)
        hub.flush()
        lines = hub.seats.setdefault(seat, set())
        try:
            await hub.serve(ws, lines, greet)
        finally:
            if not lines and not demo:  # in the demo, seats without a screen count as online
                hub.left[seat] = time.monotonic()

    # ---- counter --------------------------------------------------------------------------

    @app.post("/api/counter/sign-in")
    async def counter_sign_in(body: Secret, request: Request, response: Response):
        guarded(f"staff {request.client.host}", lambda: check_staff_password(body.password))
        grant(response, "staff", None, STAFF_SHIFT if club.host is None else COOKIE_LIFE)
        return {}

    @app.post("/api/counter/sign-out")
    async def counter_sign_out(request: Request, response: Response):
        club.db.execute("DELETE FROM tokens WHERE hash = ?", (hash_token(request.cookies.get("pcbang_staff", "")),))
        response.delete_cookie("pcbang_staff")
        return {}

    staff = {"dependencies": [Depends(staff_only)]}

    @app.post("/api/counter/pairing-code", **staff)
    async def pairing_code():
        pairing.update(code=f"{secrets.randbelow(10**6):06}", until=club.now() + PAIRING_WINDOW)
        return pairing

    @app.post("/api/counter/knocks/{knock}/let-in", **staff)
    async def let_in(knock: int, body: LetIn):
        door.let_in(knock, body.seat)
        monitor.forget(body.seat)
        hub.let_go(body.seat)
        return {}

    @app.post("/api/counter/knocks/{knock}/turn-away", **staff)
    async def turn_away(knock: int):
        door.turn_away(knock)
        return {}

    @app.post("/api/counter/seats/{seat}/let-go", **staff)
    async def let_go(seat: int):
        door.let_go(seat)
        monitor.forget(seat)
        hub.let_go(seat)
        return {}

    @app.get("/api/counter/story", **staff)
    async def story(day: str = ""):
        return monitor.story(day or club.business_day())

    @app.post("/api/counter/rules", **staff)
    async def rules(body: Rules):
        monitor.set_rules(**body.model_dump())
        return {}

    @app.post("/api/counter/seats/{seat}/guest", **staff)
    async def start_guest(seat: int, body: SeatGuest):
        if body.minutes is not None:
            return {"ticket": club.sell_ticket(seat, body.minutes, body.method)}
        club.seat_guest(seat)
        return {}

    @app.post("/api/counter/seats/{seat}/member", **staff)
    async def start_member(seat: int, body: SeatMember):
        club.seat_member(seat, body.account, body.postpaid)
        return {}

    @app.post("/api/counter/seats/{seat}/pause", **staff)
    async def pause(seat: int):
        club.pause(seat)
        return {}

    @app.post("/api/counter/seats/{seat}/resume", **staff)
    async def resume(seat: int):
        club.resume(seat)
        return {}

    @app.post("/api/counter/seats/{seat}/move", **staff)
    async def move(seat: int, body: Move):
        club.move(seat, body.to)
        return {}

    @app.post("/api/counter/seats/{seat}/settle", **staff)
    async def settle(seat: int, body: Payment):
        return {"taken": club.settle(seat, body.method)}

    @app.post("/api/counter/seats/{seat}/say", **staff)
    async def say(seat: int, body: Text):
        club.say(seat, "counter", body.body)
        club.mark_read(seat)
        return {}

    @app.post("/api/counter/seats/{seat}/read", **staff)
    async def read(seat: int):
        club.mark_read(seat)
        return {}

    @app.get("/api/counter/seats/{seat}/messages", **staff)
    async def messages(seat: int):
        return club.conversation(seat)

    @app.post("/api/counter/orders/{order}/advance", **staff)
    async def advance(order: int):
        club.advance_order(order)
        return {}

    @app.post("/api/counter/orders/{order}/pay", **staff)
    async def pay(order: int, body: Payment):
        return {"ticket": club.pay_order(order, body.method)}

    @app.post("/api/counter/orders/{order}/cancel", **staff)
    async def cancel(order: int):
        club.cancel_order(order)
        return {}

    @app.get("/api/counter/members", **staff)
    async def members(q: str = ""):
        return club.members(q)

    @app.post("/api/counter/members", **staff)
    async def add_member(body: Join):
        return {"id": club.join(body.login, body.password, body.name)}

    @app.post("/api/counter/members/{account}/password", **staff)
    async def member_password(account: int, body: Secret):
        club.set_password(account, body.password)
        return {}

    @app.post("/api/counter/members/{account}/time", **staff)
    async def member_time(account: int, body: Sale):
        if body.method == "free":
            club.give_time(account, body.minutes)
        else:
            club.sell_time(account, body.minutes, body.method)
        return {}

    @app.post("/api/counter/menu/{item}", **staff)
    async def menu_item(item: str, body: SoldOut):
        club.set_sold_out(item, body.sold_out)
        return {}

    @app.get("/api/counter/sales", **staff)
    async def sales(day: str = ""):
        return club.sales(day or club.business_day())

    @app.post("/api/counter/payments/{payment}/void", **staff)
    async def void(payment: int):
        club.void(payment)
        return {}

    @app.websocket("/ws/counter")
    async def counter_socket(ws: WebSocket):
        await ws.accept()
        if not is_staff(ws) or not same_origin(ws):
            await ws.close(4401)
            return

        def greet(line: Line):
            line.show("venue", club.venue.public())
            line.show("sold_out", club.sold_out())
            line.show("floor", hub.floor())
            line.show("monitor", monitor.view())
            show_pin(everyone=True)

        try:
            await hub.serve(ws, hub.counters, greet)
        finally:
            show_pin(everyone=True)

    # ---- the screens themselves -----------------------------------------------------------

    @app.get("/", include_in_schema=False)
    async def home():
        return RedirectResponse("/counter")

    @app.get("/seat")
    async def seat_page(request: Request, key: str = ""):
        if key:  # the app of a PC that was let in opens its page like this
            response = RedirectResponse("/seat", 303)
            if door.seat_of(key):
                remember(response, "seat", key, COOKIE_LIFE)
            return response
        response, token = await page(), request.cookies.get("pcbang_seat")
        if token_row(token, "seat"):
            remember(response, "seat", token, COOKIE_LIFE)  # starts over, so a PC in use never has to pair again
        return response

    @app.get("/counter")
    async def page():
        index = WEB / "index.html"
        if not index.exists():
            return HTMLResponse("<p>The screens are not built yet. Run <code>npm install</code> and <code>npm run build</code> in the project folder.</p>", 503)
        return FileResponse(index)

    # Python asks the Windows registry, where some programs list .js as plain text. Browsers will not run that.
    for ending, kind in FILE_TYPES.items():
        mimetypes.add_type(kind, ending)
    app.mount("/assets", StaticFiles(directory=WEB / "assets", check_dir=False))
    return app
