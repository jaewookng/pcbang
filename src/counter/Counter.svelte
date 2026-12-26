<script lang="ts">
  import { ChevronLeft, LogOut, Search, Volume2, VolumeOff } from '@lucide/svelte'
  import { post } from '../lib/api'
  import { money, timeOfDay } from '../lib/format'
  import { pick, t } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { clock } from '../lib/line.svelte'
  import { chime, sound } from '../lib/sound.svelte'
  import { desk } from './desk.svelte'
  import Floor from './Floor.svelte'
  import Label from './Label.svelte'
  import Members from './Members.svelte'
  import Menu from './Menu.svelte'
  import Monitor from './Monitor.svelte'
  import Rail from './Rail.svelte'
  import Sales from './Sales.svelte'
  import SignIn from './SignIn.svelte'
  import Slip from './Slip.svelte'

  const all = [
    ['monitor', 'F1'],
    ['floor', 'F2'],
    ['members', 'F4'],
    ['menu', 'F6'],
    ['sales', 'F7'],
  ] as const
  // At home the monitor comes first. In a real PC bang the seats are only browsers, which tell nothing.
  const watching = $derived(desk.home || !!desk.monitor?.pcs.length)
  const tabs = $derived(all.filter(([name]) => name !== 'monitor' || watching))
  let chosen = $state<(typeof all)[number][0]>()
  const tab = $derived(chosen ?? (watching ? 'monitor' : 'floor'))
  let query = $state('')
  let finder = $state<HTMLInputElement>()
  let dialog = $state<HTMLDialogElement>()

  const seats = $derived(desk.floor?.seats ?? [])
  const used = $derived(seats.filter((s) => s.session).length)

  // On an iPad the slip lies on top of the to-do list. The way back lights up for whatever came in since.
  const waiting = $derived(desk.tasks.map((task) => ('talk' in task ? `${task.key} ${task.talk.length}` : task.key)))
  let seen: string[] = []
  $effect(() => {
    if (!desk.seat) seen = waiting
  })
  const news = $derived(!!desk.seat && waiting.some((key) => !seen.includes(key)))
  $effect(() => {
    if (desk.question) dialog?.showModal()
    else dialog?.close()
  })

  /** A number goes to that seat or the one with that code, anything else to the customer whose name starts that way. */
  function find(event: SubmitEvent) {
    event.preventDefault()
    const wanted = query.trim().toLowerCase()
    if (!wanted) return
    const code = wanted.replace('-', '')
    const seat = seats.find((s) => String(s.id) === wanted) ?? seats.find((s) => code === (s.session?.ticket ?? s.ticket?.code) || s.session?.name.toLowerCase().startsWith(wanted))
    if (!seat) return desk.show(t('nobody_found'))
    chosen = 'floor'
    query = ''
    finder?.blur()
    void desk.pick(seat)
  }

  function keys(event: KeyboardEvent) {
    const target = tabs.find(([, key]) => key === event.key)
    if (target) chosen = target[0]
    else if (event.key === 'F3') finder?.select()
    else if (event.key === 'Escape' && !desk.question) {
      if (desk.moving !== undefined) desk.moving = undefined
      else desk.selected = undefined
      return
    } else return
    event.preventDefault()
  }

  /** From the monitor to everything else about a seat. */
  function open(seat: number) {
    desk.selected = seat
    chosen = 'floor'
  }

  // A monitor that has lost its line has to say so itself, unless the PC said goodbye.
  $effect(() => {
    if (desk.line.status !== 'lost' || desk.goodbye || !desk.home) return
    const timer = setTimeout(() => desk.ring(t('say_no_signal')), 10_000)
    return () => clearTimeout(timer)
  })

  async function signOut() {
    await post('counter/sign-out')
    desk.line.open()
  }
</script>

<svelte:window onkeydown={keys} />

