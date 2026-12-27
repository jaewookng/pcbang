import json

import pytest

from pcbang.house import SEATS, Refused

from .conftest import ZONE, pc_at


def refused(code, act, *args, **kwargs):
    with pytest.raises(Refused) as e:
        act(*args, **kwargs)
    assert e.value.code == code
    return e.value


def left(house, seat):
    day = house.today(house.seat_of(seat))
    return (day["allow"] - day["used"]) / 60


# ---- adults and families ----------------------------------------------------------------


def test_the_first_adult_runs_the_server(house, mina):
    assert mina.owner and house.claimed
    refused("claimed", house.new_family, "Eve", "secret", "", ZONE, "en", owner=True)
    refused("name_taken", house.new_family, "mina", "secret", "", ZONE, "en")
    refused("no_such_zone", house.new_family, "Eve", "secret", "", "Europe/Atlantis", "en")
    assert len(house.families(mina)) == 1, "nothing is left of those that did not work out"


def test_an_invitation_opens_once(house, mina, noah):
    assert not noah.owner and noah.family != mina.family
    refused("owner_only", house.invite, noah, "family")
    code = house.invite(noah, "adult")["code"]
    assert house.invited(code)["family"] == "Elsewhere"
    ada = house.accept(code, "Ada", "secret", "", ZONE, "en")
    assert ada.family == noah.family
    refused("invite_over", house.accept, code, "Eve", "secret", "", ZONE, "en")


def test_an_invitation_runs_out(house, mina, clock):
    code = house.invite(mina, "family")["code"]
    clock.forward(minutes=7 * 24 * 60)
    refused("invite_over", house.invited, code)


def test_a_new_password_signs_out_everywhere(house, mina, noah):
    token = house.sign_in(noah)
    assert house.signed_in(token) == noah and house.signed_in("x") is None and house.signed_in(None) is None
    refused("nobody", house.invite, noah, "password", mina.id)
    code = house.invite(mina, "password", noah.id)["code"]
    assert house.invited(code)["login"] == "Noah"
    assert house.accept(code, "", "other", "", ZONE, "en") == noah
    assert house.signed_in(token) is None and house.secret_of("noah")[1] == "other"


def test_adults_leave_with_a_yes_from_another(house, mina):
    ada = house.accept(house.invite(mina, "adult")["code"], "Ada", "secret", "", ZONE, "en")
    refused("has_to_stay", house.remove_adult, ada, mina.id)
    refused("has_to_stay", house.remove_adult, ada, ada.id)
    house.remove_adult(mina, ada.id)
    assert house.secret_of("Ada") == (None, None)


def test_nothing_is_left_of_a_family_that_is_removed(house, mina, noah):
    _, seat, key = pc_at(house, noah)
    house.say(seat, "Hello")
    house.make_code(noah, 7, 30)
    house.note(seat, "call")
    refused("has_to_stay", house.remove_family, mina, mina.family)
    refused("owner_only", house.remove_family, noah, mina.family)
    assert house.remove_family(noah, noah.family) == [seat]
    assert house.was_let_go(key), "the PC hears of it once it is back"
    for table in ("adults", "seats", "messages", "codes", "events", "days", "snacks"):
        rows = house._all(f"SELECT * FROM {table}")
        assert all(row["family"] == mina.family for row in rows) if table in ("adults", "seats", "snacks") else not rows, table


# ---- seats ------------------------------------------------------------------------------


def test_the_first_seat_is_number_seven(house, mina):
    assert [house.add_seat(mina, name) for name in ("Min", "Joon", "Hana")] == [7, 8, 9]
    house.let_go(mina, 8)
    assert house.add_seat(mina, "Joon") == 8
    refused("name_too_short", house.add_seat, mina, " \n ")
    for n in range(SEATS - 3):
        house.add_seat(mina, f"Kid {n}")
    refused("too_many", house.add_seat, mina, "One more")


