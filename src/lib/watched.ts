// What a PC tells about itself, in words. The seat shows the same ones as the counter.
import { duration, timeOfDay } from './format'
import { t } from './i18n.svelte'
import { gameName } from './names'
import type { Venue, Watched } from './types'

const STILL = 3 * 60 // as on the server

export type Tone = 'live' | 'quiet' | 'lost'

export const minutesSince = (at: number, now: number) => Math.max(0, Math.floor((now - at) / 60))

const lasting = (at: number, now: number) => (minutesSince(at, now) ? t('for_time', { time: duration(minutesSince(at, now)) }) : t('just_now'))

export function stateOf(pc: Watched, venue: Venue | undefined, now: number): { title: string; more: string; tone: Tone } {
  if (!pc.heard_at) return { title: t('not_heard_yet'), more: '', tone: 'quiet' }
  if (!pc.online) {
    const more = t('last_heard', { time: timeOfDay(pc.heard_at) })
    return pc.gone ? { title: t(`gone_${pc.gone}`), more, tone: 'quiet' } : { title: t('no_signal'), more, tone: 'lost' }
  }
  const still = now - pc.used_at! >= STILL
  const game = pc.games.at(-1)
  if (game) {
    const name = gameName(game, venue)
    return still
      ? { title: t('game_without_anybody', { game: name }), more: lasting(pc.used_at!, now), tone: 'quiet' }
      : { title: t('playing_game', { game: name }), more: lasting(game.since, now), tone: 'live' }
  }
  return still ? { title: t('nobody_there'), more: lasting(pc.used_at!, now), tone: 'quiet' } : { title: t('at_the_pc'), more: '', tone: 'live' }
}

/** How busy mouse and keyboard were, 0 to 10. */
export const busyness = (level: number) => t(level === 0 ? 'wave_still' : level <= 3 ? 'wave_calm' : level <= 7 ? 'wave_busy' : 'wave_wild')
