<script lang="ts">
  // One seat: how much time is left and what goes on there right now, and below that everything about it.
  import { clock } from '../lib/clock.svelte'
  import Digits from '../lib/Digits.svelte'
  import { duration, hoursMinutes, minutesOf, timeOfDay } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { playOf, usedOf } from '../lib/play'
  import TimeBar from '../lib/TimeBar.svelte'
  import Trace from '../lib/Trace.svelte'
  import type { Pc, Seat } from '../lib/types'
  import Codes from './Codes.svelte'
  import { desk, TABS } from './desk.svelte'
  import Games from './Games.svelte'
  import Hours from './Hours.svelte'
  import JoinCode from './JoinCode.svelte'
  import Machine from './Machine.svelte'
  import Plate from './Plate.svelte'
  import { stateOf } from './state'
  import Story from './Story.svelte'
  import Talk from './Talk.svelte'

  let { seat, pc }: { seat: Seat; pc: Pc | undefined } = $props()

  const state = $derived(stateOf(seat, pc, clock.now))
  const play = $derived(playOf(seat, pc, clock.now))
  const used = $derived(usedOf(seat, pc))
  const day = $derived(seat.today)
  const allowed = $derived(duration(Math.round(day.allow / 60)))
  const tone = $derived(play.can === 'yes' && play.left <= 600 && state.tone === 'live' ? 'low' : 'plain')

  const note = $derived.by(() => {
    if (play.can === 'free') return t('played_no_limits')
    if (play.can === 'yes') {
      const until = Math.max(day.from <= Math.max(seat.late_until, clock.now) && clock.now < day.to ? day.to : 0, seat.late_until)
      return t(play.hours ? 'left_then_late' : 'left_of', { all: allowed, time: timeOfDay(until) })
    }
    if (play.why === 'stopped') return t('stopped_until', { time: timeOfDay(seat.stopped_until) })
    if (play.why === 'time') return used ? t('all_used', { time: duration(minutesOf(used)) }) : t('no_games_today')
    if (day.from >= day.to) return t('no_games_today')
    return t(clock.now < day.from ? 'opens_at' : 'over_since', { from: timeOfDay(day.from), to: timeOfDay(day.to), left: duration(minutesOf(day.allow - used)) })
  })

  const give = (minutes: number) => desk.act(`seats/${seat.number}/time`, { minutes })
  const stopped = $derived(play.can === 'no' && play.why === 'stopped')
</script>

<article>
  <header>
    <Plate number={seat.number} lit={!!pc?.online} size={56} />
    <div>
      <h1 class="sign">{seat.name}</h1>
      <p class={state.tone}>{state.text}</p>
    </div>
  </header>

  {#if !seat.joined_at}
    <JoinCode {seat} />
  {:else}
    <section class="now">
      <div class={['time', tone]}>
        <p class="sign"><Digits value={play.can === 'free' ? hoursMinutes(used) : play.can === 'yes' ? hoursMinutes(play.left) : '0:00'} /></p>
        {#if seat.limits}<TimeBar share={1 - used / Math.max(1, day.allow)} {tone} />{/if}
        <p class="muted">{note}</p>
      </div>
      <div class="wave"><Trace trace={pc?.trace ?? []} at={pc?.heard_at ?? null} live={!!pc?.online} height={88} /></div>
    </section>

    <div class="give">
      {#if seat.limits}
        {#each [15, 30, 60] as minutes (minutes)}<button class="button" onclick={() => give(minutes)}>+ {duration(minutes)}</button>{/each}
        <button class="button" disabled={day.allow <= used} onclick={() => give(-15)}>− {duration(15)}</button>
      {/if}
      {#if stopped}
        <button class="button main" onclick={() => desk.act(`seats/${seat.number}/resume`)}>{t('allow_again')}</button>
      {:else if seat.limits}
        <button class="button" onclick={() => desk.act(`seats/${seat.number}/stop`)}>{t('stop_today')}</button>
      {:else}
        <button class="button main" onclick={() => (desk.tab = 'hours')}>{t('set_limits')}</button>
      {/if}
    </div>

    {#if pc?.admin}
      <button class="warning" onclick={() => (desk.tab = 'pc')}>{t('admin_short', { name: seat.name })}</button>
    {/if}

    <nav class="scroll">
      {#each TABS as tab (tab)}
        <button aria-current={desk.tab === tab ? 'page' : undefined} onclick={() => (desk.tab = tab)}>
          {t(`tab_${tab}`)}{#if tab === 'talk' && seat.unread}<i class="sign">{seat.unread}</i>{/if}
        </button>
      {/each}
    </nav>

    {#if desk.tab === 'today'}<Story {seat} />
    {:else if desk.tab === 'hours'}<Hours {seat} />
    {:else if desk.tab === 'games'}<Games {seat} online={!!pc?.online} />
    {:else if desk.tab === 'codes'}<Codes {seat} />
    {:else if desk.tab === 'talk'}<Talk {seat} />
    {:else}<Machine {seat} {pc} />{/if}
  {/if}
</article>

<style>
  article {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 24px;
    max-width: 1040px;
    margin: 0 auto;
    padding: 24px 32px 48px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  h1 {
    font-size: 32px;
  }
  header p {
    margin-top: 4px;
    color: var(--ink-2);
  }
  header .live {
    color: var(--ink);
  }
  header .lost {
    color: var(--stop);
  }
  .now {
    display: grid;
    grid-template-columns: 264px minmax(0, 1fr);
    align-items: end;
    gap: 40px;
  }
  .time {
    display: grid;
    gap: 8px;
  }
  .time .sign {
    font-size: 88px;
  }
  .low .sign {
    color: var(--signal);
  }
  .muted {
    font-size: 14px;
  }
  .give {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .give .button:last-child {
    margin-left: auto;
  }
  .warning {
    padding: 12px 16px;
    border-radius: 8px;
    background: rgb(240 97 106 / 0.12);
    color: var(--stop);
    text-align: left;
  }
  nav {
    display: flex;
    gap: 4px;
    overflow: auto hidden;
    margin: 8px 0 0;
    border-bottom: 1px solid var(--line);
    scrollbar-width: none;
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 44px;
    padding: 0 12px;
    border-bottom: 2px solid transparent;
    color: var(--ink-2);
    font-weight: 500;
    white-space: nowrap;
  }
  nav button:first-child {
    margin-left: -12px;
  }
  nav [aria-current] {
    border-color: var(--ink);
    color: var(--ink);
  }
  @media (hover: hover) {
    nav button:hover {
      color: var(--ink);
    }
  }
  i {
    display: grid;
    place-items: center;
    min-width: 20px;
    height: 20px;
    border-radius: 4px;
    background: var(--paper);
    color: var(--paper-ink);
    font-size: 14px;
    font-style: normal;
  }
  @media (max-width: 1100px) {
    article {
      padding: 20px 24px 40px;
    }
    .now {
      grid-template-columns: 208px minmax(0, 1fr);
      gap: 24px;
    }
    .time .sign {
      font-size: 68px;
    }
  }
  @media (max-width: 759px) {
    article {
      padding: 4px 16px 40px;
    }
    .now {
      grid-template-columns: minmax(0, 1fr);
    }
    .time .sign {
      font-size: 80px;
    }
    .give .button {
      flex: 1 1 auto;
      margin: 0;
    }
  }
</style>
