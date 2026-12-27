import { lang, t } from './i18n.svelte'

/** Of the family. An adult may look at the counter from anywhere, and there a day is still a day at home. */
let zone: string | undefined
export function useZone(name: string) {
  zone = name
}

const place = () => (lang.code === 'ko' ? 'ko-KR' : 'en-US')
const show = (at: number, how: Intl.DateTimeFormatOptions) => new Date(at * 1000).toLocaleString(place(), { timeZone: zone, ...how })
const two = (n: number) => String(n).padStart(2, '0')

/** 1:24:08 */
export function countdown(seconds: number): string {
  const s = Math.max(0, seconds)
  return `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}`
}

/** 1:24. Rounded up, so it never shows 0:00 while there is time left. */
export function hoursMinutes(seconds: number): string {
  const m = Math.ceil(Math.max(0, seconds) / 60)
  return `${Math.floor(m / 60)}:${two(m % 60)}`
}

/** 3 h, 90 min, 1 h 30 min */
export function duration(minutes: number): string {
  const [h, m] = [Math.floor(minutes / 60), minutes % 60]
  const parts = lang.code === 'ko' ? [h && `${h}시간`, m && `${m}분`] : [h && `${h} h`, m && `${m} min`]
  return parts.filter(Boolean).join(' ') || (lang.code === 'ko' ? '0분' : '0 min')
}

/** The same for reading aloud: 2 hours, 15 minutes */
export function spoken(minutes: number): string {
  if (lang.code === 'ko') return duration(minutes)
  const [h, m] = [Math.floor(minutes / 60), minutes % 60]
  return [h && `${h} hour${h > 1 ? 's' : ''}`, m && `${m} minute${m > 1 ? 's' : ''}`].filter(Boolean).join(' ')
}

/** 9:14 PM */
export const timeOfDay = (at: number) => show(at, { hour: 'numeric', minute: '2-digit' })

/** 9 PM */
export const hourOf = (at: number) => show(at, { hour: 'numeric' })

/** 0 to 23 */
export const hourNumber = (at: number) => Number(new Date(at * 1000).toLocaleString('en-US', { timeZone: zone, hour: 'numeric', hourCycle: 'h23' }))

/** Dec 25, 9:14 PM */
export const dayAndTime = (at: number) => show(at, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })

/** A moment that may have been days ago: 9:14 PM, or Dec 25, 9:14 PM. */
export const lately = (at: number, now: number) => (now - at < 12 * 3600 ? timeOfDay(at) : dayAndTime(at))

/** Minutes after midnight as a time: 1:30 AM. Hours after 24:00 belong to the evening before. */
export function wallTime(minutes: number): string {
  return new Date(Date.UTC(2024, 0, 1, 0, minutes)).toLocaleTimeString(place(), { timeZone: 'UTC', hour: 'numeric', minute: '2-digit' })
}

const date = (day: string) => new Date(`${day}T12:00:00Z`)
/** Thursday, December 24 */
export const dayName = (day: string) => date(day).toLocaleDateString(place(), { timeZone: 'UTC', weekday: 'long', month: 'long', day: 'numeric' })
/** Thu, Dec 24 */
export const dayShort = (day: string) => date(day).toLocaleDateString(place(), { timeZone: 'UTC', weekday: 'short', month: 'short', day: 'numeric' })
/** Thursday, with 0 for Monday */
export const weekday = (n: number) => new Date(Date.UTC(2024, 0, 1 + n, 12)).toLocaleDateString(place(), { timeZone: 'UTC', weekday: 'long' })
/** 0 for Monday */
export const weekdayOf = (day: string) => (date(day).getUTCDay() + 6) % 7

/** Whole minutes, and one for anything that has only just begun. */
export const minutesOf = (seconds: number) => Math.max(1, Math.round(seconds / 60))

/** Ramen, 2 × Water */
export const items = (all: { name: string; count: number }[]) => all.map((i) => (i.count > 1 ? t('n_of', { n: i.count, name: i.name }) : i.name)).join(', ')
