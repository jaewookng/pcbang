<script lang="ts">
  // Whatever waits for an adult, on slips of paper like the orders in a kitchen.
  import { clock } from '../lib/clock.svelte'
  import { duration, items } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import type { Ask, Message, Order } from '../lib/types'
  import { desk, type Task } from './desk.svelte'
  import Plate from './Plate.svelte'

  /** What was asked for, and up to two smaller answers. */
  const offers = (minutes: number) => [minutes, ...[60, 30, 15].filter((m) => m < minutes).slice(0, 2)]
  const ago = (at: number) => {
    const minutes = Math.floor((clock.now - at) / 60)
    return minutes > 0 ? t('ago', { time: duration(minutes) }) : t('just_now')
  }
</script>

{#snippet slip(task: Task, title: string)}
  <header>
    <Plate number={task.seat} />
    <h2>{title}</h2>
    <time class="muted">{ago(task.at)}</time>
  </header>
{/snippet}

{#snippet wish(task: Task, ask: Ask)}
  {@render slip(task, t('asks_for', { name: desk.name(ask.seat), time: duration(ask.minutes) }))}
  {#if ask.note}<p>{ask.note}</p>{/if}
  <div>
    {#each offers(ask.minutes) as minutes, i (minutes)}
      <button class={['button', { main: !i }]} onclick={() => desk.act(`asks/${ask.id}`, { minutes })}>{t('give', { time: duration(minutes) })}</button>
    {/each}
    <button class="button" onclick={() => desk.act(`asks/${ask.id}`, { minutes: 0 })}>{t('no')}</button>
  </div>
{/snippet}

{#snippet snack(task: Task, order: Order)}
  {@render slip(task, t('would_like', { name: desk.name(order.seat) }))}
  <p class="items">{items(order.items)}</p>
  {#if order.note}<p>{order.note}</p>{/if}
  <div>
    {#if order.state === 'new'}
      <button class="button main" onclick={() => desk.act(`orders/${order.id}`, { to: 'coming' })}>{t('on_its_way')}</button>
      <button class="button" onclick={() => desk.act(`orders/${order.id}`, { to: 'cancelled' })}>{t('no')}</button>
    {:else}
      <button class="button main" onclick={() => desk.act(`orders/${order.id}`, { to: 'served' })}>{t('served')}</button>
    {/if}
  </div>
{/snippet}

{#snippet talk(task: Task, said: Message[])}
  {const calls = $derived(said.some((m) => m.kind === 'call'))}
  {@render slip(task, t(calls ? 'calls_you' : 'says', { name: desk.name(task.seat) }))}
  {#each said.filter((m) => m.body).slice(-3) as message (message.id)}<p>{message.body}</p>{/each}
  <div>
    <button class="button main" onclick={() => desk.show(task.seat, 'talk')}>{t('answer')}</button>
    <button class="button" onclick={() => desk.act(`seats/${task.seat}/read`)}>{t('seen')}</button>
  </div>
{/snippet}

<div class="waiting" aria-live="polite">
  {#each desk.tasks as task (task.key)}
    <article class="slip">
      {#if 'ask' in task}{@render wish(task, task.ask)}{:else if 'order' in task}{@render snack(task, task.order)}{:else}{@render talk(task, task.said)}{/if}
    </article>
  {/each}
</div>

<style>
  .waiting {
    display: grid;
    gap: 8px;
  }
  article {
    display: grid;
    gap: 8px;
    padding: 12px;
  }
  header {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 12px;
  }
  h2 {
    font-weight: 600;
    line-height: 1.3;
  }
  time {
    font-size: 13px;
  }
  .items {
    font-family: var(--sign);
    font-size: 20px;
    line-height: 1.3;
  }
  div {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .button {
    flex: 1 1 auto;
    padding: 0 12px;
  }
</style>
