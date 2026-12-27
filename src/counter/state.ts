// What goes on at a seat, in words.
import { duration, lately } from '../lib/format'
import { t } from '../lib/i18n.svelte'
import { gameName } from '../lib/signs'
import type { Pc, Seat } from '../lib/types'

const NOBODY = 600 // seconds without a touch, as in the guard

/** `live`: somebody plays. `lost`: the PC fell silent without a word, which an adult may want to look into. */
export type Tone = 'live' | 'quiet' | 'off' | 'lost'

const lasting = (since: number, now: number) => {
  const minutes = Math.floor((now - since) / 60)
  return minutes > 0 ? duration(minutes) : t('just_now')
}

export function stateOf(seat: Seat, pc: Pc | undefined, now: number): { text: string; tone: Tone } {
  if (!seat.joined_at) return { text: t('not_joined'), tone: 'off' }
  if (!pc?.online) {
    const since = Math.max(pc?.heard_at ?? 0, seat.seen_at ?? 0)
    const time = lately(since, now)
    return pc?.gone ? { text: t(`gone_${pc.gone}`, { time }), tone: 'off' } : { text: t('gone_silent', { time }), tone: 'lost' }
  }
  const game = pc.games?.at(-1)
  if (pc.locked) return { text: t('screen_locked'), tone: 'quiet' }
  if (game) return { text: t('plays', { game: gameName(game), time: lasting(game.since, now) }), tone: 'live' }
  if ((pc.idle ?? 0) >= NOBODY) return { text: t('nobody_there'), tone: 'quiet' }
  return { text: t('no_game_open'), tone: 'quiet' }
}
