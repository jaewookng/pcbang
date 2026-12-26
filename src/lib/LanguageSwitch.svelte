<script lang="ts">
  import { lang, setLanguage } from './i18n.svelte'
</script>

<button class="corner" onclick={() => setLanguage(lang.code === 'ko' ? 'en' : 'ko')}>
  {lang.code === 'ko' ? 'English' : '한국어'}
</button>