def test_a_pc_joins_with_a_code_that_works_once(house, mina, clock):
    number = house.add_seat(mina, "Min")
    code = house.join_code(mina, number)["code"]
    refused("wrong_code", house.join, "nope", "PC")
    seat, key = house.join(f" {code[:4]}-{code[4:].lower()} ", "DESKTOP-1")
    assert house.seat_by_key(key) == seat and house.seat_by_key("x") is None
    refused("wrong_code", house.join, code, "PC")
    late = house.join_code(mina, number)["code"]
    clock.forward(minutes=60)
    refused("wrong_code", house.join, late, "PC")


def test_another_pc_takes_the_place_of_the_first(house, mina):
    number, seat, old = pc_at(house, mina)
    _, new = house.join(house.join_code(mina, number)["code"], "DESKTOP-2")
    assert house.seat_by_key(new) == seat and house.seat_by_key(old) is None and house.was_let_go(old)
    assert house.view(mina.family)["seats"][0]["pc"] == "DESKTOP-2"


def test_a_pc_that_was_released(house, mina, seven):
    before = house.plan(seven)["release"]
    house.released(seven)
    row = house.seat(mina, 7)
    assert row["key"] is None and row["joined_at"] is None and row["release"] != before
    assert house.alerts[-1][1]["kind"] == "released"
    assert house.join(house.join_code(mina, 7)["code"], "DESKTOP-2")[0] == seven, "the seat is still there, with its week"


def test_families_never_reach_each_other(house, mina, noah):
    _, hers, _ = pc_at(house, mina, "Min")
    _, his, _ = pc_at(house, noah, "Finn")
    for seat in (hers, his):
        house.ask(seat, 30, "")
        house.order(seat, {house._snacks(house.seat_of(seat)["family"])[0]["id"]: 1}, "")
    code = house.make_code(mina, 7, 30)
    snack = house.view(mina.family)["snacks"][0]["id"]
    before = json.dumps(house.view(mina.family))
    refused("ask_gone", house.answer, noah, house.view(mina.family)["asks"][0]["id"], 30)
    refused("order_gone", house.advance, noah, house.view(mina.family)["orders"][0]["id"], "coming")
    refused("no_such_seat", house.give, noah, 8, 30)
    refused("nobody", house.remove_adult, noah, mina.id)
    refused("snack_gone", house.order, his, {snack: 1}, "")
    refused("order_gone", house.cancel_order, his, house.view(mina.family)["orders"][0]["id"])
    refused("owner_only", house.families, noah)
    house.drop_code(noah, code["id"])
    house.set_snack(noah, snack, True)
    house.drop_snack(noah, snack)
    house.give(noah, 7, 60)
    house.stop(noah, 7)
    house.reply(noah, 7, "Hello")
    refused("wrong_code", house.use_code, his, code["code"])
    assert json.dumps(house.view(mina.family)) == before
    assert "Finn" not in before and "Min" not in json.dumps(house.view(noah.family))


# ---- time -------------------------------------------------------------------------------


def test_given_time_always_is_that_much_more(house, mina, seven):
    assert left(house, seven) == 60
    house.give(mina, 7, 30)
    assert left(house, seven) == 90
    house.give(mina, 7, -60)
    assert left(house, seven) == 30
    house.used(seven, "2027-01-13", 20 * 60)
    house.give(mina, 7, -120)
    assert left(house, seven) == 0, "what was used stays used"
    house.give(mina, 7, 15)
    assert left(house, seven) == 15
    house.used(seven, "2027-01-13", 50 * 60)  # played while the server was away
    house.give(mina, 7, 30)
    assert left(house, seven) == 30


def test_time_is_for_one_day(house, mina, seven, clock):
    house.give(mina, 7, 30)
    clock.at("2027-01-14 04:59")
    assert left(house, seven) == 90
    clock.at("2027-01-14 05:00")
    assert left(house, seven) == 60
    assert house.history(mina, 7)[-2:] == [{"day": "2027-01-13", "used": 0, "allow": 5400}, {"day": "2027-01-14", "used": 0, "allow": 3600}]


