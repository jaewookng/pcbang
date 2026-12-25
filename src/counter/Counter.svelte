<script lang="ts">
  import { LogOut, Search, Volume2, VolumeOff } from '@lucide/svelte'
  import { post } from '../lib/api'
  import { money, timeOfDay } from '../lib/format'
  import { pick, t } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { clock } from '../lib/line.svelte'
  import { desk } from './desk.svelte'
  import Floor from './Floor.svelte'
  import Members from './Members.svelte'
  import Menu from './Menu.svelte'
  import Rail from './Rail.svelte'
  import Sales from './Sales.svelte'
  import SignIn from './SignIn.svelte'
  import Slip from './Slip.svelte'

  const tabs = [
    ['floor', 'F1'],
    ['members', 'F2'],
    ['menu', 'F4'],
    ['sales', 'F6'],
  ] as const
  let tab = $state<(typeof tabs)[number][0]>('floor')
  let query = $state('')
  let finder = $state<HTMLInputElement>()
  let dialog = $state<HTMLDialogElement>()

  const seats = $derived(desk.floor?.seats ?? [])
  const used = $derived(seats.filter((s) => s.session).length)

  $effect(() => {
    if (desk.question) dialog?.showModal()
    else dialog?.close()
  })

  /** A number goes to that seat, anything else to the customer whose name starts that way. */
  function find(event: SubmitEvent) {
    event.preventDefault()
    const wanted = query.trim().toLowerCase()
    if (!wanted) return
    const seat = seats.find((s) => String(s.id) === wanted) ?? seats.find((s) => s.session?.ticket === wanted || s.session?.name.toLowerCase().startsWith(wanted))
    if (!seat) return desk.show(t('nobody_found'))
    tab = 'floor'
    query = ''
    finder?.blur()
    void desk.pick(seat)
  }

  function keys(event: KeyboardEvent) {
    const target = tabs.find(([, key]) => key === event.key)
    if (target) tab = target[0]
    else if (event.key === 'F3') finder?.select()
    else if (event.key === 'Escape' && !desk.question) {
      if (desk.moving !== undefined) desk.moving = undefined
      else desk.selected = undefined
      return
    } else return
    event.preventDefault()
  }

  async function signOut() {
    await post('counter/sign-out')
    desk.line.open()
  }
</script>

<svelte:window onkeydown={keys} />

