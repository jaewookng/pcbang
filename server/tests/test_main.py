import pytest

from pcbang.__main__ import pick_lan


@pytest.mark.parametrize(
    "found, printed",
    [
        (["192.168.0.10", "192.168.0.10"], ["192.168.0.10"]),
        (["100.100.1.2", "192.168.0.10", "127.0.0.1"], ["192.168.0.10"]),  # a VPN beside the LAN
        (["10.0.0.5", "172.20.0.1", "10.0.0.5"], ["10.0.0.5", "172.20.0.1"]),  # a virtual network beside it
        (["100.100.1.2", "127.0.0.1"], ["100.100.1.2"]),
        (["127.0.0.1"], ["127.0.0.1"]),
        ([], ["127.0.0.1"]),
    ],
)
def test_the_address_for_seats(found, printed):
    assert pick_lan(found) == printed
