<script lang="ts">
  // The games on this PC and how each one is treated. Everything that is not in this list is free to use.
  import { t } from '../lib/i18n.svelte'
  import { gameName } from '../lib/signs'
  import type { Named, Seat, Treat } from '../lib/types'
  import { get } from '../lib/api'
  import { explain } from '../lib/problem'
  import { desk } from './desk.svelte'

  let { seat, online }: { seat: Seat; online: boolean } = $props()
  type Program = { file: string; name: string; game: boolean }

  const treats: Treat[] = ['time', 'free', 'never']
  /** The guard knows a program that an adult calls a game by its file. */
  const idOf = (file: string) => `file:${file.toLowerCase()}`
  const own = $derived(seat.own.map((o) => ({ id: idOf(o.file), name: o.name, file: o.file })))
  const games = $derived.by(() => {
    const all = new Map<string, Named & { file?: string }>(own.map((o) => [o.id, o]))
    for (const game of seat.found) if (!all.has(game.id)) all.set(game.id, game)
    for (const id of Object.keys(seat.rules)) if (!all.has(id)) all.set(id, { id, name: id.replace(/^file:/, '') })
    return [...all.values()].sort((a, b) => gameName(a).localeCompare(gameName(b)))
  })

  let programs = $state.raw<Program[]>()
  let looking = $state(false)
  async function look() {
    looking = true
    try {
      programs = await get(`seats/${seat.number}/programs`)
    } catch (error) {
      desk.tell(explain(error))
    }
    looking = false
  }
  const call = (program: Program, game: boolean) => desk.act(`seats/${seat.number}/own`, { file: program.file, name: program.name, game })
  const known = (program: Program) => program.game || seat.own.some((o) => o.file.toLowerCase() === program.file.toLowerCase())
</script>

<section>
  <p class="muted">{t('games_hint')}</p>
  {#if games.length}
    <ul>
      {#each games as game (game.id)}
        {const treat = $derived(seat.rules[game.id] ?? 'time')}
        <li>
          <h3>{gameName(game)}{#if game.file}<button class="corner" onclick={() => call({ file: game.file!, name: game.name, game: true }, false)}>{t('no_game')}</button>{/if}</h3>
          <div role="radiogroup" aria-label={gameName(game)}>
            {#each treats as rule (rule)}
              <button role="radio" aria-checked={treat === rule} class={rule} onclick={() => desk.act(`seats/${seat.number}/rule`, { game: game.id, rule })}>{t(`treat_${rule}`)}</button>
            {/each}
          </div>
        </li>
      {/each}
    </ul>
  {:else}
    <p>{t('no_games_found', { name: seat.name })}</p>
  {/if}
</section>

<section>
  <h2>{t('missing_game')}</h2>
  <p class="muted">{t('missing_game_hint', { name: seat.name })}</p>
  <button class="button" disabled={!online || looking} onclick={look}>{t(programs ? 'look_again' : 'look_programs')}</button>
  {#if programs}
    <ul>
      {#each programs as program (program.file)}
        <li>
          <h3>{program.name}<small>{program.file}</small></h3>
          {#if known(program)}<span class="muted">{t('is_a_game')}</span>
          {:else}<button class="button" onclick={() => call(program, true)}>{t('call_it_a_game')}</button>{/if}
        </li>
      {:else}
        <li>{t('nothing_open')}</li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  section {
    display: grid;
    justify-items: start;
    gap: 12px;
  }
  section + section {
    margin-top: 16px;
  }
  h2 {
    font-size: 17px;
    font-weight: 500;
  }
  p {
    max-width: 640px;
  }
  ul {
    width: 100%;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    min-height: 60px;
    padding: 8px 0;
    border-bottom: 1px solid var(--line);
  }
  h3 {
    min-width: 0;
    font-weight: 500;
  }
  h3 .corner {
    margin-left: 4px;
    font-weight: 400;
  }
  small {
    display: block;
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 400;
  }
  [role='radiogroup'] {
    display: flex;
    padding: 2px;
    border-radius: 10px;
    background: var(--raised);
  }
  [role='radio'] {
    height: 40px;
    padding: 0 12px;
    border-radius: 8px;
    color: var(--ink-2);
    font-size: 14px;
    font-weight: 500;
    white-space: nowrap;
  }
  [aria-checked='true'] {
    background: var(--ink);
    color: var(--signal-ink);
  }
  [aria-checked='true'].never {
    background: var(--stop);
    color: #1b0a0b;
  }
  @media (max-width: 759px) {
    [role='radiogroup'] {
      width: 100%;
    }
    [role='radio'] {
      flex: 1;
      padding: 0 4px;
    }
  }
</style>
