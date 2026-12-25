"""Passwords, tokens and a brake on guessing."""

from __future__ import annotations

import hashlib
import hmac
import secrets


def hash_password(password: str) -> str:
    salt = secrets.token_bytes(16)
    return f"{salt.hex()}${_scrypt(password, salt).hex()}"


def check_password(password: str, stored: str | None) -> bool:
    # An unknown login still costs one hash, so timing does not reveal which IDs exist.
    salt, _, digest = (stored or f"{'00' * 16}${'00' * 32}").partition("$")
    match = hmac.compare_digest(_scrypt(password, bytes.fromhex(salt)), bytes.fromhex(digest))
    return match and stored is not None


def _scrypt(password: str, salt: bytes) -> bytes:
    return hashlib.scrypt(password.encode(), salt=salt, n=2**14, r=8, p=1, dklen=32)


def new_token() -> tuple[str, str]:
    """A secret for the client and the hash the server keeps."""
    token = secrets.token_urlsafe(32)
    return token, hash_token(token)


def hash_token(token: str) -> str:
    return hashlib.sha256(token.encode()).hexdigest()


class Brake:
    """After `limit` wrong tries, a caller waits until `window` seconds have passed."""

    def __init__(self, now, limit: int = 5, window: int = 60):
        self.now, self.limit, self.window = now, limit, window
        self.misses: dict[str, list[int]] = {}

    def wait(self, who: str) -> int:
        recent = [t for t in self.misses.get(who, []) if self.now() - t < self.window]
        if recent:
            self.misses[who] = recent
        else:
            self.misses.pop(who, None)
        return self.window - (self.now() - recent[0]) if len(recent) >= self.limit else 0

    def miss(self, who: str) -> None:
        self.misses.setdefault(who, []).append(self.now())

    def clear(self, who: str) -> None:
        self.misses.pop(who, None)
