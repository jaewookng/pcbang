<script lang="ts">
  import { BellRing, LockKeyhole, MessageSquare, MonitorOff, Pause, Utensils } from '@lucide/svelte'
  import { hoursMinutes, money } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { gameName } from '../lib/names'
  import TimeBar from '../lib/TimeBar.svelte'
  import { leftOf, playedOf, shareOf, toneOf } from '../lib/time'
  import type { FloorSeat } from '../lib/types'
  import { desk } from './desk.svelte'

  let { seat }: { seat: FloorSeat } = $props()

  const s = $derived(seat.session)
  const orders = $derived(desk.floor!.orders.filter((o) => o.seat === seat.id))
  const called = $derived(seat.unread.some((m) => m.kind === 'call'))
  // The number lights up yellow while something at this seat waits for staff.
  const waiting = $derived(seat.unread.length > 0 || orders.some((o) => o.state !== 'served'))
  const lost = $derived(!!s && !seat.online)
  const game = $derived(desk.monitor?.pcs.find((pc) => pc.seat === seat.id)?.games.at(-1))
</script>

<button
  class={['tile', { on: s, off: !s && !seat.online, over: s?.state === 'expired', dim: desk.moving !== undefined && (s || seat.for_show) }]}
  aria-pressed={desk.selected === seat.id}
  aria-label={t('seat_n', { seat: seat.id })}
  onclick={() => desk.pick(seat)}
>
  <span class="top">
    <span class={['sign number', { waiting }]}>{seat.id}</span>
    <span class="marks">
      {#if called}<BellRing size={16} />{:else if seat.unread.length}<MessageSquare size={16} />{/if}
      {#if orders.some((o) => o.kind === 'food' && o.state !== 'served')}<Utensils size={16} />{/if}
      {#if lost}<MonitorOff size={16} class="lost" />{:else if s?.away}<LockKeyhole size={16} />{:else if s?.state === 'paused'}<Pause size={16} />{/if}
    </span>
  </span>
  {#if s}
    <span class="name">{game ? gameName(game, desk.venue) : s.guest ? t('guest') : s.name}</span>
    {#if s.state === 'settling'}
      <span class="due">{money(s.due)}</span>
    {:else if s.state === 'expired'}
      <span class="time small">{t('held')}</span>
    {:else}
      <span class="sign time">{s.mode === 'prepaid' ? hoursMinutes(leftOf(s)) : `+${hoursMinutes(playedOf(s))}`}</span>
    {/if}
    {#if s.mode === 'prepaid' && s.state !== 'settling'}<span class="bar"><TimeBar share={shareOf(s)} tone={toneOf(s)} /></span>{/if}
  {:else if !seat.online}
    <span class="name">{t('pc_off')}</span>
  {:else if seat.ticket}
    <span class="name">{t('code')}</span>
    <span class="sign time sold">{seat.ticket.code.slice(-4)}</span>
  {/if}
</button>

<style>
  .tile {
    container-type: size;
    position: relative;
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    padding: 8px;
    overflow: hidden;
    border-radius: 6px;
    background: var(--wall);
    color: var(--ink-3);
    text-align: left;
    line-height: 1.2;
    transition: background-color 140ms var(--ease);
  }
  .on {
    background: #333337;
    color: var(--ink);
  }
  .off {
    background: none;
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .over {
    background: #4a2326;
  }
  @media (hover: hover) {
    .tile:hover {
      background: var(--raised);
    }
    .on:hover {
      background: #3d3d42;
    }
    .over:hover {
      background: #5a2a2e;
    }
  }
  .dim {
    opacity: 0.35;
  }
  .tile[aria-pressed='true'] {
    box-shadow: inset 0 0 0 2px var(--ink);
  }

  .top {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }
  .number {
    min-width: 28px;
    margin: -2px 0 0 -2px;
    padding: 2px 4px;
    border-radius: 3px;
    font-size: 24px;
    white-space: nowrap;
  }
  .number.waiting {
    background: var(--signal);
    color: var(--signal-ink);
    text-align: center;
  }
  .marks {
    display: flex;
    gap: 4px;
    color: var(--signal);
  }
  .marks :global(.lost) {
    color: var(--stop);
  }
  .name {
    margin-top: auto;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .on .name {
    color: var(--ink-2);
  }
  .time {
    margin-top: 4px;
    font-size: 24px;
    white-space: nowrap;
  }
  .sold {
    color: var(--ink);
  }
  .small {
    font-size: 14px;
    font-weight: 500;
  }
  .due {
    align-self: flex-start;
    margin: 4px 0 0 -2px;
    padding: 2px 6px;
    border-radius: 2px;
    background: var(--paper);
    color: var(--paper-ink);
    font-size: 14px;
    font-weight: 700;
    white-space: nowrap;
  }
  .bar {
    position: absolute;
    inset: auto 0 0;
  }

  /* Small counter screens, or big floors. Times and amounts shrink with the tile, so they stay whole. */
  @media (max-width: 1339px) {
    .tile {
      padding: 6px 5px 8px;
    }
  }
  @container (max-width: 72px) {
    .top {
      flex-direction: column;
      gap: 4px;
    }
    .number {
      font-size: 20px;
    }
    .name {
      font-size: 12px;
    }
    .time {
      margin-top: 2px;
      font-size: min(20px, 42cqw);
    }
    .due {
      align-self: stretch;
      margin: 2px -3px 0;
      padding: 2px 0;
      font-size: min(14px, 28cqw);
      text-align: center;
    }
    .small {
      font-size: 12px;
      white-space: normal;
    }
  }
  @container (max-height: 88px) {
    .name {
      display: none;
    }
    .time,
    .due {
      margin-top: auto;
    }
  }
</style>
