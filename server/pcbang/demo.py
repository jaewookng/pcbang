"""A busy evening made up for `--demo`, played through the same rules as a real one."""

from __future__ import annotations

from .club import Club

MEMBERS = ["Minjun", "Seoyeon", "Jiho", "Hayoon", "Doyun", "Sua", "Eunwoo", "Yuna", "Siwoo", "Chaewon", "Hyunwoo", "Nari"]
PASSWORD = "demo1234"

# minutes ago, seat, who (a member's name, or None for a guest), minutes bought (None: postpaid)
ARRIVALS = [
    (205, 1, "Minjun", 300), (204, 2, "Seoyeon", 300), (198, 25, "Jiho", 600), (190, 31, "Hayoon", 300), (190, 32, "Doyun", 300),
    (171, 8, None, 180), (150, 26, "Sua", 180), (149, 27, "Eunwoo", 180), (140, 14, None, None), (121, 15, None, 180),
    (112, 35, "Yuna", 180), (95, 9, None, 180), (94, 10, None, 180), (93, 11, None, 180), (72, 21, "Siwoo", 180), (57, 4, None, 60),
    (55, 19, "Chaewon", 60), (41, 28, "Hyunwoo", 180), (33, 37, None, 60), (24, 22, None, None), (12, 5, None, 60), (3, 38, None, 180),
]
# minutes ago, seat, items, how far along (0 new, 1 being made, 2 brought over), paid
MEALS = [
    (160, 1, {"ramen-cheese": 1, "cola": 1}, 2, True), (133, 25, {"kimchi-rice": 1, "egg": 1, "iced-americano": 1}, 2, True),
    (118, 31, {"tteokbokki": 1, "chicken": 1, "cola": 2}, 2, True), (88, 26, {"hotdog": 2}, 2, True), (64, 9, {"ramen": 3, "cola": 3}, 2, True),
    (46, 14, {"iced-americano": 1}, 2, False), (30, 35, {"pork-bowl": 1}, 2, True), (11, 10, {"ramen-dumpling": 1, "sausage": 1}, 1, False),
    (6, 21, {"ramen-cheese": 1, "egg": 1, "iced-tea": 1}, 0, False), (2, 28, {"fries": 1, "cola": 1}, 0, False),
]


def fill(club: Club) -> None:
    real, start = club.now, club.now() - 210 * 60
    clock = [start]
    club.now = lambda: clock[0]
    accounts = {name: club.join(name.lower(), PASSWORD, name) for name in MEMBERS}
    spare = club.join("demo", PASSWORD, "Demo")
    club.give_time(spare, 120)

    plan: dict[int, list] = {}
    for ago, seat, who, minutes in ARRIVALS:
        plan.setdefault(ago, []).append(lambda seat=seat, who=who, minutes=minutes, ago=ago: _arrive(club, accounts, seat, who, minutes, ago))
    for ago, seat, items, steps, paid in MEALS:
        plan.setdefault(ago, []).append(lambda seat=seat, items=items, steps=steps, paid=paid, ago=ago: _eat(club, seat, items, steps, paid, ago))
    plan.setdefault(62, []).append(lambda: club.sell_time(accounts["Seoyeon"], 60, "card"))
    plan.setdefault(20, []).append(lambda: club.step_away(31))
    plan.setdefault(16, []).append(lambda: club.pause(15))
    plan.setdefault(4, []).append(lambda: club.say(27, "seat", "The left side of my headset has no sound"))
    plan.setdefault(2, []).append(lambda: club.ask_for_time(18, 180, "cash"))
    plan.setdefault(1, []).append(lambda: club.leave(14))

    for minute in range(210, -1, -1):
        clock[0] = real() - minute * 60
        club.tick()
        for event in plan.get(minute, []):
            event()
    club.now = real
    club.set_sold_out("jjapa", True)
    club.online = set(club.venue.seats) - {24, 40}
    club.alerts.clear()


def _arrive(club: Club, accounts: dict, seat: int, who: str | None, minutes: int | None, ago: int) -> None:
    method = "cash" if (seat + ago) % 3 == 0 else "card"
    if who:
        club.sell_time(accounts[who], minutes, method)
        club.seat_member(seat, accounts[who])
    elif minutes:
        club.use_ticket(seat, club.sell_ticket(seat, minutes, method))
    else:
        club.seat_guest(seat)


def _eat(club: Club, seat: int, items: dict, steps: int, paid: bool, ago: int) -> None:
    method = "cash" if (seat + ago) % 2 else "card"
    order = club.order_food(seat, items, method, tender=50000 if method == "cash" else None)
    for _ in range(steps):
        club.advance_order(order)
    if paid:
        club.pay_order(order, method)
