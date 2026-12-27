<script lang="ts">
  // An invitation to send to somebody. It works once.
  import { dayAndTime } from '../lib/format'
  import { t } from '../lib/i18n.svelte'

  let { code, until, hint }: { code: string; until: number; hint: string } = $props()
  const link = $derived(`${location.origin}/#invite=${code}`)
  let field = $state<HTMLInputElement>()
  let copied = $state(false)

  /** Browsers only let a page with https write to the clipboard by itself. */
  async function copy() {
    field?.select()
    copied = await navigator.clipboard?.writeText(link).then(() => true, () => false) ?? document.execCommand('copy')
  }
</script>

<div>
  <p>{hint}</p>
  <span>
    <input class="field" bind:this={field} readonly value={link} aria-label={t('link')} onfocus={() => field?.select()} />
    <button class="button main" onclick={copy}>{t(copied ? 'copied' : 'copy')}</button>
  </span>
  <small class="muted">{t('link_until', { time: dayAndTime(until) })}</small>
</div>

<style>
  div {
    display: grid;
    gap: 8px;
    width: 100%;
    padding: 16px;
    border-radius: 12px;
    background: var(--wall);
  }
  span {
    display: flex;
    gap: 8px;
  }
  .button {
    min-height: 48px;
  }
</style>
