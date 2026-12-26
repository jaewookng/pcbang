<script lang="ts">
  // The one lively thing on the page: how busy mouse and keyboard were, like the sound on a baby monitor.
  // One bar a pulse, the newest on the right. If nothing moves, it is a dotted line.
  import { timeOfDay } from './format'
  import { t } from './i18n.svelte'
  import { busyness } from './watched'

  type Props = { trace: number[]; at: number | null; live: boolean; height?: number }
  let { trace, at, live, height = 104 }: Props = $props()

  const SLOTS = 150
  const PULSE = 2

  let width = $state(0)
  let bars = $state<SVGGElement>()
  let under = $state<number>()

  const step = $derived(width / SLOTS)
  const thick = $derived(Math.max(1.5, step - 2))
  const x = (i: number) => width - (trace.length - i - 0.5) * step
  const bar = (i: number) => {
    const tall = Math.max(0.01, (trace[i]! / 10) * (height - thick))
    return `M${x(i).toFixed(1)} ${((height - tall) / 2).toFixed(1)}v${tall.toFixed(1)}`
  }
  const path = $derived(trace.map((_, i) => bar(i)).join(''))

  // A new pulse pushes the others along.
  const still = matchMedia('(prefers-reduced-motion: reduce)')
  $effect(() => {
    if (at && step && !still.matches) bars?.animate([{ transform: `translateX(${step}px)` }, { transform: 'none' }], { duration: 320, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' })
  })

  function point(event: PointerEvent) {
    const left = (event.currentTarget as Element).getBoundingClientRect().left
    const i = trace.length - 1 - Math.floor((width - (event.clientX - left)) / step)
    under = i in trace ? i : undefined
  }
</script>

<figure class={{ live }}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div bind:clientWidth={width} style:height="{height}px" onpointermove={point} onpointerdown={point} onpointerleave={() => (under = undefined)}>
    <svg {width} {height} role="img" aria-label="{t('wave')}: {busyness(live ? (trace.at(-1) ?? 0) : 0)}">
      <g bind:this={bars} style:stroke-width={thick}>
        <path d={path} />
        {#if under !== undefined}<path class="under" d={bar(under)} />{/if}
      </g>
    </svg>
    {#if under !== undefined && at}
      <p class="tip" style:left="{Math.min(Math.max(x(under), 72), width - 72)}px">{timeOfDay(at - (trace.length - 1 - under) * PULSE)}, {busyness(trace[under]!)}</p>
    {/if}
  </div>
  <figcaption><span>{t('wave')}</span><span>{t('wave_now')}</span></figcaption>
</figure>

<style>
  figure {
    margin: 0;
  }
  div {
    position: relative;
  }
  svg {
    display: block;
    overflow: hidden;
  }
  path {
    fill: none;
    stroke: var(--ink-3);
    stroke-linecap: round;
    opacity: 0.5;
  }
  .live path {
    stroke: var(--signal);
    opacity: 1;
  }
  .live .under {
    stroke: var(--ink);
  }
  .tip {
    position: absolute;
    bottom: calc(100% + 4px);
    transform: translateX(-50%);
    padding: 4px 8px;
    border-radius: 6px;
    background: var(--ink);
    color: var(--signal-ink);
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
    pointer-events: none;
  }
  figcaption {
    display: flex;
    justify-content: space-between;
    margin-top: 8px;
    color: var(--ink-3);
    font-size: 13px;
  }
</style>
