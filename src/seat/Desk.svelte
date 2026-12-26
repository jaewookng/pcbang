<script lang="ts">
  // The right half of the lock screen: whatever this customer has to do next.
  import { post, Problem } from '../lib/api'
  import Digits from '../lib/Digits.svelte'
  import { countdown, money } from '../lib/format'
  import { pick, t } from '../lib/i18n.svelte'
  import { clock } from '../lib/line.svelte'
  import { explain } from '../lib/problem'
  import type { Method, SeatView, Venue } from '../lib/types'
  import Packages from './Packages.svelte'

  type Props = {
    venue: Venue
    view: SeatView
    /** Somebody has tried to open this game without a code. */
    wanted: string | undefined
    act: (path: string, body?: unknown) => Promise<boolean>
  }
  let { venue, view, wanted, act }: Props = $props()

  let step = $state<'sign-in' | 'join' | 'buy' | 'buy-as-member'>('sign-in')
  let who = $state<'guest' | 'member'>('guest')
  let login = $state('')
  let password = $state('')
  let name = $state('')
  let ticket = $state('')
  let problem = $state('')
  let hint = $state('')
  let elsewhere = $state<number>()
  let busy = $state(false)

  const session = $derived(view.session)
  const asked = $derived(view.orders.find((o) => o.kind === 'time' && o.state === 'new'))
  const unpaid = $derived(view.orders.filter((o) => o.kind === 'food' && !o.paid && o.state !== 'cancelled'))

  // Nothing the last customer typed may still be there for the next one.
  $effect(() => {
    session?.id
    step = 'sign-in'
    who = 'guest'
    login = password = name = ticket = problem = hint = ''
    elsewhere = undefined
  })

  async function attempt(work: () => Promise<unknown>) {
    if (busy) return
    busy = true
    problem = ''
    try {
      await work()
    } catch (error) {
      if (error instanceof Problem && error.code === 'in_use_elsewhere') elsewhere = error.detail.seat
      else if (error instanceof Problem && error.code === 'no_time' && who === 'member') step = 'buy-as-member'
      else {
        problem = explain(error)
        if (step === 'sign-in') password = ''
      }
    } finally {
      busy = false
    }
  }

  const signIn = (move = false) =>
    attempt(() => (who === 'member' ? post('seat/sign-in', { login, password, move }) : post('seat/ticket', { ticket, move })))

  const join = () =>
    attempt(async () => {
      await post('seat/join', { login, password, name })
      hint = t('joined')
      step = 'buy-as-member'
    })

  const buy = (minutes: number, method: Method) =>
    attempt(() => post('seat/time', { minutes, method, ...(step === 'buy-as-member' && { login, password }) }))

  const unlock = () =>
    attempt(async () => {
      await post('seat/back', { password })
      password = ''
    })

  function go(to: typeof step) {
    step = to
    problem = hint = ''
    elsewhere = undefined
  }

  const form = (work: () => void) => (event: SubmitEvent) => {
    event.preventDefault()
    work()
  }
</script>

