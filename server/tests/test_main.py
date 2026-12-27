import json
import os
import socket
import subprocess
import sys
import time
import urllib.request
from contextlib import suppress

import pytest

from pcbang import db
from pcbang.__main__ import pick_lan
from pcbang.auth import check_password
from pcbang.house import House


@pytest.mark.parametrize(
    "found, printed",
    [
        (["192.168.0.10", "192.168.0.10"], ["192.168.0.10"]),
        (["192.168.0.10", "100.100.1.2", "127.0.0.1"], ["192.168.0.10", "100.100.1.2"]),  # Tailscale beside the LAN
        (["192.168.0.10", "203.0.113.5"], ["192.168.0.10"]),  # an address on the internet beside it
        (["10.5.0.2", "192.168.0.10"], ["10.5.0.2", "192.168.0.10"]),  # a VPN that everything goes through
        (["100.64.1.2", "172.20.0.1"], ["100.64.1.2", "172.20.0.1"]),  # a building's network, a virtual one beside it
        (["10.0.0.5", "172.20.0.1", "10.0.0.5"], ["10.0.0.5", "172.20.0.1"]),  # a virtual network beside it
        (["100.100.1.2", "127.0.0.1"], ["100.100.1.2"]),
        (["127.0.0.1", "169.254.3.4"], ["127.0.0.1"]),  # not connected to anything
        ([], ["127.0.0.1"]),
    ],
)
def test_the_address_for_seats(found, printed):
    assert pick_lan(found) == printed


def run(tmp_path, *args, **options):
    return subprocess.run([sys.executable, "-m", "pcbang", "--data", str(tmp_path / "pcbang.db"), *args], capture_output=True, timeout=30, **options)


@pytest.mark.parametrize("password", ["battery staple", "바둑이 1마리 강아지"])
def test_an_adult_gets_a_new_password(tmp_path, password):
    house = House(db.connect(str(tmp_path / "pcbang.db")))
    token = house.sign_in(house.new_family("Mina", "forgotten", "", "UTC", "en", owner=True))
    assert run(tmp_path, "password", "mina", input=f"{password}\r\n".encode()).returncode == 0
    assert check_password(password, house.secret_of("Mina")[1]) and house.signed_in(token) is None


def test_what_does_not_work_is_said(tmp_path):
    House(db.connect(str(tmp_path / "pcbang.db"))).new_family("Mina", "x", "", "UTC", "en", owner=True)
    short = run(tmp_path, "password", "Mina", input=b"4821\n")
    assert short.returncode == 2 and b"at least 8" in short.stderr
    nobody = run(tmp_path, "password", "Eve", input=b"battery staple\n")
    assert nobody.returncode == 2 and b"Whose?" in nobody.stderr


def test_it_starts_and_tells_how_to_set_it_up(tmp_path):
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = str(s.getsockname()[1])
    args = [sys.executable, "-m", "pcbang", "--data", str(tmp_path / "pcbang.db"), "--host", "127.0.0.1"]
    server = subprocess.Popen(args, stdout=subprocess.PIPE, text=True, env={**os.environ, "PORT": port, "PCBANG_SETUP_CODE": "CHOSEN"})
    try:
        assert any("The page asks for this code: CHOSEN" in line for line in server.stdout)
        for _ in range(50):
            with suppress(OSError):
                with urllib.request.urlopen(f"http://127.0.0.1:{port}/api/ping", timeout=2) as answer:
                    assert json.load(answer)["claimed"] is False
                    return
            time.sleep(0.1)
        raise AssertionError("no answer")
    finally:
        server.terminate()
        server.communicate(timeout=10)
