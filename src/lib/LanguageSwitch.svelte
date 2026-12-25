<script lang="ts">
  import { lang, setLanguage } from './i18n.svelte'
</script>

<button class="switch" onclick={() => setLanguage(lang.code === 'ko' ? 'en' : 'ko')}>
  {lang.code === 'ko' ? 'English' : '한국어'}
</button>

<style>
  .switch {
    height: max(32px, var(--tap));
    padding: 0 8px;
    border-radius: 6px;
    color: var(--ink-2);
    font-size: 14px;
  }
  @media (hover: hover) {
    .switch:hover {
      color: var(--ink);
    }
  }
</style>
