<script lang="ts">
  // The one page that ships inside the Windows app. It waits for the server.
  import { setLanguage, t } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { shell } from '../lib/shell'

  const PATIENCE = 60_000
  let hint = $state<'starting_hint' | 'port_taken' | 'server_failed'>('starting_hint')

  const chosen = localStorage.getItem('language')
  setLanguage(chosen === 'ko' || (!chosen && navigator.language.startsWith('ko')) ? 'ko' : 'en', false)

  /** Keeps asking until the server answers. The app then swaps this page for the seat's. */
  async function wait() {
    const start = Date.now()
    for (;;) {
      const found = await shell.connect().catch(() => undefined)
      if (found === 'server') return
      if (found === 'stranger') hint = 'port_taken'
      else if (Date.now() - start > PATIENCE) hint = 'server_failed'
      await new Promise((resolve) => setTimeout(resolve, 500))
    }
  }
  void wait()
</script>

<main>
  <h1 class="sign">{t('starting')}</h1>
  <p class="muted" role="status">{t(hint)}</p>
  <footer><LanguageSwitch /></footer>
</main>

<style>
  main {
    display: grid;
    align-content: center;
    justify-items: center;
    gap: 12px;
    height: 100%;
    padding: 32px;
    text-align: center;
  }
  h1 {
    font-size: 40px;
    line-height: 1.2;
  }
  p {
    max-width: 56ch;
    text-wrap: balance;
  }
  footer {
    position: fixed;
    right: 32px;
    bottom: 24px;
  }
</style>