def test_an_adult_can_give_time_late_at_night_and_stop_it_all(house, mina, seven, clock):
    now = clock.at("2027-01-13 22:00")
    house.stop(mina, 7)
    plan = house.plan(seven)
    assert plan["stopped_until"] == plan["days"][0]["end"]
    house.give(mina, 7, 30)
    plan = house.plan(seven)
    assert plan["stopped_until"] == 0 and plan["late_until"] == now + 30 * 60
    house.stop(mina, 7)
    assert house.plan(seven)["late_until"] == 0
    house.resume(mina, 7)
    assert house.plan(seven)["stopped_until"] == 0
    assert [e["kind"] for e in house.story(mina, 7, "2027-01-13")["events"]] == ["joined", "stopped", "given", "stopped", "resumed"]


def test_used_time_only_goes_up(house, seven):
    assert house.used(seven, "2027-01-13", 600)
    assert not house.used(seven, "2027-01-13", 300), "from a PC that has forgotten"
    assert left(house, seven) == 50


def test_the_week(house, mina, seven):
    week = [{"minutes": 45, "from": 16 * 60, "to": 19 * 60}] * 7
    house.set_week(mina, 7, week)
    assert left(house, seven) == 45
    for bad in (week[:6], [{"minutes": 45, "from": 19 * 60, "to": 16 * 60}] * 7, [{"minutes": 45, "from": 0, "to": 30 * 60}] * 7):
        refused("bad_request", house.set_week, mina, 7, bad)


def test_rules_for_games(house, mina, seven):
    house.set_rule(mina, 7, "cs2", "never")
    house.set_rule(mina, 7, "minecraft", "free")
    house.set_rule(mina, 7, "cs2", "time")
    assert house.plan(seven)["rules"] == {"minecraft": "free"}
    house.set_own(mina, 7, "Odd.exe", "An odd game", True)
    house.set_own(mina, 7, "odd.exe", "", True)
    assert house.plan(seven)["own"] == [{"file": "odd.exe", "name": "odd.exe"}]
    house.set_own(mina, 7, "ODD.exe", "", False)
    assert house.plan(seven)["own"] == []


# ---- codes ------------------------------------------------------------------------------


def test_a_code_is_worth_time_once(house, mina, seven, clock):
    made = house.make_code(mina, 7, 45)
    assert len(made["code"]) == 4 and made["seat"] == 7 and made["name"] == "Kid"
    clock.at("2027-01-14 16:00")
    assert house.use_code(seven, f" {made['code']} ") == 45
    assert left(house, seven) == 105 and house.plan(seven)["late_until"] == 0
    refused("wrong_code", house.use_code, seven, made["code"])


def test_a_code_belongs_to_its_seat(house, mina, seven):
    _, eight, _ = pc_at(house, mina, "Joon")
    code = house.make_code(mina, 7, 45)
    refused("wrong_code", house.use_code, eight, code["code"])
    house.drop_code(mina, code["id"])
    refused("wrong_code", house.use_code, seven, code["code"])


def test_a_code_keeps_when_there_is_no_use_for_it(house, mina, seven, clock):
    code = house.make_code(mina, 7, 45)["code"]
    house.stop(mina, 7)
    refused("stopped", house.use_code, seven, code)
    house.resume(mina, 7)
    house.set_limits(mina, 7, False)
    refused("no_limits", house.use_code, seven, code)
    house.set_limits(mina, 7, True)
    clock.at("2027-01-13 21:00")
    refused("day_over", house.use_code, seven, code)
    clock.at("2027-01-14 05:00")
    assert house.use_code(seven, code) == 45


