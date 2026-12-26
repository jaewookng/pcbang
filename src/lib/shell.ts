import { invoke, isTauri } from '@tauri-apps/api/core'
import type { GameName, Why } from './types'

/** What the Windows app can do that a page cannot. In a browser every call is a quiet no-op, so the
 *  same screens work there for the counter, for trying things out and for development. */
export const inShell = isTauri()

const ask = async <T>(command: string, args?: Record<string, unknown>): Promise<T | undefined> =>
  inShell ? invoke<T>(command, args) : undefined

/** A game or another program on this PC. Those in venue.toml come without a name. */
export type Program = GameName & { game: boolean }
/** What this PC is: the one that runs the PC bang, or a seat at another one, which `at` names. */
export type About = { host: boolean; at: string; autostart: boolean }
/** Another PC with PC Bang. `fits`: both versions understand each other. */
export type Other = { at: string; name: string; fits: boolean }
export type Step =
  | { step: 'choose' | 'starting' | 'stranger' }
  | { step: 'away' | 'version' | 'knocking' | 'declined'; name: string }
  | { step: 'open'; path: string }

/** The app also speaks up by itself: `wanted` when somebody wants to see the window and not the strip, `closing`
 *  when they click on its X, and `gate` with one of these when it has closed a game or could not. */
export type Gate = GameName & { kind: 'stopped' | 'closed' | 'stuck'; why: Why }

export const shell = {
  installed: () => ask<Program[]>('installed'),
  launch: (game: string) => ask<void>('launch', { game }),
  /** An ordinary window, or the strip on top of the game. */
  setMode: (mode: 'window' | 'strip') => ask<void>('set_mode', { mode }),
  /** From the strip to the game, if one is open. The app of another PC may be too old to know how. */
  back: () => ask<void>('back').catch(() => undefined),
  /** Call it while the mouse button is down on the strip. */
  drag: () => ask<void>('drag'),
  about: () => ask<About>('about'),
  startWithWindows: (on: boolean) => ask<void>('start_with_windows', { on }),
  /** To the page inside the app that asks what this PC is. */
  choose: () => ask<void>('choose'),
  /** The app goes on next to the clock. */
  hide: () => ask<void>('hide'),
  quit: () => ask<void>('quit'),
  /** The language of the menu next to the clock. */
  speak: (korean: boolean) => ask<void>('speak', { korean }),

  // Only for the page inside the app.
  /** Opens the server's page if that is ready, and says what is missing if not. `again`: ask the counter once more. */
  connect: (again: boolean) => ask<Step>('connect', { again }),
  others: () => ask<Other[]>('others'),
  beHost: () => ask<boolean>('be_host'),
  join: (at: string, name: string) => ask<boolean>('join', { at, name }),
}
