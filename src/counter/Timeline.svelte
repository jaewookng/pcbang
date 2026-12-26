<script lang="ts">
  // One evening at a seat on one line: the games, when somebody was active, and whatever interrupted it.
  import { duration, timeOfDay } from '../lib/format'
  import { lang, t } from '../lib/i18n.svelte'
  import { clock } from '../lib/line.svelte'
  import { gameName } from '../lib/names'
  import type { Span, Story, Venue } from '../lib/types'
  import { entriesOf, type Entry } from './happened'

  type Props = { seat: Story['seats'][number]; venue: Venue; from: number; to: number; plate: boolean }
  let { seat, venue, from, to, plate }: Props = $props()

  const HOUR = 3600
  let width = $state(0)
  let tip = $state<{ text: string; x: number; lane: number }>()

  const minute = $derived(Math.floor(clock.now / 60) * 60)
  const x = (at: number) => (Math.min(Math.max(at, from), to) - from) / (to - from)
  const until = (s: Span) => s.to ?? Math.min(minute, to)

  /** At most every 72 pixels, at round hours. */
  const ticks = $derived.by(() => {
    const every = [1, 2, 3, 4, 6].find((h) => (h * HOUR * width) / (to - from) >= 72) ?? 12
    const out: number[] = []
    for (let at = Math.ceil(from / HOUR) * HOUR; at <= to; at += HOUR) if (new Date(at * 1000).getHours() % every === 0) out.push(at)
    return out
  })
  const hour = (at: number) => new Date(at * 1000).toLocaleTimeString(lang.code === 'ko' ? 'ko-KR' : 'en-US', { hour: 'numeric' })

  const games = $derived(seat.spans.filter((s) => s.kind === 'game'))
  const sessions = $derived(seat.spans.filter((s) => s.kind === 'session'))
  /** Somebody was active whenever the PC was on and not still. */
  const active = $derived.by(() => {
    const still = seat.spans.filter((s) => s.kind === 'still')
    const out: { from: number; to: number }[] = []
    for (const on of seat.spans.filter((s) => s.kind === 'on')) {
      let start = on.from
      for (const s of still) {
        if (s.from >= until(on) || until(s) <= start) continue
        if (s.from > start) out.push({ from: start, to: s.from })
        start = Math.max(start, until(s))
      }
      if (start < until(on)) out.push({ from: start, to: until(on) })
    }
    return out
  })

  /** Marks that would lie on top of each other share one, with the sign of what matters most. */
  const marks = $derived.by(() => {
    const out: { x: number; entries: Entry[] }[] = []
    for (const entry of entriesOf(seat, venue)) {
      if (!entry.mark || entry.at < from || entry.at > to) continue
      const last = out.at(-1)
      if (last && (x(entry.at) - last.x) * width < 32) last.entries.push(entry)
      else out.push({ x: x(entry.at), entries: [entry] })
    }
    return out
  })
  const first = (entries: Entry[]) => entries.reduce((a, b) => (b.mark > a.mark ? b : a))

  const range = (a: number, b: number) => `${timeOfDay(a)} – ${timeOfDay(b)}, ${duration(Math.max(1, Math.round((b - a) / 60)))}`
  const told = (entries: Entry[]) => entries.map((e) => `${timeOfDay(e.at)} ${e.text}`).join('\n')
  const point = (text: string, at: number, lane: number) => ({
    'aria-label': text,
    onpointerenter: () => (tip = { text, x: at, lane }),
    onpointerleave: () => (tip = undefined),
    onfocus: () => (tip = { text, x: at, lane }),
    onblur: () => (tip = undefined),
  })
</script>

