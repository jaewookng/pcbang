import { post, Problem } from '../lib/api'
import { spoken, useCurrency } from '../lib/format'
import { t, useVenueLanguage, type Key } from '../lib/i18n.svelte'
import { Line } from '../lib/line.svelte'
import { gameName } from '../lib/names'
import { explain } from '../lib/problem'
import { chime, say } from '../lib/sound.svelte'
import type { Alert, FloorSeat, FloorView, Knock, MonitorView, Order, Venue } from '../lib/types'

type Question = { text: string; yes: string; no: string; answer: (yes: boolean) => void }

/** Something that waits for staff. */
export type Task = { key: string; at: number; seat: number } & ({ order: Order } | { talk: FloorSeat['unread'] } | { due: number } | { knock: Knock })

/** What the counter knows and has open. There is one counter per window, so there is one desk. */
class Desk {
  venue = $state.raw<Venue>()
  floor = $state.raw<FloorView>()
  monitor = $state.raw<MonitorView>()
  soldOut = $state.raw<string[]>([])
  selected = $state<number>()
  moving = $state<number>()
  replying = $state(false)
  toast = $state('')
  question = $state.raw<Question>()
  sound = $state(localStorage.getItem('sound') !== 'off')
  #toastTimer?: ReturnType<typeof setTimeout>

  line = new Line('/ws/counter', (type, data) => {
    if (type === 'venue') {
      this.venue = data
      useCurrency(data.currency)
      useVenueLanguage(data.language)
    } else if (type === 'floor') {
      const first = !this.floor
      this.floor = data
      if (first && this.home) this.selected = this.real[0]?.id
    } else if (type === 'sold_out') this.soldOut = data
    else if (type === 'monitor') this.monitor = data
    else if (type === 'alert') this.#announce(data)
  })

  seat = $derived(this.floor?.seats.find((s) => s.id === this.selected))
  /** A PC bang at home: only some of the seats have a PC, and the others are for show. */
  home = $derived(!!this.floor?.seats.some((s) => s.for_show))
  real = $derived(this.floor?.seats.filter((s) => !s.for_show) ?? [])
  /** Why the PC with the server fell silent, if it said so. Then nobody has to worry about the lost line. */
  goodbye = $derived(this.monitor?.pcs.find((pc) => pc.host)?.gone)

  /** What a label for the selected seat says. */
  label = $derived.by(() => {
    const { id, ticket, session, for_show } = this.seat ?? {}
    if (!id || for_show) return
    if (ticket) return { seat: id, code: ticket.code, minutes: Math.floor(ticket.left / 60) }
    if (session?.ticket) return { seat: id, code: session.ticket }
  })

  /** Everything that waits for staff in one line, oldest first. */
  tasks = $derived.by((): Task[] => {
    if (!this.floor) return []
    const { orders, seats, knocks } = this.floor
    const settling = seats.filter((s) => s.session?.state === 'settling')
    return [
      ...knocks.map((knock) => ({ key: `k${knock.id}`, at: 0, seat: 0, knock })),
      // A seat that is paying gets one ticket for everything, below.
      ...orders.filter((o) => !(o.state === 'served' && settling.some((s) => s.id === o.seat))).map((order) => ({ key: `o${order.id}`, at: order.created_at, seat: order.seat, order })),
      ...seats.filter((s) => s.unread.length).map((s) => ({ key: `m${s.id}`, at: s.unread[0]!.at, seat: s.id, talk: s.unread })),
      ...settling.map((s) => ({ key: `s${s.id}`, at: s.session!.started_at + s.session!.used, seat: s.id, due: s.session!.due })),
    ].sort((a, b) => a.at - b.at)
  })

  #announce(alert: Alert) {
    const text = this.#words(alert)
    // Whatever waits for staff has a card of its own. The rest would only be heard.
    if (!['order', 'time', 'call', 'message', 'settling', 'knock'].includes(alert.kind)) this.show(text)
    this.ring(text)
  }

  #words(alert: Alert): string {
    const { kind, seat } = alert
    switch (kind) {
      case 'bye':
        return t(`say_bye_${alert.why}`, { seat })
      case 'crash':
        return t(alert.code ? 'say_crash' : 'say_power_loss', { seat })
      case 'stopped':
        return t(alert.why === 'no_code' ? 'say_stopped_no_code' : 'say_stopped_elsewhere', { seat, game: gameName(alert.game, this.venue) })
      case 'stuck':
        return t('say_stuck', { seat, game: gameName(alert.game, this.venue) })
      case 'away':
      case 'long':
      case 'food':
        return t(`say_${kind}`, { seat, time: spoken(alert.minutes) })
      case 'knock':
        return t('say_knock', { name: alert.name })
      default:
        return t(`say_${kind}` as Key, { seat })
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
    else speechSynthesis?.cancel()
  }

  show(text: string) {
    this.toast = text
    clearTimeout(this.#toastTimer)
    this.#toastTimer = setTimeout(() => (this.toast = ''), 5000)
  }

  /** Runs an action and shows any refusal. Resolves to the answer, or undefined if it was refused. */
  async act(path: string, body?: unknown): Promise<any> {
    try {
      return await post(`counter/${path}`, body)
    } catch (error) {
      this.show(explain(error))
      if (error instanceof Problem && error.code === 'staff_only') this.line.open()
    }
  }

  ask(text: string, yes: string, no = t('back')): Promise<boolean> {
    this.question?.answer(false)
    return new Promise((resolve) => {
      this.question = {
        text,
        yes,
        no,
        answer: (answer) => {
          this.question = undefined
          resolve(answer)
        },
      }
    })
  }

  /** Clicking a seat selects it, or finishes a move. */
  async pick(seat: FloorSeat) {
    const from = this.moving
    if (from === undefined) {
      this.selected = seat.id
      this.replying = false
      return
    }
    if (seat.session || seat.for_show) return
    this.moving = undefined
    if (await this.act(`seats/${from}/move`, { to: seat.id })) this.selected = seat.id
  }

  zone(seat: number) {
    return this.venue?.zones.find((z) => z.seats.includes(seat))
  }

  unpaidFood(seat: number): Order[] {
    return this.floor?.orders.filter((o) => o.seat === seat && o.kind === 'food' && !o.paid) ?? []
  }
}

export const desk = new Desk()
