<script lang="ts">
  // The page that ships inside the Windows app, for as long as the seat's own page cannot open: what this PC is,
  // and what is still missing.
  import { setLanguage, t } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { shell, type Other, type Step } from '../lib/shell'

  const PATIENCE = 60_000

  const chosen = localStorage.getItem('language')
  setLanguage(chosen === 'ko' || (!chosen && navigator.language.startsWith('ko')) ? 'ko' : 'en', false)

  let step = $state.raw<Step>()
  const changing = location.hash === '#choose' // this PC already is something, and stays it until somebody decides
  let choosing = $state(changing)
  let others = $state.raw<Other[]>()
  let at = $state('')
  let problem = $state('')
  let late = $state(false)
  let again = false

  // The seat's page explains it in full the first time. Here a click on the X is just that.
  addEventListener('closing', () => void shell.hide())

  const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))

  /** Keeps asking until the seat's page can open. The app then swaps this one for it. */
  async function wait() {
    let since = Date.now()
    for (;;) {
      if (!choosing) {
        const next = await shell.connect(again).catch(() => undefined)
        again = false
        if (next?.step === 'open') return
        if (next?.step !== step?.step) since = Date.now()
        late = next?.step === 'starting' && Date.now() - since > PATIENCE
        if (next?.step === 'choose' && !choosing) {
          choosing = true
          void look(true)
        } else step = next
      }
      await pause(step?.step === 'knocking' || step?.step === 'away' ? 1000 : 500)
    }
  }

  /** On a new PC, nobody has to choose anything if there is only one thing that it can be. */
  async function look(first = false) {
    others = undefined
    const found = (await shell.others().catch(() => undefined)) ?? []
    if (first && !found.length) await host()
    else others = found
  }

  async function host() {
    if (await shell.beHost().catch(() => false)) start()
    else problem = t('server_failed')
  }

  async function join(there: string, name = '') {
    if (await shell.join(there, name).catch(() => false)) start()
    else problem = t('no_such_address')
  }

  function start() {
    ;[problem, step, choosing] = ['', undefined, false]
  }

  function choose() {
    choosing = true
    void look()
  }

  if (changing) void look()
  void wait()

  const words = $derived.by((): [string, string] => {
    switch (step?.step) {
      case 'stranger':
        return [t('starting'), t('port_taken')]
      case 'away':
        return [t('no_answer', { name: step.name }), t('no_answer_hint')]
      case 'version':
        return [t('version_differs', { name: step.name }), t('version_differs_hint')]
      case 'knocking':
        return [t('knocking'), t('knocking_hint', { name: step.name })]
      case 'declined':
        return [t('declined'), t('declined_hint', { name: step.name })]
      default:
        return [t('starting'), t(late ? 'server_failed' : 'starting_hint')]
    }
  })
</script>

<main class={{ choosing: choosing && others }}>
  {#if choosing && others}
    <h1 class="sign">{t('what_is_this_pc')}</h1>
    <ul>
      {#each others as other (other.at)}
        <li>
          <button class="choice" disabled={!other.fits} onclick={() => join(other.at, other.name)}>
            {t('be_a_seat', { name: other.name })}<small>{t(other.fits ? 'be_a_seat_hint' : 'other_version')}</small>
          </button>
        </li>
      {/each}
      <li><button class="choice" onclick={host}>{t('run_it_here')}<small>{t('run_it_here_hint')}</small></button></li>
    </ul>
    <form onsubmit={(e) => (e.preventDefault(), join(at))}>
      <label for="at">{t(others.length ? 'another_address' : 'nobody_found_there')}</label>
      <div>
        <input id="at" class="field" required bind:value={at} placeholder={t('address_there')} autocomplete="off" spellcheck="false" />
        <button class="button">{t('join')}</button>
      </div>
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    </form>
    <div class="row">
      <button class="button" onclick={() => look()}>{t('look_again')}</button>
      {#if changing}<button class="button" onclick={start}>{t('back')}</button>{/if}
    </div>
  {:else if choosing}
    <h1 class="sign">{t('looking')}</h1>
  {:else}
    <h1 class="sign">{words[0]}</h1>
    <p class="muted" role="status">{words[1]}</p>
    {#if step && 'name' in step}
      <div class="row">
        {#if step.step === 'declined'}<button class="button main" onclick={() => (again = true)}>{t('ask_again')}</button>{/if}
        <button class="button" onclick={choose}>{t('something_else')}</button>
      </div>
    {/if}
  {/if}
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
  .choosing {
    justify-items: stretch;
    align-content: safe center;
    gap: 24px;
    width: min(520px, 100%);
    margin: 0 auto;
    text-align: left;
    overflow-y: auto;
  }
  h1 {
    font-size: 40px;
    line-height: 1.2;
  }
  p {
    max-width: 56ch;
    text-wrap: balance;
  }
  ul {
    display: grid;
    gap: 8px;
  }
  .choice {
    display: block;
    width: 100%;
    padding: 16px 20px;
    border-radius: 12px;
    background: var(--raised);
    font-size: 17px;
    font-weight: 500;
    text-align: left;
    transition: background-color 140ms var(--ease);
  }
  .choice:hover:not(:disabled) {
    background: var(--raised-2);
  }
  .choice:disabled {
    color: var(--ink-2);
  }
  small {
    display: block;
    color: var(--ink-2);
    font-size: 14px;
    font-weight: 400;
  }
  form {
    display: grid;
    gap: 8px;
    color: var(--ink-2);
    font-size: 14px;
  }
  form div,
  .row {
    display: flex;
    gap: 8px;
  }
  main:not(.choosing) .row {
    margin-top: 12px;
  }
  .field {
    color: var(--ink);
    font-size: 15px;
  }
  form .button {
    min-height: 48px;
    color: var(--ink);
  }
  footer {
    position: fixed;
    right: 32px;
    bottom: 24px;
  }
</style>