{#snippet band(kind: string, a: number, b: number, text: string, lane: number, label = '', now = false)}
  <button class={['band', kind, { now }]} style:left="{x(a) * 100}%" style:width="max(3px, {(x(b) - x(a)) * 100}% - 2px)" {...point(text, (x(a) + x(b)) / 2, lane)}>
    {#if label && (x(b) - x(a)) * width > 56}<span>{label}</span>{/if}
  </button>
{/snippet}

<div class="line" style:--marks="{marks.length ? 36 : 4}px">
  {#if plate}<p class="sign plate">{seat.seat}</p>{/if}
  <ul class="names">
    <li>{t('lane_games')}</li>
    <li>{t('lane_there')}</li>
    <li>{t('lane_session')}</li>
  </ul>
  <div class="field" bind:clientWidth={width}>
    {#each ticks as at (at)}<i style:left="{x(at) * 100}%"></i>{/each}
    <div class="marks">
      {#each marks as { x: at, entries } (entries[0]!.at)}
        {const { icon: Icon, bad } = $derived(first(entries))}
        <button class={['mark', { bad }]} style:left="{at * 100}%" {...point(told(entries), at, 0)}>
          <Icon size={16} />{#if entries.length > 1}<span>{entries.length}</span>{/if}
        </button>
      {/each}
    </div>
    <div class="lane tall">
      {#each games as s (`${s.game}${s.from}`)}
        {const name = $derived(gameName({ id: s.game, name: s.name }, venue))}
        {@render band('game', s.from, until(s), `${name}, ${range(s.from, until(s))}`, 1, name, s.to === null)}
      {/each}
    </div>
    <div class="lane">
      {#each active as s (s.from)}{@render band('active', s.from, s.to, `${t('lane_there')}, ${range(s.from, s.to)}`, 2)}{/each}
    </div>
    <div class="lane">
      {#each sessions as s (s.from)}{@render band('session', s.from, until(s), `${t('lane_session')}, ${range(s.from, until(s))}`, 3)}{/each}
    </div>
    <p class="hours">{#each ticks as at (at)}<time style:left="{x(at) * 100}%">{hour(at)}</time>{/each}</p>
    {#if tip}
      <p class="tip" style:left="{Math.min(Math.max(tip.x * width, 160), Math.max(160, width - 160))}px" style:top="calc(var(--marks) + {[-36, -4, 36, 60][tip.lane]}px)">{tip.text}</p>
    {/if}
  </div>
</div>

<style>
  .line {
    display: grid;
    grid-template-columns: auto auto minmax(0, 1fr);
    gap: 12px;
  }
  .plate {
    display: grid;
    place-items: center;
    align-self: start;
    min-width: 32px;
    height: 32px;
    margin-top: var(--marks);
    padding: 0 6px;
    border-radius: 4px;
    background: var(--raised-2);
    font-size: 20px;
  }
  .names {
    grid-column: 2;
    display: grid;
    grid-template-rows: 32px 16px 16px;
    align-content: start;
    gap: 8px;
    margin-top: var(--marks);
    color: var(--ink-2);
    font-size: 13px;
    line-height: 16px;
  }
  .names li:first-child {
    line-height: 32px;
  }
  .field {
    position: relative;
    grid-column: 3;
    height: calc(120px + var(--marks));
    padding: 0;
    border: 0;
    background: none;
    font-size: 13px;
  }
  .field > i {
    position: absolute;
    inset: calc(var(--marks) - 4px) auto 24px;
    width: 1px;
    background: var(--line);
  }
  .marks {
    position: relative;
    height: var(--marks);
  }
  .mark {
    position: absolute;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 2px;
    min-width: 32px;
    height: 32px;
    transform: translateX(-50%);
    border-radius: 6px;
    color: var(--ink);
    font-size: 12px;
    font-weight: 500;
  }
  .mark.bad {
    color: var(--stop);
  }
  .lane {
    position: relative;
    height: 16px;
    margin-bottom: 8px;
  }
  .tall {
    height: 32px;
  }
  .band {
    position: absolute;
    height: 100%;
    overflow: hidden;
    border-radius: 4px;
    text-align: left;
    white-space: nowrap;
  }
  .band::after {
    content: '';
    position: absolute;
    inset: -4px 0; /* easier to hit than it is tall */
  }
  .band span {
    display: block;
    padding: 0 8px;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--signal-ink);
    font-weight: 500;
  }
  .game {
    background: #8f8f96;
  }
  .game.now {
    background: var(--signal);
  }
  .active {
    background: #6f6f76;
  }
  .session {
    background: none;
    border: 1px solid #6f6f76;
  }
  @media (hover: hover) {
    .mark:hover {
      background: var(--raised);
    }
    .band:hover {
      filter: brightness(1.15);
    }
  }
  .hours {
    position: relative;
    color: var(--ink-3);
  }
  .hours time {
    position: absolute;
    transform: translateX(-50%);
    white-space: nowrap;
  }
  .hours time:first-child {
    transform: translateX(min(-50%, 0px));
  }
  .tip {
    position: absolute;
    z-index: 2;
    transform: translate(-50%, calc(-100% - 4px));
    width: max-content;
    max-width: 320px;
    padding: 6px 10px;
    border-radius: 6px;
    background: var(--ink);
    color: var(--signal-ink);
    font-weight: 500;
    white-space: pre-line;
    pointer-events: none;
  }
</style>
