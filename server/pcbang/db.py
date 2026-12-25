"""The SQLite file: one connection, used from the server's single event loop."""

from __future__ import annotations

import sqlite3

SCHEMA = """
CREATE TABLE IF NOT EXISTS accounts (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('member', 'guest')),
  login TEXT NOT NULL UNIQUE,            -- a member's ID, or a guest's ticket number
  name TEXT NOT NULL,
  secret TEXT,                           -- password hash; a guest signs in with the ticket alone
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
  ended_at INTEGER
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
CREATE TABLE IF NOT EXISTS seats (
  id INTEGER PRIMARY KEY,
  hostname TEXT, mac TEXT, version TEXT,
  games TEXT NOT NULL DEFAULT '[]'       -- ids of the games found on this PC
);
CREATE TABLE IF NOT EXISTS sold_out (item TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS tokens (
  hash TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('staff', 'seat')),
  seat INTEGER,
  expires_at INTEGER
);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
"""


def connect(path: str) -> sqlite3.Connection:
    # check_same_thread is off because the test client opens the app from another thread; the
    # server itself only ever touches the connection from its event loop.
    db = sqlite3.connect(path, isolation_level=None, check_same_thread=False)
    db.row_factory = sqlite3.Row
    db.execute("PRAGMA journal_mode = WAL")
    db.execute("PRAGMA synchronous = NORMAL")
    db.execute("PRAGMA foreign_keys = ON")
    db.executescript(SCHEMA)
    return db
