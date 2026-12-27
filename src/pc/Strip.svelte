<script lang="ts">
  // The strip that stays on top of the game. In the app the whole window shrinks to it.
  import { BellRing, Maximize2 } from '@lucide/svelte'
  import Digits from '../lib/Digits.svelte'
  import { countdown } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import TimeBar from '../lib/TimeBar.svelte'
  import type { Face } from '../lib/types'
  import { app, guard, inApp } from './guard.svelte'

  type Props = { face: Face; toast: string; act: (work: Promise<unknown>) => Promise<boolean>; open: () => void }
  let { face, toast, act, open }: Props = $props()

  const day = $derived(face.day)
  const closing = $derived(face.closing !== null && face.games.length > 0)
  const tone = $derived(closing ? 'over' : face.play === 'yes' && face.left! <= 600 ? 'low' : 'plain')
  const time = $derived(countdown(closing ? face.closing! : face.play === 'free' ? (day?.used ?? 0) : (face.left ?? 0)))
  const note = $derived.by(() => {
    if (closing) return t('closes_in')
    if (toast) return toast
    return t(face.play === 'free' ? 'played_today' : 'time_left')
  })
  let called = $state(false)

  async function call() {
    called = await act(guard.do('call'))
    setTimeout(() => (called = false), 30_000)
    await app.back() // the click took the keyboard from the game
  }

  /** The strip may be over something that somebody needs, so it can be pushed aside. */
  function grab(event: PointerEvent) {
    if (event.pointerType === 'mouse' && event.button === 0 && !(event.target as Element).closest('button')) void app.drag()
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class={['strip', tone, { browser: !inApp }]} onpointerdown={grab}>
  <p class="sign seat">{face.seat}</p>
  <div class="time">
    <p class="sign"><Digits value={time} /></p>
    {#if face.play === 'yes' && !closing}<TimeBar share={1 - (day?.used ?? 0) / Math.max(1, day?.allow ?? 1)} {tone} />{/if}
    <p class="note" title={note}>{note}</p>
  </div>
  <button aria-label={t('call_counter')} title={t('call_counter')} disabled={called || !face.online} class={{ called }} onclick={call}><BellRing size={18} /></button>
  <button aria-label={t('open_pcbang')} title={t('open_pcbang')} onclick={open}><Maximize2 size={18} /></button>
</div>

<style>
  .strip {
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
    flex: none;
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
    grid-template-columns: minmax(0, 1fr);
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
  .note {
    overflow: hidden;
    color: var(--ink-2);
    font-size: 12px;
    line-height: 1.2;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  button {
    display: grid;
    flex: none;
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
    opacity: 0.4;
  }
  .called:disabled {
    color: var(--signal);
    opacity: 1;
  }
</style>
