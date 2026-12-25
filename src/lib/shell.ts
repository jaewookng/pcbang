import { invoke, isTauri } from '@tauri-apps/api/core'

/** What the Windows app can do that a page cannot. In a browser every call is a quiet no-op, so the
 *  same screens work there for the counter, for trying things out and for development. */
export const inShell = isTauri()

const ask = async <T>(command: string, args?: Record<string, unknown>): Promise<T | undefined> =>
  inShell ? invoke<T>(command, args) : undefined

export const shell = {
  /** The ids of the games that this PC has. */
  installed: () => ask<string[]>('installed'),
  launch: (game: string) => ask<void>('launch', { game }),
  /** An ordinary window, or the strip on top of the game. */
  setMode: (mode: 'window' | 'strip') => ask<void>('set_mode', { mode }),
  /** Call it while the mouse button is down on the strip. */
  drag: () => ask<void>('drag'),
  /** Only for the page inside the app: opens the server's page if the server is there. */
  connect: () => ask<'nobody' | 'stranger' | 'server'>('connect'),
}