def test_guessing_gets_slower_and_is_told(house, mina, seven, clock):
    code = house.make_code(mina, 7, 45)["code"]
    wrong = f"{(int(code) + 1) % 10000:04}"
    for _ in range(5):
        refused("wrong_code", house.use_code, seven, wrong)
    assert refused("too_many_tries", house.use_code, seven, code).detail == {"wait": 60}
    tries, start = 5, clock()
    while clock() - start < 24 * 3600:
        clock.forward(seconds=refused("too_many_tries", house.use_code, seven, wrong).detail["wait"])
        refused("wrong_code", house.use_code, seven, wrong)
        tries += 1
    assert tries < 40, "in a whole day"
    assert [a["kind"] for _, a in house.alerts].count("guessing") == 1


# ---- asking, snacks and words -----------------------------------------------------------


def test_asking_for_time(house, mina, seven, clock):
    house.ask(seven, 60, "")
    house.ask(seven, 30, "One more\nmatch")
    (ask,) = house.view(mina.family)["asks"]
    assert (ask["minutes"], ask["note"], ask["seat"]) == (30, "One more match", 7)
    house.answer(mina, ask["id"], 15)
    assert left(house, seven) == 75 and house.view(mina.family)["asks"] == []
    assert house.seat_view(seven)["ask"]["answer"] == 15
    refused("ask_gone", house.answer, mina, ask["id"], 15)
    clock.forward(minutes=11)
    assert house.seat_view(seven)["ask"] is None
    house.ask(seven, 30, "")
    house.answer(mina, house.view(mina.family)["asks"][0]["id"], 0)
    assert left(house, seven) == 75
    house.ask(seven, 30, "")
    house.withdraw(seven)
    assert house.view(mina.family)["asks"] == []


def test_snacks(house, mina, seven, clock):
    ramen, toast = [s["id"] for s in house.view(mina.family)["snacks"][:2]]
    house.set_snack(mina, toast, True)
    house.add_snack(mina, " toast ")
    assert [(s["id"], s["gone"]) for s in house.view(mina.family)["snacks"][:2]] == [(ramen, False), (toast, False)], "there is some again, and not twice"
    refused("snack_gone", house.order, seven, {}, "")
    refused("snack_gone", house.order, seven, {ramen: 1, 999: 1}, "")
    house.set_snack(mina, toast, True)
    refused("snack_gone", house.order, seven, {toast: 1}, "")
    house.order(seven, {ramen: 2, toast: 0}, "No egg")
    (order,) = house.view(mina.family)["orders"]
    assert order["items"] == [{"name": "Ramen", "count": 2}] and order["note"] == "No egg"
    house.advance(mina, order["id"], "coming")
    refused("order_gone", house.cancel_order, seven, order["id"])
    house.advance(mina, order["id"], "served")
    assert house.view(mina.family)["orders"] == [] and house.seat_view(seven)["orders"][0]["state"] == "served"
    clock.forward(minutes=40)
    assert house.seat_view(seven)["orders"] == []
    for _ in range(3):
        house.order(seven, {ramen: 1}, "")
    refused("too_many", house.order, seven, {ramen: 1}, "")
    house.add_snack(mina, "Pizza")
    house.drop_snack(mina, ramen)
    assert [s["name"] for s in house.view(mina.family)["snacks"]][-1] == "Pizza"


def test_words_in_both_directions(house, mina, seven):
    house.say(seven, "Can I\x00 eat here?")
    house.say(seven, "", call=True)
    refused("nothing_said", house.say, seven, "  ")
    seat = house.view(mina.family)["seats"][0]
    assert seat["unread"] == 2 and seat["messages"][0]["body"] == "Can I eat here?"
    house.reply(mina, 7, "Yes")
    assert house.spoken == [(seven, "Yes")] and house.view(mina.family)["seats"][0]["unread"] == 0
    assert house.seat_view(seven)["messages"][-1]["sender"] == "Mina"
    house.read_at_seat(seven)
    assert all(m["seen"] for m in house.seat_view(seven)["messages"])
    for _ in range(8):
        house.say(seven, "Hello")
    refused("too_many_tries", house.say, seven, "Hello")


