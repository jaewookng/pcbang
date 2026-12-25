<script lang="ts">
  // The board on the wall of a snack bar on the left, the order slip on the right.
  import { Minus, Plus } from '@lucide/svelte'
  import { money, notesFor, timeOfDay } from '../lib/format'
  import { pick, t, type Key } from '../lib/i18n.svelte'
  import type { Category, Item, Method, SeatView } from '../lib/types'

  type Props = { menu: Category[]; soldOut: string[]; view: SeatView; act: (path: string, body?: unknown) => Promise<boolean> }
  let { menu, soldOut, view, act }: Props = $props()

  let cart = $state<Record<string, number>>({})
  let method = $state<Method>('card')
  let tender = $state<number | null>(null)
  let note = $state('')
  let busy = $state(false)

  const items = $derived(menu.flatMap((c) => c.items))
  const lines = $derived(items.filter((i) => cart[i.id] && !soldOut.includes(i.id)).map((i) => ({ item: i, qty: cart[i.id]! })))
  const total = $derived(lines.reduce((sum, l) => sum + l.item.price * l.qty, 0))
  const notes = $derived(notesFor(total))
  const earlier = $derived(view.orders.filter((o) => o.kind === 'food'))

  $effect(() => {
    if (tender !== null && !notes.includes(tender)) tender = null
  })

  const change = (item: Item, by: number) => (cart[item.id] = Math.min(20, Math.max(0, (cart[item.id] ?? 0) + by)))

  async function send() {
    busy = true
    const order = { items: Object.fromEntries(lines.map((l) => [l.item.id, l.qty])), method, tender: method === 'cash' ? tender : null, note }
    if (await act('food', order)) {
      cart = {}
      note = ''
      tender = null
    }
    busy = false
  }
</script>

