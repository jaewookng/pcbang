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
export type FloorView = { seats: FloorSeat[]; orders: Order[]; today: Totals }
export type Alert = { kind: 'order' | 'time' | 'call' | 'message' | 'expired' | 'settling' | 'offline'; seat: number }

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
