// A day at a seat, in sentences.
import { Ban, Check, ClockPlus, Gamepad2, Hand, KeyRound, Link, OctagonAlert, Phone, Play, Power, ShieldOff, Square, Ticket, TriangleAlert, Unlink, Utensils, X } from '@lucide/svelte'
import { duration, items, minutesOf } from '../lib/format'
import { t } from '../lib/i18n.svelte'
import { gameName } from '../lib/signs'
import { stopName } from '../lib/stopcodes'
import type { Happening, Story } from '../lib/types'

export type Entry = {
  at: number
  icon: typeof Ban
  text: string
  /** It interrupted something, so it gets a mark of its own on the timeline. The higher, the more it matters. */
  mark: number
  bad?: true
}

export function entriesOf(story: Story, name: string): Entry[] {
  const out: Entry[] = []
  for (const span of story.spans) {
    const time = duration(minutesOf(span.to - span.from))
    if (span.kind === 'game') out.push({ at: span.from, icon: Gamepad2, text: t('log_game', { game: gameName(span), time }), mark: 0 })
    else out.push({ at: span.from, icon: Power, text: t('log_on', { time }), mark: 0 })
  }
  for (const event of story.events) {
    const told = tell(event, name)
    if (told) out.push({ at: event.at, ...told })
  }
  for (const { at, code } of story.crashes) {
    if (at >= story.start && at < story.end) out.push({ at, icon: OctagonAlert, text: code ? `${t('blue_screen')}: ${stopName(code)}` : t('power_loss'), mark: 7, bad: true })
  }
  return out.sort((a, b) => a.at - b.at)
}

function tell(event: Happening, name: string): Omit<Entry, 'at'> | undefined {
  switch (event.kind) {
    case 'joined':
      return { icon: Link, text: t('log_joined'), mark: 0 }
    case 'released':
      return { icon: Unlink, text: t('log_released'), mark: 6, bad: true }
    case 'given': {
      const time = duration(Math.abs(event.minutes))
      return { icon: ClockPlus, text: t(event.minutes > 0 ? 'log_given' : 'log_taken', { by: event.by, time }), mark: 0 }
    }
    case 'stopped':
    case 'resumed':
      return { icon: event.kind === 'stopped' ? Hand : Play, text: t(`log_${event.kind}`, { by: event.by }), mark: 1 }
    case 'limits':
      return { icon: event.on ? Check : ShieldOff, text: t(event.on ? 'log_limits_on' : 'log_limits_off', { by: event.by }), mark: 0 }
    case 'code':
      return { icon: Ticket, text: t('log_code', { time: duration(event.minutes) }), mark: 0 }
    case 'guessing':
      return { icon: KeyRound, text: t('log_guessing'), mark: 5, bad: true }
    case 'ask':
      return { icon: Hand, text: t('log_ask', { name }), mark: 0 }
    case 'declined':
      return { icon: X, text: t('log_declined', { by: event.by }), mark: 0 }
    case 'order':
      return { icon: Utensils, text: t('log_order', { items: items(event.items) }), mark: 2 }
    case 'call':
      return { icon: Phone, text: t('log_call', { name }), mark: 0 }
    case 'gap':
      return { icon: ShieldOff, text: t('log_gap', { time: duration(minutesOf(event.at - event.since)) }), mark: 6, bad: true }
    case 'blocked':
      return { icon: Ban, text: t(event.why === 'elsewhere' ? 'log_blocked_elsewhere' : 'log_blocked', { game: gameName(event.game) }), mark: 4 }
    case 'closed':
      return { icon: Square, text: t('log_closed', { game: gameName(event.game) }), mark: 1 }
    case 'stuck':
      return { icon: TriangleAlert, text: t('log_stuck', { game: gameName(event.game) }), mark: 5, bad: true }
  }
}
