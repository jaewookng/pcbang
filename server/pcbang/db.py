"""The SQLite file: one connection, used from the server's single event loop."""

from __future__ import annotations

import sqlite3

# Whatever belongs to a family goes with it when the family is deleted.
SCHEMA = """
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS families (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  zone TEXT NOT NULL,                    -- such as Europe/Berlin
  language TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS adults (
  id INTEGER PRIMARY KEY,
  family INTEGER NOT NULL REFERENCES families(id) ON DELETE CASCADE,
  login TEXT NOT NULL UNIQUE COLLATE NOCASE,
  secret TEXT NOT NULL,                  -- password hash
  owner INTEGER NOT NULL DEFAULT 0,      -- runs this server, and may invite other families
  created_at INTEGER NOT NULL,
  seen_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS adults_of_family ON adults(family);
CREATE TABLE IF NOT EXISTS tokens (
  hash TEXT PRIMARY KEY,
  adult INTEGER NOT NULL REFERENCES adults(id) ON DELETE CASCADE,
  expires_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS tokens_of_adult ON tokens(adult);
CREATE TABLE IF NOT EXISTS invites (
  hash TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('family', 'adult', 'password')),
  family INTEGER REFERENCES families(id) ON DELETE CASCADE,  -- NULL: a new one
  adult INTEGER REFERENCES adults(id) ON DELETE CASCADE,     -- whose password it changes
  expires_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS seats (
  id INTEGER PRIMARY KEY,
  family INTEGER NOT NULL REFERENCES families(id) ON DELETE CASCADE,
  number INTEGER NOT NULL,
  name TEXT NOT NULL,                    -- of whoever plays there
  pc TEXT NOT NULL DEFAULT '',           -- what Windows calls the PC
  version TEXT NOT NULL DEFAULT '',
  key TEXT UNIQUE,                       -- hash of what the PC shows; NULL until one has joined
  joined_at INTEGER,
  seen_at INTEGER,
  heard INTEGER NOT NULL DEFAULT 0,      -- the number of the last event that came from the PC
  code TEXT UNIQUE,                      -- hash of what a PC joins with
  code_until INTEGER,
  release TEXT NOT NULL,                 -- lets the PC go without the server
  limits INTEGER NOT NULL DEFAULT 1,
  week TEXT NOT NULL,                    -- JSON: from Monday on {minutes, from, to}
  stopped_until INTEGER NOT NULL DEFAULT 0,
  late_until INTEGER NOT NULL DEFAULT 0, -- time that an adult gave counts outside of the hours as well
  rules TEXT NOT NULL DEFAULT '{}',      -- JSON: game -> free or never
  own TEXT NOT NULL DEFAULT '[]',        -- JSON: programs that an adult calls games: {file, name}
  found TEXT NOT NULL DEFAULT '[]',      -- JSON: the games on the PC: {id, name}
  UNIQUE (family, number)
);
-- Keys of PCs that were let go while they were away. They hear of it when they are back.
CREATE TABLE IF NOT EXISTS let_go (key TEXT PRIMARY KEY, at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS days (
  seat INTEGER NOT NULL REFERENCES seats(id) ON DELETE CASCADE,
  day TEXT NOT NULL,                     -- such as 2027-01-31
  used INTEGER NOT NULL DEFAULT 0,       -- seconds, as the PC counted them
  extra INTEGER NOT NULL DEFAULT 0,      -- seconds that an adult or a code gave
  allow INTEGER,                         -- seconds that the day had, kept once it is over
  PRIMARY KEY (seat, day)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS codes (
  id INTEGER PRIMARY KEY,
  seat INTEGER NOT NULL REFERENCES seats(id) ON DELETE CASCADE,
  code TEXT NOT NULL,
  minutes INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  UNIQUE (seat, code)
);
CREATE TABLE IF NOT EXISTS asks (
  id INTEGER PRIMARY KEY,
  seat INTEGER NOT NULL REFERENCES seats(id) ON DELETE CASCADE,
  minutes INTEGER NOT NULL,
  note TEXT NOT NULL,
  at INTEGER NOT NULL,
  answer INTEGER,                        -- minutes, 0 for a no
  answered_at INTEGER
);
CREATE INDEX IF NOT EXISTS asks_of_seat ON asks(seat, id);
CREATE TABLE IF NOT EXISTS snacks (
  id INTEGER PRIMARY KEY,
  family INTEGER NOT NULL REFERENCES families(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  gone INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS snacks_of_family ON snacks(family);
CREATE TABLE IF NOT EXISTS orders (
  id INTEGER PRIMARY KEY,
  seat INTEGER NOT NULL REFERENCES seats(id) ON DELETE CASCADE,
  state TEXT NOT NULL CHECK (state IN ('new', 'coming', 'served', 'cancelled')),
  items TEXT NOT NULL,                   -- JSON: {name, count}
  note TEXT NOT NULL,
  at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS orders_of_seat ON orders(seat, id);
CREATE TABLE IF NOT EXISTS messages (
  id INTEGER PRIMARY KEY,
  seat INTEGER NOT NULL REFERENCES seats(id) ON DELETE CASCADE,
  at INTEGER NOT NULL,
  sender TEXT NOT NULL,                  -- empty: the seat. Otherwise the name of the adult
  kind TEXT NOT NULL CHECK (kind IN ('text', 'call')),
  body TEXT NOT NULL,
  seen INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS messages_of_seat ON messages(seat, id);
-- What lasted: the PC was on, a game was open.
CREATE TABLE IF NOT EXISTS spans (
  id INTEGER PRIMARY KEY,
  seat INTEGER NOT NULL REFERENCES seats(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('on', 'game')),
  game TEXT NOT NULL,
  name TEXT NOT NULL,
  started_at INTEGER NOT NULL,
  ended_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS spans_of_seat ON spans(seat, ended_at);
CREATE TABLE IF NOT EXISTS events (
  id INTEGER PRIMARY KEY,
  seat INTEGER NOT NULL REFERENCES seats(id) ON DELETE CASCADE,
  at INTEGER NOT NULL,
  kind TEXT NOT NULL,
  detail TEXT NOT NULL                   -- JSON
);
CREATE INDEX IF NOT EXISTS events_of_seat ON events(seat, at);
"""


def connect(path: str) -> sqlite3.Connection:
    # check_same_thread is off because the test client opens the app from another thread. The server itself only ever
    # touches the connection from its event loop.
    db = sqlite3.connect(path, isolation_level=None, check_same_thread=False)
    db.row_factory = sqlite3.Row
    db.execute("PRAGMA journal_mode = WAL")
    db.execute("PRAGMA synchronous = NORMAL")  # a power cut may take the last moments, and the PCs say those again
    db.execute("PRAGMA foreign_keys = ON")
    db.executescript(SCHEMA)
    return db
