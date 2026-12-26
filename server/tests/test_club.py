import re
import sqlite3
from types import SimpleNamespace

import pytest

from pcbang import db
from pcbang.club import Club, Refused
from pcbang.venue import parse

from .conftest import RAW, seat_with_code


def refused(code):
    return pytest.raises(Refused, match=f"^{code}$")


def left(club, seat):
    return club.seat_view(seat)["session"]["left"]


def order_of(club, seat, n=0):
    return club.seat_view(seat)["orders"][n]


def amounts(club):
    return [(r["kind"], r["method"], r["amount"], r["minutes"]) for r in reversed(club.sales(club.business_day())["rows"])]


# ---- prepaid time ----


def test_time_runs_only_while_seated(club, clock, mina):
    clock.forward(minutes=30)  # not seated: nothing is used
    club.sign_in(1, "Mina ", "ramen123")
    assert left(club, 1) == 3600
    clock.forward(minutes=25)
    assert left(club, 1) == 35 * 60
    club.leave(1)
    clock.forward(minutes=500)
    club.sign_in(2, "mina", "ramen123")
    assert left(club, 2) == 35 * 60


def test_ends_at_is_steady_while_the_clock_runs(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    first = club.seat_view(1)["session"]["ends_at"]
    clock.forward(minutes=13, seconds=7)
    assert club.seat_view(1)["session"]["ends_at"] == first == club.now() + left(club, 1)


def test_top_up_in_the_middle_adds_exactly_the_package(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    clock.forward(minutes=50)
    club.sell_time(mina, 180, "cash")
    assert left(club, 1) == (10 + 180) * 60
    assert club.elapsed(club.live(1)) == 50 * 60


def test_pause_stops_the_clock(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    clock.forward(minutes=10)
    club.pause(1)
    clock.forward(minutes=90)
    club.tick()
    assert club.live(1)["state"] == "paused"
    assert left(club, 1) == 50 * 60 and club.seat_view(1)["session"]["ends_at"] is None
    club.resume(1)
    clock.forward(minutes=1)
    assert left(club, 1) == 49 * 60


def test_time_runs_out_then_seat_is_held_then_freed(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    clock.forward(minutes=60)
    club.tick()
    assert club.live(1)["state"] == "expired"
    assert {"kind": "expired", "seat": 1} in club.alerts
    clock.forward(minutes=2, seconds=59)
    club.tick()
    assert club.live(1)
    clock.forward(seconds=1)
    club.tick()
    assert club.live(1) is None
    with refused("no_time"):
        club.sign_in(1, "mina", "ramen123")


def test_top_up_while_held_carries_on(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    clock.forward(minutes=60)
    club.tick()
    order = club.ask_for_time(1, 60, "cash")
    clock.forward(minutes=1)
    club.pay_order(order, "cash")
    session = club.seat_view(1)["session"]
    assert (session["state"], session["left"], session["hold_until"]) == ("active", 3600, None)


def test_late_tick_never_charges_more_than_the_balance(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    clock.forward(minutes=75)  # the server was busy and nobody ticked
    assert left(club, 1) == 0
    club.leave(1)
    assert club.account(mina)["balance"] == 0
    assert club.db.execute("SELECT used FROM sessions").fetchone()[0] == 3600


# ---- who sits where ----


def test_one_session_per_member_and_moving_by_signing_in(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    clock.forward(minutes=5)
    with pytest.raises(Refused) as e:
        club.sign_in(4, "mina", "ramen123")
    assert (e.value.code, e.value.detail) == ("in_use_elsewhere", {"seat": 1})
    club.sign_in(4, "mina", "ramen123", move=True)
    assert club.live(1) is None and left(club, 4) == 55 * 60


def test_seat_and_account_are_unique_even_past_the_rules(club, mina):
    club.sign_in(1, "mina", "ramen123")
    row = "INSERT INTO sessions (seat, account, mode, state, per_hour, started_at) VALUES (?, ?, 'prepaid', 'active', 1, 1)"
    for seat, account in ((1, club._new_guest(1)["id"]), (2, mina)):
        with pytest.raises(sqlite3.IntegrityError):
            club.db.execute(row, (seat, account))


def test_taken_and_unknown_seats(club, mina):
    seat_with_code(club, 1)
    with refused("seat_taken"):
        club.sign_in(1, "mina", "ramen123")
    with refused("seat_taken"):
        club.seat_guest(1)
    with refused("seat_taken"):
        club.sell_ticket(1, 60)
    with refused("no_such_seat"):
        club.sign_in(99, "mina", "ramen123")
    with refused("no_such_seat"):
        club.sell_ticket(99, 60)
    seat_with_code(club, 2)
    with refused("seat_taken"):
        club.move(1, 2)


def ticket_at(club, seat):
    return club.floor_view()["seats"][seat - 1]["ticket"]


def test_a_sold_code_belongs_to_its_seat_and_starts_nothing_yet(club, clock, mina):
    club.ask_for_time(3, 180, "cash")  # at the seat, but then they came to the counter
    code = club.sell_ticket(3, 60, "card")
    assert re.fullmatch(r"3\d{4}", code)
    assert ticket_at(club, 3) == {"code": code, "account": club.account(mina)["id"] + 1, "left": 3600}
    assert [ticket_at(club, n) for n in (1, 2, 4, 5)] == [None] * 4
    assert amounts(club)[1:] == [("time", "card", 1500, 60)]
    assert club.seat_view(3) == {"seat": 3, "session": None, "orders": [], "messages": []}, "the seat's screen must not tell"
    clock.forward(minutes=500)
    club.use_ticket(3, code)
    assert left(club, 3) == 3600 and club.seat_view(3)["session"]["ticket"] == code and ticket_at(club, 3) is None


@pytest.mark.parametrize("typed", ["{0}-{1}", "{0}{1}", "{1}", " {0} {1} ", "#{1}"])
def test_ways_to_type_a_code(club, typed):
    code = club.sell_ticket(3, 60)
    club.use_ticket(3, typed.format(code[:1], code[1:]))
    club.step_away(3)
    with refused("wrong_ticket"):
        club.come_back(3, "0000" if code[1:] != "0000" else "1111")
    club.come_back(3, typed.format(code[:1], code[1:]))
    assert not club.seat_view(3)["session"]["away"]


def test_a_code_can_be_used_again_and_at_another_seat(club, clock):
    code = seat_with_code(club, 1)
    clock.forward(minutes=20)
    club.leave(1)
    assert ticket_at(club, 1)["left"] == 40 * 60
    with refused("wrong_ticket"):
        club.use_ticket(3, code[1:])  # without the seat it was sold for
    club.use_ticket(3, code)
    assert left(club, 3) == 40 * 60
    for nothing in ("", " ", "-"):
        with refused("wrong_ticket"):
            club.use_ticket(2, nothing)


def test_the_last_code_sold_for_a_seat_is_the_one_on_show(club):
    first, second = club.sell_ticket(1, 60), club.sell_ticket(1, 180)
    assert ticket_at(club, 1)["code"] == second
    club.void(club.sales(club.business_day())["rows"][0]["id"])
    assert ticket_at(club, 1)["code"] == first
    club.use_ticket(1, first)
    assert left(club, 1) == 3600


def test_codes_in_use_are_never_given_out_twice_and_used_ones_go_round(club, clock, monkeypatch):
    draws = []
    monkeypatch.setattr("pcbang.club.secrets", SimpleNamespace(randbelow=lambda _: draws.pop(0)))
    draws += [7]
    assert club.sell_ticket(1, 60) == "10007"
    draws += [7, 7, 8]  # still has its hour
    assert club.sell_ticket(1, 60) == "10008"
    club.use_ticket(1, "0007")
    clock.forward(minutes=60)
    club.tick()
    draws += [7, 9]  # held for a moment more, in case they add time
    assert club._new_guest(1)["login"] == "10009"
    clock.forward(minutes=3)
    club.tick()
    draws += [7]
    assert club.sell_ticket(1, 180) == "10007"
    club.use_ticket(1, "0007")
    assert left(club, 1) == 180 * 60 and len(amounts(club)) == 3


def test_the_counter_can_start_a_guest_without_the_code(club):
    club.sell_ticket(2, 60)
    club.seat_member(2, ticket_at(club, 2)["account"])
    assert left(club, 2) == 3600


def test_stepping_away_needs_the_password_to_come_back(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    club.step_away(1)
    with refused("wrong_login"):
        club.come_back(1, "guess")
    clock.forward(minutes=5)
    club.come_back(1, "ramen123")
    assert left(club, 1) == 55 * 60  # the clock keeps running
    club.seat_guest(3)
    with refused("no_ticket"):
        club.step_away(3)


@pytest.mark.parametrize(
    "login, password, name, code",
    [("mina", "ramen123", "Other", "login_taken"), ("ab", "ramen123", "A", "bad_login_name"), ("123456", "ramen123", "A", "bad_login_name"),
     ("민아민아", "ramen123", "A", "bad_login_name"), ("junho", "short", "A", "short_password"), ("junho", "ramen123", "  ", "bad_name")],
)
def test_joining_checks(club, mina, login, password, name, code):
    with refused(code):
        club.join(login, password, name)


# ---- postpaid ----


@pytest.mark.parametrize("minutes, seconds, charge", [(0, 0, 1000), (0, 1, 1000), (40, 0, 1000), (40, 1, 1300), (60, 0, 1500), (60, 1, 1800), (125, 0, 3300)])
def test_postpaid_charges_started_blocks(club, clock, minutes, seconds, charge):
    club.seat_guest(1)
    clock.forward(minutes, seconds)
    assert club.seat_view(1)["session"]["charge"] == charge


def test_postpaid_move_charges_each_seat_at_its_own_price(club, clock):
    club.seat_guest(1)  # 1500 an hour
    clock.forward(minutes=60)
    club.move(1, 4)  # 3000 an hour
    clock.forward(minutes=60)
    assert club.seat_view(4)["session"]["charge"] == 4500


def test_postpaid_pause_is_free(club, clock):
    club.seat_guest(1)
    clock.forward(minutes=60)
    club.pause(1)
    clock.forward(minutes=60)
    assert club.seat_view(1)["session"]["charge"] == 1500


def test_postpaid_leaves_by_paying(club, clock):
    club.seat_guest(1)
    clock.forward(minutes=60)
    club.leave(1)
    assert club.live(1)["state"] == "settling"
    clock.forward(minutes=30)  # waiting at the counter is not charged
    assert club.settle(1, "card") == 1500
    assert club.live(1) is None
    assert amounts(club) == [("postpaid", "card", 1500, 60)]


def test_reopening_a_seat_that_was_about_to_pay(club, clock):
    club.seat_guest(1)
    clock.forward(minutes=60)
    club.leave(1)
    club.resume(1)
    clock.forward(minutes=60)
    assert club.seat_view(1)["session"]["charge"] == 3000


# ---- food ----


def test_order_uses_the_servers_prices(club, mina):
    club.sign_in(1, "mina", "ramen123")
    club.order_food(1, {"ramen": 2, "cola": 1}, "cash", tender=50000, note=" no onion ")
    order = order_of(club, 1)
    assert (order["total"], order["tender"], order["note"], order["state"], order["paid"]) == (10000, 50000, "no onion", "new", False)


def test_a_note_too_small_for_the_bill_is_dropped(club, mina):
    club.sign_in(1, "mina", "ramen123")
    club.order_food(1, {"ramen": 1}, "cash", tender=1000)
    club.order_food(1, {"ramen": 1}, "card", tender=10000)
    assert [o["tender"] for o in club.seat_view(1)["orders"]] == [None, None]


@pytest.mark.parametrize("wanted", [{}, {"steak": 1}, {"ramen": 0}, {"ramen": -1}, {"ramen": 21}])
def test_bad_orders(club, mina, wanted):
    club.sign_in(1, "mina", "ramen123")
    with refused("bad_order"):
        club.order_food(1, wanted, "cash")


def test_sold_out(club, mina):
    club.sign_in(1, "mina", "ramen123")
    club.set_sold_out("ramen", True)
    with refused("sold_out"):
        club.order_food(1, {"cola": 1, "ramen": 1}, "cash")
    assert club.seat_view(1)["orders"] == []
    club.set_sold_out("ramen", False)
    club.order_food(1, {"ramen": 1}, "cash")


def test_food_needs_a_session(club):
    with refused("seat_empty"):
        club.order_food(1, {"ramen": 1}, "cash")


def test_order_moves_through_the_kitchen_and_off_the_rail(club, mina):
    club.sign_in(1, "mina", "ramen123")
    order = club.order_food(1, {"ramen": 1}, "card")
    club.advance_order(order)
    club.advance_order(order)
    assert [o["state"] for o in club.floor_view()["orders"]] == ["served"]  # still unpaid
    club.pay_order(order, "card")
    assert club.floor_view()["orders"] == []
    with refused("already_paid"):
        club.pay_order(order, "card")
    with refused("not_now"):
        club.advance_order(order)


def test_leaving_with_an_unpaid_bill(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    order = club.order_food(1, {"ramen": 1}, "cash")
    clock.forward(minutes=10)
    club.leave(1)
    assert club.seat_view(1)["session"]["due"] == 4000
    with pytest.raises(Refused) as e:
        club.sign_in(2, "mina", "ramen123", move=True)
    assert (e.value.code, e.value.detail) == ("owes", {"seat": 1, "due": 4000})
    club.pay_order(order, "cash")
    assert club.live(1) is None  # paying the last bill closes the seat
    assert club.account(mina)["balance"] == 50 * 60


def test_unpaid_food_survives_running_out_of_time(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    club.order_food(1, {"ramen": 1}, "cash")
    clock.forward(minutes=60)
    club.tick()
    clock.forward(minutes=3)
    club.tick()
    assert club.live(1)["state"] == "settling"
    assert club.settle(1, "cash") == 4000


def test_cancelling_a_paid_order_gives_the_money_back(club, mina):
    club.sign_in(1, "mina", "ramen123")
    order = club.order_food(1, {"ramen": 1}, "card")
    club.pay_order(order, "card")
    club.cancel_order(order)
    assert amounts(club)[1:] == [("food", "card", 4000, 0), ("food", "card", -4000, 0)]
    assert club.floor_view()["orders"] == []
    with refused("order_cancelled"):
        club.pay_order(order, "card")


# ---- asking for time ----


def test_guest_buys_time_from_the_lock_screen(club):
    order = club.ask_for_time(2, 60, "cash")
    with refused("already_asked"):
        club.ask_for_time(2, 180, "cash")
    assert club.live(2) is None  # nothing starts before the money is taken
    ticket = club.pay_order(order, "cash")
    session = club.seat_view(2)["session"]
    assert (session["left"], session["guest"], session["ticket"]) == (3600, True, ticket)


def test_member_without_time_buys_from_the_lock_screen(club):
    club.join("junho", "ramen123", "Junho")
    with refused("wrong_login"):
        club.ask_for_time(2, 60, "card", "junho", "nope")
    order = club.ask_for_time(2, 60, "card", "junho", "ramen123")
    assert club.pay_order(order, "card") is None
    assert club.seat_view(2)["session"]["name"] == "Junho"


def test_withdrawn_and_overtaken_requests_disappear(club, mina):
    club.ask_for_time(1, 60, "cash")
    club.withdraw_time(1)
    assert club.floor_view()["orders"] == []
    order = club.ask_for_time(1, 60, "cash")
    club.sign_in(1, "mina", "ramen123")  # someone with time sat down instead
    assert club.floor_view()["orders"] == []
    with refused("order_cancelled"):
        club.pay_order(order, "cash")


def test_time_request_is_dropped_when_the_customer_leaves(club, mina):
    club.sign_in(1, "mina", "ramen123")
    club.ask_for_time(1, 180, "cash")
    club.leave(1)
    assert club.live(1) is None and club.floor_view()["orders"] == []


# ---- sales ----


def test_totals_and_free_time(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    club.pay_order(club.order_food(1, {"ramen": 1}, "cash"), "cash")
    club.give_time(mina, 30)
    club.seat_guest(2)
    clock.forward(minutes=60)
    club.settle(2, "cash")
    t = club.totals(club.business_day())
    assert (t["total"], t["time"], t["food"], t["cash"], t["card"], t["free_minutes"]) == (7000, 3000, 4000, 5500, 1500, 30)


def test_void_takes_back_unused_time_once(club, clock, mina):
    club.sign_in(1, "mina", "ramen123")
    club.sell_time(mina, 180, "cash")
    payment = club.sales(club.business_day())["rows"][0]["id"]
    clock.forward(minutes=90)
    club.void(payment)
    assert left(club, 1) == 0  # 60 bought, 90 played: never below zero
    club.tick()
    assert club.live(1)["state"] == "expired"
    with refused("already_void"):
        club.void(payment)
    assert club.totals(club.business_day())["total"] == 1500


def test_void_reopens_a_food_bill(club, mina):
    club.sign_in(1, "mina", "ramen123")
    order = club.order_food(1, {"ramen": 1}, "cash")
    club.pay_order(order, "cash")
    club.void(club.sales(club.business_day())["rows"][0]["id"])
    assert club.seat_view(1)["session"]["due"] == 4000
    club.pay_order(order, "card")
    assert club.totals(club.business_day())["card"] == 1500 + 4000


def test_a_failed_sale_leaves_no_trace(club, clock):
    club.seat_guest(1)
    account = club.live(1)["account"]
    with refused("postpaid_session"):
        club.sell_time(account, 60, "cash")
    assert amounts(club) == [] and not club._depth


# ---- messages ----


def test_messages_and_calls(club, mina):
    club.sign_in(1, "mina", "ramen123")
    club.alerts.clear()
    club.say(1, "seat", " The mouse is broken ")
    club.call_staff(1)
    club.call_staff(1)  # pressing it again does not ring twice
    assert [a["kind"] for a in club.alerts] == ["message", "call"]
    seat = club.floor_view()["seats"][0]
    assert [(m["kind"], m["body"]) for m in seat["unread"]] == [("text", "The mouse is broken"), ("call", "")]
    club.say(1, "counter", "On my way")
    club.mark_read(1)
    assert club.floor_view()["seats"][0]["unread"] == []
    assert len(club.seat_view(1)["messages"]) == 3
    club.leave(1)
    seat_with_code(club, 1)
    assert club.seat_view(1)["messages"] == []  # the next customer does not see them


# ---- restarts ----


def test_restart_keeps_sessions_and_does_not_charge_for_downtime(tmp_path, clock):
    path = str(tmp_path / "pcbang.db")
    club = Club(parse(RAW), db.connect(path), clock)
    seat_with_code(club, 1)
    clock.forward(minutes=10)
    club.tick()  # last heartbeat
    club.db.close()
    clock.forward(minutes=45)
    again = Club(parse(RAW), db.connect(path), clock)
    assert again.seat_view(1)["session"]["left"] == 50 * 60


def test_quick_restart_changes_nothing(tmp_path, clock):
    path = str(tmp_path / "pcbang.db")
    club = Club(parse(RAW), db.connect(path), clock)
    seat_with_code(club, 1)
    clock.forward(minutes=10)
    club.tick()
    club.db.close()
    clock.forward(seconds=20)
    again = Club(parse(RAW), db.connect(path), clock)
    assert again.seat_view(1)["session"]["left"] == 50 * 60 - 20


@pytest.mark.parametrize("jump", [3600, -3600])
def test_a_clock_that_was_set_costs_and_gives_nothing(club, clock, mina, jump):
    club.sign_in(1, "mina", "ramen123")
    club.seat_guest(4)
    clock.forward(minutes=20)
    before = [club.seat_view(n)["session"] for n in (1, 4)]
    clock.forward(seconds=jump)
    club.skip(jump)
    club.tick()
    after = [club.seat_view(n)["session"] for n in (1, 4)]
    assert after[0]["ends_at"] == before[0]["ends_at"] + jump
    assert (after[0]["left"], after[1]["charge"]) == (before[0]["left"], before[1]["charge"])
    assert {1, 4} <= club.dirty


def test_a_clock_set_back_while_the_server_was_off(tmp_path, clock):
    path = str(tmp_path / "pcbang.db")
    club = Club(parse(RAW), db.connect(path), clock)
    seat_with_code(club, 1)
    clock.forward(minutes=10)
    club.tick()
    club.db.close()
    clock.forward(minutes=-300)
    assert Club(parse(RAW), db.connect(path), clock).seat_view(1)["session"]["left"] == 50 * 60


def test_whoever_sat_at_the_real_seat_comes_along_when_its_number_changes(tmp_path, clock):
    path = str(tmp_path / "pcbang.db")
    club = Club(parse(RAW), db.connect(path), clock, host=1)
    account = club.join("mina", "ramen123", "Mina")
    club.sell_time(account, 60, "card")
    club.sign_in(1, "mina", "ramen123")
    eaten, coming = club.order_food(1, {"ramen": 1}, "cash"), club.order_food(1, {"cola": 1}, "cash")
    club.advance_order(eaten)
    club.advance_order(eaten)
    club.say(1, "seat", "Hi")
    club.db.close()
    for _ in range(2):  # and the next start changes nothing more
        again = Club(parse(RAW), db.connect(path), clock, host=3)
        view = again.seat_view(3)
        assert (view["session"]["name"], view["session"]["left"], view["session"]["due"]) == ("Mina", 3600, 6000)
        assert {o["id"]: o["state"] for o in view["orders"]} == {eaten: "served", coming: "new"}
        assert [m["body"] for m in view["messages"]] == ["Hi"]
        floor = again.floor_view()
        assert {o["seat"] for o in floor["orders"]} == {3} and "for_show" in floor["seats"][0]
        assert [u["body"] for u in floor["seats"][2]["unread"]] == ["Hi"]
        again.db.close()
