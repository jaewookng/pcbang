import { invoke, isTauri } from '@tauri-apps/api/core'

/** What the Windows app can do that a page cannot. In a browser every call is a quiet no-op, so the
 *  same screens work there for the counter, for trying things out and for development. */
export const inShell = isTauri()

export type Mode = 'locked' | 'home' | 'dock'
export type ShellInfo = { version: string; hostname: string; mac: string; games: string[] }
export type Setup = { role: 'seat' | 'counter'; server: string; autostart: boolean }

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
  leaveKiosk: (pin?: string) => ask<void>('leave_kiosk', { pin }),
  // Only the setup page inside the app may call these.
  setup: () => ask<Setup | null>('read_setup'),
  saveSetup: (setup: Setup & { pin: string }) => ask<void>('save_setup', { setup }),
  connect: () => ask<boolean>('connect'),
}
