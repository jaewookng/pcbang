<script lang="ts">
  // The strip that stays on top of the game. In the app the whole window shrinks to it; in a browser it
  // sits in the corner where that window would be.
  import { BellRing, Maximize2 } from '@lucide/svelte'
  import Digits from '../lib/Digits.svelte'
  import { countdown, money } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { clock } from '../lib/line.svelte'
  import { gameName } from '../lib/names'
  import { inShell, shell } from '../lib/shell'
  import TimeBar from '../lib/TimeBar.svelte'
  import { leftOf, playedOf, shareOf, toneOf } from '../lib/time'
  import type { SeatView, Venue, Watched } from '../lib/types'

  type Props = { venue: Venue; view: SeatView; pc: Watched | undefined; act: (path: string) => Promise<boolean>; home: () => void }
  let { venue, view, pc, act, home }: Props = $props()

  const session = $derived(view.session)
  const prepaid = $derived(session?.mode === 'prepaid')
  const closing = $derived(pc?.closing_at && pc.games.length ? pc.closing_at : 0)
  const tone = $derived(closing ? 'over' : session ? toneOf(session) : 'plain')
  const cooking = $derived(view.orders.some((o) => o.kind === 'food' && o.state === 'preparing'))

  const shown = $derived.by(() => {
    if (closing) return { time: countdown(closing - clock.now), note: t('closing_game', { game: gameName(pc!.games.at(-1)!, venue) }) }
    if (!session) return { note: t('seat_free') }
    if (session.state === 'expired') return { time: countdown((session.hold_until ?? 0) - clock.now), note: t('time_is_up') }
    if (session.state === 'settling') return { due: money(session.due), note: t('pay_at_counter') }
    const note = session.away ? t('away') : session.state === 'paused' ? t('paused') : cooking ? t('state_preparing') : t(prepaid ? 'time_left' : 'time_played')
    return { time: countdown(prepaid ? leftOf(session) : playedOf(session)), note }
  })
  let called = $state(false)

  async function call() {
    called = await act('call')
    void shell.back() // the click took the keyboard from the game
  }

  /** The strip may be over something the customer needs, so it can be pushed aside. */
  function grab(event: PointerEvent) {
    if (event.pointerType === 'mouse' && event.button === 0 && !(event.target as Element).closest('button')) void shell.drag()
  }
</script>

{#if !inShell}<p class="game muted">{t('game_here')}</p>{/if}
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class={['dock', tone, { browser: !inShell }]} onpointerdown={grab}>
  <p class="sign seat">{view.seat}</p>
  <div class="time">
    {#if shown.time}<p class="sign"><Digits value={shown.time} /></p>{:else if shown.due}<p class="sign">{shown.due}</p>{/if}
    {#if session && prepaid && tone !== 'over'}<TimeBar share={shareOf(session)} {tone} />{/if}
    <p class="muted">{shown.note}</p>
  </div>
  <button aria-label={t('call_staff')} title={t('call_staff')} disabled={called} onclick={call}><BellRing size={18} /></button>
  <button aria-label={t('open_home')} title={t('open_home')} onclick={home}><Maximize2 size={18} /></button>
</div>

<style>
  .game {
    display: grid;
    place-items: center;
    height: 100%;
  }
  .dock {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 100%;
    padding: 0 8px 0 12px;
    background: var(--wall);
    cursor: move;
  }
  .browser {
    position: fixed;
    top: 96px;
    right: 16px;
    width: 296px;
    height: 80px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    cursor: default;
  }
  .seat {
    display: grid;
    place-items: center;
    min-width: 44px;
    height: 44px;
    padding: 0 8px;
    border-radius: 4px;
    background: var(--signal);
    color: var(--signal-ink);
    font-size: 28px;
  }
  .time {
    flex: 1;
    display: grid;
    gap: 4px;
  }
  .time .sign {
    font-size: 30px;
  }
  .low .time .sign {
    color: var(--signal);
  }
  .over .time .sign {
    color: var(--stop);
  }
  .muted {
    font-size: 12px;
    line-height: 1.1;
  }
  button {
    display: grid;
    place-items: center;
    width: 36px;
    height: 44px;
    border-radius: 6px;
    color: var(--ink-2);
  }
  button:hover:not(:disabled) {
    background: var(--raised);
    color: var(--ink);
  }
  button:disabled {
    color: var(--signal);
  }
</style>
