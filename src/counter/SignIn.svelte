<script lang="ts">
  import { get, post } from '../lib/api'
  import { t } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { explain } from '../lib/problem'

  let { done }: { done: () => void } = $props()
  let password = $state('')
  let problem = $state('')

  // With one real seat the counter opens with the PIN on that seat's screen. A floor of real seats has a password.
  let pin = $state<boolean>()
  void get('ping').then((server) => (pin = server.only !== null), () => (pin = false))

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    try {
      await post('counter/sign-in', { password })
      done()
    } catch (error) {
      problem = explain(error)
      password = ''
    }
  }
</script>

<main>
  <form onsubmit={submit}>
    <h1 class="sign">{t('counter_sign_in')}</h1>
    {#if pin !== undefined}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" autofocus required bind:value={password} placeholder={t(pin ? 'pin' : 'password')} aria-label={t(pin ? 'pin' : 'password')}
        type={pin ? 'text' : 'password'} inputmode={pin ? 'numeric' : undefined} autocomplete={pin ? 'off' : 'current-password'} />
      {#if pin}<p class="muted">{t('pin_hint')}</p>{/if}
      <button class="button main big">{t('sign_in')}</button>
    {/if}
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  </form>
  <footer><LanguageSwitch /></footer>
</main>

<style>
  main {
    display: grid;
    place-items: center;
    height: 100%;
  }
  form {
    display: grid;
    gap: 12px;
    width: min(360px, calc(100% - 64px));
  }
  h1 {
    margin-bottom: 12px;
    font-size: 48px;
  }
  footer {
    position: fixed;
    right: 24px;
    bottom: 24px;
  }
</style>
