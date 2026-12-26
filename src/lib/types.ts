export type Words = { en: string; ko: string }
export type Method = 'cash' | 'card'

export type Package = { minutes: number; price: number }
export type Zone = { name: Words; seats: number[]; per_hour: number }
export type Game = { id: string; name: Words; sign: [string, string]; shape: 'plain' | 'wide' | 'tall'; kind: 'game' | 'app' }
export type Item = { id: string; name: Words; price: number }
export type Category = { category: Words; items: Item[] }
export type Fixture = 'counter' | 'kitchen' | 'door' | 'wc' | 'smoking'
export type Cell = { x: number; y: number; w: number; seat?: number; fixture?: Fixture }

export type Venue = {
  name: Words
  language: 'en' | 'ko'
  currency: string
  hold: number
  packages: Package[]
  plan: Cell[]
  columns: number
  rows: number
  zones: Zone[]
  notices: Words[]
  games: Game[]
  menu: Category[]
}

export type Session = {
  id: number
  mode: 'prepaid' | 'postpaid'
  state: 'active' | 'paused' | 'expired' | 'settling'
  away: boolean
  /** The clock stands still because the PC went silent. */
  held: boolean
  account: number
  guest: boolean
  name: string
  ticket: string | null
  started_at: number
  clock_from: number | null
  used: number
  ends_at: number | null
  left: number | null
  hold_until: number | null
  per_hour: number
  charge: number
  due: number
}

export type Order = {
  id: number
  kind: 'food' | 'time'
  seat: number
  state: 'new' | 'preparing' | 'served' | 'cancelled'
  method: Method
  tender: number | null
  note: string
  total: number
  minutes: number
  created_at: number
  paid: boolean
  name: string | null
  lines: { item: string; name: Words; price: number; qty: number }[]
}

export type Message = { id: number; at: number; sender: 'seat' | 'counter'; kind: 'text' | 'call'; body: string }
export type SeatView = { seat: number; session: Session | null; orders: Order[]; messages: Message[] }

export type FloorSeat = {
  id: number
  online: boolean
  session: Session | null
  /** Sold for this seat and not in use. */
  ticket: { code: string; account: number; left: number } | null
  unread: Pick<Message, 'id' | 'at' | 'kind' | 'body'>[]
  /** Not a PC but part of the scenery, with made-up customers. */
  for_show?: true
}
export type Totals = { day: string; total: number; time: number; food: number; cash: number; card: number; free_minutes: number }
/** Another PC that wants to be a seat, and which ones it can have, the best first. */
export type Knock = { id: number; name: string; seats: number[] }
export type FloorView = { seats: FloorSeat[]; orders: Order[]; today: Totals; knocks: Knock[] }

export type Gone = 'closed' | 'asleep' | 'off'
/** Why a game was closed: nobody had signed in, it was not opened in PC Bang, or the time was up. */
export type Why = 'no_code' | 'elsewhere' | 'time'
export type GameName = { id: string; name: string }

/** What a PC tells about itself. */
export type Watched = {
  seat: number
  name: string
  /** It runs the server. */
  host: boolean
  online: boolean
  gone: Gone | null
  version: string
  booted_at: number | null
  heard_at: number | null
  used_at: number | null
  /** How busy mouse and keyboard were, 0 to 10, every two seconds. */
  trace: number[]
  games: (GameName & { since: number })[]
  closing_at: number | null
  playing_from: number | null
  fed_at: number | null
  cpu: number | null
  memory: number | null
  battery: number | null
  plugged: boolean | null
  delay: number | null
}
/** Games only through PC Bang, and after how many minutes the counter rings. 0 is never. */
export type Rules = { games: boolean; away: number; long: number; food: number }
export type MonitorView = { pcs: Watched[]; rules: Rules; page: number }

export type Span = { kind: 'on' | 'game' | 'still' | 'session'; game: string; name: string; from: number; to: number | null }
export type Happening = { at: number } & (
  | { kind: 'sat' | 'left' | 'call' | 'gone' }
  | { kind: 'back'; since: number }
  | { kind: 'bye'; why: Gone }
  | { kind: 'order'; items: { name: Words; qty: number }[] }
  | { kind: 'stopped' | 'stuck' | 'closed'; game: GameName; why: Why }
  | { kind: 'away' | 'long' | 'food'; minutes: number }
  | { kind: 'crash'; code: number; driver: string }
)
export type Crash = { at: number; code: number; driver: string }
export type Story = { day: string; start: number; end: number; seats: { seat: number; spans: Span[]; events: Happening[]; crashes: Crash[] }[] }

export type Alert = { seat: number } & (
  | { kind: 'order' | 'time' | 'call' | 'message' | 'expired' | 'settling' | 'offline' }
  | { kind: 'knock'; name: string }
  | { kind: 'bye'; why: Gone }
  | { kind: 'crash'; code: number }
  | { kind: 'stopped' | 'stuck'; game: GameName; why: Why }
  | { kind: 'away' | 'long' | 'food'; minutes: number }
)

export type Member = { id: number; guest: boolean; login: string; name: string; left: number; seat: number | null; since: number }
export type Sale = {
  id: number
  at: number
  kind: 'time' | 'food' | 'postpaid'
  method: Method | 'free'
  amount: number
  minutes: number
  seat: number | null
  voids: number | null
  name: string | null
  guest: boolean
  voided: boolean
}
