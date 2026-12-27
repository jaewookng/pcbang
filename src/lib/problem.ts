import { Problem } from './api'
import { duration } from './format'
import { has, t } from './i18n.svelte'

/** What to tell the person in front of the screen. */
export function explain(error: unknown): string {
  if (!(error instanceof Problem)) {
    console.error(error)
    return t('bad_request')
  }
  return why(error.code, error.detail)
}

export function why(code: string, { wait, ...detail }: Record<string, any> = {}): string {
  const words = { ...detail, wait: wait > 90 ? duration(Math.ceil(wait / 60)) : t('n_seconds', { n: wait ?? 60 }) }
  return has(code) ? t(code, words) : t('bad_request')
}
