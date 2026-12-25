<script lang="ts">
  import { post } from '../lib/api'
  import { useCurrency } from '../lib/format'
  import { t, useVenueLanguage } from '../lib/i18n.svelte'
  import { Line } from '../lib/line.svelte'
  import { explain } from '../lib/problem'
  import { inShell, shell } from '../lib/shell'
  import { chime, say } from '../lib/sound.svelte'
  import { leftOf } from '../lib/time'
  import type { SeatView, Venue } from '../lib/types'
  import Dock from './Dock.svelte'
  import Home from './Home.svelte'
  import Lock from './Lock.svelte'
  import Pair from './Pair.svelte'

  let venue = $state.raw<Venue>()
  let view = $state.raw<SeatView>()
  let soldOut = $state.raw<string[]>([])
  let address = $state<string>() // where the counter opens, if this PC runs the server itself
  let pin = $state<string>() // and what it asks for there, until one is open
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
  })

  const session = $derived(view?.session)
  const open = $derived(!!session && !session.away && (session.state === 'active' || session.state === 'paused'))

  // Only whoever sits here turns the window into the strip and back. Whatever happens at the counter, it
  // never comes up over a game by itself.
  $effect(() => void shell.setMode(docked ? 'strip' : 'window'))
  // The app says this when somebody starts it a second time: they want to see it, and not the strip.
  addEventListener('wanted', () => (docked = false))

  $effect(() => {
    if (!session) playing = false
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
      show(`${t('counter')}: ${reply.body}`)
      chime()
    }
    lastReply = reply?.id ?? 0
  })

  function show(text: string) {
    toast = text
    clearTimeout(toastTimer)
    toastTimer = setTimeout(() => (toast = ''), 6000)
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

  async function launch(game: string) {
    if (!inShell) {
      show(t('only_in_windows'))
      docked = playing = true
      return
    }
    // First the strip, then the game. The other way round, the strip could take the keyboard from it.
    const wasPlaying = playing
    docked = playing = true
    await shell.setMode('strip')
    try {
      await shell.launch(game)
    } catch {
      docked = false
      playing = wasPlaying
      show(t('launch_failed'))
    }
  }
</script>

{#if line.status === 'refused'}
  <Pair paired={() => line.open()} />
{:else if venue && view}
  {#if docked}
    <Dock {view} {act} home={() => (docked = false)} />
  {:else if !session || !open}
    <Lock {venue} {view} {address} {pin} {act} />
  {:else}
    <Home {venue} {view} {session} {soldOut} {act} {launch} {show} {playing} dock={() => (docked = true)} />
  {/if}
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
