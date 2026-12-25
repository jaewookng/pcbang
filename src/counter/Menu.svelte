<script lang="ts">
  import { money } from '../lib/format'
  import { pick, t } from '../lib/i18n.svelte'
  import type { Category } from '../lib/types'
  import { desk } from './desk.svelte'

  let { menu }: { menu: Category[] } = $props()
</script>

<div class="menu">
  <h1 class="sign">{t('menu')}</h1>
  <p class="muted">{t('menu_hint')}</p>
  <div class="board">
    {#each menu as group (group.category.en)}
      <section>
        <h2 class="sign">{pick(group.category)}</h2>
        {#each group.items as item (item.id)}
          {const out = $derived(desk.soldOut.includes(item.id))}
          <button class={{ out }} role="switch" aria-checked={!out} onclick={() => desk.act(`menu/${item.id}`, { sold_out: !out })}>
            <span class="sign">{pick(item.name)}</span><i></i><span class="price">{out ? t('sold_out') : money(item.price)}</span>
          </button>
        {/each}
      </section>
    {/each}
  </div>
</div>

<style>
  .menu {
    max-width: 1120px;
    margin: 0 auto;
  }
  h1 {
    margin-bottom: 8px;
    font-size: 32px;
  }
  .board {
    columns: 2 360px;
    column-gap: 64px;
    margin-top: 40px;
  }
  section {
    break-inside: avoid;
    margin-bottom: 40px;
  }
  h2 {
    margin-bottom: 8px;
    color: var(--signal);
    font-size: 22px;
  }
  button {
    display: flex;
    align-items: baseline;
    gap: 12px;
    width: 100%;
    min-height: 48px;
    padding: 8px 0;
  }
  button .sign {
    font-size: 24px;
    text-align: left;
  }
  i {
    flex: 1;
    min-width: 24px;
    border-bottom: 2px dotted var(--line-2);
  }
  .price {
    color: var(--ink-2);
    white-space: nowrap;
  }
  @media (hover: hover) {
    button:hover .sign {
      color: var(--signal);
    }
  }
  .out .sign {
    color: var(--ink-3);
    text-decoration: line-through;
    text-decoration-thickness: 2px;
  }
  .out .price {
    color: var(--stop);
  }
</style>
