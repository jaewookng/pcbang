<script lang="ts">
  // One day at a seat on one line: the games, when the PC was on, and whatever interrupted it.
  import { duration, hourNumber, hourOf, minutesOf, timeOfDay } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { gameName } from '../lib/signs'
  import type { Story } from '../lib/types'
  import { entriesOf, type Entry } from './happened'

  let { story, name }: { story: Story; name: string } = $props()

  const HOUR = 3600
  let width = $state(0)
  let tip = $state<{ text: string; x: number; lane: number }>()

  /** From an hour before anything happened to an hour after, and never less than six hours. */
  const [from, to] = $derived.by(() => {
    const all = [...story.spans.flatMap((s) => [s.from, s.to]), ...entriesOf(story, name).map((e) => e.at)]
    let a = Math.floor(Math.min(...all) / HOUR) * HOUR
    let b = Math.ceil(Math.max(...all) / HOUR) * HOUR
    while (b - a < 6 * HOUR) {
      if (b < story.end) b += HOUR
      if (b - a < 6 * HOUR && a > story.start) a -= HOUR
    }
    return [a, b]
  })
  const x = (at: number) => (Math.min(Math.max(at, from), to) - from) / (to - from)

  /** At most every 72 pixels, at round hours. */
  const ticks = $derived.by(() => {
    const every = [1, 2, 3, 4, 6].find((h) => (h * HOUR * width) / (to - from) >= 72) ?? 12
    const out: number[] = []
    for (let at = from; at <= to; at += HOUR) if (hourNumber(at) % every === 0) out.push(at)
    return out
  })

  const games = $derived(story.spans.filter((s) => s.kind === 'game'))
  const on = $derived(story.spans.filter((s) => s.kind === 'on'))

  /** Marks that would lie on top of each other share one, with the sign of what matters most. */
  const marks = $derived.by(() => {
    const out: { x: number; entries: Entry[] }[] = []
    for (const entry of entriesOf(story, name)) {
      if (!entry.mark) continue
      const last = out.at(-1)
      if (last && (x(entry.at) - last.x) * width < 32) last.entries.push(entry)
      else out.push({ x: x(entry.at), entries: [entry] })
    }
    return out
  })
  const first = (entries: Entry[]) => entries.reduce((a, b) => (b.mark > a.mark ? b : a))

  const range = (a: number, b: number) => `${timeOfDay(a)} – ${timeOfDay(b)}, ${duration(minutesOf(b - a))}`
  const told = (entries: Entry[]) => entries.map((e) => `${timeOfDay(e.at)} ${e.text}`).join('\n')
  const point = (text: string, at: number, lane: number) => ({
    'aria-label': text,
    onpointerenter: () => (tip = { text, x: at, lane }),
    onpointerleave: () => (tip = undefined),
    onfocus: () => (tip = { text, x: at, lane }),
    onblur: () => (tip = undefined),
  })
</script>

{#snippet band(kind: string, a: number, b: number, text: string, lane: number, label = '')}
  <button class={['band', kind]} style:left="{x(a) * 100}%" style:width="max(3px, {(x(b) - x(a)) * 100}% - 2px)" {...point(text, (x(a) + x(b)) / 2, lane)}>
    {#if label && (x(b) - x(a)) * width > 56}<span>{label}</span>{/if}
  </button>
{/snippet}

<div class="line" style:--marks="{marks.length ? 36 : 4}px">
  <ul>
    <li>{t('lane_games')}</li>
    <li>{t('lane_on')}</li>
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
      {#each games as s (`${s.id}${s.from}`)}{@render band('game', s.from, s.to, `${gameName(s)}, ${range(s.from, s.to)}`, 1, gameName(s))}{/each}
    </div>
    <div class="lane">
      {#each on as s (s.from)}{@render band('on', s.from, s.to, `${t('lane_on')}, ${range(s.from, s.to)}`, 2)}{/each}
    </div>
    <p class="hours">{#each ticks as at (at)}<time style:left="{x(at) * 100}%">{hourOf(at)}</time>{/each}</p>
    {#if tip}
      <p class="tip" style:left="{Math.min(Math.max(tip.x * width, 160), Math.max(160, width - 160))}px" style:top="calc(var(--marks) + {[-36, -4, 36][tip.lane]}px)">{tip.text}</p>
    {/if}
  </div>
</div>

<style>
  .line {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 12px;
  }
  ul {
    display: grid;
    grid-template-rows: 32px 16px;
    align-content: start;
    gap: 8px;
    margin-top: var(--marks);
    color: var(--ink-2);
    font-size: 13px;
    line-height: 16px;
  }
  li:first-child {
    line-height: 32px;
  }
  .field {
    position: relative;
    height: calc(96px + var(--marks));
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
  .on {
    background: #6f6f76;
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
