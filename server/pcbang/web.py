"""HTTP for what adults do, WebSockets for what screens show, and one for the PCs."""

import asyncio
import hmac
import logging
import mimetypes
import secrets
from collections.abc import Callable
from contextlib import asynccontextmanager, suppress
from pathlib import Path
from typing import Annotated
from urllib.parse import urlsplit

from fastapi import Depends, FastAPI, Request, Response, WebSocket, WebSocketDisconnect
from fastapi.exceptions import RequestValidationError
from fastapi.responses import FileResponse, HTMLResponse, JSONResponse, RedirectResponse
from fastapi.staticfiles import StaticFiles
from pydantic import ValidationError
from starlette.requests import HTTPConnection

from . import PROTOCOL, __version__, said
from .auth import Brake, check_password, hash_password
from .house import SIGNED_IN, Adult, House, Refused
from .hub import Hub, Line, message

log = logging.getLogger("pcbang")
WEB = Path(__file__).parent / "web"
FILE_TYPES = {".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2"}
CSP = (
    "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; "
    "connect-src 'self' ws: wss:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'"
)
LONGEST = 64 * 1024  # bytes that anybody may send at once
GREETING = 20  # seconds in which a PC has to say who it is


def create_app(house: House, setup_code: str, home: bool = False, addresses: Callable[[], list[str]] | None = None, demo=None) -> FastAPI:
    """`home`: this server runs on one of the PCs, for one family and without encryption. `addresses` tells where the
    counter opens there. It is asked again and again, because a PC can change networks."""
    hub = Hub(house, addresses)
    names, places = Brake(house.now, free=10), Brake(house.now, free=30)
    hashing = asyncio.Semaphore(2)  # each takes a processor for a moment, and there are others who wait
    marks = house.setting("marks", lambda: secrets.token_hex(32)).encode()

    async def ticker():
        while True:
            try:
                if demo:
                    demo.tick(house, hub)
                await hub.tick()
            except Exception:
                log.exception("tick failed")
            await asyncio.sleep(1)

    @asynccontextmanager
    async def lifespan(_):
        task = asyncio.create_task(ticker())
        yield
        task.cancel()

    app = FastAPI(title="PC Bang", version=__version__, lifespan=lifespan, docs_url=None, redoc_url=None, openapi_url=None)
    app.state.hub = hub

    # ---- who is asking --------------------------------------------------------------------

    # All of these are async although some never wait: FastAPI runs others on a thread of their own, and there is only
    # one connection to the database.
    async def adult(request: Request) -> Adult:
        who = house.signed_in(request.cookies.get("pcbang"))
        if not who:
            raise Refused("sign_in_first", 401)
        return who

    Who = Annotated[Adult, Depends(adult)]

    def same_origin(conn: HTTPConnection) -> bool:
        origin = conn.headers.get("origin")
        return origin is None or urlsplit(origin).netloc == conn.headers.get("host")

    def remember(request: Request, response: Response, who: Adult) -> None:
        secure = request.url.scheme == "https"
        for name, value in (("pcbang", house.sign_in(who)), ("pcbang_known", mark(who.login))):
            response.set_cookie(name, value, max_age=SIGNED_IN, httponly=True, samesite="strict", secure=secure)

    def mark(login: str) -> str:
        """Proves that somebody has signed in here before."""
        return hmac.new(marks, login.casefold().encode(), "sha256").hexdigest()

    def same(typed: str, code: str) -> bool:
        plain = ["".join(text.split()).casefold().encode() for text in (typed, code)]
        return hmac.compare_digest(*plain)

    async def hashed(password: str) -> str:
        async with hashing:
            return await asyncio.to_thread(hash_password, password)

    async def checked(request: Request, login: str, password: str) -> Adult:
        """Slows down whoever guesses, without locking out an adult: a browser that they have used before is slowed
        down on its own."""
        known = hmac.compare_digest(request.cookies.get("pcbang_known", "").encode(), mark(login).encode())
        who, where = f"{login.casefold()} {known}", request.client.host
        if wait := max(names.wait(who), places.wait(where)):
            raise Refused("too_many_tries", 429, wait=wait)
        found, secret = house.secret_of(login)
        async with hashing:
            right = await asyncio.to_thread(check_password, password, secret)
        if not right or not found:
            names.miss(who)
            places.miss(where)
            raise Refused("wrong_password", 401)
        names.clear(who)
        return found

    # ---- plumbing -------------------------------------------------------------------------

    @app.exception_handler(Refused)
    async def refused(_, e: Refused):
        return JSONResponse({"error": e.code, **e.detail}, e.status)

    @app.exception_handler(RequestValidationError)
    async def invalid(_, e: RequestValidationError):
        short = any(p["loc"][-1] in ("password", "new") and p["type"] == "string_too_short" for p in e.errors())
        return JSONResponse({"error": "password_too_short" if short else "bad_request"}, 422)

    @app.middleware("http")
    async def around(request: Request, call_next):
        if request.method not in ("GET", "HEAD"):
            if not same_origin(request):
                return JSONResponse({"error": "bad_origin"}, 403)
            length = request.headers.get("content-length", "")
            if not length.isdecimal() or int(length) > LONGEST:
                return JSONResponse({"error": "bad_request"}, 413)
        response = await call_next(request)
        hub.flush()
        response.headers["Content-Security-Policy"] = CSP
        response.headers["X-Content-Type-Options"] = "nosniff"
        response.headers["Referrer-Policy"] = "no-referrer"
        if request.url.scheme == "https" and not home:  # at home, the same name also opens without encryption
            response.headers["Strict-Transport-Security"] = "max-age=31536000"
        response.headers["Cache-Control"] = (
            "public, max-age=31536000, immutable" if request.url.path.startswith("/assets/") and response.status_code == 200 else "no-store"
        )
        return response

    @app.get("/api/ping")
    async def ping():
        return {"app": "pcbang", "version": __version__, "protocol": PROTOCOL, "home": home, "claimed": house.claimed, "demo": demo is not None}

    # ---- coming in ------------------------------------------------------------------------

    @app.post("/api/set-up")
    async def set_up(body: said.SetUp, request: Request, response: Response):
        """The first adult. The code shows that they are the one who runs this server."""
        if wait := places.wait(request.client.host):
            raise Refused("too_many_tries", 429, wait=wait)
        if house.claimed:
            raise Refused("claimed")
        if not same(body.code, setup_code):
            places.miss(request.client.host)
            raise Refused("wrong_code", 401)
        who = house.new_family(body.login, await hashed(body.password), body.family, body.zone, body.language, owner=True)
        remember(request, response, who)
        return {}

    @app.post("/api/sign-in")
    async def sign_in(body: said.SignIn, request: Request, response: Response):
        remember(request, response, await checked(request, body.login, body.password))
        return {}

    @app.post("/api/sign-out")
    async def sign_out(request: Request, response: Response):
        house.sign_out(request.cookies.get("pcbang", ""))
        response.delete_cookie("pcbang")
        return {}

    @app.get("/api/invite")
    async def invited(code: str):
        invite = house.invited(code)
        return {k: invite[k] for k in ("kind", "family", "login")}

    @app.post("/api/invite")
    async def accept(body: said.Accept, request: Request, response: Response):
        house.invited(body.code)
        remember(request, response, house.accept(body.code, body.login, await hashed(body.password), body.family, body.zone, body.language))
        return {}

    # ---- the family -----------------------------------------------------------------------

    @app.get("/api/me")
    async def me(who: Who):
        return {"id": who.id, "login": who.login, "owner": who.owner, "home": home}

    @app.post("/api/password")
    async def password(body: said.NewPassword, who: Who, request: Request, response: Response):
        await checked(request, who.login, body.old)
        house.set_password(who.id, await hashed(body.new))
        remember(request, response, who)
        return {}

    @app.post("/api/invites")
    async def invite(body: said.Invite, who: Who):
        return house.invite(who, body.kind, body.adult)

    @app.post("/api/adults/{adult_id}/remove")
    async def remove_adult(adult_id: int, who: Who):
        house.remove_adult(who, adult_id)
        hub.sign_out(who.family)
        return {}

    @app.post("/api/family")
    async def family(body: said.Family, who: Who):
        house.set_family(who, body.name, body.zone, body.language)
        return {}

    @app.post("/api/snacks")
    async def add_snack(body: said.Named, who: Who):
        house.add_snack(who, body.name)
        return {}

    @app.post("/api/snacks/{snack}")
    async def set_snack(snack: int, body: said.Gone, who: Who):
        house.set_snack(who, snack, body.gone)
        return {}

    @app.post("/api/snacks/{snack}/drop")
    async def drop_snack(snack: int, who: Who):
        house.drop_snack(who, snack)
        return {}

    @app.get("/api/families")
    async def families(who: Who):
        return house.families(who)

    @app.post("/api/families/{family_id}/remove")
    async def remove_family(family_id: int, who: Who):
        for seat in house.remove_family(who, family_id):
            hub.let_go(seat)
        hub.sign_out(family_id)
        return {}

    # ---- seats ----------------------------------------------------------------------------

    @app.post("/api/seats")
    async def add_seat(body: said.Named, who: Who):
        number = house.add_seat(who, body.name)
        return {"number": number, **house.join_code(who, number)}

    @app.post("/api/seats/{number}/join-code")
    async def join_code(number: int, who: Who):
        return house.join_code(who, number)

    @app.post("/api/seats/{number}/plan")
    async def plan(number: int, body: said.Plan, who: Who):
        if body.week is not None:
            house.set_week(who, number, [{"minutes": d.minutes, "from": d.start, "to": d.end} for d in body.week])
        if body.limits is not None:
            house.set_limits(who, number, body.limits)
        if body.name is not None:
            house.rename(who, number, body.name)
        return {}

    @app.post("/api/seats/{number}/time")
    async def give(number: int, body: said.Give, who: Who):
        house.give(who, number, body.minutes)
        return {}

    @app.post("/api/seats/{number}/stop")
    async def stop(number: int, who: Who):
        house.stop(who, number)
        return {}

    @app.post("/api/seats/{number}/resume")
    async def resume(number: int, who: Who):
        house.resume(who, number)
        return {}

    @app.post("/api/seats/{number}/rule")
    async def rule(number: int, body: said.Rule, who: Who):
        house.set_rule(who, number, body.game, body.rule)
        return {}

    @app.post("/api/seats/{number}/own")
    async def own(number: int, body: said.Own, who: Who):
        house.set_own(who, number, body.file, body.name, body.game)
        return {}

    @app.get("/api/seats/{number}/programs")
    async def programs(number: int, who: Who):
        found = await hub.look(house.seat(who, number)["id"])
        if found is None:
            raise Refused("pc_away")
        return found

    @app.post("/api/seats/{number}/codes")
    async def make_code(number: int, body: said.Code, who: Who):
        return house.make_code(who, number, body.minutes)

    @app.post("/api/codes/{code}/drop")
    async def drop_code(code: int, who: Who):
        house.drop_code(who, code)
        return {}

    @app.post("/api/seats/{number}/say")
    async def reply(number: int, body: said.Say, who: Who):
        house.reply(who, number, body.text)
        return {}

    @app.post("/api/seats/{number}/read")
    async def read(number: int, who: Who):
        house.read(who, number)
        return {}

    @app.post("/api/seats/{number}/let-go")
    async def let_go(number: int, who: Who):
        hub.let_go(house.let_go(who, number))
        return {}

    @app.get("/api/seats/{number}/story")
    async def story(number: int, who: Who, day: str):
        return house.story(who, number, day)

    @app.get("/api/seats/{number}/history")
    async def history(number: int, who: Who):
        return house.history(who, number)

    @app.post("/api/asks/{ask}")
    async def answer(ask: int, body: said.Answer, who: Who):
        house.answer(who, ask, body.minutes)
        return {}

    @app.post("/api/orders/{order}")
    async def order(order: int, body: said.Order, who: Who):
        house.advance(who, order, body.to)
        return {}

    @app.websocket("/ws/counter")
    async def counter_socket(ws: WebSocket):
        await ws.accept()
        who = house.signed_in(ws.cookies.get("pcbang"))
        if not who or not same_origin(ws):
            await ws.close(4401)
            return
        line = Line(ws)
        hub.open(who.family, line)
        writer = asyncio.create_task(line.run())
        try:
            while (await ws.receive())["type"] != "websocket.disconnect":
                pass  # pages never speak here. This only notices them leaving
        finally:
            hub.shut(who.family, line)
            writer.cancel()

    # ---- PCs ------------------------------------------------------------------------------

    async def hear(ws: WebSocket):
        text = await ws.receive_text()
        if len(text) > LONGEST:
            raise Refused("bad_request")
        try:
            return said.Said.validate_json(text)
        except ValidationError as e:
            log.warning("a PC said something odd: %s", e.errors(include_input=False, include_url=False)[:2])
            raise Refused("bad_request") from None

    async def let_in(ws: WebSocket, first) -> tuple[int, str | None]:
        """Which seat this PC is, and its key if that is new."""
        if first.type == "hello":
            seat = house.seat_by_key(first.key)
            if seat is None:
                raise Refused("let_go" if house.was_let_go(first.key) else "unknown_pc", 401)
            return seat, None
        if first.type == "join":
            if wait := places.wait(ws.client.host):
                raise Refused("too_many_tries", 429, wait=wait)
            try:
                return house.join(first.code, first.pc)
            except Refused:
                places.miss(ws.client.host)
                raise
        if first.type == "claim" and home:
            if not same(first.secret, setup_code):
                raise Refused("wrong_code", 401)
            who = house.new_family(first.login, await hashed(first.password), "", first.zone, first.language, owner=True)
            return house.join(house.join_code(who, house.add_seat(who, first.name))["code"], first.pc)
        raise Refused("bad_request")

    def do(seat: int, wish: said.Do) -> dict:
        """What somebody at the seat wants. Returns what the window has to know beyond the news that follow anyway."""
        match wish.what:
            case "ask":
                house.ask(seat, wish.minutes, wish.text)
            case "withdraw":
                house.withdraw(seat)
            case "order":
                house.order(seat, wish.items, wish.text)
            case "cancel":
                house.cancel_order(seat, wish.order)
            case "code":
                return {"minutes": house.use_code(seat, wish.code)}
            case "say":
                house.say(seat, wish.text)
            case "call":
                house.say(seat, "", call=True)
            case "read":
                house.read_at_seat(seat)
        return {}

    @app.websocket("/ws/pc")
    async def pc_socket(ws: WebSocket):
        await ws.accept()
        if ws.headers.get("origin"):  # a page in some browser, and no PC
            await ws.close(4403)
            return
        await ws.send_text(message("door", {"app": "pcbang", "version": __version__, "protocol": PROTOCOL}))
        try:
            first = await asyncio.wait_for(hear(ws), GREETING)
            seat, key = await let_in(ws, first)
        except (Refused, TimeoutError) as e:
            code = e.code if isinstance(e, Refused) else "too_slow"
            with suppress(RuntimeError, WebSocketDisconnect):
                await ws.send_text(message("let_go", {}) if code == "let_go" else message("refused", {"error": code, **getattr(e, "detail", {})}))
                await ws.close(4401)
            return
        except WebSocketDisconnect:
            return
        line = Line(ws)
        pc = hub.arrive(seat, line, first.version)
        writer = None
        try:
            if key:
                await ws.send_text(message("joined", {"key": key}))
            writer = asyncio.create_task(line.run())
            hub.flush()
            while True:
                words = await hear(ws)
                pc.heard_at = house.now()
                match words.type:
                    case "state":
                        hub.heard(pc, words.model_dump())
                    case "events":
                        line.send("got", {"n": house.heard(seat, [e.model_dump() for e in words.events])})
                    case "do":
                        try:
                            line.send("done", {"id": words.id, **do(seat, words)})
                        except Refused as e:
                            line.send("done", {"id": words.id, "error": e.code, **e.detail})
                    case "programs":
                        hub.looked(pc, words.id, [p.model_dump() for p in words.programs])
                    case "bye":
                        hub.bye(pc, words.why)
                        if words.why == "released":
                            house.released(seat)
                hub.flush()
        except WebSocketDisconnect:
            pass
        except Refused as e:  # it said something that no PC says, or it was let go in the meantime and hears of that
            if e.code != "no_such_seat":
                await ws.close(4400)
        finally:
            hub.leave(pc, line)
            hub.flush()
            if writer:
                writer.cancel()

    # ---- the screens themselves -----------------------------------------------------------

    @app.get("/counter")
    async def old_address():
        return RedirectResponse("/")

    @app.get("/")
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
