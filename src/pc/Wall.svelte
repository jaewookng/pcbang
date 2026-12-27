<script lang="ts">
  // Games as a wall of shop signs, the way they cover a building with a PC bang in it.
  import { Search } from '@lucide/svelte'
  import { onMount } from 'svelte'
  import { lang, t } from '../lib/i18n.svelte'
  import { lettering, width } from '../lib/lettering'
  import { bothNames, gameName, signOf, type Shape } from '../lib/signs'
  import type { Face } from '../lib/types'
  import { guard } from './guard.svelte'
  import { whyNot } from './words'

  type Props = { face: Face; launch: (game: string) => void; more: () => void }
  let { face, launch, more }: Props = $props()
  onMount(() => guard.say({ type: 'find' })) // there may be more of them by now
  let query = $state('')

  // First the ones to play, then the ones that an adult has ruled out, and other programs in the end.
  const rank = (g: Face['wall'][number]) => (g.game ? (g.treat === 'never' ? 1 : 0) : 2)
  const here = $derived(face.wall.toSorted((a, b) => rank(a) - rank(b)))
  const plain = (text: string) => text.toLowerCase().replace(/\s/g, '')
  const found = $derived(here.filter((g) => plain(bothNames(g)).includes(plain(query))))

  // Lettering fills the board, as sign painters do it: try every way to break the name into lines
  // and keep the one that comes out biggest. Sizes are per em, so the boards can stretch freely.
  let ready = $state(false)
  void lettering.then(() => (ready = true))
  const ratio = { plain: 1.4, wide: 2.8 }

  function letter(name: string, shape: Shape) {
    if (shape === 'tall') return { text: name, across: 0.7, down: 1 / (lang.code === 'ko' ? name.length : width(name)) }
    const words = name.split(' ')
    let best = { text: name, across: 0, down: 0, size: 0 }
    for (let breaks = 0; breaks < 2 ** (words.length - 1); breaks++) {
      const text = words.reduce((line, word, i) => line + ((breaks >> (i - 1)) & 1 ? '\n' : ' ') + word)
      const lines = text.split('\n')
      if (breaks && lines.some((line) => line.length < 3)) continue // no "2" or "II" on a line of its own
      const across = 1 / Math.max(...lines.map(width))
      const down = 1 / (lines.length * 1.05)
      const size = Math.min(ratio[shape] * across, down) + across / 1000 // of equals, the more even one
      if (size > best.size) best = { text, across, down, size }
    }
    return best
  }

  function open(event: SubmitEvent) {
    event.preventDefault()
    const only = found[0]
    if (query && only) launch(only.id)
  }
</script>

<div class="wall scroll">
  <form onsubmit={open}>
    <Search size={18} />
    <!-- svelte-ignore a11y_autofocus -->
    <input class="field" autofocus bind:value={query} placeholder={t('search')} aria-label={t('search')} autocomplete="off" spellcheck="false" />
  </form>

  {#if face.play === 'no'}
    <div class="closed">
      <p><strong>{t('no_games_now')}</strong> {whyNot(face.why!, face)}<br /><span class="muted">{t('rest_is_free')}</span></p>
      {#if face.why !== 'no_plan'}<button class="button main" onclick={more}>{t('more_time')}</button>{/if}
    </div>
  {/if}
  {#if here.length && !found.length}<p class="muted">{t('no_such_game')}</p>{/if}
  {#if !here.length}<p class="muted">{t('no_games_here')}</p>{/if}
  <div class={['signs', { few: here.length <= 6 }]}>
    {#each ready ? found : [] as game (game.id)}
      {const look = $derived(signOf(game))}
      {const shape = $derived(!game.game || query ? 'plain' : look.shape)}
      {const sign = $derived(letter(gameName(game), shape))}
      {const off = $derived(game.game && (game.treat === 'never' || (face.play === 'no' && game.treat !== 'free')))}
      <button
        class={['sign', 'board', shape, { app: !game.game, off }]}
        lang={lang.code}
        aria-label={game.game && game.treat === 'free' ? `${gameName(game)}, ${t('always_free')}` : gameName(game)}
        style:background={look.paint[0]}
        style:color={look.paint[1]}
        style:--across={sign.across}
        style:--down={sign.down}
        onclick={() => launch(game.id)}
      >
        <span>{sign.text}</span>
        {#if game.game && game.treat === 'free'}<small>{t('always_free')}</small>{:else if game.treat === 'never'}<small>{t('not_allowed')}</small>{/if}
      </button>
    {/each}
  </div>
</div>

<style>
  .wall {
    height: 100%;
    padding: 24px 32px 32px;
  }
  form {
    position: relative;
    width: 320px;
    margin-bottom: 24px;
  }
  form :global(svg) {
    position: absolute;
    left: 16px;
    top: 15px;
    color: var(--ink-3);
  }
  .field {
    padding-left: 44px;
  }
  .closed {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    margin-bottom: 24px;
    padding: 16px 20px;
    border-radius: 12px;
    background: var(--raised);
  }
  strong {
    font-weight: 500;
  }
  .signs {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(clamp(176px, 15vw, 360px), 1fr));
    grid-auto-rows: clamp(120px, 18.5vh, 280px);
    grid-auto-flow: dense;
    gap: 6px;
  }
  .few {
    grid-template-columns: repeat(auto-fill, minmax(clamp(224px, 22vw, 480px), 1fr));
    grid-auto-rows: clamp(144px, 27vh, 340px);
  }
  .board {
    container-type: size;
    position: relative;
    display: grid;
    place-items: center;
    overflow: hidden;
    border-radius: 3px;
    /* The folded edge of a painted sheet-metal sign. */
    box-shadow:
      inset 0 0 0 1px rgb(255 255 255 / 0.1),
      inset 0 -3px 0 rgb(0 0 0 / 0.22);
    transition: filter 140ms var(--ease), transform 140ms var(--ease);
  }
  .wide {
    grid-column: span 2;
  }
  .tall {
    grid-row: span 2;
  }
  .board span {
    font-size: min((100cqw - 40px) * var(--across), (100cqh - 40px) * var(--down));
    line-height: 1.05;
    text-align: center;
    white-space: pre;
  }
  .tall span {
    font-size: min(100cqw * var(--across), (100cqh - 48px) * var(--down));
    writing-mode: vertical-rl;
  }
  .tall:lang(ko) span {
    text-orientation: upright;
  }
  .app span {
    font-size: min((100cqw - 64px) * var(--across), 100cqh * var(--down) * 0.36);
  }
  .off span {
    opacity: 0.4;
  }
  .board small {
    position: absolute;
    right: 8px;
    bottom: 10px;
    padding: 0 6px;
    border-radius: 3px;
    background: rgb(0 0 0 / 0.6);
    color: #fff;
    font: 500 12px/20px 'Pretendard', sans-serif;
  }
  .off {
    filter: saturate(0.25) brightness(0.55);
  }
  .board:not(.off):hover {
    filter: brightness(1.12);
  }
  .board:active {
    transform: scale(0.985);
  }
</style>
