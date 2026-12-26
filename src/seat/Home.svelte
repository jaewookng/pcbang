<script lang="ts">
  import { BellRing, ClockPlus, Eye, Gamepad2, Languages, LockKeyhole, LogOut, MessageSquare, Minimize2, Utensils } from '@lucide/svelte'
  import Digits from '../lib/Digits.svelte'
  import { codeOf, countdown, duration, money, timeOfDay } from '../lib/format'
  import { lang, setLanguage, t } from '../lib/i18n.svelte'
  import { gameName } from '../lib/names'
  import type { Program } from '../lib/shell'
  import TimeBar from '../lib/TimeBar.svelte'
  import { leftOf, playedOf, shareOf, toneOf } from '../lib/time'
  import type { Method, SeatView, Session, Venue, Watched } from '../lib/types'
  import Food from './Food.svelte'
  import Packages from './Packages.svelte'
  import Talk from './Talk.svelte'
  import Wall from './Wall.svelte'

  type Props = {
    venue: Venue
    view: SeatView
    session: Session
    soldOut: string[]
    programs: Program[] | undefined
    /** Asks for the programs again. */
    look: () => void
    pc: Watched | undefined
    act: (path: string, body?: unknown) => Promise<boolean>
    launch: (game: string) => void
    show: (text: string) => void
    /** A game was started from here. */
    playing: boolean
    /** Shows what the counter sees of this PC. */
    about: (() => void) | undefined
    /** Shrinks this screen to the strip, on top of the game or of whatever else is open. */
    dock: () => void
  }
  let { venue, view, session, soldOut, programs, look, pc, act, launch, show, playing, about, dock }: Props = $props()

  type Page = 'games' | 'food' | 'time' | 'talk' | 'end'
  let page = $state<Page>('games')
  let busy = $state(false)

  const prepaid = $derived(session.mode === 'prepaid')
  const tone = $derived(toneOf(session))
  const asked = $derived(view.orders.find((o) => o.kind === 'time' && o.state === 'new'))
  const cooking = $derived(view.orders.some((o) => o.kind === 'food' && (o.state === 'new' || o.state === 'preparing')))

  async function once(work: () => Promise<unknown>) {
    if (busy) return
    busy = true
    await work()
    busy = false
  }

  const buy = (minutes: number, method: Method) => once(() => act('time', { minutes, method }))
  const call = () => once(async () => (await act('call')) && show(t('called')))
</script>

