import { t } from './i18n.svelte'

/** How busy mouse and keyboard are, from 0 to 10, in a word. */
export const busyness = (level: number) => t(level === 0 ? 'wave_still' : level <= 3 ? 'wave_calm' : level <= 7 ? 'wave_busy' : 'wave_wild')
