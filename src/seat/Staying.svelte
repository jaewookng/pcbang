<script lang="ts">
  // After the first click on the X: PC Bang does not end, it goes on next to the clock.
  import { t } from '../lib/i18n.svelte'
  import { shell } from '../lib/shell'

  let { close }: { close: (known: boolean) => void } = $props()
  let dialog = $state<HTMLDialogElement>()
  $effect(() => dialog?.showModal())
</script>

<dialog bind:this={dialog} onclose={() => close(false)}>
  <h1 class="sign">{t('stays_on')}</h1>
  <p>{t('stays_on_hint')}</p>
  <div>
    <button class="button" onclick={() => shell.quit()}>{t('exit_app')}</button>
    <!-- svelte-ignore a11y_autofocus -->
    <button class="button main" autofocus onclick={() => close(true)}>{t('got_it')}</button>
  </div>
</dialog>

<style>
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
  h1 {
    margin-bottom: 12px;
    font-size: 28px;
  }
  div {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 24px;
  }
</style>
