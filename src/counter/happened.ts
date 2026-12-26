// The day at a seat, in sentences.
import { Ban, BellRing, Gamepad2, LogIn, LogOut, Moon, OctagonAlert, Power, Square, Timer, TriangleAlert, Utensils, Waves, Wifi, WifiOff } from '@lucide/svelte'
import { duration } from '../lib/format'
import { pick, t } from '../lib/i18n.svelte'
import { gameName } from '../lib/names'
import { stopName } from '../lib/stopcodes'
import type { Happening, Story, Venue } from '../lib/types'

export type Entry = {
  at: number
  seat: number
  icon: typeof Ban
  text: string
  /** It interrupted something, so it gets a mark of its own on the timeline. The higher, the more it matters. */
  mark: number
  bad?: true
}
type Told = Omit<Entry, 'at' | 'seat'>

const minutes = (from: number, to: number) => duration(Math.max(1, Math.round((to - from) / 60)))

export function entriesOf({ seat, spans, events }: Story['seats'][number], venue: Venue): Entry[] {
  const out: Entry[] = []
  for (const { kind, game, name, from, to } of spans) {
    const time = to === null ? '' : minutes(from, to)
    if (kind === 'game') {
      const words = { game: gameName({ id: game, name }, venue), time }
      out.push({ at: from, seat, icon: Gamepad2, text: t(time ? 'log_game' : 'log_game_now', words), mark: 0 })
    } else if (kind === 'still') {
      out.push({ at: from, seat, icon: Waves, text: t(time ? 'log_still' : 'log_still_now', { time }), mark: 0 })
    } else if (kind === 'on' && !events.some((e) => e.kind === 'back' && Math.abs(e.at - from) < 10)) {
      out.push({ at: from, seat, icon: Power, text: t('log_on'), mark: 0 })
    }
  }
  for (const event of events) {
    const told = tell(event, venue)
    if (told) out.push({ at: event.at, seat, ...told })
  }
  return out.sort((a, b) => a.at - b.at)
}

function tell(event: Happening, venue: Venue): Told | undefined {
  switch (event.kind) {
    case 'sat':
      return { icon: LogIn, text: t('log_sat'), mark: 0 }
    case 'left':
      return { icon: LogOut, text: t('log_left'), mark: 0 }
    case 'order':
      return { icon: Utensils, text: t('log_order', { items: event.items.map((i) => pick(i.name) + (i.qty > 1 ? ` × ${i.qty}` : '')).join(', ') }), mark: 2 }
    case 'call':
      return { icon: BellRing, text: t('staff_called'), mark: 3 }
    case 'stopped':
      return { icon: Ban, text: t(event.why === 'no_code' ? 'log_stopped_no_code' : 'log_stopped_elsewhere', { game: gameName(event.game, venue) }), mark: 4 }
    case 'stuck':
      return { icon: TriangleAlert, text: t('log_stuck', { game: gameName(event.game, venue) }), mark: 5 }
    case 'closed':
      return { icon: Square, text: t('log_closed', { game: gameName(event.game, venue) }), mark: 1 }
    case 'gone':
      return { icon: WifiOff, text: t('log_gone'), mark: 6, bad: true }
    case 'back':
      return { icon: Wifi, text: t('log_back', { time: minutes(event.since, event.at) }), mark: 0 }
    case 'bye':
      return { icon: event.why === 'asleep' ? Moon : Power, text: t(`log_bye_${event.why}`), mark: 0 }
    case 'crash':
      return { icon: OctagonAlert, text: event.code ? `${t('blue_screen')}: ${stopName(event.code)}` : t('power_loss'), mark: 7, bad: true }
    case 'long':
    case 'food':
      return { icon: Timer, text: t(`log_reminder_${event.kind}`, { time: duration(event.minutes) }), mark: 1 }
  }
}
