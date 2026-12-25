<script lang="ts">
  import { post } from '../lib/api'
  import { t } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { explain } from '../lib/problem'
  import StaffDoor from './StaffDoor.svelte'

  let { paired }: { paired: () => void } = $props()
  let seat = $state('')
  let code = $state('')
  let problem = $state('')

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    problem = ''
    try {
      await post('seat/pair', { seat: Number(seat), code })
      paired()
    } catch (error) {
      problem = explain(error)
    }
  }
</script>

<main>
  <form onsubmit={submit}>
    <h1 class="sign">{t('pair_title')}</h1>
    <p class="muted">{t('pair_hint')}</p>
    <div class="two">
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" inputmode="numeric" pattern="[0-9]+" autocomplete="off" required autofocus bind:value={seat} placeholder={t('seat_number')} aria-label={t('seat_number')} />
      <input class="field" inputmode="numeric" required bind:value={code} placeholder={t('pair_code')} aria-label={t('pair_code')} autocomplete="off" />
    </div>
    <button class="button main big">{t('pair')}</button>
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  </form>
  <footer><LanguageSwitch /><StaffDoor /></footer>
</main>

<style>
  main {
    display: grid;
    place-items: center;
    height: 100%;
    padding: 32px;
  }
  form {
    display: grid;
    gap: 16px;
    width: min(440px, 100%);
  }
  h1 {
    font-size: 40px;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 8px;
  }
  footer {
    position: fixed;
    right: 32px;
    bottom: 24px;
    display: flex;
    gap: 8px;
  }
</style>
