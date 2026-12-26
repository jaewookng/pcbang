<script lang="ts">
  import { ChevronLeft, ChevronRight } from '@lucide/svelte'
  import { lang, t } from '../lib/i18n.svelte'

  let { day = $bindable(), today }: { day: string; today: string } = $props()

  function step(by: number) {
    const date = new Date(`${day}T12:00:00Z`)
    date.setUTCDate(date.getUTCDate() + by)
    day = date.toISOString().slice(0, 10)
  }

  const title = $derived(
    new Date(`${day}T12:00:00Z`).toLocaleDateString(lang.code === 'ko' ? 'ko-KR' : 'en-US', { timeZone: 'UTC', weekday: 'long', month: 'long', day: 'numeric' }),
  )
</script>

<header>
  <h1 class="sign">{title}</h1>
  <button class="button" aria-label={t('earlier')} title={t('earlier')} onclick={() => step(-1)}><ChevronLeft size={18} /></button>
  <button class="button" aria-label={t('later')} title={t('later')} disabled={day >= today} onclick={() => step(1)}><ChevronRight size={18} /></button>
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-bottom: 16px;
  }
  h1 {
    margin-right: auto;
    font-size: 32px;
  }
  .button {
    width: max(40px, var(--tap));
    padding: 0;
  }
</style>
