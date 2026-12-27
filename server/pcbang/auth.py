"""Passwords, tokens and a brake on guessing."""

from __future__ import annotations

import hashlib
import hmac
import secrets


def hash_password(password: str) -> str:
    salt = secrets.token_bytes(16)
    return f"{salt.hex()}${_scrypt(password, salt).hex()}"


def check_password(password: str, stored: str | None) -> bool:
    # An unknown name still costs one hash, so timing does not tell which names exist.
    salt, _, digest = (stored or f"{'00' * 16}${'00' * 32}").partition("$")
    match = hmac.compare_digest(_scrypt(password, bytes.fromhex(salt)), bytes.fromhex(digest))
    return match and stored is not None


def _scrypt(password: str, salt: bytes) -> bytes:
    return hashlib.scrypt(password.encode(), salt=salt, n=2**14, r=8, p=1, dklen=32)


def new_token() -> tuple[str, str]:
    """A secret for the other side, and the hash that the server keeps."""
    token = secrets.token_urlsafe(32)
    return token, hash_token(token)


def hash_token(token: str) -> str:
    return hashlib.sha256(token.encode()).hexdigest()


def digits(length: int) -> str:
    return f"{secrets.randbelow(10**length):0{length}}"


def letters(length: int) -> str:
    """To be typed from another screen, so without those that look alike. Eight of them take ages to guess."""
    return "".join(secrets.choice("ABCDEFGHJKMNPQRSTUVWXYZ23456789") for _ in range(length))


class Brake:
    """After `free` wrong tries each further one has to wait, twice as long every time. With four digits and an hour
    as the longest wait, somebody who guesses day and night gets about thirty tries a day."""

    def __init__(self, now, free: int = 5, first: int = 60, longest: int = 3600, forgets: int = 6 * 3600):
        self.now, self.free, self.first, self.longest, self.forgets = now, free, first, longest, forgets
        self.misses: dict[str, tuple[int, int]] = {}  # how many, and when the last one was

    def wait(self, who: str) -> int:
        """How many seconds until the next try."""
        count, at = self.misses.get(who, (0, 0))
        if count < self.free:
            return 0
        pause = min(self.longest, self.first * 2 ** min(count - self.free, 20))
        return max(0, at + pause - self.now())

    def miss(self, who: str) -> int:
        """Counts a wrong try, and returns how many there have been."""
        now = self.now()
        if len(self.misses) >= 10_000:
            self.misses = {w: m for w, m in self.misses.items() if now - m[1] < self.first}
        count, at = self.misses.get(who, (0, now))
        count = 1 if now - at > self.forgets else count + 1
        self.misses[who] = count, now
        return count

    def clear(self, who: str) -> None:
        self.misses.pop(who, None)
