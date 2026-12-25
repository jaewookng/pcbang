import pytest

from pcbang import db
from pcbang.club import Club
from pcbang.venue import parse

RAW = {
    "name": "Test",
    "floor": {"plan": "1 2 3 . 4\ncounter counter . . 5"},
    "zones": [{"name": "Standard", "seats": "1-3", "per_hour": 1500}, {"name": "Premium", "seats": "4,5", "per_hour": 3000}],
    "packages": [{"minutes": 60, "price": 1500}, {"minutes": 180, "price": 4000}],
    "postpaid": {"unit_minutes": 10, "minimum": 1000, "round_to": 100},
    "session": {"hold_minutes": 3},
    "games": [{"id": "lol", "name": "League of Legends"}],
    "menu": [{"category": "Ramen", "items": [{"id": "ramen", "name": {"en": "Ramen", "ko": "라면"}, "price": 4000}, {"id": "cola", "name": "Cola", "price": 2000}]}],
}


class Clock:
    def __init__(self):
        self.t = 1_800_000_000

    def __call__(self):
        return self.t

    def forward(self, minutes=0, seconds=0):
        self.t += minutes * 60 + seconds


@pytest.fixture
def clock():
    return Clock()


@pytest.fixture
def club(clock):
    return Club(parse(RAW), db.connect(":memory:"), clock)


def seat_with_code(club, seat, minutes=60):
    """A guest who bought time and typed in the code. Returns the code."""
    code = club.sell_ticket(seat, minutes)
    club.use_ticket(seat, code)
    return code


@pytest.fixture
def mina(club):
    """A member with an hour on the account."""
    account = club.join("mina", "ramen123", "Mina")
    club.sell_time(account, 60, "card")
    return account
