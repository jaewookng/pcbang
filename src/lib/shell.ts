import { invoke, isTauri } from '@tauri-apps/api/core'

/** What the Windows app can do that a page cannot. In a browser every call is a quiet no-op, so the
 *  same screens work there for the counter, for trying things out and for development. */
export const inShell = isTauri()

export type Mode = 'locked' | 'home' | 'dock'
export type ShellInfo = { version: string; games: string[] }

const ask = async <T>(command: string, args?: Record<string, unknown>): Promise<T | undefined> =>
  inShell ? invoke<T>(command, args) : undefined

export const shell = {
  /** Tells the app that this page still runs. If it stops hearing that, it starts the page over. */
  alive: () => ask<void>('alive'),
  info: () => ask<ShellInfo>('shell_info'),
  setMode: (mode: Mode) => ask<void>('set_mode', { mode }),
  /** Call it while the mouse button is down on the strip. */
  drag: () => ask<void>('drag'),
  launch: (game: string) => ask<void>('launch', { game }),
  closeGames: () => ask<void>('close_games'),
  power: (action: 'restart' | 'shutdown') => ask<void>('power', { action }),
  leaveKiosk: (password?: string) => ask<void>('leave_kiosk', { password }),
  // Only the setup page inside the app may call these.
  isSetUp: () => ask<boolean>('is_set_up'),
  setUp: (password: string, autostart: boolean) => ask<void>('set_up', { password, autostart }),
  connect: () => ask<boolean>('connect'),
}
