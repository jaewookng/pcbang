<script lang="ts">
  import { Plus } from '@lucide/svelte'
  import { clock } from '../lib/clock.svelte'
  import { hoursMinutes } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { playOf, usedOf } from '../lib/play'
  import TimeBar from '../lib/TimeBar.svelte'
  import type { Seat } from '../lib/types'
  import { desk } from './desk.svelte'
  import Plate from './Plate.svelte'
  import { stateOf } from './state'

  let { seats, open }: { seats: Seat[]; open: number | undefined } = $props()
</script>

<nav aria-label={t('seats')}>
  {#each seats as seat (seat.number)}
    {const pc = $derived(desk.pcs[seat.number])}
    {const state = $derived(stateOf(seat, pc, clock.now))}
    {const play = $derived(playOf(seat, pc, clock.now))}
    <button aria-current={open === seat.number ? 'page' : undefined} onclick={() => desk.show(seat.number)}>
      <Plate number={seat.number} lit={!!pc?.online} size={40} />
      <span class="who">
        <strong>{seat.name}</strong>
        <span class={state.tone}>{state.text}</span>
      </span>
      {#if seat.joined_at}
        <span class={['sign', 'left', { low: play.can === 'yes' && play.left <= 600 && state.tone === 'live' }]}>
          {play.can === 'free' ? '' : play.can === 'yes' ? hoursMinutes(play.left) : '0:00'}
        </span>
        {#if seat.limits}
          <span class="bar"><TimeBar share={1 - usedOf(seat, pc) / Math.max(1, seat.today.allow)} tone={play.can === 'yes' && play.left <= 600 ? 'low' : 'plain'} /></span>
        {/if}
      {/if}
    </button>
  {/each}
  <button class="new" aria-current={desk.open === 'new' ? 'page' : undefined} onclick={() => (desk.open = 'new')}><Plus size={18} />{t('add_pc')}</button>
</nav>

<style>
  nav {
    display: grid;
    gap: 4px;
  }
  button {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 4px 12px;
    width: 100%;
    min-height: 64px;
    padding: 12px;
    border-radius: 12px;
    text-align: left;
    transition: background-color 140ms var(--ease);
  }
  [aria-current] {
    background: var(--raised);
  }
  @media (hover: hover) {
    button:hover {
      background: var(--raised);
    }
  }
  .who {
    display: grid;
    min-width: 0;
    line-height: 1.35;
  }
  strong {
    font-size: 17px;
    font-weight: 500;
  }
  .who span {
    overflow: hidden;
    color: var(--ink-2);
    font-size: 14px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .who .live {
    color: var(--ink);
  }
  .who .lost {
    color: var(--stop);
  }
  .left {
    color: var(--ink-2);
    font-size: 26px;
  }
  .low {
    color: var(--signal);
  }
  .bar {
    grid-column: 2 / -1;
  }
  .new {
    grid-template-columns: 40px 1fr;
    justify-items: center;
    min-height: 48px;
    padding-block: 4px;
    color: var(--ink-2);
    font-weight: 500;
  }
  .new {
    justify-items: start;
  }
  .new :global(svg) {
    justify-self: center;
  }
</style>
