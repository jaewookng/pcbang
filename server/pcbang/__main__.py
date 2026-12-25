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
    here = f"http://localhost:{port}"
    if args.demo:
        demo.fill(club)
        set_staff_password(club, "demo")
        print(f"\nDemo: made-up customers, nothing is saved.\n  Counter   {here}/counter   password: demo")
        print(f"  A seat    {here}/seat?as=12   member: demo / {demo.PASSWORD}\n")
    else:
        if not staff_password_is_set(club):
            letters = "abcdefghjkmnpqrstuvwxyz23456789"
            password = "-".join("".join(secrets.choice(letters) for _ in range(4)) for _ in range(3))
            set_staff_password(club, password)
            print(f"\nFirst start. The counter password is  {password}\nWrite it down: it is not shown again. Change it with: python -m pcbang password")
        seats = "  or  ".join(f"{address}:{port}" for address in _lan_addresses())
        print(f"\n{venue.name['en']} is open.\n  Counter   {here}/counter\n  Seats     {seats}\n")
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


def _lan_addresses() -> list[str]:
    """Where other PCs can reach this one. With several network cards there are several, and a VPN's
    address is left out unless there is no other."""
    found = set()
    with suppress(OSError):
        found.update(socket.gethostbyname_ex(socket.gethostname())[2])
    for network in ("192.168.255.255", "10.255.255.255", "172.31.255.255"):
        with suppress(OSError), socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            s.connect((network, 1))  # sends nothing, only picks the network card
            found.add(s.getsockname()[0])
    return pick_lan(found)


def pick_lan(addresses: set[str]) -> list[str]:
    lan = [ip_network(n) for n in ("192.168.0.0/16", "10.0.0.0/8", "172.16.0.0/12")]
    inside = [[a for a in sorted(addresses) if ip_address(a) in n] for n in lan]
    return sum(inside, []) or sorted(a for a in addresses if not ip_address(a).is_loopback) or ["127.0.0.1"]


if __name__ == "__main__":
    sys.exit(main())
