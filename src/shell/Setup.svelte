<script lang="ts">
  // The one page that ships inside the Windows app: first start, and waiting for the server.
  import { t, setLanguage } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { Problem } from '../lib/api'
  import { explain } from '../lib/problem'
  import { inShell, shell, type Setup } from '../lib/shell'

  let setup = $state<Setup>({ role: 'seat', server: '', autostart: true })
  let pin = $state('')
  let problem = $state('')
  let screen = $state<'loading' | 'form' | 'waiting' | 'leave'>('loading')
  let busy = $state(false)

  const chosen = localStorage.getItem('language')
  setLanguage(chosen === 'ko' || (!chosen && navigator.language.startsWith('ko')) ? 'ko' : 'en', false)

  void shell.setup().then((saved) => {
    if (saved) {
      setup = saved
      screen = 'waiting'
      void wait()
    } else screen = 'form'
  })

  /** Keeps asking until the server answers. The app then swaps this page for the real screen. */
  async function wait() {
    while (screen === 'waiting' || screen === 'leave') {
      if (await shell.connect().catch(() => false)) return
      await new Promise((resolve) => setTimeout(resolve, 2000))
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
      await shell.saveSetup({ ...setup, pin })
      if (!(await shell.connect())) throw 'no_connection'
    })
  }

  const leave = (event: SubmitEvent) => {
    event.preventDefault()
    void attempt(async () => {
      await shell.leaveKiosk(pin)
      pin = ''
      screen = 'form'
    })
  }
</script>

<main>
  {#if screen === 'form'}
    <form onsubmit={save}>
      <h1 class="sign">{t('setup_title')}</h1>
      <div class="roles" role="radiogroup">
        {#each ['seat', 'counter'] as const as role (role)}
          <button type="button" role="radio" aria-checked={setup.role === role} onclick={() => (setup.role = role)}>
            <b>{t(`setup_${role}`)}</b><span class="muted">{t(`setup_${role}_hint`)}</span>
          </button>
        {/each}
      </div>
      <label>
        {t('server_address')}
        <!-- svelte-ignore a11y_autofocus -->
        <input class="field" autofocus required bind:value={setup.server} placeholder="192.168.0.10:8787" autocomplete="off" spellcheck="false" />
        <span class="muted">{t('server_address_hint')}</span>
      </label>
      {#if setup.role === 'seat'}
        <label>
          {t('maintenance_pin')}
          <input class="field" type="password" inputmode="numeric" required minlength="4" maxlength="12" bind:value={pin} autocomplete="off" />
          <span class="muted">{t('maintenance_pin_hint')}</span>
        </label>
      {/if}
      <label class="check"><input type="checkbox" bind:checked={setup.autostart} />{t('start_with_windows')}</label>
      <button class="button main big" disabled={busy || !inShell}>{t('save_and_connect')}</button>
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    </form>
  {:else if screen === 'waiting'}
    <div class="waiting">
      <h1 class="sign">{t('waiting_for_counter')}</h1>
      <p class="muted">{t('waiting_hint', { server: setup.server })}</p>
    </div>
  {:else if screen === 'leave'}
    <form onsubmit={leave}>
      <h1 class="sign">{t('staff_exit')}</h1>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" type="password" inputmode="numeric" autofocus required bind:value={pin} placeholder={t('maintenance_pin')} aria-label={t('maintenance_pin')} autocomplete="off" />
      <button class="button main big" disabled={busy}>{t('unlock')}</button>
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
      <button type="button" class="button" onclick={() => ((screen = 'waiting'), (problem = ''))}>{t('back')}</button>
    </form>
  {/if}
  <footer>
    <LanguageSwitch />
    {#if screen === 'waiting'}
      <button class="link" onclick={() => (screen = setup.role === 'seat' ? 'leave' : 'form')}>{t(setup.role === 'seat' ? 'staff_exit' : 'change_settings')}</button>
    {/if}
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
  .roles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .roles button {
    display: grid;
    align-content: start;
    gap: 4px;
    padding: 16px;
    border-radius: 8px;
    background: var(--raised);
    text-align: left;
  }
  .roles [aria-checked='true'] {
    box-shadow: inset 0 0 0 2px var(--ink);
  }
  b {
    font-weight: 500;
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
