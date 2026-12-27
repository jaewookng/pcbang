<script lang="ts">
  // Four digits that are worth time at one seat, on a label or read out. Good for a treat, or for a chore that is done.
  import { Printer, Trash2 } from '@lucide/svelte'
  import { duration } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import type { Seat } from '../lib/types'
  import { desk } from './desk.svelte'
  import Label from './Label.svelte'

  let { seat }: { seat: Seat } = $props()

  let shown = $state<number>()
  const code = $derived(seat.codes.find((c) => c.id === shown) ?? seat.codes.at(-1))

  async function make(minutes: number) {
    const made = await desk.act(`seats/${seat.number}/codes`, { minutes })
    if (made) shown = made.id
  }
</script>

<section>
  <p class="muted">{t('codes_hint', { name: seat.name })}</p>
  <div class="make">
    {#each [15, 30, 60, 120] as minutes (minutes)}<button class="button" onclick={() => make(minutes)}>{t('code_for', { time: duration(minutes) })}</button>{/each}
  </div>
  {#if code}
    <div class="codes">
      <div class="paper">
        <Label seat={seat.number} name={seat.name} code={code.code} minutes={code.minutes} />
        <button class="button main" onclick={() => desk.print({ seat: seat.number, name: seat.name, code: code.code, minutes: code.minutes })}><Printer size={18} />{t('print_label')}</button>
      </div>
      <ul>
        {#each seat.codes.toReversed() as one (one.id)}
          <li>
            <button class="pick" aria-pressed={one.id === code.id} onclick={() => (shown = one.id)}><span class="sign">{one.code}</span>{duration(one.minutes)}</button>
            <button class="drop" aria-label={t('delete_code', { code: one.code })} title={t('delete')} onclick={() => desk.act(`codes/${one.id}/drop`)}><Trash2 size={18} /></button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: 16px;
  }
  p {
    max-width: 640px;
  }
  .make {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .codes {
    display: grid;
    grid-template-columns: minmax(0, 400px) minmax(200px, 1fr);
    align-items: start;
    gap: 24px 32px;
    margin-top: 8px;
  }
  .paper {
    display: grid;
    gap: 12px;
  }
  .paper :global(.label) {
    border-radius: 3px;
  }
  li {
    display: flex;
    align-items: center;
    border-bottom: 1px solid var(--line);
  }
  .pick {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 16px;
    height: 52px;
    color: var(--ink-2);
  }
  .pick .sign {
    font-size: 26px;
  }
  [aria-pressed='true'] {
    color: var(--ink);
  }
  .drop {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 8px;
    color: var(--ink-3);
  }
  @media (hover: hover) {
    .pick:hover,
    .drop:hover {
      color: var(--ink);
    }
  }
  @media (max-width: 1000px) {
    .codes {
      grid-template-columns: minmax(0, 1fr);
    }
    .paper {
      max-width: 400px;
    }
  }
</style>
