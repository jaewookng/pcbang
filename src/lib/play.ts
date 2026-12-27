// The same rules as in the guard's plan.rs, so that the counter shows what the PC does.
import type { Pc, Seat, Why } from './types'

export type Play = { can: 'free' } | { can: 'yes'; left: number; hours: boolean } | { can: 'no'; why: Why }

/** Whoever has counted more is right: the PC is ahead of what the server has written down. */
export const usedOf = (seat: Seat, pc: Pc | undefined) => Math.max(seat.today.used, pc?.used?.[seat.today.day] ?? 0)

export function playOf(seat: Seat, pc: Pc | undefined, now: number): Play {
  if (!seat.limits) return { can: 'free' }
  if (seat.stopped_until > now) return { can: 'no', why: 'stopped' }
  const { from, to, allow } = seat.today
  const left = Math.max(0, allow - usedOf(seat, pc))
  if (!left) return { can: 'no', why: 'time' }
  const late = Math.max(seat.late_until, now)
  const end = from <= late && now < to ? Math.max(late, to) : late
  if (end <= now) return { can: 'no', why: 'hours' }
  return { can: 'yes', left: Math.min(left, end - now), hours: end - now < left }
}
