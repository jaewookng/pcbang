import { Problem } from './api'
import { money } from './format'
import { has, pick, t } from './i18n.svelte'

/** What to tell the person in front of the screen. */
export function explain(error: unknown): string {
  if (!(error instanceof Problem)) {
    console.error(error)
    return t('bad_request')
  }
  const { code, detail } = error
  if (code === 'sold_out') return t('item_sold_out', { item: pick(detail.item) })
  if (code === 'owes') return t('owes', { seat: detail.seat, due: money(detail.due) })
  return has(code) ? t(code, detail) : t('bad_request')
}