<div class="food">
  <div class="scroll"><div class="board">
    {#each menu as group (group.category.en)}
      <section>
        <h2 class="sign">{pick(group.category)}</h2>
        <ul>
          {#each group.items as item (item.id)}
            {const out = $derived(soldOut.includes(item.id))}
            <li class={{ out }}>
              <button class="dish" disabled={out} onclick={() => change(item, 1)}>
                <span class="sign">{pick(item.name)}</span>
                <i></i>
                <span class="price">{out ? t('sold_out') : money(item.price)}</span>
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div></div>

  <div class="side scroll">
    <section class="slip">
      <header class="row"><h2 class="sign">{t('your_order')}</h2><span class="sign">{t('seat_n', { seat: view.seat })}</span></header>
      {#if !lines.length}
        <p class="muted empty">{t('empty_order')}</p>
      {:else}
        {#each lines as { item, qty } (item.id)}
          <div class="row line">
            <span>{pick(item.name)}</span>
            <span class="steps">
              <button aria-label={t('one_less', { item: pick(item.name) })} onclick={() => change(item, -1)}><Minus size={16} /></button>
              {qty}
              <button aria-label={t('one_more', { item: pick(item.name) })} onclick={() => change(item, 1)}><Plus size={16} /></button>
            </span>
            <span class="sum">{money(item.price * qty)}</span>
          </div>
        {/each}
        <p class="row total"><span>{t('total')}</span><span>{money(total)}</span></p>

        <div class="choices" role="radiogroup" aria-label={t('pay_by')}>
          {#each ['card', 'cash'] as const as m (m)}
            <button role="radio" aria-checked={method === m} onclick={() => (method = m)}>{t(m)}</button>
          {/each}
        </div>
        {#if method === 'cash' && notes.length}
          <p class="muted">{t('bring_change')}</p>
          <div class="choices" role="radiogroup" aria-label={t('bring_change')}>
            <button role="radio" aria-checked={tender === null} onclick={() => (tender = null)}>{t('exact')}</button>
            {#each notes as n (n)}
              <button role="radio" aria-checked={tender === n} onclick={() => (tender = n)}>{money(n)}</button>
            {/each}
          </div>
        {/if}
        <input class="field" maxlength="100" bind:value={note} placeholder={t('note_kitchen')} aria-label={t('note_kitchen')} />
        <button class="button main big" disabled={busy} onclick={send}>{t('send_order')}</button>
        <p class="muted small">{t('pay_on_delivery')}</p>
      {/if}
    </section>

    {#if earlier.length}
      <section class="earlier">
        <h2>{t('earlier_orders')}</h2>
        {#each earlier as order (order.id)}
          <div>
            <p>{order.lines.map((l) => pick(l.name) + (l.qty > 1 ? ` × ${l.qty}` : '')).join(', ')}</p>
            <p class="muted">
              <span class={{ hot: order.state === 'new' || order.state === 'preparing' }}>{t(`state_${order.state}` as Key)}</span>,
              {timeOfDay(order.created_at)}
            </p>
          </div>
        {/each}
      </section>
    {/if}
  </div>
</div>

<style>
  .food {
    display: grid;
    grid-template-columns: 1fr 376px;
    height: 100%;
  }
  /* As high as its content, inside of what scrolls. Otherwise it would go on to the right, out of sight. */
  .board {
    columns: 2 360px;
    column-gap: 64px;
    padding: 40px 40px 0;
  }
  .board section {
    break-inside: avoid;
    margin-bottom: 40px;
  }
  .board h2 {
    margin-bottom: 8px;
    color: var(--signal);
    font-size: 22px;
  }
  .dish {
    display: flex;
    align-items: baseline;
    gap: 12px;
    width: 100%;
    min-height: 56px;
    padding: 12px 0;
  }
  .dish .sign {
    font-size: 28px;
    text-align: left;
  }
  .dish i {
    flex: 1;
    min-width: 24px;
    border-bottom: 2px dotted var(--line-2);
  }
  .price {
    color: var(--ink-2);
    font-size: 17px;
    white-space: nowrap;
  }
  .dish:hover:not(:disabled) .price,
  .dish:hover:not(:disabled) .sign {
    color: var(--signal);
  }
  .out .sign {
    color: var(--ink-3);
    text-decoration: line-through;
    text-decoration-thickness: 2px;
  }

  .side {
    display: flex;
    flex-direction: column;
    gap: 32px;
    padding: 24px 32px 24px 0;
  }
  .slip {
    display: grid;
    gap: 12px;
    padding: 20px;
  }
  .slip header {
    border-bottom: 2px solid var(--paper-ink);
    padding-top: 0;
    font-size: 24px;
  }
  .slip .row {
    padding: 8px 0;
  }
  .slip .line {
    display: grid;
    grid-template-columns: 1fr auto 76px;
    align-items: center;
    gap: 12px;
    margin-top: -12px;
  }
  .slip .total {
    margin-top: -4px;
  }
  .empty {
    padding: 24px 0;
  }
  .steps {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .steps button {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 4px;
    background: var(--paper-2);
  }
  .choices {
    display: grid;
    grid-auto-columns: 1fr;
    grid-auto-flow: column;
    gap: 4px;
  }
  .choices button {
    height: 40px;
    border-radius: 6px;
    background: var(--paper-2);
    font-weight: 500;
    font-size: 14px;
  }
  .choices [aria-checked='true'] {
    background: var(--paper-ink);
    color: var(--paper);
  }
  .small {
    font-size: 13px;
    text-align: center;
  }

  .earlier {
    display: grid;
    gap: 12px;
    padding: 0 4px;
    font-size: 14px;
  }
  .earlier h2 {
    color: var(--ink-2);
  }
  .hot {
    color: var(--signal);
  }

  /* As a window on a laptop: smaller lettering, so that the whole board is in sight. */
  @media (max-width: 1600px) {
    .food {
      grid-template-columns: 1fr 336px;
    }
    .board {
      columns: 2 240px;
      column-gap: 40px;
      padding: 24px 32px 0;
    }
    .board section {
      margin-bottom: 24px;
    }
    .board h2 {
      margin-bottom: 4px;
      font-size: 19px;
    }
    .dish {
      min-height: 44px;
      padding: 8px 0;
    }
    .dish .sign {
      font-size: 21px;
    }
    .price {
      font-size: 15px;
    }
    .side {
      padding-right: 24px;
    }
  }
</style>
