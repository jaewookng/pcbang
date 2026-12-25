<script lang="ts">
  import { lang, setLanguage } from './i18n.svelte'
</script>

<button class="switch" onclick={() => setLanguage(lang.code === 'ko' ? 'en' : 'ko')}>
  {lang.code === 'ko' ? 'English' : '한국어'}
</button>

<style>
  .switch {
    height: 32px;
    padding: 0 8px;
    border-radius: 6px;
    color: var(--ink-2);
    font-size: 14px;
  }
  .switch:hover {
    color: var(--ink);
  }
</style>
