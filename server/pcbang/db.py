"""The SQLite file: one connection, used from the server's single event loop."""

from __future__ import annotations

import sqlite3

SCHEMA = """
CREATE TABLE IF NOT EXISTS accounts (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('member', 'guest')),
  login TEXT NOT NULL UNIQUE,            -- a member's ID, or the code on a guest's ticket
  name TEXT NOT NULL,
  secret TEXT,                           -- password hash; a guest signs in with the code alone
  balance INTEGER NOT NULL DEFAULT 0 CHECK (balance >= 0),  -- seconds of prepaid time
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS sessions (
  id INTEGER PRIMARY KEY,
  seat INTEGER NOT NULL,
  account INTEGER NOT NULL REFERENCES accounts(id),
  mode TEXT NOT NULL CHECK (mode IN ('prepaid', 'postpaid')),
  -- active: clock running. paused: stopped by staff. expired: out of time, seat held for a top-up.
  -- settling: customer is done and owes money. ended: over.
  state TEXT NOT NULL CHECK (state IN ('active', 'paused', 'expired', 'settling', 'ended')),
  away INTEGER NOT NULL DEFAULT 0,       -- screen locked by the customer, clock still running
  per_hour INTEGER NOT NULL,             -- postpaid price of the seat the session is on now
  started_at INTEGER NOT NULL,
  clock_from INTEGER,                    -- when the running clock was last started; NULL if stopped
  used INTEGER NOT NULL DEFAULT 0,       -- seconds used before clock_from
  value INTEGER NOT NULL DEFAULT 0,      -- those seconds times the price per hour they were played at
  expired_at INTEGER,
  ended_at INTEGER,
  held INTEGER NOT NULL DEFAULT 0        -- paused because the PC went silent, until it is back
);
CREATE UNIQUE INDEX IF NOT EXISTS one_session_per_seat ON sessions(seat) WHERE ended_at IS NULL;
CREATE UNIQUE INDEX IF NOT EXISTS one_session_per_account ON sessions(account) WHERE ended_at IS NULL;
CREATE TABLE IF NOT EXISTS orders (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('food', 'time')),
  seat INTEGER NOT NULL,
  account INTEGER REFERENCES accounts(id),   -- NULL: time for a guest who has no ticket yet
  session INTEGER REFERENCES sessions(id),
  state TEXT NOT NULL CHECK (state IN ('new', 'preparing', 'served', 'cancelled')),
  method TEXT NOT NULL CHECK (method IN ('cash', 'card')),  -- how the customer wants to pay
  tender INTEGER,                        -- the note they will hand over, so staff can bring change
  note TEXT NOT NULL DEFAULT '',
  total INTEGER NOT NULL,
  minutes INTEGER NOT NULL DEFAULT 0,
  paid_at INTEGER,
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS open_orders ON orders(state, paid_at);
CREATE TABLE IF NOT EXISTS order_lines (
  order_id INTEGER NOT NULL REFERENCES orders(id),
  item TEXT NOT NULL,
  name_en TEXT NOT NULL,
  name_ko TEXT NOT NULL,
  price INTEGER NOT NULL,
  qty INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS lines_of_order ON order_lines(order_id);
-- Money taken. Rows are never edited: a void is a new row with the opposite amount.
CREATE TABLE IF NOT EXISTS payments (
  id INTEGER PRIMARY KEY,
  at INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('time', 'food', 'postpaid')),
  method TEXT NOT NULL CHECK (method IN ('cash', 'card', 'free')),
  amount INTEGER NOT NULL,
  minutes INTEGER NOT NULL DEFAULT 0,
  seat INTEGER,
  account INTEGER REFERENCES accounts(id),
  order_id INTEGER REFERENCES orders(id),
  voids INTEGER UNIQUE REFERENCES payments(id)
);
CREATE INDEX IF NOT EXISTS payments_by_time ON payments(at);
CREATE TABLE IF NOT EXISTS messages (
  id INTEGER PRIMARY KEY,
  seat INTEGER NOT NULL,
  session INTEGER REFERENCES sessions(id),
  at INTEGER NOT NULL,
  sender TEXT NOT NULL CHECK (sender IN ('seat', 'counter')),
  kind TEXT NOT NULL CHECK (kind IN ('text', 'call')),
  body TEXT NOT NULL DEFAULT '',
  seen INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS messages_by_seat ON messages(seat, id);
CREATE TABLE IF NOT EXISTS sold_out (item TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS tokens (
  hash TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('staff', 'seat')),
  seat INTEGER,
  expires_at INTEGER
);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
-- Other PCs that the counter let in as seats.
CREATE TABLE IF NOT EXISTS pcs (
  seat INTEGER PRIMARY KEY,
  name TEXT NOT NULL,                    -- what Windows calls the PC
  hash TEXT NOT NULL UNIQUE,             -- of the key that the PC made up and shows with everything it asks
  since INTEGER NOT NULL
);
-- What the monitor saw. It forgets after two weeks.
CREATE TABLE IF NOT EXISTS spans (
  id INTEGER PRIMARY KEY,
  seat INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('on', 'game', 'still')),  -- still: nobody uses mouse or keyboard
  game TEXT NOT NULL DEFAULT '',
  name TEXT NOT NULL DEFAULT '',
  started_at INTEGER NOT NULL,
  ended_at INTEGER NOT NULL              -- or when it was last seen
);
CREATE INDEX IF NOT EXISTS spans_by_end ON spans(ended_at);
CREATE TABLE IF NOT EXISTS events (
  id INTEGER PRIMARY KEY,
  seat INTEGER NOT NULL,
  at INTEGER NOT NULL,
  kind TEXT NOT NULL,
  detail TEXT NOT NULL DEFAULT '{}'      -- JSON
);
CREATE INDEX IF NOT EXISTS events_by_time ON events(at);
"""


def connect(path: str) -> sqlite3.Connection:
    # check_same_thread is off because the test client opens the app from another thread; the
    # server itself only ever touches the connection from its event loop.
    db = sqlite3.connect(path, isolation_level=None, check_same_thread=False)
    db.row_factory = sqlite3.Row
    db.execute("PRAGMA journal_mode = WAL")
    db.execute("PRAGMA synchronous = FULL")  # a PC that crashes loses nothing that was already on a screen
    db.execute("PRAGMA foreign_keys = ON")
    db.executescript(SCHEMA)
    if not any(column["name"] == "held" for column in db.execute("PRAGMA table_info(sessions)")):  # from before version 0.4.0
        db.execute("ALTER TABLE sessions ADD COLUMN held INTEGER NOT NULL DEFAULT 0")
    return db
