import { lang } from './i18n.svelte'

let formatter: Intl.NumberFormat | undefined
let key = ''
let currency = 'KRW'

export function useCurrency(code: string) {
  currency = code
}

/** Prices are whole smallest units: won for KRW, cents for USD. */
export function money(amount: number): string {
  if (key !== lang.code + currency) {
    formatter = new Intl.NumberFormat(lang.code === 'ko' ? 'ko-KR' : 'en-US', { style: 'currency', currency, currencyDisplay: 'narrowSymbol' })
    key = lang.code + currency
  }
  const digits = formatter!.resolvedOptions().maximumFractionDigits ?? 0
  const value = amount / 10 ** digits
  if (currency === 'KRW' && lang.code === 'ko') return `${value.toLocaleString('ko-KR')}원`
  return formatter!.format(value)
}

/** 7-4821: the seat that a ticket was sold for, and the digits that make it unique. */
export const codeOf = (ticket: string) => `${ticket.slice(0, -4)}-${ticket.slice(-4)}`

/** 1:24:08 */
export function countdown(seconds: number): string {
  const s = Math.max(0, seconds)
  const two = (n: number) => String(n).padStart(2, '0')
  return `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}`
}

/** 1:24. Rounded up, so a seat never shows 0:00 while there is time left. */
export function hoursMinutes(seconds: number): string {
  const m = Math.ceil(Math.max(0, seconds) / 60)
  return `${Math.floor(m / 60)}:${String(m % 60).padStart(2, '0')}`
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

export function timeOfDay(at: number): string {
  return new Date(at * 1000).toLocaleTimeString(lang.code === 'ko' ? 'ko-KR' : 'en-US', { hour: 'numeric', minute: '2-digit' })
}

export function dateOf(at: number): string {
  return new Date(at * 1000).toLocaleDateString(lang.code === 'ko' ? 'ko-KR' : 'en-US', { year: 'numeric', month: 'short', day: 'numeric' })
}

/** Dec 25, 9:14 PM */
export function dayAndTime(at: number): string {
  return new Date(at * 1000).toLocaleString(lang.code === 'ko' ? 'ko-KR' : 'en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })
}

/** The notes a customer may hand over for a bill, so staff can bring the change along. */
export function notesFor(total: number): number[] {
  const notes = currency === 'KRW' ? [10_000, 50_000] : [2_000, 5_000, 10_000]
  return notes.filter((n) => n > total)
}