{#if desk.line.status === 'refused'}
  <SignIn done={() => desk.line.open()} />
{:else if desk.venue && desk.floor}
  <div class={['counter', { picked: desk.seat }]}>
    <header>
      <h1 class="sign">{pick(desk.venue.name)}</h1>
      <nav>
        {#each tabs as [name, key] (name)}
          <button aria-current={tab === name ? 'page' : undefined} onclick={() => (chosen = name)}>{t(name)}<kbd class="keycap">{key}</kbd></button>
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
      <aside class="scroll seat">
        <button class={['back', { news }]} onclick={() => (desk.selected = undefined)}><ChevronLeft size={18} />{t('to_do')}<span>{desk.tasks.length || ''}</span></button>
        <Slip />
      </aside>
      <main><Floor venue={desk.venue} {seats} /></main>
      <aside class="scroll rail"><Rail /></aside>
    {:else}
      <main class="page scroll">
        {#if tab === 'monitor'}{#if desk.monitor}<Monitor venue={desk.venue} monitor={desk.monitor} {open} />{/if}
        {:else if tab === 'members'}<Members />
        {:else if tab === 'menu'}<Menu menu={desk.venue.menu} />
        {:else}<Sales />{/if}
      </main>
    {/if}
  </div>
  {#if tab === 'floor' && desk.label}<div class="paper"><Label {...desk.label} /></div>{/if}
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

{#if desk.line.status === 'lost' && desk.goodbye}
  <p class="toast" role="status">{t(`goodbye_${desk.goodbye}`)}</p>
{:else if desk.line.status === 'lost'}
  <p class="toast lost" role="alert">{t(desk.home ? 'say_no_signal' : 'no_connection_long')}</p>
{:else if desk.toast}
  <p class="toast" role="status">{desk.toast}</p>
{:else if desk.venue && desk.sound && !sound.ready}
  <button class="toast silent" onclick={chime}><Volume2 size={18} />{t('start_sound')}</button>
{/if}

<style>
  .counter {
    display: grid;
    grid-template: 'top top top' 64px 'seat floor rail' minmax(0, 1fr) / 336px minmax(0, 1fr) 320px;
    height: 100%;
  }
  header {
    grid-area: top;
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
    height: max(36px, var(--tap));
    padding: 0 12px;
    border-radius: 8px;
    color: var(--ink-2);
    font-weight: 500;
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
    height: max(36px, var(--tap));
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
  @media (pointer: coarse) {
    form .field {
      padding-right: 8px;
    }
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
    width: max(32px, var(--tap));
    height: max(32px, var(--tap));
    border-radius: 6px;
    color: var(--ink-2);
  }
  @media (hover: hover) {
    nav button:hover,
    .icon:hover {
      color: var(--ink);
    }
  }

  aside {
    padding: 16px;
  }
  .seat {
    grid-area: seat;
    border-right: 1px solid var(--line);
  }
  .rail {
    grid-area: rail;
    border-left: 1px solid var(--line);
  }
  main {
    grid-area: floor;
    min-width: 0;
    min-height: 0;
  }
  .page {
    grid-area: 2 / 1 / -1 / -1;
    padding: 32px;
  }
  .back {
    display: none;
    position: sticky;
    z-index: 1;
    top: 0;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 44px;
    margin-bottom: 12px;
    padding: 0 12px 0 8px;
    border-radius: 8px;
    background: var(--raised);
    font-weight: 500;
  }
  .back span {
    margin-left: auto;
  }
  .news {
    background: var(--signal);
    color: var(--signal-ink);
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
  .silent {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    background: var(--signal);
    white-space: nowrap;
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

  /* Most iPads. Beside the floor there is room for one column: the to-do list, or the slip of the
     seat that was picked. Held upright, both fit below the floor. */
  @media (max-width: 1339px) {
    .counter {
      grid-template: 'top top' 64px 'floor side' minmax(0, 1fr) / minmax(0, 1fr) 320px;
    }
    .seat,
    .rail {
      grid-area: side;
      border: 0 solid var(--line);
      border-left-width: 1px;
    }
    .picked .rail,
    .counter:not(.picked) .seat {
      display: none;
    }
    .back {
      display: flex;
    }
    form {
      width: 160px;
    }
    .tools time {
      display: none; /* an iPad shows the time above the page */
    }
    .page {
      padding: 24px;
    }
  }
  @media (max-width: 1100px) and (orientation: landscape) {
    dl div:first-child {
      display: none;
    }
  }
  @media (max-width: 1339px) and (orientation: portrait) {
    .counter {
      grid-template: 'top top' auto 'floor floor' minmax(0, 1fr) 'seat rail' minmax(0, 1fr) / 1fr 1fr;
    }
    header {
      display: grid;
      grid-template: 'name totals tools' auto 'tabs tabs find' auto / auto 1fr auto;
      gap: 4px 16px;
      padding: 8px 16px;
    }
    h1 {
      grid-area: name;
    }
    nav {
      grid-area: tabs;
      margin-left: -12px;
    }
    form {
      grid-area: find;
      justify-self: end;
      width: 208px;
    }
    dl {
      grid-area: totals;
    }
    dl div:nth-child(2) {
      display: flex;
    }
    .tools {
      grid-area: tools;
      justify-self: end;
      margin-right: -13px;
    }
    .seat,
    .counter .rail,
    .counter:not(.picked) .seat {
      display: block;
      border-width: 1px 0 0;
    }
    .seat {
      grid-area: seat;
    }
    .rail {
      grid-area: rail;
    }
    .back {
      display: none;
    }
  }

  /* When there is a label, it is all that is printed: in the middle of the paper and as big as that allows, but
     no bigger than labels are. Safari knows the height of the paper only as 100% all the way down, not as 100vh. */
  .paper {
    display: none;
  }
  @media print {
    @page {
      margin: 0;
    }
    :global(html),
    :global(body),
    :global(#app),
    .paper {
      height: 100%;
      background: #fff;
    }
    :global(#app:has(> .paper)) > :global(:not(.paper)) {
      display: none;
    }
    .paper {
      display: block;
    }
    .paper :global(> svg) {
      max-width: 100mm;
      height: 98%;
      margin: auto;
    }
  }
</style>