# ---- what the PCs tell ------------------------------------------------------------------


def event(n, kind, at, **more):
    return {"n": n, "at": at, "kind": kind, "id": "", "name": "", "why": "", "since": None, "code": 0, "driver": "", **more}


def test_events_arrive_once_however_often_they_are_said(house, mina, seven, clock):
    clock.forward(minutes=1)
    now, game = clock(), {"id": "cs2", "name": "Counter-Strike 2"}
    events = [
        event(1, "on", now - 600, since=now - 7200),
        event(2, "game", now - 900, since=now - 3600, **game),
        event(3, "blocked", now - 5, why="time", **game),
    ]
    assert house.heard(seven, events) == 3
    assert house.heard(seven, events) == 3
    assert house.heard(seven, [*events, event(4, "blocked", now, why="time", **game)]) == 4
    story = house.story(mina, 7, "2027-01-13")
    assert [(s["kind"], s["to"] - s["from"]) for s in story["spans"]] == [("on", 6600), ("game", 2700)]
    assert [e["kind"] for e in story["events"]] == ["joined", "blocked", "blocked"] and story["events"][1]["game"] == game
    assert [a["kind"] for _, a in house.alerts] == ["blocked"], "a game that starts itself again and again rings once"


def test_an_evening_that_comes_in_pieces_is_one(house, mina, seven, clock):
    start, game = clock(), {"id": "overwatch", "name": "Overwatch"}
    clock.forward(minutes=60)
    pieces = [event(n + 1, "game", start + (n + 1) * 300, since=start + n * 300, **game) for n in range(3)]
    house.heard(seven, [*pieces, event(4, "on", start + 900, since=start), event(5, "game", start + 1500, since=start + 1100, **game)])
    spans = house.story(mina, 7, "2027-01-13")["spans"]
    assert [(s["kind"], s["from"] - start, s["to"] - start) for s in spans] == [("game", 0, 900), ("on", 0, 900), ("game", 1100, 1500)]


def test_a_clock_that_is_ahead_does_not_reach_the_future(house, mina, seven, clock):
    house.heard(seven, [event(1, "game", clock() + 9999, since=clock() + 8888, id="x", name="X")])
    (span,) = house.story(mina, 7, "2027-01-13")["spans"]
    assert span["from"] == span["to"] == clock()


def test_a_time_without_the_guard_is_told(house, mina, seven, clock):
    house.heard(seven, [event(1, "gap", clock(), since=clock() - 1200)])
    assert house.alerts[-1][1]["kind"] == "gap" and house.story(mina, 7, "2027-01-13")["events"][-1]["since"] == clock() - 1200


def test_crashes(house, mina, seven, clock):
    at = clock() - 60
    house.heard(seven, [event(1, "crash", at, code=0x133), event(2, "crash", at - 90 * 60, code=0)])
    house.heard(seven, [event(3, "crash", at, code=0x133, driver="ndis.sys")])
    crashes = house.story(mina, 7, "2027-01-13")["crashes"]
    assert [(c["code"], c["driver"]) for c in crashes] == [(0x133, "ndis.sys"), (0, "")]
    assert [a["kind"] for _, a in house.alerts] == ["crash"], "the older one is no news"


def test_it_forgets(house, mina, seven, clock):
    house.say(seven, "Hello")
    house.heard(seven, [event(1, "on", clock(), since=clock() - 60), event(2, "crash", clock(), code=1)])
    house.used(seven, "2027-01-13", 60)
    clock.forward(minutes=31 * 24 * 60)
    house.forget()
    assert not house._all("SELECT * FROM messages") and not house._all("SELECT * FROM spans")
    assert [e["kind"] for e in house._all("SELECT kind FROM events")] == ["crash"] and house._all("SELECT * FROM days")
