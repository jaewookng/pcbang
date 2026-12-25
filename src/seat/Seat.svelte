<script lang="ts">
  import { post } from '../lib/api'
  import { useCurrency } from '../lib/format'
  import { t, useVenueLanguage } from '../lib/i18n.svelte'
  import { Line } from '../lib/line.svelte'
  import { explain } from '../lib/problem'
  import { inShell, shell, type Mode } from '../lib/shell'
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
  let counter = $state<string>() // where it opens, if this PC runs the server itself
  let docked = $state(false)
  let playing = $state(false)
  let games = $state.raw<string[]>()
  let toast = $state('')
  let toastTimer: ReturnType<typeof setTimeout>

  const line = new Line('/ws/seat', (type, data) => {
    if (type === 'venue') {
      venue = data
      useCurrency(data.currency)
      useVenueLanguage(data.language)
    } else if (type === 'seat') {
      if (view?.session && !data.session) void finished()
      view = data
    } else if (type === 'sold_out') soldOut = data
    else if (type === 'beat') counter = data ?? undefined
    else if (type === 'command') void shell.power(data)
  })

  const session = $derived(view?.session)
  const open = $derived(!!session && !session.away && (session.state === 'active' || session.state === 'paused'))
  const mode = $derived<Mode>(open ? (docked ? 'dock' : 'home') : 'locked')

  // The window follows the session: covering everything, a normal screen, or a strip over the game.
  $effect(() => void shell.setMode(mode))

  $effect(() => {
    if (!open) docked = false
    if (!session) playing = false
  })

  // Tell the server which PC this is, so it can wake it later and show what is installed.
  $effect(() => {
    if (line.status !== 'open' || !inShell || games) return
    void shell.info().then((info) => {
      if (!info) return
      games = info.games
      void post('seat/report', info)
    })
  })

  // Warn before time runs out. Spoken, because a game in full screen hides anything we draw.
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
        const words = mark === 1 ? t('one_minute_left') : t('minutes_left', { n: mark })
        show(words)
        chime()
        say(words)
      }
      warned = mark
    }
  })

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

  async function finished() {
    await shell.closeGames()
    if (venue?.after === 'restart' && !view?.runs_server) await shell.power('restart')
  }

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
    try {
      await shell.launch(game)
      docked = playing = true
    } catch {
      show(t('launch_failed'))
    }
  }
</script>

{#if line.status === 'refused'}
  <Pair paired={() => line.open()} />
{:else if venue && view}
  {#if !session || !open}
    <Lock {venue} {view} {counter} {act} />
  {:else if docked}
    <Dock seat={view.seat} {session} orders={view.orders} {act} home={() => (docked = false)} />
  {:else}
    <Home {venue} {view} {session} {soldOut} {games} {act} {launch} {show} {playing} dock={() => (docked = true)} />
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
