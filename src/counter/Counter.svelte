<script lang="ts">
  // The page for the adults of a family: on the left the seats and whatever waits for an answer, and beside them
  // everything about one seat. On a phone they take turns, and whatever waits is on top of both.
  import { ChevronLeft, Settings as Gear, Volume2, VolumeOff } from '@lucide/svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import { t } from '../lib/i18n.svelte'
  import { chime, sound } from '../lib/sound.svelte'
  import { desk } from './desk.svelte'
  import Enter from './Enter.svelte'
  import Label from './Label.svelte'
  import NewSeat from './NewSeat.svelte'
  import Seat from './Seat.svelte'
  import Seats from './Seats.svelte'
  import Settings from './Settings.svelte'
  import Waiting from './Waiting.svelte'

  const wide = new MediaQuery('min-width: 760px')
  const seats = $derived(desk.house?.seats ?? [])
  const chosen = $derived(typeof desk.open === 'object' ? desk.seat(desk.open.seat) : undefined)
  const seat = $derived(desk.open === 'settings' || desk.open === 'new' ? undefined : (chosen ?? (wide.current ? seats[0] : undefined)))
  const inside = $derived(!!seat || desk.open === 'settings' || desk.open === 'new')

  let dialog = $state<HTMLDialogElement>()
  $effect(() => {
    if (desk.question) dialog?.showModal()
    else dialog?.close()
  })

  // Whoever relies on this page has to hear that it has lost its line.
  $effect(() => {
    if (desk.line.status !== 'lost') return
    const timer = setTimeout(() => desk.ring(t('no_line')), 10_000)
    return () => clearTimeout(timer)
  })
</script>

{#if desk.line.status === 'refused'}
  <Enter done={() => desk.leave()} />
{:else if desk.house}
  <div class={['counter', { inside }]}>
    <header>
      {#if inside && !wide.current}
        <button class="icon back" aria-label={t('back')} onclick={() => (desk.open = undefined)}>
          <ChevronLeft size={22} />{#if desk.tasks.length}<span class="sign">{desk.tasks.length}</span>{/if}
        </button>
      {/if}
      <h1 class="sign">{desk.house.family.name}</h1>
      <button class="icon" aria-pressed={desk.sound} title={t(desk.sound ? 'sound_on' : 'sound_off')} aria-label={t(desk.sound ? 'sound_on' : 'sound_off')} onclick={() => desk.toggleSound()}>
        {#if desk.sound}<Volume2 size={20} />{:else}<VolumeOff size={20} />{/if}
      </button>
      <button class="icon" aria-current={desk.open === 'settings' ? 'page' : undefined} title={t('settings')} aria-label={t('settings')} onclick={() => (desk.open = 'settings')}><Gear size={20} /></button>
    </header>

    {#if wide.current || !inside}
      <aside class="scroll">
        <Waiting />
        {#if seats.length}<Seats {seats} open={seat?.number} />{:else if !wide.current}<NewSeat />{/if}
      </aside>
    {/if}
    {#if wide.current || inside}
      <main class="scroll">
        {#if !wide.current && desk.tasks.length}<div class="first"><Waiting /></div>{/if}
        {#if desk.open === 'settings'}<Settings />
        {:else if seat}{#key seat.number}<Seat {seat} pc={desk.pcs[seat.number]} />{/key}
        {:else}<NewSeat />{/if}
      </main>
    {/if}
  </div>
{/if}

{#if desk.label}<div class="paper"><Label {...desk.label} /></div>{/if}

<dialog bind:this={dialog} oncancel={(e) => (e.preventDefault(), desk.question?.answer(false))}>
  {#if desk.question}
    {const { text, yes, answer } = $derived(desk.question)}
    <p>{text}</p>
    <div>
      <button class="button" onclick={() => answer(false)}>{t('back')}</button>
      <button class="button main" onclick={() => answer(true)}>{yes}</button>
    </div>
  {/if}
</dialog>

{#if desk.line.status === 'lost'}
  <p class="toast lost" role="alert">{t('no_line')}</p>
{:else if desk.toast}
  <p class="toast" role="status">{desk.toast}</p>
{:else if desk.house && desk.sound && !sound.ready}
  <button class="toast silent" onclick={chime}><Volume2 size={18} />{t('start_sound')}</button>
{/if}

<style>
  .counter {
    display: grid;
    grid-template: 'top main' 64px 'list main' minmax(0, 1fr) / 360px minmax(0, 1fr);
    height: 100%;
  }
  header {
    grid-area: top;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 12px 0 24px;
    border-right: 1px solid var(--line);
    background: var(--wall);
  }
  h1 {
    flex: 1;
    overflow: hidden;
    font-size: 24px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .icon {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 8px;
    color: var(--ink-2);
  }
  .icon[aria-current] {
    background: var(--raised);
    color: var(--ink);
  }
  @media (hover: hover) {
    .icon:hover {
      color: var(--ink);
    }
  }
  .back {
    display: flex;
    align-items: center;
    width: auto;
    min-width: 44px;
    margin-left: -16px;
    padding: 0 8px;
  }
  .back span {
    display: grid;
    place-items: center;
    min-width: 24px;
    height: 24px;
    border-radius: 4px;
    background: var(--paper);
    color: var(--paper-ink);
    font-size: 16px;
  }
  aside {
    grid-area: list;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 4px 12px 24px;
    border-right: 1px solid var(--line);
    background: var(--wall);
  }
  main {
    grid-area: main;
  }
  .first {
    padding: 4px 12px 20px;
  }

  @media (max-width: 1100px) {
    .counter {
      grid-template-columns: 320px minmax(0, 1fr);
    }
  }
  @media (max-width: 759px) {
    .counter {
      grid-template: 'top' 60px 'all' minmax(0, 1fr) / minmax(0, 1fr);
    }
    header,
    aside {
      border: 0;
      background: none;
    }
    aside,
    main {
      grid-area: all;
    }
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

  .silent {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    background: var(--signal);
    white-space: nowrap;
  }

  /* When a label is printed, it is all that is printed: in the middle of the paper and as big as that allows, but no
     bigger than labels are. Safari knows the height of the paper only as 100% all the way down, not as 100vh. */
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
