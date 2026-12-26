<script lang="ts">
  import { get } from '../lib/api'
  import { timeOfDay } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { clock } from '../lib/line.svelte'
  import type { MonitorView, Story, Venue } from '../lib/types'
  import Crashes from './Crashes.svelte'
  import Day from './Day.svelte'
  import { desk } from './desk.svelte'
  import { entriesOf } from './happened'
  import Rail from './Rail.svelte'
  import Rules from './Rules.svelte'
  import Timeline from './Timeline.svelte'
  import Watch from './Watch.svelte'

  type Props = { venue: Venue; monitor: MonitorView; open: (seat: number) => void }
  let { venue, monitor, open }: Props = $props()

  const HOUR = 3600
  const today = $derived(desk.floor!.today.day)
  let day = $state(desk.floor!.today.day)
  let story = $state.raw<Story>()

  // The server says when there is something new to tell. Orders and who sits where come with the floor.
  $effect(() => {
    monitor.page
    desk.floor
    const wanted = day
    const timer = setTimeout(async () => {
      const answer = await get(`counter/story?day=${wanted}`).catch(() => undefined)
      if (answer && wanted === day) story = answer
    }, 200)
    return () => clearTimeout(timer)
  })

  const several = $derived((story?.seats.length ?? 0) > 1)
  const entries = $derived(story ? story.seats.flatMap((seat) => entriesOf(seat, venue)).sort((a, b) => b.at - a.at) : [])

  /** From the first full hour that something happened in, to now or to the last one. Three hours at least. */
  const range = $derived.by(() => {
    if (!story || !entries.length) return
    const ends = story.seats.flatMap((seat) => seat.spans.map((s) => s.to ?? 0))
    const last = story.day === today ? Math.floor(clock.now / 60) * 60 : Math.max(entries[0]!.at, ...ends)
    const from = Math.floor(entries.at(-1)!.at / HOUR) * HOUR
    return { from, to: Math.max(from + 3 * HOUR, story.day === today ? last : Math.ceil(last / HOUR) * HOUR) }
  })
</script>

<div class="monitor">
  <div class="main">
    {#each monitor.pcs as pc (pc.seat)}<Watch {pc} alone={monitor.pcs.length === 1} {open} />{/each}

    <section class="day">
      <Day bind:day {today} />
      {#if story && range}
        <div class="lines">
          {#each story.seats as seat (seat.seat)}
            {#if seat.spans.length || seat.events.length}<Timeline {seat} {venue} {...range} plate={several} />{/if}
          {/each}
        </div>
        <ol>
          {#each entries as entry, i (i)}
            {const Icon = $derived(entry.icon)}
            <li class={{ bad: entry.bad }}>
              <time>{timeOfDay(entry.at)}</time>
              {#if several}<span class="sign seat">{entry.seat}</span>{/if}
              <Icon size={16} />
              <span>{entry.text}</span>
            </li>
          {/each}
        </ol>
      {:else if story}
        <p class="muted">{t('quiet_day')}</p>
      {/if}
    </section>
  </div>

  <aside>
    {#if desk.tasks.length}<div class="tasks"><Rail {open} /></div>{/if}
    <Rules rules={monitor.rules} />
    {#if story}<Crashes seats={story.seats} />{/if}
  </aside>
</div>

<style>
  .monitor {
    display: grid;
    grid-template-columns: minmax(0, 1120px) 336px;
    justify-content: center;
    align-items: start;
    gap: 48px;
  }
  .main {
    display: grid;
    gap: 16px;
  }
  .day {
    margin-top: 24px;
  }
  .lines {
    display: grid;
    gap: 16px;
  }
  ol {
    margin-top: 16px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 40px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }
  li time {
    flex: none;
    width: 72px;
    color: var(--ink-2);
    font-size: 14px;
  }
  li :global(svg) {
    color: var(--ink-2);
  }
  .bad,
  .bad :global(svg) {
    color: var(--stop);
  }
  .seat {
    flex: none;
    min-width: 28px;
    font-size: 18px;
  }
  aside {
    display: grid;
    gap: 40px;
  }

  @media (max-width: 1339px) {
    .monitor {
      grid-template-columns: minmax(0, 1fr) 288px;
      gap: 24px;
    }
  }
  @media (max-width: 1339px) and (orientation: portrait) {
    .monitor {
      grid-template-columns: minmax(0, 1fr);
    }
    .tasks {
      order: -1;
    }
  }
</style>
