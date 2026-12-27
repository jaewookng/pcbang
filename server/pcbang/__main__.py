"""Start the server: python -m pcbang"""

from __future__ import annotations

import argparse
import getpass
import os
import socket
import sys
from contextlib import suppress
from ipaddress import ip_address, ip_network
from pathlib import Path

import uvicorn

from . import db, demo
from .auth import hash_password, letters
from .house import House
from .web import LONGEST, create_app

PORT = 8787


def main() -> int:
    args = _arguments()
    # An old Windows console cannot print every name, and a redirected one would hold the setup code back.
    sys.stdout.reconfigure(errors="replace", line_buffering=True)
    house = House(db.connect(":memory:" if args.demo else str(args.data)))
    if args.command == "password":
        return _new_password(house, args.name)

    if args.setup:
        code = args.setup.read_text("utf-8").strip()
    else:
        code = os.environ.get("PCBANG_SETUP_CODE") or house.setting("setup_code", lambda: letters(8))
    addresses = [f"http://{a}:{args.port}" for a in ([args.host] if args.host else _lan_addresses())]
    if args.demo:
        demo.fill(house)
        print(f"\nDemo: a made-up family, and nothing is saved.\n  http://localhost:{args.port}   name: demo   password: {demo.PASSWORD}\n")
    elif not args.home:
        print("\nPC Bang's counter is open." + ("" if args.proxy else f"\n  {'  or  '.join(addresses)}"))
        if not house.claimed:
            print(f"Nobody has set it up yet. The page asks for this code: {code}\n")
    app = create_app(house, code, home=args.home, addresses=_counter_addresses(args.port) if args.home else None, demo=demo if args.demo else None)
    uvicorn.run(
        app, host=args.host or ("127.0.0.1" if args.demo else "0.0.0.0"), port=args.port, log_level="warning", server_header=False,
        # A proxy says who is asking and whether that was encrypted. With --proxy nobody else can get here. Without it,
        # only one on this computer is believed, such as Tailscale's.
        proxy_headers=True, forwarded_allow_ips="*" if args.proxy else "127.0.0.1",
        # Compression would take more memory for each PC than all the rest.
        ws_per_message_deflate=False, ws_max_size=2 * LONGEST, ws_ping_interval=20, ws_ping_timeout=20, timeout_graceful_shutdown=3,
    )
    return 0


def _arguments() -> argparse.Namespace:
    p = argparse.ArgumentParser(prog="pcbang", description="The counter of PC Bang: families, their PCs and the time to play")
    p.add_argument("command", nargs="?", choices=["serve", "password"], default="serve", help="password: give an adult a new password")
    p.add_argument("name", nargs="?", help="whose password")
    p.add_argument("--data", type=Path, default=Path("pcbang.db"), help="the file that everything is kept in (default: pcbang.db)")
    p.add_argument("--host", help="address to listen on (default: every network card, or only this PC with --demo)")
    p.add_argument("--port", type=int, default=int(os.environ.get("PORT", PORT)))
    p.add_argument("--proxy", action="store_true", help="it is only reachable through a proxy that takes care of the encryption")
    p.add_argument("--setup", type=Path, metavar="FILE", help="has the code that the first adult needs")
    kind = p.add_mutually_exclusive_group()
    kind.add_argument("--demo", action="store_true", help="try it out with a made-up family")
    kind.add_argument("--home", action="store_true", help="it runs on one of the PCs, for one family")
    return p.parse_args()


def _new_password(house: House, name: str | None) -> int:
    adult, _ = house.secret_of(name or "")
    if not adult:
        print("Whose? Give the name that they sign in with: python -m pcbang password NAME", file=sys.stderr)
        return 2
    password = getpass.getpass("New password: ") if sys.stdin.isatty() else sys.stdin.buffer.readline().decode().rstrip("\r\n")
    if len(password) < 8:
        print("Use at least 8 characters.", file=sys.stderr)
        return 2
    house.set_password(adult.id, hash_password(password))
    print("Saved. They have to sign in again everywhere.")
    return 0


def _counter_addresses(port: int):
    return lambda: [f"http://{a}:{port}" for a in _lan_addresses() if a != "127.0.0.1"]


def _lan_addresses() -> list[str]:
    """Where other devices can reach this PC, the likeliest first. There are several with several network cards, some
    of them virtual."""
    found = []
    # 192.0.2.1 stands for anywhere on the internet. The card that leads there comes first. The last one is Tailscale
    # itself, if this PC has it.
    for network in ("192.0.2.1", "192.168.255.255", "10.255.255.255", "172.31.255.255", "100.100.100.100"):
        with suppress(OSError), socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            s.connect((network, 1))  # sends nothing, only picks the network card
            found.append(s.getsockname()[0])
    with suppress(OSError):
        found += socket.gethostbyname_ex(socket.gethostname())[2]
    return pick_lan(found)


def pick_lan(addresses: list[str]) -> list[str]:
    """The first one always counts. The rest only counts if it looks like a home network or like Tailscale, which joins
    devices on different networks with addresses that begin with 100."""
    networks = [ip_network(n) for n in ("192.168.0.0/16", "10.0.0.0/8", "172.16.0.0/12", "100.64.0.0/10")]
    usable = [a for a in dict.fromkeys(addresses) if not ip_address(a).is_loopback and not ip_address(a).is_link_local]
    lan = [a for a in usable if any(ip_address(a) in n for n in networks)]
    return list(dict.fromkeys(usable[:1] + lan)) or ["127.0.0.1"]


if __name__ == "__main__":
    sys.exit(main())
