<script lang="ts">
  // The PC itself: how it does, its blue screens, and how it is let go.
  import { get } from '../lib/api'
  import { dayAndTime } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { driverName, hex, stopHelp, stopName, stopPage } from '../lib/stopcodes'
  import type { Crash, Pc, Seat, Story } from '../lib/types'
  import { desk } from './desk.svelte'
  import JoinCode from './JoinCode.svelte'

  let { seat, pc }: { seat: Seat; pc: Pc | undefined } = $props()

  let crashes = $state.raw<Crash[]>([])
  $effect(() => {
    desk.house!.page
    get(`seats/${seat.number}/story?day=${seat.today.day}`).then((story: Story) => (crashes = story.crashes), () => {})
  })
  /** The same ones together. The newest comes first. */
  const kinds = $derived.by(() => {
    const out = new Map<string, { last: Crash; times: number }>()
    for (const crash of crashes) {
      const key = `${crash.code} ${crash.driver}`
      const known = out.get(key)
      if (known) known.times++
      else out.set(key, { last: crash, times: 1 })
    }
    return [...out.values()]
  })

  const percent = (n: number | null | undefined) => (n == null ? '' : `${n}%`)
  const facts = $derived(
    [
      [t('pc_name'), seat.pc],
      [t('version'), seat.version],
      [t('processor'), pc?.online ? percent(pc.cpu) : ''],
      [t('memory'), pc?.online ? percent(pc.memory) : ''],
      [t('battery'), pc?.online && pc.battery != null ? `${pc.battery}%${pc.plugged ? `, ${t('plugged')}` : ''}` : ''],
      [t('since'), seat.joined_at ? dayAndTime(seat.joined_at) : ''],
    ].filter(([, value]) => value),
  )

  let name = $state('')
  $effect(() => void (name = seat.name))
  let release = $state(false)
  let again = $state(false)

  async function rename(event: SubmitEvent) {
    event.preventDefault()
    await desk.act(`seats/${seat.number}/plan`, { name })
  }
  async function letGo() {
    if (!(await desk.ask(t('let_go_sure', { name: seat.name }), t('let_go')))) return
    if (await desk.act(`seats/${seat.number}/let-go`)) desk.open = undefined
  }
</script>

<div class="machine">
  {#if pc?.admin}
    <section class="warning">
      <h2>{t('admin_title', { name: seat.name })}</h2>
      <p>{t('admin_hint')}</p>
      <a href="https://support.microsoft.com/search/results?query=change+user+account+type+standard" target="_blank" rel="noreferrer">{t('admin_link')}</a>
    </section>
  {/if}

  <section>
    <dl>
      {#each facts as [what, value] (what)}<div><dt>{what}</dt><dd>{value}</dd></div>{/each}
    </dl>
  </section>

  <section>
    <h2>{t('blue_screens')}</h2>
    {#each kinds as { last, times } (`${last.code} ${last.driver}`)}
      <article>
        <h3>{last.code ? stopName(last.code) : t('power_loss')}</h3>
        <p class="muted">{[dayAndTime(last.at), times > 1 && t('times', { n: times }), last.code && hex(last.code)].filter(Boolean).join(', ')}</p>
        {#if last.driver}<p>{t('names_driver', { driver: driverName(last.driver) })}</p>{/if}
        <p>{stopHelp(last.code)}</p>
        {#if last.code}<a href={stopPage(last.code)} target="_blank" rel="noreferrer">{t('look_it_up')}</a>{/if}
      </article>
    {:else}
      <p class="muted">{t('no_blue_screens')}</p>
    {/each}
  </section>

  <section>
    <form onsubmit={rename}>
      <label>{t('who_plays')}<input class="field" bind:value={name} maxlength="40" required autocomplete="off" /></label>
      <button class="button" disabled={!name.trim() || name === seat.name}>{t('save')}</button>
    </form>
  </section>

  <section>
    <h2>{t('another_pc')}</h2>
    <p class="muted">{t('another_pc_hint', { name: seat.name })}</p>
    {#if again}<JoinCode {seat} />{:else}<button class="button" onclick={() => (again = true)}>{t('show_join_code')}</button>{/if}
  </section>

  <section>
    <h2>{t('let_go_title')}</h2>
    <p class="muted">{t('let_go_hint')}</p>
    <div class="row">
      <button class="button" onclick={letGo}>{t('let_go')}</button>
      {#if release}<p class="sign code">{seat.release.slice(0, 3)} {seat.release.slice(3)}</p>
      {:else}<button class="button" onclick={() => (release = true)}>{t('show_release')}</button>{/if}
    </div>
    {#if release}<p class="muted">{t('release_hint')}</p>{/if}
  </section>
</div>

<style>
  .machine {
    display: grid;
    gap: 32px;
    max-width: 640px;
  }
  section {
    display: grid;
    justify-items: start;
    gap: 12px;
  }
  h2 {
    font-size: 17px;
    font-weight: 500;
  }
  .warning {
    gap: 8px;
    padding: 16px;
    border-radius: 12px;
    background: rgb(240 97 106 / 0.12);
  }
  .warning h2 {
    color: var(--stop);
  }
  dl {
    width: 100%;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 8px 0;
    border-bottom: 1px solid var(--line);
  }
  dt {
    color: var(--ink-2);
  }
  dd {
    font-weight: 500;
  }
  article {
    display: grid;
    gap: 4px;
    font-size: 14px;
    font-variant-ligatures: none; /* 0x133 is no multiplication */
  }
  h3 {
    color: var(--stop);
    font-size: 15px;
    font-weight: 500;
  }
  a {
    display: inline-flex;
    align-items: center;
    min-height: var(--tap);
    color: var(--ink);
  }
  form {
    display: flex;
    align-items: end;
    gap: 8px;
    width: 100%;
  }
  label {
    display: grid;
    flex: 1;
    gap: 8px;
    font-weight: 500;
  }
  form .button {
    min-height: 48px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 16px;
  }
  .code {
    font-size: 32px;
    -webkit-user-select: all;
    user-select: all;
  }
</style>
