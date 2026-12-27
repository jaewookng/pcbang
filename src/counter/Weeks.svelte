<script lang="ts">
  // How long games were open on each of the last 28 days, with a line at what was allowed.
  import { dayShort, duration, minutesOf } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import type { Past } from '../lib/types'

  let { past, day, choose }: { past: Past[]; day: string; choose: (day: string) => void } = $props()

  const HOUR = 3600
  const most = $derived(Math.max(HOUR, ...past.map((p) => Math.max(p.used, p.allow ?? 0))))
  /** Whole hours, and never more than four lines. */
  const every = $derived(Math.max(1, Math.ceil(most / HOUR / 4)))
  const top = $derived(Math.ceil(most / HOUR / every) * every * HOUR)
  const lines = $derived(Array.from({ length: top / HOUR / every + 1 }, (_, i) => i * every))
  const y = (seconds: number) => (seconds / top) * 100

  const mean = $derived(past.reduce((sum, p) => sum + p.used, 0) / Math.max(1, past.length))
  let tip = $state<number>()
  const told = (p: Past) => {
    const played = p.used ? t('played_for', { time: duration(minutesOf(p.used)) }) : t('nothing_played')
    return `${dayShort(p.day)}: ${played}${p.allow === null ? '' : `, ${t('allowed_for', { time: duration(Math.round(p.allow / 60)) })}`}`
  }
</script>

<figure>
  <figcaption>
    <h2>{t('last_weeks')}</h2>
    <p class="muted">{t('mean', { time: duration(Math.round(mean / 60)) })}</p>
    <p class="key muted"><i></i>{t('allowed')}</p>
  </figcaption>
  <div class="plot">
    {#each lines as h (h)}<p class="grid" style:bottom="{y(h * HOUR)}%"><span>{h ? duration(h * 60) : '0'}</span></p>{/each}
    <div class="bars">
      {#each past as p, i (p.day)}
        <button aria-pressed={p.day === day} aria-label={told(p)} onclick={() => choose(p.day)} onpointerenter={() => (tip = i)} onpointerleave={() => (tip = undefined)} onfocus={() => (tip = i)} onblur={() => (tip = undefined)}>
          {#if p.used}<i class="bar" style:height="{y(p.used)}%"></i>{/if}
          {#if p.allow !== null}<i class="allow" style:bottom="{y(p.allow)}%"></i>{/if}
        </button>
      {/each}
    </div>
    {#if tip !== undefined && past[tip]}
      <p class="tip" style:left="clamp(136px, {((tip + 0.5) / past.length) * 100}%, 100% - 136px)" style:bottom="calc({y(Math.max(past[tip]!.used, past[tip]!.allow ?? 0))}% + 8px)">{told(past[tip]!)}</p>
    {/if}
  </div>
  <p class="ends muted"><span>{dayShort(past[0]!.day)}</span><span>{dayShort(past.at(-1)!.day)}</span></p>
</figure>

<style>
  figure {
    margin: 0;
  }
  figcaption {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 16px;
    margin-bottom: 24px;
  }
  h2 {
    font-size: 17px;
    font-weight: 500;
  }
  figcaption p {
    font-size: 14px;
  }
  .key {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
  }
  .key i {
    width: 16px;
    height: 2px;
    background: var(--ink-2);
  }
  .plot {
    position: relative;
    height: 128px;
    margin-left: 40px;
  }
  .grid {
    position: absolute;
    inset-inline: 0;
    height: 1px;
    background: var(--line);
  }
  .grid span {
    position: absolute;
    right: calc(100% + 8px);
    transform: translateY(-50%);
    color: var(--ink-3);
    font-size: 13px;
    line-height: 1;
    white-space: nowrap;
  }
  .bars {
    position: absolute;
    inset: 0;
    display: flex;
  }
  .bars button {
    position: relative;
    flex: 1;
    min-width: 0;
    touch-action: pan-y;
  }
  .bar {
    position: absolute;
    inset: auto 2px 0;
    max-width: 20px;
    min-height: 2px;
    margin: 0 auto;
    border-radius: 4px 4px 0 0;
    background: #6f6f76;
  }
  .allow {
    position: absolute;
    inset-inline: 0;
    height: 2px;
    max-width: 24px;
    margin: 0 auto -1px;
    background: var(--ink-2);
    box-shadow: 0 0 0 1px var(--floor);
  }
  [aria-pressed='true'] .bar {
    background: var(--signal);
  }
  @media (hover: hover) {
    .bars button:hover .bar {
      background: #8f8f96;
    }
    .bars [aria-pressed='true']:hover .bar {
      background: var(--signal);
    }
  }
  .tip {
    position: absolute;
    z-index: 2;
    transform: translateX(-50%);
    padding: 6px 10px;
    border-radius: 6px;
    background: var(--ink);
    color: var(--signal-ink);
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
    pointer-events: none;
  }
  .ends {
    display: flex;
    justify-content: space-between;
    margin: 8px 0 0 40px;
    font-size: 13px;
  }
</style>
