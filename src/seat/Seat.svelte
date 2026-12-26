<script lang="ts">
  import { post } from '../lib/api'
  import { X } from '@lucide/svelte'
  import { spoken, useCurrency } from '../lib/format'
  import { lang, t, useVenueLanguage } from '../lib/i18n.svelte'
  import { clock, Line } from '../lib/line.svelte'
  import { gameName } from '../lib/names'
  import { explain } from '../lib/problem'
  import { inShell, shell, type Gate, type Program } from '../lib/shell'
  import { chime, say } from '../lib/sound.svelte'
  import { leftOf } from '../lib/time'
  import type { Rules, SeatView, Venue, Watched } from '../lib/types'
  import Dock from './Dock.svelte'
  import Home from './Home.svelte'
  import Lock from './Lock.svelte'
  import Pair from './Pair.svelte'
  import Staying from './Staying.svelte'
  import ThisPc from './ThisPc.svelte'

  let venue = $state.raw<Venue>()
  let view = $state.raw<SeatView>()
  let soldOut = $state.raw<string[]>([])
  let address = $state<string>() // where the counter opens, if this PC runs the server itself
  let pin = $state<string>() // and what it asks for there, until one is open
  let watched = $state.raw<{ pc: Watched; rules: Rules }>() // what the counter sees of this PC
  let programs = $state.raw<Program[]>() // what this PC has
  let stopped = $state.raw<Gate>() // a game that was closed, because it only opens from here
  let dialog = $state<'pc' | 'staying'>()
  let docked = $state(false)
  let playing = $state(false)
  let toast = $state('')
  let toastTimer: ReturnType<typeof setTimeout>

  const line = new Line('/ws/seat', (type, data) => {
    if (type === 'venue') {
      venue = data
      useCurrency(data.currency)
      useVenueLanguage(data.language)
    } else if (type === 'seat') view = data
    else if (type === 'sold_out') soldOut = data
    else if (type === 'beat') address = data ?? undefined
    else if (type === 'pin') pin = data ?? undefined
    else if (type === 'watched') watched = data
  })

  const look = async () => (programs = await shell.installed().catch(() => programs))
  void look()

  const session = $derived(view?.session)
  const open = $derived(!!session && !session.away && (session.state === 'active' || session.state === 'paused'))

  // Only whoever sits here turns the window into the strip and back. Whatever happens at the counter, it
  // never comes up over a game by itself.
  $effect(() => void shell.setMode(docked ? 'strip' : 'window'))
  $effect(() => void shell.speak(lang.code === 'ko'))

  addEventListener('wanted', () => {
    docked = false
    dialog = undefined
    void look()
  })
  addEventListener('closing', () => {
    if (localStorage.getItem('stays') === 'known') hide()
    else [docked, dialog] = [false, 'staying']
  })
  addEventListener('gate', (event) => {
    const gate = (event as CustomEvent<Gate>).detail
    const game = gameName(gate, venue)
    if (gate.kind === 'closed') tell(t('game_was_closed', { game }))
    else if (gate.kind === 'stuck') tell(t('game_stuck', { game }))
    else {
      ;[docked, dialog, stopped] = [false, undefined, gate]
      chime()
      say(t(open ? 'opens_only_here' : 'opens_here', { game }))
    }
  })

  function hide() {
    ;[docked, dialog] = [false, undefined]
    void shell.hide()
  }

  let sat: number | undefined
  $effect(() => {
    if (!session) playing = false
    if (sat && !session) stopped = undefined // that was for whoever sat here before
    sat = session?.id
  })

  // Games end with the session. Whoever plays hears of it in time.
  let ending = false
  $effect(() => {
    const { closing_at: at = null, games = [] } = watched?.pc ?? {}
    const soon = at !== null && games.length > 0
    if (soon && !ending) {
      const words = t('closes_soon', { game: gameName(games.at(-1)!, venue), time: spoken(Math.max(1, Math.round((at - clock.now) / 60))) })
      if (!docked) show(words) // the strip counts it down already
      chime()
      say(words)
    }
    ending = soon
  })

  // Warn before time runs out, and when it has.
  let warned = $state(Infinity)
  $effect(() => {
    if (!session || !open || session.mode !== 'prepaid') {
      warned = Infinity
      return
    }
    const left = leftOf(session)
    const mark = [1, 5, 10].find((m) => left <= m * 60)
    if (!mark) {
      warned = Infinity
    } else if (mark < warned) {
      // Someone who sat down with little time left knows it already.
      if (warned !== Infinity || left > mark * 60 - 5) {
        tell(mark === 1 ? t('one_minute_left') : t('minutes_left', { n: mark }))
      }
      warned = mark
    }
  })
  let before: string | undefined
  $effect(() => {
    if (before === 'active' && session?.state === 'expired') tell(t('time_is_up'))
    before = session?.state
  })

  /** Spoken as well, because a game in full screen hides anything we draw. */
  function tell(words: string) {
    show(words)
    chime()
    say(words)
  }

  // A reply from the counter must not go unnoticed behind the home screen.
  let lastReply: number | undefined
  $effect(() => {
    if (!view) return
    const reply = view.messages.findLast((m) => m.sender === 'counter')
    // Whatever was there when the page opened has been seen before.
    if (reply && lastReply !== undefined && reply.id > lastReply) {
      show(`${t('counter')}: ${reply.body}`, 15)
      chime()
      say(reply.body)
    }
    lastReply = reply?.id ?? 0
  })

  function show(text: string, seconds = 6) {
    toast = text
    clearTimeout(toastTimer)
    toastTimer = setTimeout(() => (toast = ''), seconds * 1000)
  }

  /** Every action on a seat goes through here, so a refusal always reaches the customer. */
  async function act(path: string, body?: unknown): Promise<boolean> {
    try {
      await post(`seat/${path}`, body)
      return true
    } catch (error) {
      show(explain(error))
      return false
    }
  }

  /** Shrinks to the strip. That alone would leave a game that fills the screen on the taskbar. */
  async function dock() {
    docked = true
    if (!playing) return
    await shell.setMode('strip')
    await shell.back()
  }

  async function launch(game: string) {
    if (!inShell) {
      show(t('only_in_windows'))
      docked = playing = true
      return
    }
    // First the strip, then the game. The other way round, the strip could take the keyboard from it.
    const wasPlaying = playing
    if (open) {
      docked = playing = true
      await shell.setMode('strip')
    }
    try {
      await shell.launch(game)
      stopped = undefined
    } catch (error) {
      docked = false
      playing = wasPlaying
      show(t(error === 'no_code' ? 'no_code_yet' : 'launch_failed'))
    }
  }
