<script lang="ts">
  // Time to hand over: the number of the seat, as it stands on its screen, and the digits to type there. Black on
  // white, because label printers know no grey. The size is that of a common label, 62 by 29 mm, in tenths.
  import { duration } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { ink, lettering } from '../lib/lettering'

  type Props = { seat: number; name: string; code: string; minutes: number }
  let { seat, name, code, minutes }: Props = $props()

  let ready = $state(false)
  void lettering.then(() => (ready = true))

  const time = $derived(duration(minutes))
</script>

{#snippet sign(text: string, x: number, y: number, width: number, height: number)}
  {const box = $derived(ink(text))}
  <svg {x} {y} {width} {height} viewBox="{box.x} {box.y} {box.w} {box.h}"><text>{text}</text></svg>
{/snippet}

<svg class="label" viewBox="0 0 620 290" role="img" aria-label="{t('seat_n', { seat })}, {name}, {t('code_n', { code })}, {time}">
  <text class="small" x="30" y="60">{t('seat')}</text>
  <text class="small" x="196" y="60">{t('code')}</text>
  <rect x="30" y="78" width="140" height="140" rx="10" />
  {#if ready}
    <g fill="#fff">{@render sign(String(seat), 50, 100, 100, 96)}</g>
    {@render sign(code, 196, 78, 394, 140)}
  {/if}
  <text class="small" x="30" y="264">{name}</text>
  <text class="small" x="590" y="264" text-anchor="end">{time}</text>
</svg>

<style>
  .label {
    display: block;
    width: 100%;
    background: #fff;
    fill: #000;
  }
  text {
    font: 100px 'Do Hyeon';
  }
  .small {
    font: 600 36px 'Pretendard', sans-serif;
  }
</style>
