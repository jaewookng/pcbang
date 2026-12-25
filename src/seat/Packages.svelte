<script lang="ts">
  import { duration, money } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import type { Method, Package } from '../lib/types'

  let { packages, busy, buy }: { packages: Package[]; busy: boolean; buy: (minutes: number, method: Method) => void } = $props()
  let chosen = $state<number>()
  let method = $state<Method>('card')
</script>

<div class="packages">
  {#each packages as p (p.minutes)}
    <button aria-pressed={chosen === p.minutes} onclick={() => (chosen = p.minutes)}>
      <span class="sign">{duration(p.minutes)}</span><span>{money(p.price)}</span>
    </button>
  {/each}
</div>
<div class="method" role="radiogroup" aria-label={t('pay_by')}>
  {#each ['card', 'cash'] as const as m (m)}
    <button role="radio" aria-checked={method === m} onclick={() => (method = m)}>{t(m)}</button>
  {/each}
</div>
<button class="button main big" disabled={!chosen || busy} onclick={() => chosen && buy(chosen, method)}>{t('ask_counter')}</button>

<style>
  .packages,
  .method {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  button:not(.button) {
    border-radius: 8px;
    background: var(--raised);
    box-shadow: inset 0 0 0 1px transparent;
    transition: background-color 140ms var(--ease);
  }
  button:not(.button):hover {
    background: var(--raised-2);
  }
  .packages button {
    display: grid;
    gap: 4px;
    padding: 16px;
    text-align: left;
    color: var(--ink-2);
  }
  .packages .sign {
    color: var(--ink);
    font-size: 24px;
  }
  .method button {
    height: 44px;
    color: var(--ink-2);
    font-weight: 500;
  }
  [aria-pressed='true'],
  [aria-checked='true'] {
    box-shadow: inset 0 0 0 2px var(--ink) !important;
    color: var(--ink) !important;
  }
</style>