{#snippet to(where: Page, Icon: typeof Utensils, label: string, note = '')}
  <button class="to" aria-current={page === where ? 'page' : undefined} onclick={() => (page = where)}>
    <Icon size={18} />{label}{#if note}<span class="note">{note}</span>{/if}
  </button>
{/snippet}

<div class="home">
  <aside class="scroll">
    <header>
      <p class="sign seat">{view.seat}</p>
      <div>
        <p class="who">{session.guest ? t('guest') : session.name}</p>
        {#if session.ticket}<p class="muted">{t('code_n', { code: codeOf(session.ticket) })}</p>{/if}
      </div>
    </header>

    <section class="clock {tone}">
      <p class="muted">{t(prepaid ? 'time_left' : 'time_played')}</p>
      <p class="sign time"><Digits value={countdown(prepaid ? leftOf(session) : playedOf(session))} /></p>
      {#if prepaid}<TimeBar share={shareOf(session)} {tone} />{/if}
      <p class="muted">
        {#if session.state === 'paused'}{t('clock_stopped')}
        {:else if prepaid && session.ends_at}{t('until', { time: timeOfDay(session.ends_at) })}
        {:else}{t('since', { time: timeOfDay(session.started_at) })}, {t('so_far', { amount: money(session.charge) })}{/if}
      </p>
    </section>

    <nav>
      <button class="to" onclick={dock}><Minimize2 size={18} />{t(playing ? 'back_to_game' : 'use_desktop')}</button>
      {@render to('games', Gamepad2, t('games'))}
      {@render to('food', Utensils, t('order_food'), cooking ? t('state_preparing') : '')}
      {#if prepaid}{@render to('time', ClockPlus, t('add_time'))}{/if}
      {@render to('talk', MessageSquare, t('messages'))}
      <button class="to" onclick={call} disabled={busy}><BellRing size={18} />{t('call_staff')}</button>
    </nav>

    <nav class="last">
      <button class="to" onclick={() => once(() => act('away'))} disabled={busy}><LockKeyhole size={18} />{t('step_away')}</button>
      {@render to('end', LogOut, t('end_session'))}
      {#if about}<button class="to" onclick={about}><Eye size={18} />{t('this_pc')}</button>{/if}
      <button class="to" onclick={() => setLanguage(lang.code === 'ko' ? 'en' : 'ko')}><Languages size={18} />{lang.code === 'ko' ? 'English' : '한국어'}</button>
    </nav>
  </aside>

  <main>
    {#if page === 'games'}
      <Wall games={venue.games} {programs} {look} {launch} />
    {:else if page === 'food'}
      <Food menu={venue.menu} {soldOut} {view} {act} />
    {:else if page === 'talk'}
      <Talk messages={view.messages} {act} />
    {:else if page === 'time'}
      <div class="narrow">
        {#if asked}
          <h1 class="sign">{t('waiting_for_staff')}</h1>
          <p class="muted">{duration(asked.minutes)}, {money(asked.total)}</p>
          <button class="button" onclick={() => act('time/withdraw')}>{t('withdraw')}</button>
        {:else}
          <h1 class="sign">{t('add_time')}</h1>
          <Packages packages={venue.packages} {busy} {buy} />
        {/if}
      </div>
    {:else}
      <div class="narrow">
        <h1 class="sign">{t('end_sure')}</h1>
        {#if prepaid}
          {const left = $derived(duration(Math.floor(leftOf(session) / 60)))}
          <p>{session.ticket ? t('end_keeps_code', { time: left, code: codeOf(session.ticket) }) : t('end_keeps_member', { time: left })}</p>
        {/if}
        {#if session.due}<p>{t('end_owes', { amount: money(session.due) })}</p>{/if}
        {#if pc?.games.length}<p>{t('end_closes', { game: gameName(pc.games.at(-1)!, venue) })}</p>{/if}
        <div class="choice">
          <button class="button big" onclick={() => (page = 'games')}>{t('stay')}</button>
          <button class="button main big" disabled={busy} onclick={() => once(() => act('leave'))}>{t('end_session')}</button>
        </div>
      </div>
    {/if}
  </main>
</div>

<style>
  .home {
    display: grid;
    grid-template-columns: 304px 1fr;
    height: 100%;
  }
  aside {
    display: flex;
    flex-direction: column;
    gap: 32px;
    padding: 24px;
    background: var(--wall);
    border-right: 1px solid var(--line);
  }
  header {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .seat {
    display: grid;
    place-items: center;
    min-width: 64px;
    height: 64px;
    padding: 0 12px;
    border-radius: 6px;
    background: var(--signal);
    color: var(--signal-ink);
    font-size: 40px;
  }
  .who {
    font-size: 17px;
    font-weight: 500;
  }
  .clock {
    display: grid;
    gap: 8px;
  }
  .time {
    font-size: 64px;
  }
  .low .time {
    color: var(--signal);
  }
  nav {
    display: grid;
    gap: 4px;
  }
  .last {
    margin-top: auto;
  }
  .to {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 44px;
    padding: 0 12px;
    border-radius: 8px;
    color: var(--ink-2);
    font-weight: 500;
    text-align: left;
    transition: background-color 140ms var(--ease), color 140ms var(--ease);
  }
  .to:hover {
    color: var(--ink);
  }
  .to[aria-current] {
    background: var(--raised);
    color: var(--ink);
  }
  .note {
    margin-left: auto;
    color: var(--signal);
    font-size: 13px;
    font-weight: 400;
  }
  main {
    min-width: 0;
    height: 100%;
    overflow: hidden;
  }
  .narrow {
    display: grid;
    align-content: center;
    gap: 16px;
    width: min(480px, 100% - 64px);
    height: 100%;
    margin: 0 auto;
  }
  h1 {
    font-size: 40px;
    line-height: 1.2;
  }
  .choice {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 16px;
  }

  /* As a window on a small laptop */
  @media (max-height: 800px) {
    aside {
      gap: 20px;
      padding-block: 20px;
    }
    .seat {
      min-width: 52px;
      height: 52px;
      font-size: 32px;
    }
    .time {
      font-size: 56px;
    }
    nav {
      gap: 2px;
    }
    .to {
      height: 36px;
    }
  }
  @media (max-width: 1400px) {
    .home {
      grid-template-columns: 272px 1fr;
    }
    aside {
      padding-inline: 16px;
    }
    .time {
      font-size: 56px;
    }
  }

  /* The smallest window, or a laptop on which Windows makes everything larger: all of the menu still fits */
  @media (max-height: 680px) {
    aside {
      gap: 12px;
      padding-block: 12px;
    }
    .clock {
      gap: 4px;
    }
    .time {
      font-size: 44px;
    }
    .to {
      height: 32px;
    }
  }
</style>
