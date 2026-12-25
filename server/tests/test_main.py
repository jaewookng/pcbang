import subprocess
import sys

import pytest

from pcbang import db
from pcbang.__main__ import pick_lan
from pcbang.auth import check_password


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


@pytest.mark.parametrize("password", ["4821", "바둑이 1마리"])
def test_the_counter_password_can_be_set(tmp_path, password):
    assert run(tmp_path, "password", input=f"{password}\r\n".encode()).returncode == 0
    stored = db.connect(str(tmp_path / "pcbang.db")).execute("SELECT value FROM settings WHERE key = 'staff_password'").fetchone()
    assert check_password(password, stored["value"])


def test_what_does_not_work_is_said(tmp_path):
    short = run(tmp_path, "password", input=b"482\n")
    assert short.returncode == 2 and b"at least 4" in short.stderr
    nowhere = run(tmp_path, "--seat", "41")
    assert nowhere.returncode == 2 and b"no seat 41" in nowhere.stderr
