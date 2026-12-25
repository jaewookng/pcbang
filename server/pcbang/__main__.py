"""Start the server: python -m pcbang"""

from __future__ import annotations

import argparse
import getpass
import secrets
import socket
import sys
from contextlib import suppress
from ipaddress import ip_address, ip_network
from pathlib import Path

import uvicorn

from . import db, demo
from .club import Club
from .venue import VenueError, load
from .web import create_app, set_staff_password, staff_password_is_set


def main() -> int:
    args = _arguments()
    # An old Windows console cannot print every name, and a redirected one would hold the password back.
    sys.stdout.reconfigure(errors="replace", line_buffering=True)
    try:
        venue = load(args.venue)
    except VenueError as e:
        print(e, file=sys.stderr)
        return 2
    club = Club(venue, db.connect(":memory:" if args.demo else str(args.data)))

    if args.command == "password":
        password = getpass.getpass("New counter password: ")
        if len(password) < 8:
            print("Use at least 8 characters.", file=sys.stderr)
            return 2
        set_staff_password(club, password)
        print("Saved. The counter has to sign in again.")
        return 0

    port = args.port or venue.port
    host = args.host or ("127.0.0.1" if args.demo else "0.0.0.0")
    lan = [f"{address}:{port}" for address in _lan_addresses()]
    if args.demo:
        demo.fill(club)
        set_staff_password(club, "demo")
        here = lan[0] if host == "0.0.0.0" else f"localhost:{port}"
        print(f"\nDemo: made-up customers, nothing is saved.\n  Counter   http://{here}/counter   password: demo")
        print(f"  A seat    http://{here}/seat?as=12   member: demo / {demo.PASSWORD}\n")
    else:
        if not staff_password_is_set(club):
            letters = "abcdefghjkmnpqrstuvwxyz23456789"
            password = "-".join("".join(secrets.choice(letters) for _ in range(4)) for _ in range(3))
            set_staff_password(club, password)
            print(f"\nFirst start. The counter password is  {password}\nWrite it down: it is not shown again. Change it with: python -m pcbang password")
        print(f"\n{venue.name['en']} is open.")
        print(f"  Counter   {'  or  '.join(f'http://{a}' for a in lan)}   in the browser of an iPad or a PC")
        print(f"  Seats     {'  or  '.join(lan)}   in the app. On this PC: localhost:{port}\n")
    _stay_awake()
    # Short pings, so the counter sees within seconds that a seat PC has dropped out.
    uvicorn.run(create_app(club, demo=args.demo), host=host, port=port, log_level="warning",
                ws_ping_interval=5, ws_ping_timeout=10, timeout_graceful_shutdown=3)
    return 0


def _arguments() -> argparse.Namespace:
    p = argparse.ArgumentParser(prog="pcbang", description="PC bang server")
    p.add_argument("command", nargs="?", choices=["serve", "password"], default="serve", help="password: change the counter password")
    p.add_argument("--venue", type=Path, default=Path("venue.toml"), help="floor, prices, menu and games (default: venue.toml)")
    p.add_argument("--data", type=Path, default=Path("pcbang.db"), help="where sales and members are kept (default: pcbang.db)")
    p.add_argument("--host", help="address to listen on (default: every network card, or only this PC with --demo)")
    p.add_argument("--port", type=int)
    p.add_argument("--demo", action="store_true", help="try it out with made-up customers")
    return p.parse_args()


def _stay_awake() -> None:
    """A laptop falls asleep even while others play through it. This ends with the program."""
    if sys.platform == "win32":
        import ctypes

        continuous, system_required = 0x80000000, 0x00000001
        ctypes.windll.kernel32.SetThreadExecutionState(continuous | system_required)


def _lan_addresses() -> list[str]:
    """Where other PCs can reach this one, the likeliest first. There are several with several network
    cards, some of them virtual. A VPN's address is left out unless there is no other."""
    found = []
    # 192.0.2.1 stands for anywhere on the internet. The card that leads there comes first.
    for network in ("192.0.2.1", "192.168.255.255", "10.255.255.255", "172.31.255.255"):
        with suppress(OSError), socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            s.connect((network, 1))  # sends nothing, only picks the network card
            found.append(s.getsockname()[0])
    with suppress(OSError):
        found += socket.gethostbyname_ex(socket.gethostname())[2]
    return pick_lan(found)


def pick_lan(addresses: list[str]) -> list[str]:
    networks = [ip_network(n) for n in ("192.168.0.0/16", "10.0.0.0/8", "172.16.0.0/12")]
    others = [a for a in dict.fromkeys(addresses) if not ip_address(a).is_loopback]
    lan = [a for a in others if any(ip_address(a) in n for n in networks)]
    return lan or others or ["127.0.0.1"]


if __name__ == "__main__":
    sys.exit(main())
