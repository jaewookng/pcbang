from datetime import date, datetime, timezone
from zoneinfo import ZoneInfo

from pcbang import days
from pcbang.house import WEEK

BERLIN = ZoneInfo("Europe/Berlin")


def utc(moment: int) -> str:
    return datetime.fromtimestamp(moment, timezone.utc).strftime("%m-%d %H:%M")


def test_a_day_goes_from_five_to_five():
    at = lambda text: int(datetime.fromisoformat(text).replace(tzinfo=BERLIN).timestamp())
    assert days.day_of(at("2027-01-14 04:59"), BERLIN) == date(2027, 1, 13)
    assert days.day_of(at("2027-01-14 05:00"), BERLIN) == date(2027, 1, 14)
    assert [utc(m) for m in days.bounds(date(2027, 1, 13), BERLIN)] == ["01-13 04:00", "01-14 04:00"]


def test_the_clock_on_the_wall_counts_when_summer_time_begins_and_ends():
    # On 28 March 2027 the clocks go forward, on 31 October back.
    for day, hours in ((date(2027, 3, 27), 23), (date(2027, 3, 28), 24), (date(2027, 10, 30), 25)):
        start, end = days.bounds(day, BERLIN)
        assert (end - start) / 3600 == hours
    assert utc(days.moment(date(2027, 3, 28), 15 * 60, BERLIN)) == "03-28 13:00"
    assert utc(days.moment(date(2027, 3, 27), 15 * 60, BERLIN)) == "03-27 14:00"


def test_two_weeks_ahead():
    now = int(datetime(2027, 1, 13, 15, 30, tzinfo=BERLIN).timestamp())
    ahead = days.ahead(now, BERLIN, WEEK, {"2027-01-13": 1800, "2027-01-14": -7200}, {"2027-01-13": 600})
    assert len(ahead) == days.AHEAD and all(a["end"] == b["start"] for a, b in zip(ahead, ahead[1:]))
    today, tomorrow, friday = ahead[:3]
    assert (today["day"], today["allow"], today["used"]) == ("2027-01-13", 5400, 600)
    assert (utc(today["from"]), utc(today["to"])) == ("01-13 14:00", "01-13 20:00")
    assert (tomorrow["allow"], friday["allow"]) == (0, 7200), "less than nothing is nothing"


def test_hours_may_end_after_midnight():
    now = int(datetime(2027, 1, 15, 12, 0, tzinfo=BERLIN).timestamp())
    late = days.ahead(now, BERLIN, [{"minutes": 300, "from": 18 * 60, "to": 25 * 60}] * 7, {}, {})[0]
    assert utc(late["to"]) == "01-16 00:00" and late["to"] < late["end"]