{#if desk.line.status === 'refused'}
  <SignIn done={() => desk.line.open()} />
{:else if desk.venue && desk.floor}
  <div class="counter">
    <header>
      <h1 class="sign">{pick(desk.venue.name)}</h1>
      <nav>
        {#each tabs as [name, key] (name)}
          <button aria-current={tab === name ? 'page' : undefined} onclick={() => (tab = name)}>{t(name)}<kbd class="keycap">{key}</kbd></button>
        {/each}
      </nav>
      <form onsubmit={find}>
        <Search size={16} />
        <input class="field" bind:this={finder} bind:value={query} placeholder={t('find')} aria-label={t('find')} autocomplete="off" spellcheck="false" />
        <kbd class="keycap">F3</kbd>
      </form>
      <dl>
        <div><dt>{t('in_use')}</dt><dd class="sign">{used}</dd></div>
        <div><dt>{t('free')}</dt><dd class="sign">{seats.length - used}</dd></div>
        <div><dt>{t('today')}</dt><dd class="sign">{money(desk.floor.today.total)}</dd></div>
      </dl>
      <div class="tools">
        <button class="icon" aria-pressed={desk.sound} title={t(desk.sound ? 'sound_on' : 'sound_off')} aria-label={t(desk.sound ? 'sound_on' : 'sound_off')} onclick={() => desk.toggleSound()}>
          {#if desk.sound}<Volume2 size={18} />{:else}<VolumeOff size={18} />{/if}
        </button>
        <LanguageSwitch />
        <button class="icon" title={t('sign_out')} aria-label={t('sign_out')} onclick={signOut}><LogOut size={18} /></button>
        <time class="sign">{timeOfDay(clock.now)}</time>
      </div>
    </header>

    {#if tab === 'floor'}
      <aside class="scroll"><Slip /></aside>
      <main><Floor venue={desk.venue} {seats} /></main>
      <aside class="scroll rail"><Rail floor={desk.floor} /></aside>
    {:else}
      <main class="page scroll">
        {#if tab === 'members'}<Members />
        {:else if tab === 'menu'}<Menu menu={desk.venue.menu} />
        {:else}<Sales />{/if}
      </main>
    {/if}
  </div>
{/if}

<dialog bind:this={dialog} oncancel={(e) => (e.preventDefault(), desk.question?.answer(false))}>
  {#if desk.question}
    {const { text, yes, no, answer } = $derived(desk.question)}
    <p>{text}</p>
    <div>
      <button class="button" onclick={() => answer(false)}>{no}</button>
      <button class="button main" onclick={() => answer(true)}>{yes}</button>
    </div>
  {/if}
</dialog>

{#if desk.line.status === 'lost'}
  <p class="toast lost" role="alert">{t('no_connection_long')}</p>
{:else if desk.toast}
  <p class="toast" role="status">{desk.toast}</p>
{/if}

<style>
  .counter {
    display: grid;
    grid-template: 64px minmax(0, 1fr) / 336px minmax(0, 1fr) 320px;
    height: 100%;
  }
  header {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 24px;
    padding: 0 24px;
    border-bottom: 1px solid var(--line);
    white-space: nowrap;
  }
  h1 {
    font-size: 24px;
  }
  nav {
    display: flex;
    gap: 4px;
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 12px;
    border-radius: 8px;
    color: var(--ink-2);
    font-weight: 500;
  }
  nav button:hover {
    color: var(--ink);
  }
  nav [aria-current] {
    background: var(--raised);
    color: var(--ink);
  }
  form {
    position: relative;
    display: flex;
    align-items: center;
    width: 208px;
  }
  form .field {
    height: 36px;
    padding: 0 40px 0 36px;
  }
  form :global(svg) {
    position: absolute;
    left: 12px;
    color: var(--ink-3);
  }
  form kbd {
    position: absolute;
    right: 8px;
  }
  dl {
    display: flex;
    gap: 24px;
    margin-left: auto;
  }
  dl div {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  dt {
    color: var(--ink-2);
    font-size: 14px;
  }
  dd {
    font-size: 24px;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .tools time {
    margin-left: 12px;
    font-size: 20px;
  }
  .icon {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 6px;
    color: var(--ink-2);
  }
  .icon:hover {
    color: var(--ink);
  }

  aside {
    padding: 16px;
    border-right: 1px solid var(--line);
  }
  .rail {
    border-right: 0;
    border-left: 1px solid var(--line);
  }
  main {
    min-width: 0;
    min-height: 0;
  }
  .page {
    grid-column: 1 / -1;
    padding: 32px;
  }

  dialog {
    width: min(440px, calc(100vw - 32px));
    padding: 24px;
    border: 1px solid var(--line-2);
    border-radius: 14px;
    background: var(--wall);
    color: var(--ink);
    font-size: 17px;
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.6);
  }
  dialog div {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 24px;
  }

  .toast {
    position: fixed;
    z-index: 10;
    left: 50%;
    bottom: 32px;
    transform: translateX(-50%);
    padding: 12px 20px;
    border-radius: 8px;
    background: var(--ink);
    color: var(--signal-ink);
    font-weight: 500;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.4);
  }
  .lost {
    background: var(--stop);
    color: #1b0a0b;
  }

  @media (max-width: 1500px) {
    .counter {
      grid-template-columns: 304px minmax(0, 1fr) 288px;
    }
    header {
      gap: 16px;
      padding: 0 16px;
    }
    nav .keycap,
    dl div:nth-child(2) {
      display: none;
    }
  }
</style>
