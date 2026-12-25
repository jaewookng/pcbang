<script lang="ts">
  import { post } from '../lib/api'
  import { t } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { explain } from '../lib/problem'

  let { done }: { done: () => void } = $props()
  let password = $state('')
  let problem = $state('')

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
    <!-- svelte-ignore a11y_autofocus -->
    <input class="field" type="password" autofocus required bind:value={password} placeholder={t('password')} aria-label={t('password')} autocomplete="current-password" />
    <button class="button main big">{t('sign_in')}</button>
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
