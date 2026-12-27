// The line to the guard, the Windows service that keeps to the rules. This window shows what the guard says and asks
// it for things. It decides nothing itself.
import { invoke, isTauri } from '@tauri-apps/api/core'
import { Problem } from '../lib/api'
import { setClock } from '../lib/clock.svelte'
import type { Face, Why } from '../lib/types'

type OfGame = { game: string; name: string }
/** Why a game was closed at once, or did not open in the first place. */
export type Stop = { type: 'blocked' | 'not_now'; why: Why } & OfGame
export type News =
  | Stop
  | ({ type: 'closed'; why: Why } & OfGame)
  /** It does not let itself be closed. */
  | ({ type: 'stuck'; why: Why } & OfGame)
  /** `usual`: it may open, but nobody knows how to start it from here. */
  | ({ type: 'started'; how: 'opened' | 'usual' | 'failed' } & OfGame)
  | { type: 'refused'; error: string; wait?: number }
  | { type: 'say'; text: string }
  | { type: 'joined' }
  | { type: 'let_go' }
  /** An adult has asked which programs are open. */
  | { type: 'looked' }
type Words = News | ({ type: 'face' } & Face) | { type: 'nobody' } | ({ type: 'start' } & OfGame) | { type: 'done'; id: number; error?: string; wait?: number; minutes?: number }

export const inApp = isTauri()

class Guard {
  face = $state.raw<Face>()
  /** Nobody answers: the service does not run. */
  gone = $state(false)
  #tell: (news: News) => void = () => {}
  #send: (words: object) => void = () => {}
  #answers = new Map<number, (words: { error?: string; wait?: number; minutes?: number }) => void>()
  #last = 0

  async listen(tell: (news: News) => void) {
    this.#tell = tell
    if (inApp) {
      this.#send = (words) => void invoke('say', { words })
      addEventListener('guard', (event) => this.#hear((event as CustomEvent<Words>).detail))
      for (const words of await invoke<Words[]>('hello')) this.#hear(words)
    } else this.#connect()
  }

  /** While developing, the guard also talks to a page in a browser. It prints the address to open. */
  #connect() {
    const desk = new URLSearchParams(location.search).get('desk')
    if (!desk) {
      this.gone = true
      return
    }
    const socket = new WebSocket(desk)
    this.#send = (words) => socket.readyState === WebSocket.OPEN && socket.send(JSON.stringify(words))
    socket.onmessage = (event) => this.#hear(JSON.parse(event.data))
    socket.onclose = () => {
      this.#hear({ type: 'nobody' })
      setTimeout(() => this.#connect(), 500)
    }
  }

  #hear(words: Words) {
    switch (words.type) {
      case 'face':
        setClock(words.now)
        this.face = words
        this.gone = false
        return
      case 'nobody':
        this.gone = true
        for (const answer of this.#answers.values()) answer({ error: 'away' })
        this.#answers.clear()
        return
      case 'done':
        this.#answers.get(words.id)?.(words)
        this.#answers.delete(words.id)
        return
      case 'start': // only a browser hears this one, and it cannot start a game
        return this.#tell({ type: 'started', how: 'opened', game: words.game, name: words.name })
      default:
        this.#tell(words)
    }
  }

  say(words: { type: string; [key: string]: unknown }) {
    this.#send(words)
  }

  /** Something that the counter has to know. Resolves once it does. */
  do(what: 'ask' | 'withdraw' | 'order' | 'cancel' | 'code' | 'say' | 'call' | 'read', rest: object = {}): Promise<{ minutes?: number }> {
    if (this.gone) return Promise.reject(new Problem('away'))
    const id = ++this.#last
    return new Promise((resolve, reject) => {
      this.#answers.set(id, ({ error, ...more }) => (error ? reject(new Problem(error, more)) : resolve(more)))
      this.#send({ type: 'do', id, what, ...rest })
    })
  }
}

export const guard = new Guard()

const ask = async (command: string, args?: Record<string, unknown>) => {
  if (inApp) await invoke(command, args)
}

/** What the app itself does. In a browser, each of these does nothing. */
export const app = {
  /** An ordinary window, or the strip on top of the game. */
  setMode: (mode: 'window' | 'strip') => ask('set_mode', { mode }),
  /** From the strip to the game, if one is open. */
  back: () => ask('back'),
  /** Call it while the mouse button is down on the strip. */
  drag: () => ask('drag'),
  /** The app goes on next to the clock. */
  hide: () => ask('hide'),
  /** The language of the menu next to the clock. */
  speak: (korean: boolean) => ask('speak', { korean }),
}
