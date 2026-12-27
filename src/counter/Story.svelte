<script lang="ts">
  // The last four weeks at a glance, and one of those days with everything that happened.
  import { ChevronLeft, ChevronRight } from '@lucide/svelte'
  import { get } from '../lib/api'
  import { dayName, duration, minutesOf, timeOfDay } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { explain } from '../lib/problem'
  import type { Past, Seat, Story } from '../lib/types'
  import { desk } from './desk.svelte'
  import { entriesOf } from './happened'
  import Timeline from './Timeline.svelte'
  import Weeks from './Weeks.svelte'

  let { seat }: { seat: Seat } = $props()

  const today = $derived(seat.today.day)
  let chosen = $state<string>()
  const day = $derived(chosen ?? today)
  let past = $state.raw<Past[]>([])
  let story = $state.raw<Story>()
  let problem = $state('')

  // Again whenever there is something new, but not with every word of a PC.
  let asked = -Infinity
  let timer: ReturnType<typeof setTimeout>
  $effect(() => {
    desk.house!.page
    const wanted = day
    clearTimeout(timer)
    timer = setTimeout(() => void load(wanted), Math.max(0, asked + 2000 - performance.now()))
    return () => clearTimeout(timer)
  })
  async function load(wanted: string) {
    asked = performance.now()
    try {
      const [weeks, one] = await Promise.all([get(`seats/${seat.number}/history`), get(`seats/${seat.number}/story?day=${wanted}`)])
      if (wanted === day) [past, story, problem] = [weeks, one, '']
    } catch (error) {
      problem = explain(error)
    }
  }
  function choose(next: string) {
    asked = -Infinity
    chosen = next === today ? undefined : next
  }
  function step(by: number) {
    const at = past.findIndex((p) => p.day === day)
    const next = past[at + by]
    if (next) choose(next.day)
  }

  // Of today, the server knows as much as the PC has told so far.
  const used = $derived(day === today ? Math.max(story?.used ?? 0, seat.today.used) : (story?.used ?? 0))
  const entries = $derived(story ? entriesOf(story, seat.name).reverse() : [])
</script>

{#if past.length}
  <Weeks {past} {day} {choose} />
{/if}

{#if story}
  <section>
    <header>
      <h2 class="sign">{day === today ? t('today') : dayName(day)}</h2>
      <p class="muted">{used ? t('played_for', { time: duration(minutesOf(used)) }) : t('nothing_played')}</p>
      <button class="button" aria-label={t('earlier')} title={t('earlier')} disabled={day === past[0]?.day} onclick={() => step(-1)}><ChevronLeft size={18} /></button>
      <button class="button" aria-label={t('later')} title={t('later')} disabled={day === today} onclick={() => step(1)}><ChevronRight size={18} /></button>
    </header>
    {#if entries.length}
      <Timeline {story} name={seat.name} />
      <ol>
        {#each entries as { at, icon: Icon, text, bad }, i (`${at} ${i}`)}
          <li class={{ bad }}><time>{timeOfDay(at)}</time><Icon size={18} /><span>{text}</span></li>
        {/each}
      </ol>
    {:else}
      <p class="muted">{t('nothing_happened')}</p>
    {/if}
  </section>
{:else if problem}
  <p class="problem">{problem}</p>
{/if}

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 24px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  h2 {
    margin-right: 12px;
    font-size: 26px;
  }
  header p {
    flex: 1;
  }
  header .button {
    width: max(40px, var(--tap));
    padding: 0;
  }
  li {
    display: grid;
    grid-template-columns: 76px 18px minmax(0, 1fr);
    align-items: start;
    gap: 12px;
    padding: 8px 0;
    line-height: 20px;
  }
  li :global(svg) {
    margin-top: 1px;
    color: var(--ink-2);
  }
  time {
    color: var(--ink-2);
    text-align: right;
    white-space: nowrap;
  }
  .bad,
  .bad :global(svg) {
    color: var(--stop);
  }
</style>
