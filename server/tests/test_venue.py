import copy
from pathlib import Path

import pytest

from pcbang.venue import VenueError, load, parse

from .conftest import RAW


def test_the_shipped_venue_file_is_valid():
    venue = load(Path(__file__).parent.parent / "venue.toml")
    assert venue.seats == list(range(1, 41)) and venue.columns == 13


def test_plan_merges_fixtures_and_places_seats():
    venue = parse(RAW)
    assert venue.plan == (
        {"x": 0, "y": 0, "w": 1, "seat": 1}, {"x": 1, "y": 0, "w": 1, "seat": 2}, {"x": 2, "y": 0, "w": 1, "seat": 3},
        {"x": 4, "y": 0, "w": 1, "seat": 4}, {"x": 0, "y": 1, "w": 2, "fixture": "counter"}, {"x": 4, "y": 1, "w": 1, "seat": 5},
    )
    assert venue.zone_of(5).per_hour == 3000


@pytest.mark.parametrize(
    "change, message",
    [
        (lambda r: r["floor"].update(plan="1 1"), "seat 1 is on the floor plan twice"),
        (lambda r: r["floor"].update(plan="1 2 3 4 5 6"), "seats without a zone: 6"),
        (lambda r: r["floor"].update(plan="1 2 3 4 5 bar"), "'bar' on the floor plan is not"),
        (lambda r: r["floor"].update(plan=""), "no seats"),
        (lambda r: r["zones"][0].update(seats="1-9"), "lists seat 6"),
        (lambda r: r["zones"][1].update(seats="3-5"), "seat 3 is in two zones"),
        (lambda r: r["zones"][0].update(seats="one"), "cannot read seats 'one'"),
        (lambda r: r["packages"][0].update(price="1500"), "price must be a whole number"),
        (lambda r: r["packages"][0].update(price=True), "price must be a whole number"),
        (lambda r: r["packages"][0].update(minutes=180), "package minutes used twice: 180"),
        (lambda r: r["menu"][0]["items"][0].update(id="cola"), "menu item id used twice: cola"),
        (lambda r: r["games"][0].update(sign=["red", "#FFFFFF"]), "sign must be two colours"),
        (lambda r: r.update(day_starts_at="6am"), "day_starts_at must look like"),
        (lambda r: r.pop("packages"), "add at least one [[packages]]"),
    ],
)
def test_mistakes_are_named(change, message):
    raw = copy.deepcopy(RAW)
    change(raw)
    with pytest.raises(VenueError) as e:
        parse(raw)
    assert message in str(e.value)


def test_notepad_byte_order_mark(tmp_path):
    source = (Path(__file__).parent.parent / "venue.toml").read_text("utf-8")
    path = tmp_path / "venue.toml"
    path.write_text(source, "utf-8-sig")
    assert load(path).name["en"] == "PC Bang"


def test_broken_toml_names_the_file(tmp_path):
    path = tmp_path / "venue.toml"
    path.write_text("name = ")
    with pytest.raises(VenueError, match="venue.toml"):
        load(path)


@pytest.mark.parametrize(
    "ip, seat",
    [("192.168.0.101", 1), ("192.168.0.105", 5), ("192.168.0.100", None), ("192.168.0.106", None), ("fe80::1", None), ("testclient", None)],
)
def test_seats_by_address(ip, seat):
    assert parse(RAW | {"first_seat_ip": "192.168.0.101"}).seat_at(ip) == seat
    assert parse(RAW).seat_at(ip) is None


def test_a_wrong_first_address_is_named():
    with pytest.raises(VenueError, match="first_seat_ip must be an address"):
        parse(RAW | {"first_seat_ip": "192.168.0"})
