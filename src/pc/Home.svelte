<script lang="ts">
  import { ClockPlus, Eye, Gamepad2, MessageSquare, Minimize2, Utensils } from '@lucide/svelte'
  import Digits from '../lib/Digits.svelte'
  import { countdown } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import TimeBar from '../lib/TimeBar.svelte'
  import type { Face } from '../lib/types'
  import More from './More.svelte'
  import Sees from './Sees.svelte'
  import Snacks from './Snacks.svelte'
  import Talk from './Talk.svelte'
  import Wall from './Wall.svelte'
  import { timeNote } from './words'

  type Props = {
    face: Face
    act: (work: Promise<unknown>) => Promise<boolean>
    launch: (game: string) => void
    show: (text: string) => void
    /** To the strip, on top of the game or of whatever else is open. */
    shrink: () => void
    refused: string
    clear: () => void
  }
  let { face, act, launch, show, shrink, refused, clear }: Props = $props()

  type Page = 'games' | 'snacks' | 'more' | 'talk' | 'sees'
  let page = $state<Page>('games')

  const day = $derived(face.day)
  const playing = $derived(face.games.length > 0)
  const tone = $derived(face.play === 'yes' && face.left! <= 600 ? 'low' : 'plain')
  const coming = $derived(face.view.orders?.some((o) => o.state === 'coming'))
  const asked = $derived(face.view.ask?.answer === null)
  const unread = $derived(face.view.messages?.filter((m) => m.sender && !m.seen).length ?? 0)
</script>

{#snippet to(where: Page, Icon: typeof Eye, label: string, note = '')}
  <button class="to" aria-current={page === where ? 'page' : undefined} onclick={() => (page = where)}>
    <Icon size={18} />{label}{#if note}<span class="note">{note}</span>{/if}
  </button>
{/snippet}

<div class="home">
  <aside class="scroll">
    <header>
      <p class="sign seat">{face.seat}</p>
      <div>
        <p class="who">{face.name}</p>
        <p class="muted">{face.online ? face.family : t('counter_away_short')}</p>
      </div>
    </header>

    <section class="clock {tone}">
      <p class="muted">{t(face.play === 'free' ? 'played_today' : 'time_left')}</p>
      <p class={['sign', 'time', { none: face.play === 'no' }]}><Digits value={countdown(face.play === 'free' ? (day?.used ?? 0) : (face.left ?? 0))} /></p>
      {#if face.limits && day}<TimeBar share={1 - day.used / Math.max(1, day.allow)} {tone} />{/if}
      <p class="muted">{timeNote(face)}</p>
    </section>

    <nav>
      <button class="to" onclick={shrink}><Minimize2 size={18} />{t(playing ? 'back_to_game' : 'make_small')}</button>
      {@render to('games', Gamepad2, t('games'))}
      {@render to('snacks', Utensils, t('snacks'), coming ? t('is_coming') : '')}
      {#if face.limits}{@render to('more', ClockPlus, t('more_time'), asked ? t('is_asked') : '')}{/if}
      {@render to('talk', MessageSquare, t('messages'), unread ? String(unread) : '')}
    </nav>

    <nav class="last">
      {@render to('sees', Eye, t('counter_sees'))}
      <LanguageSwitch />
    </nav>
  </aside>

  <main>
    {#if page === 'games'}<Wall {face} {launch} more={() => (page = 'more')} />
    {:else if page === 'snacks'}<Snacks {face} {act} {show} />
    {:else if page === 'more'}<More {face} {act} {show} />
    {:else if page === 'talk'}<Talk {face} {act} />
    {:else}<Sees {face} {refused} {clear} />{/if}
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
  .none {
    color: var(--ink-3);
  }
  .low .time {
    color: var(--signal);
  }
  nav {
    display: grid;
    gap: 4px;
  }
  .last {
    justify-items: start;
    margin-top: auto;
  }
  .last :global(.corner) {
    margin-left: 4px;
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
      height: 40px;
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
</style>
