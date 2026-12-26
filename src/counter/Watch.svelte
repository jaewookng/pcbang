<script lang="ts">
  // One PC, live: what goes on there, the trace, how the PC is doing, and a way to say something.
  import { duration, countdown, hoursMinutes } from '../lib/format'
  import { t, type Key } from '../lib/i18n.svelte'
  import { clock } from '../lib/line.svelte'
  import { gameName } from '../lib/names'
  import { leftOf, playedOf } from '../lib/time'
  import Trace from '../lib/Trace.svelte'
  import type { Watched } from '../lib/types'
  import { minutesSince, stateOf } from '../lib/watched'
  import { desk } from './desk.svelte'
  import Signal from './Signal.svelte'

  type Props = { pc: Watched; alone: boolean; open: (seat: number) => void }
  let { pc, alone, open }: Props = $props()

  const now = $derived(stateOf(pc, desk.venue, clock.now))
  const session = $derived(desk.floor?.seats.find((s) => s.id === pc.seat)?.session)
  const since = (at: number) => duration(minutesSince(at, clock.now))

  const vitals = $derived.by(() => {
    const out: [string, string][] = []
    if (!session) out.push([t('time_left'), t('no_code')])
    else if (session.mode === 'prepaid') out.push([t('time_left'), countdown(leftOf(session))])
    else out.push([t('time_played'), hoursMinutes(playedOf(session))])
    // The server counts from when they sat down, for as long as nobody has ordered.
    if (session) out.push([t('last_food'), pc.fed_at && pc.fed_at !== session.started_at ? t('ago', { time: since(pc.fed_at) }) : t('nothing_yet')])
    if (!pc.online) return out
    if (pc.playing_from) out.splice(1, 0, [t('without_break'), since(pc.playing_from)])
    if (pc.booted_at) out.push([t('pc_on_for'), since(pc.booted_at)])
    if (pc.cpu !== null) out.push([t('processor'), `${pc.cpu}%`])
    if (pc.memory !== null) out.push([t('memory'), `${pc.memory}%`])
    if (pc.battery !== null) out.push([t('battery'), `${pc.battery}%`])
    return out
  })

  let words = $state('')
  const phrases: Key[] = ['phrase_food', 'phrase_water', 'phrase_stretch', 'phrase_come']
  async function say(body: string) {
    if (!(await desk.act(`seats/${pc.seat}/say`, { body }))) return false
    desk.show(t('said', { seat: pc.seat }))
    return true
  }
  async function send(event: SubmitEvent) {
    event.preventDefault()
    if (await say(words)) words = ''
  }
</script>

<section class={now.tone} aria-label={t('seat_n', { seat: pc.seat })}>
  <header>
    <p class="sign plate">{pc.seat}</p>
    <div>
      <h2 class="sign">{now.title}</h2>
      <p class="muted">{[now.more, pc.name].filter(Boolean).join(', ')}</p>
    </div>
    {#if pc.heard_at}<Signal delay={pc.delay} online={pc.online} />{/if}
    <button class="button" onclick={() => open(pc.seat)}>{t(session ? 'open_seat' : 'sell_time')}</button>
  </header>

  {#if pc.closing_at && pc.games.length}
    <p class="closing">{t('closes_in', { game: gameName(pc.games.at(-1)!, desk.venue), time: countdown(pc.closing_at - clock.now) })}</p>
  {/if}

  <Trace trace={pc.trace} at={pc.heard_at} live={pc.online} height={alone ? 104 : 72} />

  <dl>
    {#each vitals as [name, value] (name)}<div><dt>{name}</dt><dd>{value}</dd></div>{/each}
  </dl>

  <form onsubmit={send}>
    {#each phrases as phrase (phrase)}<button type="button" class="button" disabled={!pc.online} onclick={() => say(t(phrase))}>{t(phrase)}</button>{/each}
    <label>
      <input class="field" maxlength="200" bind:value={words} placeholder={t('say_there', { seat: pc.seat })} aria-label={t('say_there', { seat: pc.seat })} autocomplete="off" />
      <button class="button" disabled={!pc.online || !words.trim()}>{t('say_it')}</button>
    </label>
  </form>
</section>

<style>
  section {
    display: grid;
    gap: 20px;
    padding: 24px;
    border-radius: 14px;
    background: var(--wall);
  }
  header {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  header div {
    flex: 1;
    min-width: 0;
  }
  .plate {
    display: grid;
    place-items: center;
    min-width: 56px;
    height: 56px;
    padding: 0 12px;
    border-radius: 6px;
    background: var(--signal);
    color: var(--signal-ink);
    font-size: 36px;
  }
  .quiet .plate,
  .lost .plate {
    background: var(--raised-2);
    color: var(--ink);
  }
  h2 {
    font-size: 32px;
    line-height: 1.1;
  }
  .lost h2 {
    color: var(--stop);
  }
  header .muted {
    margin-top: 2px;
  }
  .closing {
    margin: -4px 0;
    color: var(--signal);
    font-weight: 500;
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 16px 32px;
  }
  dt {
    color: var(--ink-2);
    font-size: 13px;
  }
  dd {
    font-size: 18px;
    font-weight: 500;
  }
  form {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  label {
    flex: 1 1 280px;
    display: flex;
    gap: 8px;
  }
  .field {
    flex: 1;
    min-width: 0;
    height: max(40px, var(--tap));
  }
</style>
