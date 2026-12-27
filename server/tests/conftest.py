from datetime import datetime
from zoneinfo import ZoneInfo

import pytest

from pcbang import db
from pcbang.house import House

ZONE = "Europe/Berlin"


class Clock:
    """Starts on a Wednesday, half an hour after the hours for games have begun."""

    def __init__(self):
        self.t = self.at("2027-01-13 15:30")

    def __call__(self):
        return self.t

    def at(self, text: str) -> int:
        self.t = int(datetime.fromisoformat(text).replace(tzinfo=ZoneInfo(ZONE)).timestamp())
        return self.t

    def forward(self, minutes=0, seconds=0):
        self.t += minutes * 60 + seconds


@pytest.fixture
def clock():
    return Clock()


@pytest.fixture
def house(clock):
    return House(db.connect(":memory:"), clock)


@pytest.fixture
def mina(house):
    """Runs the server."""
    return house.new_family("Mina", "secret", "Home", ZONE, "en", owner=True)


@pytest.fixture
def noah(house, mina):
    """From another family."""
    return house.accept(house.invite(mina, "family")["code"], "Noah", "secret", "Elsewhere", ZONE, "en")


def pc_at(house, who, name="Kid"):
    """A seat with a PC. Returns its number, its id and the PC's key."""
    number = house.add_seat(who, name)
    return number, *house.join(house.join_code(who, number)["code"], "DESKTOP-1")


@pytest.fixture
def seven(house, mina):
    number, seat, _ = pc_at(house, mina)
    assert number == 7
    return seat
