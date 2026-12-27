"""What the PCs and the pages may say. Whatever does not fit is not heard."""

from __future__ import annotations

from typing import Annotated, Literal

from pydantic import BaseModel, Field, TypeAdapter

Short = Annotated[str, Field(max_length=200)]
Password = Annotated[str, Field(min_length=8, max_length=200)]
Text = Annotated[str, Field(max_length=1000)]
Moment = Annotated[int, Field(ge=0, lt=2**40)]
Seconds = Annotated[int, Field(ge=0, le=10**9)]
Percent = Annotated[int, Field(ge=0, le=100)]
Minutes = Annotated[int, Field(ge=1, le=24 * 60)]
Number = Annotated[int, Field(ge=1, lt=2**31)]
Why = Literal["elsewhere", "time", "hours", "stopped", "never", "no_plan", ""]


# ---- a PC ---------------------------------------------------------------------------------


class Hello(BaseModel):
    type: Literal["hello"]
    key: Short
    version: Short
    pc: Short


class Join(BaseModel):
    type: Literal["join"]
    code: Short
    version: Short
    pc: Short


class Claim(BaseModel):
    """The first PC of a counter that runs on this very PC."""

    type: Literal["claim"]
    secret: Short
    login: Short
    password: Password
    name: Short  # of whoever plays there
    zone: Short
    language: Short
    version: Short
    pc: Short


class Game(BaseModel):
    id: Short
    name: Short


class Open(Game):
    since: Moment
    counts: bool  # it uses up time


class State(BaseModel):
    """How things are right now. There is no more than this: nothing about what is typed, what is on the screen or
    which programs are open that are not games."""

    type: Literal["state"]
    idle: Seconds | None = None  # nobody has touched mouse or keyboard for this long
    level: Annotated[int, Field(ge=0, le=10)] = 0  # how busy they are
    games: Annotated[list[Open], Field(max_length=20)] = []
    used: Annotated[dict[Annotated[str, Field(pattern=r"^\d{4}-\d\d-\d\d$")], Seconds], Field(max_length=3)] = {}
    closing: Seconds | None = None  # until the open games end
    cpu: Percent | None = None
    memory: Percent | None = None
    battery: Percent | None = None
    plugged: bool | None = None
    admin: bool = False  # whoever is signed in there could remove PC Bang
    window: bool = False  # PC Bang's window runs
    locked: bool = False
    found: Annotated[list[Game], Field(max_length=300)] | None = None  # only when it has changed


class Event(BaseModel):
    n: Number
    at: Moment
    kind: Literal["on", "game", "blocked", "closed", "stuck", "gap", "crash"]
    id: Short = ""
    name: Short = ""
    why: Why = ""
    since: Moment | None = None
    code: Annotated[int, Field(ge=0, lt=2**32)] = 0
    driver: Short = ""


class Events(BaseModel):
    type: Literal["events"]
    events: Annotated[list[Event], Field(max_length=100)]


class Do(BaseModel):
    """Somebody at the seat wants something."""

    type: Literal["do"]
    id: Number
    what: Literal["ask", "withdraw", "order", "cancel", "code", "say", "call", "read"]
    minutes: Minutes = 30
    text: Text = ""
    code: Short = ""
    order: Annotated[int, Field(ge=0)] = 0
    items: Annotated[dict[int, Annotated[int, Field(ge=0, le=20)]], Field(max_length=40)] = {}


class Program(BaseModel):
    file: Short
    name: Short
    game: bool


class Programs(BaseModel):
    type: Literal["programs"]
    id: Number
    programs: Annotated[list[Program], Field(max_length=300)]


class Bye(BaseModel):
    type: Literal["bye"]
    why: Literal["off", "asleep", "stopped", "released"]


Said = TypeAdapter(Annotated[Hello | Join | Claim | State | Events | Do | Programs | Bye, Field(discriminator="type")])


# ---- the counter's page -------------------------------------------------------------------


class SetUp(BaseModel):
    code: Short
    login: Short
    password: Password
    family: Short = ""
    zone: Short
    language: Short


class SignIn(BaseModel):
    login: Short
    password: Short


class Accept(BaseModel):
    code: Short
    login: Short = ""
    password: Password
    family: Short = ""
    zone: Short = "UTC"
    language: Short = "en"


class NewPassword(BaseModel):
    old: Short
    new: Password


class Invite(BaseModel):
    kind: Literal["family", "adult", "password"]
    adult: int | None = None


class Family(BaseModel):
    name: Short | None = None
    zone: Short | None = None
    language: Short | None = None


class Named(BaseModel):
    name: Short


class Gone(BaseModel):
    gone: bool


class Give(BaseModel):
    minutes: Annotated[int, Field(ge=-24 * 60, le=24 * 60)]


class Answer(BaseModel):
    minutes: Annotated[int, Field(ge=0, le=24 * 60)]


class Day(BaseModel):
    minutes: Annotated[int, Field(ge=0, le=24 * 60)]
    start: Annotated[int, Field(ge=0, le=29 * 60, alias="from")]
    end: Annotated[int, Field(ge=0, le=29 * 60, alias="to")]


class Plan(BaseModel):
    name: Short | None = None
    limits: bool | None = None
    week: Annotated[list[Day], Field(min_length=7, max_length=7)] | None = None


class Rule(BaseModel):
    game: Short
    rule: Literal["time", "free", "never"]


class Own(BaseModel):
    file: Short
    name: Short = ""
    game: bool


class Code(BaseModel):
    minutes: Minutes


class Order(BaseModel):
    to: Literal["coming", "served", "cancelled"]


class Say(BaseModel):
    text: Text