{#snippet trouble()}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
{/snippet}

{#if asked}
  <div class="stack">
    <h1 class="sign">{t('waiting_for_staff')}</h1>
    <p class="muted">{t('starts_when_paid')}</p>
    <button class="button" onclick={() => act('time/withdraw')}>{t('withdraw')}</button>
  </div>
{:else if session?.state === 'settling'}
  <div class="slip">
    <h1 class="sign">{t('pay_at_counter')}</h1>
    {#if session.charge}
      <p class="row"><span>{t('play_time')}</span><span>{money(session.charge)}</span></p>
    {/if}
    {#each unpaid as order (order.id)}
      {#each order.lines as item (item.item)}
        <p class="row"><span>{pick(item.name)}{item.qty > 1 ? ` × ${item.qty}` : ''}</span><span>{money(item.price * item.qty)}</span></p>
      {/each}
    {/each}
    <p class="row total"><span>{t('total')}</span><span>{money(session.due)}</span></p>
  </div>
{:else if session?.state === 'expired'}
  <div class="stack">
    <h1 class="sign">{t('time_is_up')}</h1>
    <p class="sign hold"><Digits value={countdown((session.hold_until ?? 0) - clock.now)} /></p>
    <p class="muted">{t('time_is_up_hint')}</p>
    <Packages packages={venue.packages} {busy} {buy} />
    {@render trouble()}
  </div>
{:else if session}
  <form class="stack" onsubmit={form(unlock)}>
    <h1 class="sign">{session.guest ? t('back_soon_guest') : t('back_soon', { name: session.name })}</h1>
    <!-- svelte-ignore a11y_autofocus -->
    <input class="field" type={session.guest ? 'text' : 'password'} inputmode={session.guest ? 'numeric' : undefined} autofocus required bind:value={password}
      placeholder={t(session.guest ? 'code' : 'password')} aria-label={t(session.guest ? 'code' : 'password')} autocomplete="off" />
    <button class="button main big" disabled={busy}>{t('unlock')}</button>
    {@render trouble()}
  </form>
{:else if elsewhere}
  <div class="stack">
    <h1 class="sign">{t('elsewhere', { seat: elsewhere })}</h1>
    <button class="button main big" disabled={busy} onclick={() => signIn(true)}>{t('move_here')}</button>
    <button class="button" onclick={() => (elsewhere = undefined)}>{t('back')}</button>
    {@render trouble()}
  </div>
{:else if step === 'buy' || step === 'buy-as-member'}
  <div class="stack">
    <h1 class="sign">{t('how_long')}</h1>
    {#if step === 'buy-as-member'}<p class="muted">{hint || t('no_time')}</p>{/if}
    <Packages packages={venue.packages} {busy} {buy} />
    {@render trouble()}
    <button class="button" onclick={() => go('sign-in')}>{t('back')}</button>
  </div>
{:else if step === 'join'}
  <form class="stack" onsubmit={form(join)}>
    <h1 class="sign">{t('become_member')}</h1>
    <!-- svelte-ignore a11y_autofocus -->
    <input class="field" autofocus required maxlength="30" bind:value={name} placeholder={t('your_name')} aria-label={t('your_name')} autocomplete="off" />
    <label>
      <input class="field" required maxlength="20" bind:value={login} placeholder={t('member_id')} aria-label={t('member_id')} autocomplete="off" spellcheck="false" />
      <span class="muted">{t('id_hint')}</span>
    </label>
    <label>
      <input class="field" type="password" required minlength="6" bind:value={password} placeholder={t('password')} aria-label={t('password')} autocomplete="new-password" />
      <span class="muted">{t('password_hint')}</span>
    </label>
    <button class="button main big" disabled={busy}>{t('become_member')}</button>
    {@render trouble()}
    <button type="button" class="button" onclick={() => go('sign-in')}>{t('back')}</button>
  </form>
{:else}
  <form class="stack" onsubmit={form(() => signIn())}>
    <h1 class="sign">{wanted ? t('opens_here', { game: wanted }) : t('seat_free')}</h1>
    <div class="tabs" role="tablist">
      {#each ['guest', 'member'] as const as tab (tab)}
        <button type="button" role="tab" aria-selected={who === tab} onclick={() => ((who = tab), (problem = ''))}>{t(tab === 'guest' ? 'code' : 'member')}</button>
      {/each}
    </div>
    {#if who === 'member'}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" autofocus required bind:value={login} placeholder={t('member_id')} aria-label={t('member_id')} autocomplete="off" spellcheck="false" />
      <input class="field" type="password" required bind:value={password} placeholder={t('password')} aria-label={t('password')} autocomplete="off" />
    {:else}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" autofocus inputmode="numeric" required maxlength="20" bind:value={ticket} placeholder={t('code')} aria-label={t('code')} autocomplete="off" />
      <p class="muted">{t('code_hint')}</p>
    {/if}
    <button class="button main big" disabled={busy}>{t('start')}</button>
    {@render trouble()}
    <div class="other">
      <button type="button" class="button" onclick={() => go('buy')}>{t('buy_time')}</button>
      <button type="button" class="button" onclick={() => go('join')}>{t('become_member')}</button>
    </div>
  </form>
{/if}

<style>
  .stack {
    display: grid;
    gap: 12px;
  }
  h1 {
    margin-bottom: 12px;
    font-size: 32px;
    line-height: 1.2;
    text-wrap: balance;
  }
  .hold {
    color: var(--stop);
    font-size: 72px;
  }
  .tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    border-bottom: 1px solid var(--line-2);
    margin-bottom: 8px;
  }
  .tabs button {
    height: 44px;
    margin-bottom: -1px;
    border-bottom: 2px solid transparent;
    color: var(--ink-2);
    font-weight: 500;
  }
  .tabs [aria-selected='true'] {
    border-color: var(--ink);
    color: var(--ink);
  }
  .other {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 12px;
  }
  label .muted {
    display: block;
    margin-top: 4px;
    font-size: 13px;
  }
  .slip {
    padding: 24px;
  }
  @media (max-height: 640px) {
    .stack {
      gap: 8px;
    }
    h1 {
      margin-bottom: 0;
      font-size: 28px;
    }
    .tabs,
    .other {
      margin-block: 0;
    }
  }
</style>
