<script lang="ts">
  // Asks an adult for more time, and shows what became of it.
  import { duration } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import type { Face } from '../lib/types'
  import { guard } from './guard.svelte'

  let { face, act }: { face: Face; act: (work: Promise<unknown>) => Promise<boolean> } = $props()

  const ask = $derived(face.view.ask)
  let note = $state('')
  let busy = $state(false)
  let again = $state<number>() // the answer that was read

  async function once(work: () => Promise<boolean>) {
    if (busy) return
    busy = true
    await work()
    busy = false
  }
  const send = (minutes: number) => once(() => act(guard.do('ask', { minutes, text: note })))
</script>

<div class="ask">
  {#if ask && ask.answer === null}
    <p><strong>{t('asked_for', { time: duration(ask.minutes) })}</strong> {t('asked_wait')}</p>
    <button class="button" disabled={busy} onclick={() => once(() => act(guard.do('withdraw')))}>{t('withdraw')}</button>
  {:else if ask && again !== ask.id}
    <p><strong>{ask.answer ? t('got_time', { time: duration(ask.answer) }) : t('got_none')}</strong></p>
    <button class="button" onclick={() => (again = ask.id)}>{t('ask_again')}</button>
  {:else}
    <label>{t('ask_why')}<input class="field" bind:value={note} maxlength="200" autocomplete="off" /></label>
    <div>
      {#each [15, 30, 60] as minutes (minutes)}<button class="button" disabled={busy || !face.online} onclick={() => send(minutes)}>{t('ask_for', { time: duration(minutes) })}</button>{/each}
    </div>
    {#if !face.online}<p class="muted">{t('counter_away')}</p>{/if}
  {/if}
</div>

<style>
  .ask {
    display: grid;
    justify-items: start;
    gap: 12px;
  }
  label {
    display: grid;
    gap: 8px;
    width: 100%;
    font-weight: 500;
  }
  div div {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  strong {
    font-weight: 500;
  }
</style>
