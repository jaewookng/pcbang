<script lang="ts">
  import { Minus, Plus } from '@lucide/svelte'
  import { items } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import type { Face } from '../lib/types'
  import { guard } from './guard.svelte'

  type Props = { face: Face; act: (work: Promise<unknown>) => Promise<boolean>; show: (text: string) => void }
  let { face, act, show }: Props = $props()

  const snacks = $derived(face.view.snacks ?? [])
  const orders = $derived(face.view.orders ?? [])
  let count = $state<Record<number, number>>({})
  let note = $state('')
  let busy = $state(false)
  const total = $derived(snacks.reduce((sum, s) => sum + (s.gone ? 0 : (count[s.id] ?? 0)), 0))

  const add = (id: number, by: number) => (count[id] = Math.min(20, Math.max(0, (count[id] ?? 0) + by)))
  async function order() {
    busy = true
    const wanted = Object.fromEntries(snacks.filter((s) => !s.gone && count[s.id]).map((s) => [s.id, count[s.id]]))
    if (await act(guard.do('order', { items: wanted, text: note }))) {
      ;[count, note] = [{}, '']
      show(t('ordered'))
    }
    busy = false
  }
</script>

<div class="snacks scroll">
  <h1 class="sign">{t('snacks')}</h1>
  {#if orders.length}
    <ul class="orders">
      {#each orders as one (one.id)}
        <li class="slip">
          <p class="sign">{items(one.items)}</p>
          <p class="muted">{t(`order_${one.state}`)}</p>
          {#if one.state === 'new'}<button class="button" onclick={() => act(guard.do('cancel', { order: one.id }))}>{t('cancel')}</button>{/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if snacks.length}
    <ul class="menu">
      {#each snacks as snack (snack.id)}
        <li class={{ gone: snack.gone, some: count[snack.id] }}>
          <span>{snack.name}{#if snack.gone}<small class="muted">{t('is_gone')}</small>{/if}</span>
          {#if !snack.gone}
            <div>
              {#if count[snack.id]}
                <button aria-label={t('one_less', { name: snack.name })} onclick={() => add(snack.id, -1)}><Minus size={18} /></button>
                <b>{count[snack.id]}</b>
              {/if}
              <button aria-label={t('one_more', { name: snack.name })} onclick={() => add(snack.id, 1)}><Plus size={18} /></button>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
    <form
      onsubmit={(e) => {
        e.preventDefault()
        void order()
      }}
    >
      <input class="field" bind:value={note} maxlength="200" placeholder={t('snack_note')} aria-label={t('snack_note')} autocomplete="off" />
      <button class="button main" disabled={!total || busy || !face.online}>{t('order')}</button>
    </form>
    {#if !face.online}<p class="muted">{t('counter_away')}</p>{/if}
  {:else}
    <p class="muted">{t('no_snacks')}</p>
  {/if}
</div>

<style>
  .snacks {
    display: grid;
    align-content: start;
    gap: 24px;
    height: 100%;
    padding: 32px;
  }
  h1 {
    font-size: 40px;
  }
  .orders {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .orders li {
    display: grid;
    justify-items: start;
    gap: 8px;
    min-width: 200px;
    padding: 12px 16px;
  }
  .orders .sign {
    font-size: 20px;
  }
  .menu {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 8px;
  }
  .menu li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 64px;
    padding: 0 12px 0 20px;
    border: 1px solid transparent;
    border-radius: 12px;
    background: var(--raised);
    font-size: 17px;
    font-weight: 500;
  }
  .menu .some {
    border-color: var(--signal);
  }
  .gone {
    color: var(--ink-3);
  }
  small {
    margin-left: 8px;
    font-size: 13px;
    font-weight: 400;
  }
  .menu div {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .menu button {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 8px;
    color: var(--ink-2);
  }
  .menu button:hover {
    background: var(--raised-2);
    color: var(--ink);
  }
  b {
    min-width: 24px;
    font-weight: 500;
    text-align: center;
  }
  form {
    display: flex;
    gap: 8px;
    max-width: 640px;
  }
  form .button {
    min-height: 48px;
    padding: 0 32px;
  }
</style>
