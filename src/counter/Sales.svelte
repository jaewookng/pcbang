<script lang="ts">
  import { ChevronLeft, ChevronRight } from '@lucide/svelte'
  import { get } from '../lib/api'
  import { duration, money, timeOfDay } from '../lib/format'
  import { lang, t } from '../lib/i18n.svelte'
  import type { Sale, Totals } from '../lib/types'
  import { desk } from './desk.svelte'

  const today = $derived(desk.floor!.today.day)
  let day = $state(desk.floor!.today.day)
  let book = $state.raw<{ totals: Totals; rows: Sale[] }>()

  $effect(() => {
    desk.floor!.today // a new payment changes today's totals
    void load(day)
  })

  async function load(wanted: string) {
    const answer = await get(`counter/sales?day=${wanted}`).catch(() => undefined)
    if (answer && wanted === day) book = answer
  }

  function step(by: number) {
    const date = new Date(`${day}T12:00:00Z`)
    date.setUTCDate(date.getUTCDate() + by)
    day = date.toISOString().slice(0, 10)
  }

  const title = $derived(
    new Date(`${day}T12:00:00Z`).toLocaleDateString(lang.code === 'ko' ? 'ko-KR' : 'en-US', { timeZone: 'UTC', weekday: 'long', month: 'long', day: 'numeric' }),
  )

  function what(sale: Sale) {
    const kind = sale.kind === 'food' ? t('food') : sale.kind === 'postpaid' ? t('postpaid') : duration(Math.abs(sale.minutes))
    return sale.voids ? `${t('void_of')}: ${kind}` : kind
  }

  async function refund(sale: Sale) {
    if (!(await desk.ask(t('void_sure'), t('void')))) return
    if (await desk.act(`payments/${sale.id}/void`)) await load(day)
  }
</script>

<div class="sales">
  <section>
    <header>
      <h1 class="sign">{title}</h1>
      <button class="button" aria-label={t('earlier')} title={t('earlier')} onclick={() => step(-1)}><ChevronLeft size={18} /></button>
      <button class="button" aria-label={t('later')} title={t('later')} disabled={day >= today} onclick={() => step(1)}><ChevronRight size={18} /></button>
    </header>
    {#if book?.rows.length}
      <table>
        <thead>
          <tr><th>{t('when')}</th><th class="number">{t('seat')}</th><th>{t('customer')}</th><th>{t('what')}</th><th>{t('method')}</th><th class="number">{t('amount')}</th><th></th></tr>
        </thead>
        <tbody>
          {#each book.rows as sale (sale.id)}
            <tr class={{ void: sale.voided }}>
              <td class="muted">{timeOfDay(sale.at)}</td>
              <td class="number">{sale.seat ?? ''}</td>
              <td>{sale.guest || !sale.name ? t('guest') : sale.name}</td>
              <td>{what(sale)}</td>
              <td class="muted">{t(sale.method === 'free' ? 'free_time' : sale.method)}</td>
              <td class="number amount">{money(sale.amount)}</td>
              <td class="number">
                {#if sale.voided}<span class="muted">{t('voided')}</span>
                {:else if !sale.voids}<button class="link" onclick={() => refund(sale)}>{t('void')}</button>{/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else if book}
      <p class="muted">{t('no_sales')}</p>
    {/if}
  </section>

  {#if book}
    <aside class="slip">
      <p class="sign sum">{money(book.totals.total)}</p>
      <p class="row"><span>{t('play')}</span><span>{money(book.totals.time)}</span></p>
      <p class="row"><span>{t('food')}</span><span>{money(book.totals.food)}</span></p>
      <p class="row gap"><span>{t('card')}</span><span>{money(book.totals.card)}</span></p>
      <p class="row"><span>{t('cash')}</span><span>{money(book.totals.cash)}</span></p>
      {#if book.totals.free_minutes}<p class="row gap"><span>{t('given_away')}</span><span>{duration(book.totals.free_minutes)}</span></p>{/if}
    </aside>
  {/if}
</div>

<style>
  .sales {
    display: grid;
    grid-template-columns: minmax(0, 880px) 336px;
    justify-content: center;
    align-items: start;
    gap: 48px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-bottom: 16px;
  }
  h1 {
    margin-right: auto;
    font-size: 32px;
  }
  header .button {
    width: max(40px, var(--tap));
    padding: 0;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th {
    height: 40px;
    color: var(--ink-2);
    font-size: 14px;
    font-weight: 400;
    text-align: left;
  }
  td {
    height: 44px;
    border-top: 1px solid var(--line);
  }
  th,
  td {
    padding: 0 12px;
  }
  .number {
    text-align: right;
  }
  .amount {
    font-weight: 500;
  }
  .void td:not(:last-child) {
    color: var(--ink-3);
    text-decoration: line-through;
  }
  .link {
    min-height: var(--tap);
    margin-right: -12px;
    padding: 0 12px;
    color: var(--ink-3);
    font-size: 14px;
  }
  @media (hover: hover) {
    .link:hover {
      color: var(--stop);
    }
  }
  .slip {
    position: sticky;
    top: 0;
    padding: 20px;
  }
  .sum {
    padding-bottom: 16px;
    border-bottom: 2px solid var(--paper-ink);
    font-size: 44px;
  }
  .gap {
    margin-top: 16px;
  }

  @media (max-width: 1339px) {
    .sales {
      grid-template-columns: minmax(0, 1fr) 320px;
      gap: 24px;
    }
  }
  @media (max-width: 1339px) and (orientation: portrait) {
    .sales {
      grid-template-columns: minmax(0, 1fr);
    }
    .slip {
      position: static;
      order: -1;
      display: grid;
      grid-template: auto auto / auto;
      grid-auto-flow: column;
      grid-auto-columns: 1fr;
      gap: 0 24px;
      padding: 12px 20px;
    }
    .sum {
      grid-row: span 2;
      align-self: center;
      padding: 0;
      border: 0;
    }
    .gap {
      margin-top: 0;
    }
  }
</style>
