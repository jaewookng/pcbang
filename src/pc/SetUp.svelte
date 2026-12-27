<script lang="ts">
  // Once on every PC, for an adult: which counter does it belong to? Until then PC Bang changes nothing here.
  import { lang, t } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import type { Face } from '../lib/types'
  import { guard } from './guard.svelte'

  let { face, refused, clear }: { face: Face; refused: string; clear: () => void } = $props()

  let way = $state<'join' | 'claim'>('join')
  let busy = $state(false)
  let [at, code, login, password, name] = $state(['', '', '', '', ''])
  $effect(() => {
    if (refused) busy = false
  })

  function submit(event: SubmitEvent) {
    event.preventDefault()
    clear()
    busy = true
    if (way === 'join') guard.say({ type: 'join', at, code })
    else guard.say({ type: 'claim', login, password, name, zone: Intl.DateTimeFormat().resolvedOptions().timeZone, language: lang.code })
  }
  const turn = (to: typeof way) => {
    clear()
    busy = false
    way = to
  }
</script>

<main class="scroll">
  <div>
    <header>
      <p class="sign board">PC Bang</p>
      <LanguageSwitch />
    </header>
    <h1 class="sign">{t('whose_pc')}</h1>
    <p class="muted">{t('whose_pc_hint')}</p>

    <div class="ways" role="tablist">
      <button role="tab" aria-selected={way === 'join'} onclick={() => turn('join')}>{t('way_join')}</button>
      <button role="tab" aria-selected={way === 'claim'} onclick={() => turn('claim')}>{t('way_claim')}</button>
    </div>

    <form onsubmit={submit}>
      {#if way === 'join'}
        <p class="muted">{t('way_join_hint')}</p>
        <label>{t('counter_address')}<input class="field" bind:value={at} required maxlength="200" placeholder="counter.example.com" autocomplete="off" spellcheck="false" /></label>
        <label>{t('code')}<input class="field code sign" bind:value={code} required maxlength="12" autocomplete="off" spellcheck="false" /></label>
      {:else}
        <p class="muted">{t('way_claim_hint')}</p>
        <div class="row">
          <label>{t('your_name')}<input class="field" bind:value={login} required minlength="2" maxlength="40" autocomplete="off" /></label>
          <label>{t('password')}<input class="field" type="password" bind:value={password} required minlength="8" autocomplete="new-password" /></label>
        </div>
        <label>{t('who_plays')}<input class="field" bind:value={name} required maxlength="40" autocomplete="off" /></label>
      {/if}
      {#if refused}<p class="problem" role="alert">{refused}</p>{/if}
      <button class="button main big" disabled={busy}>{t(busy ? 'one_moment' : way === 'join' ? 'join' : 'start')}</button>
    </form>
    {#if face.admin}<p class="muted">{t('admin_note')}</p>{/if}
  </div>
</main>

<style>
  main {
    height: 100%;
    padding: 32px;
  }
  main > div {
    display: grid;
    gap: 16px;
    max-width: 600px;
    min-height: 100%;
    margin: 0 auto;
    align-content: center;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
  }
  .board {
    padding: 10px 16px 8px;
    border-radius: 4px;
    background: var(--signal);
    color: var(--signal-ink);
    font-size: 32px;
  }
  h1 {
    font-size: 40px;
    line-height: 1.2;
    text-wrap: balance;
  }
  .ways {
    display: grid;
    grid-template-columns: 1fr 1fr;
    margin-top: 8px;
    padding: 2px;
    border-radius: 10px;
    background: var(--raised);
  }
  [role='tab'] {
    height: 44px;
    border-radius: 8px;
    color: var(--ink-2);
    font-weight: 500;
  }
  [aria-selected='true'] {
    background: var(--ink);
    color: var(--signal-ink);
  }
  form {
    display: grid;
    gap: 16px;
  }
  .row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  label {
    display: grid;
    gap: 8px;
    font-weight: 500;
  }
  .code {
    font-size: 28px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
</style>
