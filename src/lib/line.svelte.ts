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

type Status = 'connecting' | 'open' | 'lost' | 'refused'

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
  }

  open() {
    clearTimeout(this.#retry)
    this.#socket?.close()
    const url = new URL(this.path, location.href)
    url.protocol = url.protocol.replace('http', 'ws')
    if (demoSeat) url.searchParams.set('as', demoSeat)
    const socket = (this.#socket = new WebSocket(url))
    this.#listen()
    socket.onmessage = (event) => {
      if (socket !== this.#socket) return
      this.#listen()
      const { type, now, data } = JSON.parse(event.data)
      offset = now - stopwatch()
      clock.now = Math.floor(now) // at once, or a clock that has just started shows a second too many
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
      this.#retry = setTimeout(() => this.open(), Math.min(500 * 2 ** this.#tries++, 5000))
    }
  }

  #listen() {
    clearTimeout(this.#silence)
    this.#silence = setTimeout(() => {
      if (this.status === 'refused') return
      if (this.status !== 'connecting') this.status = 'lost'
      this.open()
    }, SILENCE)
  }

  close() {
    clearTimeout(this.#retry)
    clearTimeout(this.#silence)
    const socket = this.#socket
    this.#socket = undefined
    socket?.close()
  }
}
