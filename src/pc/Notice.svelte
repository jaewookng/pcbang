<script lang="ts">
  // Why a game is not open, and what can be done about it. It follows whatever an adult changes in the meantime.
  import { duration, minutesOf } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { gameName } from '../lib/signs'
  import type { Face } from '../lib/types'
  import Ask from './Ask.svelte'
  import type { Stop } from './guard.svelte'
  import { whyNot } from './words'

  type Props = { face: Face; stop: Stop; act: (work: Promise<unknown>) => Promise<boolean>; open: () => void; close: () => void }
  let { face, stop, act, open, close }: Props = $props()

  const game = $derived(gameName({ id: stop.game, name: stop.name }))
  const why = $derived(face.play === 'no' && stop.why !== 'never' ? face.why! : stop.why)
  const can = $derived(face.play !== 'no' && stop.why !== 'never')
  /** It was opened somewhere else, although it could be open. */
  const here = $derived(can && stop.why === 'elsewhere')
  const ask = $derived(!can && why !== 'never' && why !== 'no_plan')
  let dialog = $state<HTMLDialogElement>()
  $effect(() => dialog?.showModal())
</script>

<dialog bind:this={dialog} onclose={close}>
  <h1 class="sign">{t(here ? 'open_here' : can ? 'game_now' : stop.type === 'blocked' ? 'game_closed' : 'game_not_now', { game })}</h1>
  {#if here || !can}<p>{whyNot(why, face, game)}</p>
  {:else if face.left != null}<p>{t(face.hours ? 'late_in' : 'left_for', { time: duration(minutesOf(face.left)) })}</p>{/if}
  {#if ask}<Ask {face} {act} />{/if}
  <div>
    <button class="button" onclick={() => dialog?.close()}>{t(can ? 'not_now' : 'ok')}</button>
    <!-- svelte-ignore a11y_autofocus -->
    {#if can}<button class="button main" autofocus onclick={open}>{t('open_game', { game })}</button>{/if}
  </div>
</dialog>

<style>
  dialog {
    width: min(520px, calc(100vw - 32px));
    padding: 24px;
    border: 1px solid var(--line-2);
    border-radius: 14px;
    background: var(--wall);
    color: var(--ink);
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.6);
  }
  h1 {
    font-size: 32px;
    line-height: 1.2;
  }
  p {
    margin: 12px 0 20px;
    font-size: 17px;
  }
  div {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 24px;
  }
</style>
