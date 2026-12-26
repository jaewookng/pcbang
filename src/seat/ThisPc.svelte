<script lang="ts">
  // Whoever sits here sees what the counter sees, and decides what this PC is.
  import { X } from '@lucide/svelte'
  import { post } from '../lib/api'
  import { duration, timeOfDay } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { clock } from '../lib/line.svelte'
  import { gameName } from '../lib/names'
  import { explain } from '../lib/problem'
  import { shell, type About } from '../lib/shell'
  import Switch from '../lib/Switch.svelte'
  import Trace from '../lib/Trace.svelte'
  import type { Rules, Venue, Watched } from '../lib/types'
  import { minutesSince } from '../lib/watched'

  type Props = { venue: Venue; pc: Watched; rules: Rules; close: () => void }
  let { venue, pc, rules, close }: Props = $props()

  let about = $state.raw<About>()
  let problem = $state('')
  const look = async () => (about = await shell.about())
  void look()

  let dialog = $state<HTMLDialogElement>()
  $effect(() => dialog?.showModal())

  const idle = $derived(pc.used_at ? minutesSince(pc.used_at, clock.now) : 0)
  const facts = $derived([
    [t('open_games'), pc.games.map((g) => gameName(g, venue)).join(', ') || t('none')],
    [t('last_touched'), idle < 1 ? t('in_use_now') : t('untouched_for', { time: duration(idle) })],
    [t('load'), [pc.cpu, pc.memory].filter((n) => n !== null).map((n) => `${n}%`).join(', ') || t('none')],
    ...(pc.booted_at ? [[t('on_since'), timeOfDay(pc.booted_at)]] : []),
  ])

  async function autostart(on: boolean) {
    await shell.startWithWindows(on).catch(() => {})
    await look() // Windows has the last word on it
  }

  async function leave() {
    try {
      await post('seat/let-go')
      await shell.choose()
    } catch (error) {
      problem = explain(error)
    }
  }
</script>

<dialog bind:this={dialog} onclose={close} onclick={(e) => e.target === dialog && dialog?.close()}>
  <div class="scroll">
    <header>
      <h1 class="sign">{t('this_pc')}</h1>
      <button class="close" aria-label={t('back')} onclick={() => dialog?.close()}><X size={18} /></button>
    </header>

    <section>
      <h2>{t('sees_now')}</h2>
      <Trace trace={pc.trace} at={pc.heard_at} live={pc.online} height={64} />
      <dl>
        {#each facts as [name, value] (name)}<div><dt>{name}</dt><dd>{value}</dd></div>{/each}
      </dl>
      <p class="muted">{t('counter_never_sees')}</p>
      {#if rules.games}<p class="muted">{t('games_rule')}</p>{/if}
    </section>

    {#if about}
      <section>
        <div class="row">
          <p>{about.host ? t('runs_here') : t('runs_there', { name: about.at })}<small>{t(about.host ? 'runs_here_hint' : 'leave_there_hint')}</small></p>
          {#if about.host}<button class="button" onclick={() => shell.choose()}>{t('join_another')}</button>
          {:else}<button class="button" onclick={leave}>{t('leave_there', { name: about.at })}</button>{/if}
        </div>
        {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
        <Switch on={about.autostart} label={t('with_windows')} hint={t('with_windows_hint')} change={autostart} />
        <div class="row">
          <p>{t('close_for_good')}<small>{t(about.host ? 'exit_host_hint' : 'exit_guest_hint')}</small></p>
          <button class="button" onclick={() => shell.quit()}>{t('exit_app')}</button>
        </div>
      </section>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: min(560px, calc(100vw - 32px));
    max-height: calc(100vh - 32px);
    padding: 0;
    border: 1px solid var(--line-2);
    border-radius: 14px;
    background: var(--wall);
    color: var(--ink);
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.6);
  }
  .scroll {
    display: grid;
    gap: 24px;
    max-height: calc(100vh - 34px);
    padding: 24px;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h1 {
    font-size: 32px;
  }
  .close {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    margin: -8px;
    border-radius: 8px;
    color: var(--ink-2);
  }
  .close:hover {
    color: var(--ink);
  }
  h2 {
    font-weight: 500;
  }
  section {
    display: grid;
    gap: 16px;
  }
  section + section {
    padding-top: 24px;
    border-top: 1px solid var(--line);
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 4px 0;
  }
  dt {
    color: var(--ink-2);
  }
  dd {
    font-weight: 500;
    text-align: right;
  }
  section > .muted {
    font-size: 14px;
  }
  section > .muted + .muted {
    margin-top: -12px;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    font-weight: 500;
  }
  small {
    display: block;
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 400;
    line-height: 1.4;
  }
</style>
