<script lang="ts">
  // The strip that stays on top of the game. In the app it is a small window of its own; in a
  // browser it sits in the corner where that window would be.
  import { BellRing, Maximize2 } from '@lucide/svelte'
  import Digits from '../lib/Digits.svelte'
  import { countdown } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { inShell, shell } from '../lib/shell'
  import TimeBar from '../lib/TimeBar.svelte'
  import { leftOf, playedOf, shareOf, toneOf } from '../lib/time'
  import type { Order, Session } from '../lib/types'

  type Props = { seat: number; session: Session; orders: Order[]; act: (path: string) => Promise<boolean>; home: () => void }
  let { seat, session, orders, act, home }: Props = $props()

  const prepaid = $derived(session.mode === 'prepaid')
  const tone = $derived(toneOf(session))
  const cooking = $derived(orders.some((o) => o.kind === 'food' && o.state === 'preparing'))
  let called = $state(false)

  /** The strip may be over something the customer needs, so it can be pushed aside. */
  function grab(event: PointerEvent) {
    if (event.pointerType === 'mouse' && event.button === 0 && !(event.target as Element).closest('button')) void shell.drag()
  }
</script>

{#if !inShell}<p class="game muted">{t('game_here')}</p>{/if}
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class={['dock', tone, { browser: !inShell }]} onpointerdown={grab}>
  <p class="sign seat">{seat}</p>
  <div class="time">
    <p class="sign"><Digits value={countdown(prepaid ? leftOf(session) : playedOf(session))} /></p>
    {#if prepaid}<TimeBar share={shareOf(session)} {tone} />{/if}
    <p class="muted">{cooking ? t('state_preparing') : session.state === 'paused' ? t('paused') : t(prepaid ? 'time_left' : 'time_played')}</p>
  </div>
  <button aria-label={t('call_staff')} title={t('call_staff')} disabled={called} onclick={async () => (called = await act('call'))}><BellRing size={18} /></button>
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
  .muted {
    font-size: 12px;
    line-height: 1;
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
