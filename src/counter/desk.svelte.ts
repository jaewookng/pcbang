import { post, Problem } from '../lib/api'
import { useCurrency } from '../lib/format'
import { t, useVenueLanguage, type Key } from '../lib/i18n.svelte'
import { Line } from '../lib/line.svelte'
import { explain } from '../lib/problem'
import { chime, say } from '../lib/sound'
import type { Alert, FloorSeat, FloorView, Order, Venue } from '../lib/types'

type Question = { text: string; yes: string; no: string; answer: (yes: boolean) => void }

/** What the counter knows and has open. There is one counter per window, so there is one desk. */
class Desk {
  venue = $state.raw<Venue>()
  floor = $state.raw<FloorView>()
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
    } else if (type === 'floor') this.floor = data
    else if (type === 'sold_out') this.soldOut = data
    else if (type === 'alert') this.#announce(data)
  })

  seat = $derived(this.floor?.seats.find((s) => s.id === this.selected))

  #announce(alert: Alert) {
    if (!this.sound) return
    chime()
    say(t(`say_${alert.kind}` as Key, { seat: alert.seat }))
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
    if (seat.session) return
    this.moving = undefined
    if (await this.act(`seats/${from}/move`, { to: seat.id })) this.selected = seat.id
  }

  reply(seat: number) {
    this.selected = seat
    this.replying = true
  }

  zone(seat: number) {
    return this.venue?.zones.find((z) => z.seats.includes(seat))
  }

  unpaidFood(seat: number): Order[] {
    return this.floor?.orders.filter((o) => o.seat === seat && o.kind === 'food' && !o.paid) ?? []
  }
}

export const desk = new Desk()
