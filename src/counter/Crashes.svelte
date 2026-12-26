<script lang="ts">
  // Blue screens, the same ones together: what it was, how often, and what usually helps.
  import { dayAndTime } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { driverName, hex, stopHelp, stopName, stopPage } from '../lib/stopcodes'
  import type { Crash, Story } from '../lib/types'

  let { seats }: { seats: Story['seats'] } = $props()

  const kinds = $derived.by(() => {
    const out = new Map<string, { seat: number; last: Crash; times: number }>()
    for (const { seat, crashes } of seats) {
      for (const crash of crashes) {
        const key = `${seat} ${crash.code} ${crash.driver}`
        const known = out.get(key)
        if (known) known.times++ // the newest comes first
        else out.set(key, { seat, last: crash, times: 1 })
      }
    }
    return [...out.values()].sort((a, b) => b.last.at - a.last.at)
  })
</script>

<section>
  <h2 class="sign">{t('blue_screens')}</h2>
  {#each kinds as { seat, last, times } (`${seat} ${last.code} ${last.driver}`)}
    <article>
      <h3>{last.code ? stopName(last.code) : t('power_loss')}</h3>
      <p class="muted">
        {[seats.length > 1 && t('seat_n', { seat }), dayAndTime(last.at), times > 1 && t('times', { n: times }), last.code && hex(last.code)].filter(Boolean).join(', ')}
      </p>
      {#if last.driver}<p>{t('names_driver', { driver: driverName(last.driver) })}</p>{/if}
      <p>{stopHelp(last.code)}</p>
      {#if last.code}<a href={stopPage(last.code)} target="_blank" rel="noreferrer">{t('look_it_up')}</a>{/if}
    </article>
  {:else}
    <p class="muted">{t('none')}</p>
  {/each}
</section>

<style>
  section {
    display: grid;
    gap: 16px;
  }
  h2 {
    font-size: 24px;
  }
  article {
    display: grid;
    gap: 4px;
    font-size: 14px;
    font-variant-ligatures: none; /* 0x133 is no multiplication */
  }
  article + article {
    padding-top: 16px;
    border-top: 1px solid var(--line);
  }
  h3 {
    color: var(--stop);
    font-size: 15px;
    font-weight: 500;
  }
  a {
    display: inline-flex;
    align-items: center;
    min-height: var(--tap);
    color: var(--ink);
  }
</style>
