import { tick } from 'svelte'
import { get, post, Problem } from '../lib/api'
import { clock } from '../lib/clock.svelte'
import { duration, items, spoken, useZone } from '../lib/format'
import { t, useFamilyLanguage } from '../lib/i18n.svelte'
import { lettering } from '../lib/lettering'
import { Line } from '../lib/line.svelte'
import { explain } from '../lib/problem'
import { gameName } from '../lib/signs'
import { chime, say } from '../lib/sound.svelte'
import { stopName } from '../lib/stopcodes'
import type { Alert, Ask, House, Me, Message, Order, Pc } from '../lib/types'

type News = ({ type: 'house' } & House) | { type: 'live'; pcs: Record<number, Pc> } | ({ type: 'alert' } & Alert) | { type: 'beat' }
type Label = { seat: number; name: string; code: string; minutes: number }
type Question = { text: string; yes: string; answer: (yes: boolean) => void }

export const TABS = ['today', 'hours', 'games', 'codes', 'talk', 'pc'] as const
export type Tab = (typeof TABS)[number]

/** Something that waits for an adult. */
export type Task = { key: string; at: number; seat: number } & ({ ask: Ask } | { order: Order } | { said: Message[] })

/** What the counter knows and has open. There is one counter per window, so there is one desk. */
class Desk {
  me = $state.raw<Me>()
  house = $state.raw<House>()
  pcs = $state.raw<Record<number, Pc>>({})
  /** On a phone the list of seats and what is open beside it take turns. */
  open = $state<{ seat: number } | 'settings' | 'new'>()
  tab = $state<Tab>('today')
  toast = $state('')
  question = $state.raw<Question>()
  /** What the printer gets. */
  label = $state.raw<Label>()
  sound = $state(localStorage.getItem('sound') !== 'off')
  #toastTimer?: ReturnType<typeof setTimeout>

  line = new Line<News>('/ws/counter', (news) => {
    if (news.type === 'house') {
      useZone(news.family.zone)
      useFamilyLanguage(news.family.language)
      this.house = news
      if (!this.me) get('me').then((me) => (this.me = me), () => {})
    } else if (news.type === 'live') this.pcs = news.pcs
    else if (news.type === 'alert') this.#announce(news)
  })

  /** Everything that waits for an adult, the oldest first. */
  tasks = $derived.by((): Task[] => {
    if (!this.house) return []
    const { asks, orders, seats } = this.house
    const said = (messages: Message[]) => messages.filter((m) => !m.sender && !m.seen)
    return [
      ...asks.map((ask) => ({ key: `a${ask.id}`, at: ask.at, seat: ask.seat, ask })),
      ...orders.map((order) => ({ key: `o${order.id}`, at: order.at, seat: order.seat, order })),
      ...seats.filter((s) => s.unread).map((s) => ({ key: `m${s.number}`, at: said(s.messages)[0]?.at ?? clock.now, seat: s.number, said: said(s.messages) })),
    ].sort((a, b) => a.at - b.at)
  })

  seat(number: number) {
    return this.house?.seats.find((s) => s.number === number)
  }

  name = (number: number) => this.seat(number)?.name ?? String(number)

  show(seat: number, tab?: Tab) {
    this.open = { seat }
    if (tab) this.tab = tab
  }

  #announce(alert: Alert) {
    const text = this.#words(alert, duration)
    // Whatever waits for an adult has a slip of its own. The rest would only be heard.
    if (!['ask', 'order', 'call', 'message'].includes(alert.kind)) this.tell(text)
    // These two happen many times on some evenings, and there is nothing to do about them.
    if (alert.kind !== 'blocked' && alert.kind !== 'code') this.ring(this.#words(alert, spoken))
  }

  #words(alert: Alert, time: (minutes: number) => string): string {
    const { kind, name } = alert
    const game = alert.game ? gameName(alert.game) : ''
    switch (kind) {
      case 'ask':
        return t('say_ask', { name, time: time(alert.minutes ?? 0) })
      case 'code':
        return t('say_code', { name, time: time(alert.minutes ?? 0) })
      case 'order':
        return t('say_order', { name, items: items((alert as unknown as Order).items) })
      case 'message':
        return t('say_message', { name, text: alert.body ?? '' })
      case 'blocked':
        return t(alert.why === 'elsewhere' ? 'say_blocked_elsewhere' : 'say_blocked', { name, game })
      case 'stuck':
        return t('say_stuck', { name, game })
      case 'crash':
        return alert.code ? t('say_crash', { name, code: stopName(alert.code) }) : t('say_power_loss', { name })
      default:
        return t(`say_${kind}`, { name })
    }
  }

  ring(text: string) {
    if (!this.sound) return
    chime()
    say(text)
  }

  toggleSound() {
    this.sound = !this.sound
    localStorage.setItem('sound', this.sound ? 'on' : 'off')
    if (this.sound) chime()
    else window.speechSynthesis?.cancel()
  }

  tell(text: string) {
    this.toast = text
    clearTimeout(this.#toastTimer)
    this.#toastTimer = setTimeout(() => (this.toast = ''), 6000)
  }

  /** Runs an action and shows any refusal. Resolves to the answer, or to undefined if it was refused. */
  async act(path: string, body?: unknown): Promise<any> {
    try {
      return await post(path, body)
    } catch (error) {
      this.tell(explain(error))
      if (error instanceof Problem && error.code === 'sign_in_first') this.line.open()
    }
  }

  async print(label: Label) {
    this.label = label
    await lettering
    await tick()
    print()
  }

  /** For what cannot be undone. */
  ask(text: string, yes: string): Promise<boolean> {
    this.question?.answer(false)
    return new Promise((resolve) => {
      this.question = {
        text,
        yes,
        answer: (answer) => {
          this.question = undefined
          resolve(answer)
        },
      }
    })
  }

  /** Somebody else may sign in here next. */
  leave() {
    this.me = this.house = this.open = undefined
    this.pcs = {}
    this.tab = 'today'
    this.line.open()
  }
}

export const desk = new Desk()
