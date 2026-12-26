import { demoSeat } from './api'

/** The server's clock, one step per second. Everything that counts down reads this. Between messages
 *  it runs on a stopwatch and not on this PC's clock, which Windows may correct at any moment. */
export const clock = $state({ now: Math.floor(Date.now() / 1000) })
const stopwatch = () => performance.now() / 1000
let offset = Date.now() / 1000 - stopwatch()
setInterval(() => (clock.now = Math.floor(stopwatch() + offset)), 200)

/** The server sends something every 10 seconds. A line that is silent for longer is dead, even if
 *  the browser has not noticed: a pulled cable or a server PC that lost power says no goodbye. */
const SILENCE = 25_000
/** A new line brings news at once, or something is wrong. Giving up early does not help: Safari
 *  holds the next line back for 5 seconds after one that never came through. */
const PATIENCE = 10_000

type Status = 'connecting' | 'open' | 'lost' | 'refused'

/** While the line was down, the PC may have got a newer version of the app, and with it newer screens than this one. */
async function renew() {
  const mine = document.querySelector('script[type=module]')!.getAttribute('src')!
  const page = await fetch(location.href)
  if (page.ok && !(await page.text()).includes(mine)) location.reload()
}

/** A WebSocket that keeps itself open. The server sends whole snapshots, so after a drop the next
 *  message already is the full state and there is nothing to replay. */
export class Line {
  status = $state<Status>('connecting')
  #socket?: WebSocket
  #retry?: ReturnType<typeof setTimeout>
  #silence?: ReturnType<typeof setTimeout>
  #tries = 0

  constructor(
    readonly path: string,
    readonly hear: (type: string, data: any) => void,
  ) {
    this.open()
    document.addEventListener('visibilitychange', () => document.hidden || this.#awake())
    addEventListener('online', () => this.#awake())
  }

  /** While an iPad sleeps or shows another app, the line dies without a word. */
  #awake() {
    if (this.status === 'refused' || this.#socket?.readyState === WebSocket.CONNECTING) return
    if (this.status === 'open') this.status = 'lost' // until the new line brings news, which takes a moment
    this.#tries = 0
    this.open()
  }

  open() {
    clearTimeout(this.#retry)
    this.#socket?.close()
    const url = new URL(this.path, location.href)
    url.protocol = url.protocol.replace('http', 'ws')
    if (demoSeat) url.searchParams.set('as', demoSeat)
    const socket = (this.#socket = new WebSocket(url))
    this.#listen(PATIENCE)
    socket.onmessage = (event) => {
      if (socket !== this.#socket) return
      this.#listen(SILENCE)
      const { type, now, data } = JSON.parse(event.data)
      offset = now - stopwatch()
      clock.now = Math.floor(now) // at once, or a clock that has just started shows a second too many
      if (this.status === 'lost') renew().catch(() => {})
      this.status = 'open'
      this.#tries = 0
      this.hear(type, data)
    }
    socket.onclose = (event) => {
      if (socket !== this.#socket) return
      if (event.code === 4401) {
        this.status = 'refused'
        return
      }
      if (this.status !== 'connecting') this.status = 'lost'
      this.#retry = setTimeout(() => this.open(), Math.min(500 * 2 ** this.#tries++, 2000))
    }
  }

  #listen(patience: number) {
    clearTimeout(this.#silence)
    this.#silence = setTimeout(() => {
      if (this.status === 'refused') return
      if (this.status !== 'connecting') this.status = 'lost'
      this.open()
    }, patience)
  }
}
