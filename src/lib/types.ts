// What the counter and the guard say. Times are in seconds since 1970, unless a line says otherwise.

/** How an adult treats a game: it uses up time, is always allowed, or never. */
export type Treat = 'time' | 'free' | 'never'
/** Why a game may not be open. */
export type Why = 'elsewhere' | 'time' | 'hours' | 'stopped' | 'never' | 'no_plan'

export type Named = { id: string; name: string }
export type Open = Named & { since: number; counts: boolean }
/** From five in the morning to five in the next. Games may be open from `from` to `to`, for `allow` seconds altogether. */
export type Today = { day: string; start: number; end: number; from: number; to: number; allow: number; used: number }
/** For a day of the week, in minutes: how long, and between which times after midnight. */
export type Hours = { minutes: number; from: number; to: number }

export type Snack = { id: number; name: string; gone: boolean }
export type Order = { id: number; seat: number; state: 'new' | 'coming' | 'served' | 'cancelled'; items: { name: string; count: number }[]; note: string; at: number }
/** `sender` is the adult, or empty for whoever sits at the seat. */
export type Message = { id: number; at: number; sender: string; kind: 'text' | 'call'; body: string; seen: boolean }
export type Ask = { id: number; seat: number; minutes: number; note: string; at: number }
export type Code = { id: number; code: string; minutes: number; at: number }

export type Seat = {
  number: number
  name: string
  pc: string
  version: string
  joined_at: number | null
  seen_at: number | null
  limits: boolean
  /** From Monday on. */
  week: Hours[]
  stopped_until: number
  late_until: number
  today: Today
  rules: Record<string, Treat>
  own: { file: string; name: string }[]
  found: Named[]
  codes: Code[]
  messages: Message[]
  unread: number
  release: string
}

export type Adult = { id: number; login: string; owner: boolean }
export type House = {
  family: { name: string; zone: string; language: 'en' | 'ko' }
  adults: Adult[]
  snacks: Snack[]
  day: string
  start: number
  end: number
  seats: Seat[]
  asks: Ask[]
  orders: Order[]
  /** Goes up whenever a story has something new. */
  page: number
  addresses: string[]
}

/** What goes on at a PC right now. A PC that has not said anything yet has none of the lower part. */
export type Pc = {
  online: boolean
  gone: 'off' | 'asleep' | 'stopped' | 'released' | null
  heard_at: number
  trace: number[]
  idle?: number | null
  level?: number
  games?: Open[]
  used?: Record<string, number>
  closing?: number | null
  cpu?: number | null
  memory?: number | null
  battery?: number | null
  plugged?: boolean | null
  admin?: boolean
  window?: boolean
  locked?: boolean
}

export type Alert = {
  kind: 'ask' | 'order' | 'call' | 'message' | 'blocked' | 'stuck' | 'gap' | 'crash' | 'guessing' | 'code' | 'released'
  seat: number
  name: string
  minutes?: number
  body?: string
  game?: Named
  why?: Why
  code?: number
}

export type Span = Named & { kind: 'on' | 'game'; from: number; to: number }
export type Crash = { at: number; code: number; driver: string }
export type Happening = { at: number } & (
  | { kind: 'joined' | 'guessing' | 'ask' | 'call' | 'released' }
  | { kind: 'given'; minutes: number; by: string }
  | { kind: 'stopped' | 'resumed' | 'declined'; by: string }
  | { kind: 'limits'; on: boolean; by: string }
  | { kind: 'code'; minutes: number }
  | { kind: 'order'; items: Order['items'] }
  | { kind: 'gap'; since: number }
  | { kind: 'blocked' | 'closed' | 'stuck'; game: Named; why: Why }
)
export type Story = { day: string; start: number; end: number; used: number; spans: Span[]; events: Happening[]; crashes: Crash[] }
export type Past = { day: string; used: number; allow: number | null }

export type Ping = { version: string; home: boolean; claimed: boolean; demo: boolean }
export type Me = { id: number; login: string; owner: boolean; home: boolean }
export type Family = { id: number; name: string; mine: boolean; since: number; adults: { id: number; login: string; seen_at: number }[]; seats: number; seen_at: number | null }

/** All that the guard shows of itself in the window on its PC. */
export type Face = {
  now: number
  version: string
  pc: string
  /** It belongs to nobody so far. */
  mine: boolean
  counter: { at: string; home: boolean } | null
  online: boolean
  trouble: string
  watched: boolean
  seat: number
  name: string
  family: string
  language: 'en' | 'ko' | ''
  limits: boolean
  stopped_until: number
  late_until: number
  play: 'free' | 'yes' | 'no'
  why: Why | null
  /** Seconds, and whether they end because it gets late. */
  left: number | null
  hours: boolean
  day: Today | null
  next: Today | null
  games: Open[]
  /** Seconds until the open games end. */
  closing: number | null
  wall: (Named & { game: boolean; treat: Treat })[]
  view: {
    snacks?: Snack[]
    ask?: { id: number; minutes: number; at: number; answer: number | null; answered_at: number | null } | null
    orders?: Order[]
    messages?: Message[]
    addresses?: string[]
  }
  admin: boolean
}
