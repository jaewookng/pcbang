<script lang="ts">
  // As on a phone: how quickly the PC and the server hear from each other.
  import { t } from '../lib/i18n.svelte'

  let { delay, online }: { delay: number | null; online: boolean } = $props()
  const bars = $derived(!online ? 0 : delay === null || delay <= 60 ? 4 : delay <= 150 ? 3 : delay <= 350 ? 2 : 1)
</script>

<p class={{ lost: !online }} title={t('delay')}>
  <svg width="20" height="16" viewBox="0 0 20 16" aria-hidden="true">
    {#each [4, 8, 12, 16] as tall, i (tall)}<rect class={{ on: i < bars }} x={i * 5} y={16 - tall} width="3" height={tall} rx="1" />{/each}
  </svg>
  {online ? (delay === null ? '' : `${delay} ms`) : t('no_signal')}
</p>

<style>
  p {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ink-2);
    font-size: 14px;
    white-space: nowrap;
  }
  rect {
    fill: var(--raised-2);
  }
  .on {
    fill: var(--ink);
  }
  .lost {
    color: var(--stop);
  }
</style>
