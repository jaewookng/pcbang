// How things are for whoever plays here, in words.
import { duration, minutesOf, timeOfDay } from '../lib/format'
import { t } from '../lib/i18n.svelte'
import type { Face, Why } from '../lib/types'

/** Why there are no games right now, and until when. */
export function whyNot(why: Why, face: Face, game = ''): string {
  const { day, next } = face
  switch (why) {
    case 'elsewhere':
      return t('why_elsewhere', { game })
    case 'never':
      return t('why_never', { game })
    case 'stopped':
      return t('why_stopped', { time: timeOfDay(face.stopped_until) })
    case 'time':
      return day && day.used >= 60 ? t('why_time', { time: duration(minutesOf(day.used)) }) : t('why_no_day')
    case 'hours':
      if (day && face.now < day.from && day.from < day.to) return t('why_early', { time: timeOfDay(day.from) })
      return next ? t('why_late_next', { time: timeOfDay(next.from) }) : t('why_late')
    case 'no_plan':
      return t('why_no_plan')
  }
}

/** Below the clock. */
export function timeNote(face: Face): string {
  const { play, why, day, hours, late_until, now } = face
  if (play === 'free') return t('played_no_limits')
  if (play === 'no') return whyNot(why!, face)
  const until = Math.max(day && day.from <= Math.max(late_until, now) && now < day.to ? day.to : 0, late_until)
  return t(hours ? 'then_late' : 'of_today', { all: duration(Math.round((day?.allow ?? 0) / 60)), time: timeOfDay(until) })
}
