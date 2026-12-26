<script lang="ts">
  // The to-do list. Paper means money.
  import { X } from '@lucide/svelte'
  import { duration, money } from '../lib/format'
  import { pick, t } from '../lib/i18n.svelte'
  import { clock } from '../lib/line.svelte'
  import type { Knock, Method, Order } from '../lib/types'
  import { desk, type Task } from './desk.svelte'

  /** The way to a seat, which is longer from the monitor than from the floor. */
  let { open = (seat) => (desk.selected = seat) }: { open?: (seat: number) => void } = $props()

  function ago(at: number) {
    const minutes = Math.floor((clock.now - at) / 60)
    return minutes < 1 ? t('just_now') : t('minutes_ago', { n: minutes })
  }

  function pays(o: Order) {
    if (o.method === 'card') return t('pays_card')
    return o.tender ? t('pays_note', { note: money(o.tender), change: money(o.tender - o.total) }) : t('pays_exact')
  }

  async function cancel(o: Order) {
    if (await desk.ask(t('cancel_order_sure'), t('yes_cancel'), t('keep'))) await desk.act(`orders/${o.id}/cancel`)
  }
</script>

{#snippet join(knock: Knock)}
  {let picked = $state<number>()}
  {const seat = $derived(picked !== undefined && knock.seats.includes(picked) ? picked : knock.seats[0])}
  <p class="line"><b>{t('wants_in', { name: knock.name })}</b></p>
  <label class="which">
    <span class="muted">{t('seat')}</span>
    <select class="field" value={seat} onchange={(e) => (picked = Number(e.currentTarget.value))}>
      {#each knock.seats as n (n)}<option value={n}>{n}</option>{/each}
    </select>
  </label>
  <div class="two">
    <button class="button main" onclick={() => desk.act(`knocks/${knock.id}/let-in`, { seat })}>{t('let_in')}</button>
    <button class="button" onclick={() => desk.act(`knocks/${knock.id}/turn-away`)}>{t('turn_away')}</button>
  </div>
{/snippet}

{#snippet head(task: Task)}
  <button class="head" onclick={() => open(task.seat)}>
    <span class="sign">{task.seat}</span><time>{ago(task.at)}</time>
  </button>
{/snippet}

{#snippet pay(label: string, take: (method: Method) => void)}
  <div class="pay">
    <span class="muted">{label}</span>
    <button class="button" onclick={() => take('card')}>{t('card')}</button>
    <button class="button" onclick={() => take('cash')}>{t('cash')}</button>
  </div>
{/snippet}

<h2>{t('to_do')}{#if desk.tasks.length}<span>{desk.tasks.length}</span>{/if}</h2>
{#if !desk.tasks.length}<p class="muted">{t('nothing_to_do')}</p>{/if}
<ol>
  {#each desk.tasks as task (task.key)}
    {#if 'knock' in task}
      <li class="talk">{@render join(task.knock)}</li>
    {:else if 'order' in task}
      {const o = $derived(task.order)}
      <li class="slip">
        {@render head(task)}
        {#if !o.paid || o.state !== 'served'}
          <button class="cancel" aria-label={t('yes_cancel')} title={t('yes_cancel')} onclick={() => cancel(o)}><X size={16} /></button>
        {/if}
        {#if o.kind === 'time'}
          <p class="line"><b>{t('time_for', { time: duration(o.minutes) })}</b>{#if o.name}<span>{o.name}</span>{/if}</p>
        {:else}
          {#each o.lines as line (line.item)}
            <p class="line"><b>{pick(line.name)}</b>{#if line.qty > 1}<b>{line.qty}</b>{/if}</p>
          {/each}
          {#if o.note}<p class="note">{o.note}</p>{/if}
        {/if}
        <p class="line sum"><span>{o.paid ? t('paid') : pays(o)}</span><b>{money(o.total)}</b></p>
        {#if o.kind === 'food' && o.state !== 'served'}
          <button class="button main" onclick={() => desk.act(`orders/${o.id}/advance`)}>{t(o.state === 'new' ? 'make_it' : 'serve_it')}</button>
        {/if}
        {#if !o.paid && (o.kind === 'time' || o.state !== 'new')}{@render pay(t('paid_by'), (method) => desk.act(`orders/${o.id}/pay`, { method }))}{/if}
      </li>
    {:else if 'talk' in task}
      <li class="talk">
        {@render head(task)}
        {#each task.talk.slice(-3) as m (m.id)}<p>{m.kind === 'call' ? t('staff_called') : m.body}</p>{/each}
        <div class="two">
          <button class="button" onclick={() => (open(task.seat), (desk.replying = true))}>{t('reply')}</button>
          <button class="button" onclick={() => desk.act(`seats/${task.seat}/read`)}>{t('done')}</button>
        </div>
      </li>
    {:else}
      <li class="slip">
        {@render head(task)}
        <p class="line sum"><span>{t('wants_to_pay')}</span><b>{money(task.due)}</b></p>
        {@render pay(t('paid_by'), (method) => desk.act(`seats/${task.seat}/settle`, { method }))}
      </li>
    {/if}
  {/each}
</ol>

<style>
  h2 {
    display: flex;
    gap: 8px;
    margin-bottom: 12px;
    font-weight: 500;
  }
  h2 span {
    color: var(--ink-2);
  }
  ol {
    display: grid;
    gap: 8px;
  }
  li {
    position: relative;
    display: grid;
    gap: 4px;
    padding: 12px;
    font-size: 14px;
  }
  .talk {
    border-radius: 8px;
    background: var(--raised);
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 12px;
    width: 100%;
    text-align: left;
  }
  @media (pointer: coarse) {
    .head {
      margin: -8px 0;
      padding: 8px 0;
    }
  }
  .head .sign {
    font-size: 28px;
  }
  .talk .head .sign {
    color: var(--signal);
  }
  .head time {
    color: var(--ink-2);
  }
  .slip .head time {
    color: var(--paper-ink-2);
  }
  .cancel {
    position: absolute;
    top: 8px;
    right: 8px;
    display: grid;
    place-items: center;
    width: max(24px, var(--tap));
    height: max(24px, var(--tap));
    border-radius: 4px;
    color: var(--paper-ink-2);
  }
  @media (hover: hover) {
    .cancel:hover {
      color: var(--paper-stop);
    }
  }
  .line {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }
  .note {
    padding: 4px 8px;
    background: var(--paper-2);
  }
  .sum {
    margin-top: 4px;
    padding: 8px 0;
    border-top: 1px solid var(--paper-line);
  }
  .sum b {
    white-space: nowrap;
  }
  .button {
    min-height: max(36px, var(--tap));
    padding: 0 12px;
  }
  .pay {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .pay span {
    margin-right: auto;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    margin-top: 8px;
  }
  .talk .button:not(.main) {
    background: var(--raised-2);
  }
  .which {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 8px;
  }
  .which .field {
    width: auto;
    height: max(40px, var(--tap));
    padding: 0 12px;
    font-weight: 500;
  }
</style>
