"""HTTP for actions, WebSockets for what the screens show."""

import asyncio
import json
import logging
import mimetypes
import re
import secrets
import socket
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


class Report(BaseModel):
    hostname: Short = ""
    mac: Short = ""
    version: Short = ""
    games: Annotated[list[Short], Field(max_length=200)] = []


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


class Power(BaseModel):
    do: Literal["restart", "shutdown", "wake"]


class SoldOut(BaseModel):
    sold_out: bool


class Line:
    """One open WebSocket. Snapshots replace each other while the socket is busy, so a slow screen
    gets the newest state instead of a backlog. Commands and alerts are queued and never merged."""

    def __init__(self, ws: WebSocket):
        self.ws = ws
        self.latest: dict[str, str] = {}
        self.queue: deque[str] = deque(maxlen=100)
        self.wake = asyncio.Event()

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


def _message(kind: str, data) -> str:
    return json.dumps({"type": kind, "now": time.time(), "data": data}, ensure_ascii=False, separators=(",", ":"))


class Hub:
    """Knows which screens are connected and sends them what changed."""

    def __init__(self, club: Club):
        self.club = club
        self.seats: dict[int, set[Line]] = {}
        self.counters: set[Line] = set()
        self.left: dict[int, float] = {}
        self.address: str | None = None  # where the counter opens, for the lock screen

    def sweep(self) -> None:
        """A seat is offline once it has been gone for a few seconds. A page reload is faster than that."""
        for seat, since in list(self.left.items()):
            if self.seats.get(seat):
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
        if club.floor_changed:
            club.floor_changed = False
            if self.counters:
                floor = club.floor_view()
                for line in self.counters:
                    line.show("floor", floor)
        alerts, club.alerts = club.alerts, []
        for alert in alerts:
            for line in self.counters:
                line.send("alert", alert)

    def command(self, seat: int, do: str) -> None:
        lines = self.seats.get(seat)
        if not lines:
            raise Refused("seat_offline")
        for line in lines:
            line.send("command", do)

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


def create_app(club: Club, demo: bool = False, address: Callable[[], str | None] | None = None) -> FastAPI:
    """`address` tells where the counter opens. It is asked again and again, because a PC can change networks."""
    hub = Hub(club)
    brake = Brake(club.now)
    pairing = {"code": "", "until": 0}

    async def ticker():
        last, round_ = club.now(), 0
        while True:
            try:
                now = club.now()
                if not -1 <= now - last <= CLOCK_JUMP:  # this runs every second
                    log.warning("the clock moved by %d seconds, sessions are kept as they were", now - last)
                    club.skip(now - last)
                last = now
                club.tick()
                hub.sweep()
                hub.flush()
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
        if club.only is not None:  # the PC that this server runs on
            return club.only if conn.client.host == "127.0.0.1" else None
        row = token_row(conn.cookies.get("pcbang_seat"), "seat")
        if row and row["seat"] in club.venue.seats:
            return row["seat"]
        return club.venue.seat_at(conn.client.host)

    def is_staff(conn: HTTPConnection) -> bool:
        return token_row(conn.cookies.get("pcbang_staff"), "staff") is not None

    def this_seat(request: Request) -> int:
        seat = seat_of(request)
        if seat is None:
            raise Refused("not_paired", 401)
        return seat

    def staff_only(request: Request) -> None:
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
            raise Refused("wrong_password", 401)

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
        return {"app": "pcbang", "version": __version__, "name": club.venue.name, "language": club.venue.language, "demo": demo}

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

    @app.post("/api/seat/report")
    async def report(body: Report, seat: Seat):
        club.report(seat, body.hostname, body.mac, body.version, body.games)
        return {}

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

    @app.post("/api/seat/staff")
    async def seat_staff(body: Secret, request: Request):
        """Lets staff out of the lock screen on a seat PC."""
        guarded(f"staff {request.client.host}", lambda: check_staff_password(body.password))
        return {}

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
            line.show("seat", club.seat_view(seat))
            if hub.address:
                line.show("beat", hub.address)

        # With other seats around, turning this PC off takes a second thought.
        here = ws.client.host == ws.scope["server"][0] and not demo and club.only is None
        (club.hosts.add if here else club.hosts.discard)(seat)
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
        grant(response, "staff", None, STAFF_SHIFT if club.only is None else COOKIE_LIFE)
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

    @app.post("/api/counter/seats/{seat}/guest", **staff)
    async def start_guest(seat: int, body: SeatGuest):
        return {"ticket": club.seat_guest(seat, body.minutes, body.method)}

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

    @app.post("/api/counter/seats/{seat}/power", **staff)
    async def power(seat: int, body: Power):
        if body.do == "wake":
            wake(club.mac_of(seat))
        else:
            hub.command(club.check_seat(seat), body.do)
        return {}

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
            line.show("floor", club.floor_view())

        await hub.serve(ws, hub.counters, greet)

    # ---- the screens themselves -----------------------------------------------------------

    @app.get("/", include_in_schema=False)
    async def home():
        return RedirectResponse("/counter")

    @app.get("/seat")
    async def seat_page(request: Request):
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


def wake(mac: str | None) -> None:
    """Wake-on-LAN: six FF bytes, then the address sixteen times."""
    digits = re.sub(r"[^0-9a-fA-F]", "", mac or "")
    if len(digits) != 12:
        raise Refused("cannot_wake")
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
        s.sendto(b"\xff" * 6 + bytes.fromhex(digits) * 16, ("255.255.255.255", 9))
