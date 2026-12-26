<script lang="ts">
  // Games as a wall of shop signs, the way they cover a building with a PC bang in it.
  import { Search } from '@lucide/svelte'
  import { onMount } from 'svelte'
  import { lang, pick, t } from '../lib/i18n.svelte'
  import { lettering, width } from '../lib/lettering'
  import { inShell, type Program } from '../lib/shell'
  import type { Game } from '../lib/types'

  type Props = { games: Game[]; programs: Program[] | undefined; look: () => void; launch: (game: string) => void }
  let { games, programs, look, launch }: Props = $props()
  onMount(() => look()) // there may be more of them by now
  let query = $state('')

  // Only what this PC has gets a sign. Games that are not in venue.toml get one of a plain sort, the same every time.
  const paints: Game['sign'][] = [
    ['#17633F', '#F2EDDF'],
    ['#F2EDDF', '#1D4E9E'],
    ['#C9511F', '#FFFFFF'],
    ['#2B2C2F', '#F0B92B'],
    ['#F2EDDF', '#17633F'],
    ['#1D4E9E', '#FFFFFF'],
    ['#F0B92B', '#1B1A17'],
    ['#F2EDDF', '#C9511F'],
  ]
  function made({ id, name }: Program): Game {
    const sum = [...id].reduce((n, letter) => (n * 31 + letter.charCodeAt(0)) % 9973, 7)
    return { id, name: { en: name, ko: name }, sign: paints[sum % paints.length]!, shape: name.length > 16 ? 'wide' : 'plain', kind: 'game' }
  }
  const here = $derived.by(() => {
    if (!inShell) return games
    const known = games.filter((g) => programs?.some((p) => p.id === g.id))
    const others = (programs ?? []).filter((p) => p.game && p.name && !games.some((g) => g.id === p.id)).map(made)
    return [...known.filter((g) => g.kind !== 'app'), ...others, ...known.filter((g) => g.kind === 'app')]
  })

  const plain = (text: string) => text.toLowerCase().replace(/\s/g, '')
  const found = $derived(here.filter((g) => plain(g.name.en + g.name.ko).includes(plain(query))))

  // Lettering fills the board, as sign painters do it: try every way to break the name into lines
  // and keep the one that comes out biggest. Sizes are per em, so the boards can stretch freely.
  let ready = $state(false)
  void lettering.then(() => (ready = true))
  const ratio = { plain: 1.4, wide: 2.8 }

  function letter(name: string, shape: Game['shape']) {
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

  {#if here.length && !found.length}<p class="muted">{t('no_games')}</p>{/if}
  {#if inShell && programs && !here.length}<p class="muted">{t('no_games_here')}</p>{/if}
  <div class={['signs', { few: here.length <= 6 }]}>
    {#each ready ? found : [] as game (game.id)}
      {const shape = $derived(query ? 'plain' : game.shape)}
      {const sign = $derived(letter(pick(game.name), shape))}
      <button
        class="sign board {shape} {game.kind}"
        lang={lang.code}
        style:background={game.sign[0]}
        style:color={game.sign[1]}
        style:--across={sign.across}
        style:--down={sign.down}
        onclick={() => launch(game.id)}
      >
        <span>{sign.text}</span>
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
  .board:hover {
    filter: brightness(1.12);
  }
  .board:active {
    transform: scale(0.985);
  }
</style>
