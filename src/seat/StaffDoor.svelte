<script lang="ts">
  import { Power, RotateCw } from '@lucide/svelte'
  import { flushSync } from 'svelte'
  import { post } from '../lib/api'
  import { t } from '../lib/i18n.svelte'
  import { explain } from '../lib/problem'
  import { shell } from '../lib/shell'

  // Staff can leave the lock screen with the counter password. Anyone may turn an idle PC off.
  let { idle = false }: { idle?: boolean } = $props()
  let dialog: HTMLDialogElement
  let what = $state<'staff' | 'power'>()
  let password = $state('')
  let problem = $state('')
  let inside = $state(false)

  function open(which: 'staff' | 'power') {
    what = which
    password = problem = ''
    inside = false
    flushSync()
    dialog.showModal()
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    try {
      await post('seat/staff', { password })
      inside = true
    } catch (error) {
      problem = explain(error)
      password = ''
    }
  }
</script>

<div class="door">
  {#if idle}
    <button class="link" aria-label={t('shut_down_pc')} title={t('shut_down_pc')} onclick={() => open('power')}><Power size={18} /></button>
  {/if}
  <button class="link" onclick={() => open('staff')}>{t('staff_exit')}</button>
</div>

<dialog bind:this={dialog} onclose={() => (what = undefined)}>
  {#if what === 'power'}
    <h2>{t('power_sure')}</h2>
    <div class="row">
      <button class="button" onclick={() => dialog.close()}>{t('back')}</button>
      <button class="button" onclick={() => shell.power('restart')}><RotateCw size={18} />{t('restart_pc')}</button>
      <button class="button main" onclick={() => shell.power('shutdown')}>{t('shut_down_pc')}</button>
    </div>
  {:else if what && inside}
    <h2>{t('staff_exit')}</h2>
    <div class="row">
      <button class="button" onclick={() => dialog.close()}>{t('back')}</button>
      <button class="button" onclick={() => shell.power('restart')}>{t('restart_pc')}</button>
      <button class="button main" onclick={() => shell.leaveKiosk()}>{t('exit_to_windows')}</button>
    </div>
  {:else if what}
    <form onsubmit={submit}>
      <h2>{t('staff_exit_hint')}</h2>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" type="password" autofocus required bind:value={password} aria-label={t('password')} autocomplete="off" />
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
      <div class="row">
        <button type="button" class="button" onclick={() => dialog.close()}>{t('back')}</button>
        <button class="button main">{t('unlock')}</button>
      </div>
    </form>
  {/if}
</dialog>

<style>
  .door {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .link {
    display: grid;
    place-items: center;
    min-width: 32px;
    height: 32px;
    padding: 0 8px;
    border-radius: 6px;
    color: var(--ink-3);
    font-size: 14px;
  }
  .link:hover {
    color: var(--ink);
  }
  dialog {
    width: min(480px, calc(100vw - 32px));
    padding: 24px;
    border: 1px solid var(--line-2);
    border-radius: 14px;
    background: var(--wall);
    color: var(--ink);
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.6);
  }
  h2 {
    font-size: 17px;
    font-weight: 500;
  }
  form {
    display: grid;
    gap: 16px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 8px;
  }
</style>
