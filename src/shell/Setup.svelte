<script lang="ts">
  // The one page that ships inside the Windows app: first start, and waiting for the server.
  import { t, setLanguage } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { Problem } from '../lib/api'
  import { explain } from '../lib/problem'
  import { inShell, shell } from '../lib/shell'

  let password = $state('')
  let autostart = $state(false)
  let problem = $state('')
  let screen = $state<'loading' | 'form' | 'waiting' | 'leave'>('loading')
  let busy = $state(false)

  const chosen = localStorage.getItem('language')
  setLanguage(chosen === 'ko' || (!chosen && navigator.language.startsWith('ko')) ? 'ko' : 'en', false)

  void shell.isSetUp().then((done) => {
    screen = done ? 'waiting' : 'form'
    if (done) void wait()
  })

  /** Keeps asking until the server answers. The app then swaps this page for the lock screen. */
  async function wait() {
    while (screen === 'waiting' || screen === 'leave') {
      if (await shell.connect().catch(() => false)) return
      await new Promise((resolve) => setTimeout(resolve, 500))
    }
  }

  async function attempt(work: () => Promise<unknown>) {
    busy = true
    problem = ''
    try {
      await work()
    } catch (error) {
      problem = explain(typeof error === 'string' ? new Problem(error) : error)
    } finally {
      busy = false
    }
  }

  const save = (event: SubmitEvent) => {
    event.preventDefault()
    void attempt(async () => {
      await shell.setUp(password, autostart)
      password = ''
      screen = 'waiting'
      void wait()
    })
  }

  const leave = (event: SubmitEvent) => {
    event.preventDefault()
    void attempt(async () => {
      await shell.leaveKiosk(password)
      password = ''
      screen = 'form'
    })
  }
</script>

<main>
  {#if screen === 'form'}
    <form onsubmit={save}>
      <h1 class="sign">{t('setup_title')}</h1>
      <label>
        {t('counter_password')}
        <!-- svelte-ignore a11y_autofocus -->
        <input class="field" type="password" autofocus required minlength="4" bind:value={password} autocomplete="off" />
        <span class="muted">{t('counter_password_hint')}</span>
      </label>
      <label class="check"><input type="checkbox" bind:checked={autostart} />{t('start_with_windows')}</label>
      <button class="button main big" disabled={busy || !inShell}>{t(busy ? 'starting' : 'save_and_lock')}</button>
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    </form>
  {:else if screen === 'waiting'}
    <div class="waiting">
      <h1 class="sign">{t('starting')}</h1>
      <p class="muted">{t('starting_hint')}</p>
    </div>
  {:else if screen === 'leave'}
    <form onsubmit={leave}>
      <h1 class="sign">{t('staff_exit')}</h1>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" type="password" autofocus required bind:value={password} placeholder={t('counter_password')} aria-label={t('counter_password')} autocomplete="off" />
      <button class="button main big" disabled={busy}>{t('unlock')}</button>
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
      <button type="button" class="button" onclick={() => ((screen = 'waiting'), (problem = password = ''))}>{t('back')}</button>
    </form>
  {/if}
  <footer>
    <LanguageSwitch />
    {#if screen === 'waiting'}<button class="link" onclick={() => (screen = 'leave')}>{t('staff_exit')}</button>{/if}
  </footer>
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
    gap: 20px;
    width: min(480px, 100%);
  }
  h1 {
    font-size: 40px;
    line-height: 1.2;
  }
  .waiting {
    display: grid;
    gap: 12px;
    text-align: center;
  }
  label:not(.check) {
    display: grid;
    gap: 8px;
  }
  .muted {
    font-size: 14px;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .check input {
    width: 18px;
    height: 18px;
    accent-color: var(--ink);
  }
  footer {
    position: fixed;
    right: 32px;
    bottom: 24px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .link {
    height: 32px;
    padding: 0 8px;
    color: var(--ink-3);
    font-size: 14px;
  }
  .link:hover {
    color: var(--ink);
  }
</style>
