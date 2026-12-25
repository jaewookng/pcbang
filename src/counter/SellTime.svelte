<script lang="ts">
  // Pick an amount, then how it is paid. Two taps for the most common job at the counter.
  import { duration, money } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import type { Method, Package } from '../lib/types'
  import { desk } from './desk.svelte'

  type Props = { sell: (minutes: number, method: Method | 'free') => Promise<unknown>; free?: boolean }
  let { sell, free = false }: Props = $props()
  let chosen = $state<Package>()
  let busy = $state(false)

  async function pay(method: Method | 'free') {
    if (!chosen || busy) return
    busy = true
    if (await sell(chosen.minutes, method)) chosen = undefined
    busy = false
  }
</script>

<div class="amounts">
  {#each desk.venue!.packages as p (p.minutes)}
    <button aria-pressed={chosen === p} onclick={() => (chosen = chosen === p ? undefined : p)}><b>{duration(p.minutes)}</b><span>{money(p.price)}</span></button>
  {/each}
</div>
{#if chosen}
  <div class="pay">
    <button class="button main" disabled={busy} onclick={() => pay('card')}>{t('card')}</button>
    <button class="button main" disabled={busy} onclick={() => pay('cash')}>{t('cash')}</button>
    {#if free}<button class="button" disabled={busy} onclick={() => pay('free')}>{t('free_time')}</button>{/if}
  </div>
{/if}

<style>
  .amounts {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
  }
  .amounts button {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-content: center;
    align-items: baseline;
    gap: 0 8px;
    min-height: var(--tap);
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--paper-2);
    font-size: 14px;
  }
  @media (hover: hover) {
    .amounts button:hover {
      background: #dfd8c6;
    }
  }
  .amounts [aria-pressed='true'] {
    box-shadow: inset 0 0 0 2px var(--paper-ink);
  }
  b {
    font-weight: 700;
  }
  .amounts span {
    font-size: 13px;
  }
  .pay {
    display: flex;
    gap: 4px;
    margin-top: 4px;
  }
  .pay .button {
    flex: 1;
    padding: 0 8px;
  }
</style>
