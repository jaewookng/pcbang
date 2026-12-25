import { clock } from './line.svelte'
import type { Session } from './types'

const LOW = 10 * 60

/** Seconds left on a prepaid session right now. */
export function leftOf(s: Session): number {
  return s.ends_at !== null ? Math.max(0, s.ends_at - clock.now) : (s.left ?? 0)
}

export function playedOf(s: Session): number {
  return s.used + (s.clock_from !== null ? Math.max(0, clock.now - s.clock_from) : 0)
}

export function shareOf(s: Session): number {
  const left = leftOf(s)
  return left / Math.max(1, left + playedOf(s))
}

export function toneOf(s: Session): 'plain' | 'low' | 'over' {
  if (s.state === 'expired') return 'over'
  return s.mode === 'prepaid' && s.state === 'active' && leftOf(s) <= LOW ? 'low' : 'plain'
}