</script>

{#if line.status === 'refused'}
  <!-- In the app this PC was let go, and the page inside the app comes up in a moment. -->
  {#if !inShell}<Pair paired={() => line.open()} />{/if}
{:else if venue && view}
  {const about = $derived(watched && (() => (dialog = 'pc')))}
  {#if docked}
    <Dock {venue} {view} pc={watched?.pc} {act} home={() => (docked = false)} />
  {:else if !session || !open}
    <Lock {venue} {view} {address} {pin} {programs} {stopped} {act} {launch} {about} />
  {:else}
    <Home {venue} {view} {session} {soldOut} {programs} {look} pc={watched?.pc} {act} {launch} {show} {playing} {about} {dock} />
    {#if stopped}
      {const game = $derived(gameName(stopped, venue))}
      <div class="stopped" role="alert">
        <p>{t('opens_only_here', { game })}</p>
        <button class="button" onclick={() => launch(stopped!.id)}>{t('open_game', { game })}</button>
        <button class="no" aria-label={t('cancel')} onclick={() => (stopped = undefined)}><X size={18} /></button>
      </div>
    {/if}
  {/if}
  {#if dialog === 'pc' && watched}<ThisPc {venue} {...watched} close={() => dialog === 'pc' && (dialog = undefined)} />
  {:else if dialog === 'staying'}<Staying close={(known) => (known ? (localStorage.setItem('stays', 'known'), hide()) : (dialog = undefined))} />{/if}
{/if}

{#if toast}
  <p class={['toast', { docked }]} role="status">{toast}</p>
{/if}
{#if line.status === 'lost'}
  <p class={['toast lost', { docked }]} role="status">{t('no_connection_long')}</p>
{/if}

<style>
  .toast {
    position: fixed;
    z-index: 10;
    left: 50%;
    bottom: 32px;
    transform: translateX(-50%);
    max-width: min(640px, calc(100vw - 32px));
    padding: 12px 20px;
    border-radius: 8px;
    background: var(--ink);
    color: var(--signal-ink);
    font-weight: 500;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.4);
    animation: rise 200ms var(--ease);
  }
  .stopped {
    position: fixed;
    z-index: 9;
    left: 50%;
    bottom: 32px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 8px 8px 20px;
    border-radius: 12px;
    background: var(--signal);
    color: var(--signal-ink);
    font-weight: 500;
    white-space: nowrap;
    animation: rise 200ms var(--ease);
  }
  .stopped .button {
    margin-left: 12px;
    background: var(--signal-ink);
    color: var(--signal);
  }
  .no {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 8px;
  }
  .toast.lost {
    background: var(--stop);
    color: #1b0a0b;
  }
  .toast.docked {
    bottom: 4px;
    max-width: calc(100vw - 8px);
    padding: 4px 12px;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translate(-50%, 8px);
    }
  }
</style>
