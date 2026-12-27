<script lang="ts">
  // For each day of the week: how long games may be open altogether, and between which times.
  import { Minus, Plus } from '@lucide/svelte'
  import { duration, wallTime, weekday, weekdayOf } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import Switch from '../lib/Switch.svelte'
  import type { Hours, Seat } from '../lib/types'
  import { desk } from './desk.svelte'

  let { seat }: { seat: Seat } = $props()
  const DAWN = 5 * 60 // a day goes from five to five
  const LATEST = 29 * 60

  // What was changed here counts until the server has it, so that quick taps add up.
  let mine = $state.raw<Hours[]>()
  const week = $derived(mine ?? seat.week)
  let timer: ReturnType<typeof setTimeout>

  function change(next: Hours[]) {
    mine = next
    clearTimeout(timer)
    timer = setTimeout(async () => {
      await desk.act(`seats/${seat.number}/plan`, { week: next })
      if (mine === next) mine = undefined
    }, 400)
  }
  const set = (n: number, hours: Partial<Hours>) => change(week.map((day, i) => (i === n ? { ...day, ...hours } : day)))
  const copy = (from: number, to: number[]) => change(week.map((day, i) => (to.includes(i) ? { ...week[from]! } : day)))
  const more = (n: number, by: number) => set(n, { minutes: Math.min(24 * 60, Math.max(0, Math.round(week[n]!.minutes / 15) * 15 + by)) })

  /** Every half hour, and whatever is set already. */
  function times(first: number, last: number, now: number) {
    const out = []
    for (let m = first; m <= last; m += 30) out.push(m)
    return [...new Set([...out, now])].sort((a, b) => a - b)
  }
  const today = $derived(weekdayOf(seat.today.day))
  const share = (minutes: number) => ((Math.max(DAWN, minutes) - DAWN) / (LATEST - DAWN)) * 100
</script>

<section>
  <Switch on={seat.limits} label={t('limits')} hint={t('limits_hint')} change={(limits) => desk.act(`seats/${seat.number}/plan`, { limits })} />

  {#if seat.limits}
    <ul>
      {#each week as day, n (n)}
        <li class={{ today: n === today, none: !day.minutes }}>
          <h3>{weekday(n)}</h3>
          <div class="long">
            <button aria-label={t('less')} disabled={!day.minutes} onclick={() => more(n, -15)}><Minus size={16} /></button>
            <span>{day.minutes ? duration(day.minutes) : t('no_games')}</span>
            <button aria-label={t('more')} onclick={() => more(n, 15)}><Plus size={16} /></button>
          </div>
          {#if day.minutes}
            <div class="when">
              <select aria-label={t('from')} value={day.from} onchange={(e) => set(n, { from: Number(e.currentTarget.value) })}>
                {#each times(DAWN, Math.min(LATEST - 30, day.to - 30), day.from) as m (m)}<option value={m}>{wallTime(m)}</option>{/each}
              </select>
              <span class="muted">{t('to')}</span>
              <select aria-label={t('until')} value={day.to} onchange={(e) => set(n, { to: Number(e.currentTarget.value) })}>
                {#each times(Math.max(DAWN + 30, day.from + 30), LATEST, day.to) as m (m)}<option value={m}>{wallTime(m)}</option>{/each}
              </select>
            </div>
            <div class="band" aria-hidden="true"><i style:left="{share(day.from)}%" style:width="{share(day.to) - share(day.from)}%"></i></div>
          {/if}
        </li>
      {/each}
    </ul>
    <div class="copy">
      <button class="button" onclick={() => copy(0, [1, 2, 3, 4])}>{t('copy_week')}</button>
      <button class="button" onclick={() => copy(5, [6])}>{t('copy_weekend')}</button>
    </div>
    <p class="muted">{t('hours_hint')}</p>
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: 24px;
  }
  li {
    display: grid;
    grid-template-columns: 112px 176px auto minmax(80px, 1fr);
    align-items: center;
    gap: 16px 24px;
    min-height: 60px;
    border-bottom: 1px solid var(--line);
  }
  h3 {
    color: var(--ink-2);
    font-weight: 500;
  }
  .today h3 {
    color: var(--ink);
  }
  .long {
    display: grid;
    grid-template-columns: 44px 1fr 44px;
    align-items: center;
    height: 44px;
    border-radius: 8px;
    background: var(--raised);
    text-align: center;
    font-weight: 500;
  }
  .none .long span {
    color: var(--ink-2);
  }
  .long button {
    display: grid;
    place-items: center;
    height: 44px;
    color: var(--ink-2);
  }
  .long button:disabled {
    opacity: 0.3;
  }
  @media (hover: hover) {
    .long button:hover:not(:disabled) {
      color: var(--ink);
    }
  }
  .when {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  select {
    height: 44px;
    padding: 0 8px;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: var(--wall);
    color: var(--ink);
    font: inherit;
  }
  .band {
    position: relative;
    height: 8px;
    border-radius: 4px;
    background: var(--raised);
  }
  .band i {
    position: absolute;
    height: 100%;
    border-radius: 4px;
    background: #8f8f96;
  }
  .today .band i {
    background: var(--signal);
  }
  .copy {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  p {
    max-width: 640px;
    font-size: 14px;
  }
  @media (max-width: 1100px) {
    li {
      grid-template-columns: 96px 160px auto;
    }
    .band {
      display: none;
    }
  }
  @media (max-width: 759px) {
    li {
      grid-template-columns: 1fr auto;
      gap: 8px;
      padding: 12px 0;
    }
    .long {
      width: 176px;
    }
    .when {
      grid-column: 1 / -1;
      justify-content: flex-end;
    }
  }
</style>
