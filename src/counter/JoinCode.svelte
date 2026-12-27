<script lang="ts">
  // What to do at the PC that belongs to a seat. The code is only good for an hour, and only for one PC.
  import { duration } from '../lib/format'
  import { clock } from '../lib/clock.svelte'
  import { t } from '../lib/i18n.svelte'
  import type { Seat } from '../lib/types'
  import { desk } from './desk.svelte'

  let { seat }: { seat: Seat } = $props()
  let made = $state.raw<{ code: string; until: number }>()

  const make = async () => (made = (await desk.act(`seats/${seat.number}/join-code`)) ?? made)
  void make()

  const left = $derived(made ? Math.ceil((made.until - clock.now) / 60) : 0)
  /** Where this counter opens for a PC: its name on the internet, or the addresses of the PC that it runs on. */
  const named = $derived(location.protocol === 'https:' || !desk.me?.home || !desk.house!.addresses.length ? [location.origin] : [])
  const addresses = $derived([...named, ...(desk.me?.home ? desk.house!.addresses : [])])
  const INSTALLER = 'https://github.com/jaewookng/pcbang/releases/latest/download/PC-Bang-setup.exe'
</script>

<section>
  <ol>
    <li>
      <p>{t('join_1', { name: seat.name })}</p>
      <a href={INSTALLER}>PC-Bang-setup.exe</a>
      <small>{t('join_1_hint')}</small>
    </li>
    <li>
      <p>{t('join_2')}</p>
      {#each addresses as address (address)}<code>{address.replace(/^https:\/\//, '')}</code>{/each}
      {#if addresses.length > 1}<small>{t('join_2_hint')}</small>{/if}
    </li>
    <li>
      <p>{t('join_3')}</p>
      {#if made && left > 0}
        <strong class="sign">{made.code.slice(0, 4)} {made.code.slice(4)}</strong>
        <small>{t('join_3_hint', { time: duration(left) })}</small>
      {:else if made}
        <button class="button" onclick={make}>{t('new_code')}</button>
      {/if}
    </li>
  </ol>
</section>

<style>
  section {
    max-width: 640px;
  }
  ol {
    display: grid;
    gap: 24px;
    counter-reset: step;
  }
  li {
    position: relative;
    display: grid;
    justify-items: start;
    gap: 8px;
    padding-left: 48px;
  }
  li::before {
    content: counter(step);
    counter-increment: step;
    position: absolute;
    left: 0;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 4px;
    background: var(--raised);
    font: 20px/1 var(--sign);
  }
  p {
    font-size: 17px;
    line-height: 32px;
  }
  a,
  code {
    color: var(--ink);
    font: 500 17px/1.5 'Pretendard', sans-serif;
    -webkit-user-select: all;
    user-select: all;
  }
  strong {
    padding: 12px 20px;
    border-radius: 3px;
    background: var(--paper);
    color: var(--paper-ink);
    font-size: 48px;
    letter-spacing: 0.04em;
    -webkit-user-select: all;
    user-select: all;
  }
  small {
    color: var(--ink-2);
    font-size: 14px;
  }
</style>
