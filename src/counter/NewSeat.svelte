<script lang="ts">
  import { t } from '../lib/i18n.svelte'
  import { desk } from './desk.svelte'

  let name = $state('')
  let busy = $state(false)

  async function add(event: SubmitEvent) {
    event.preventDefault()
    busy = true
    const made = await desk.act('seats', { name })
    busy = false
    if (made) desk.show(made.number)
  }
</script>

<form onsubmit={add}>
  <h1 class="sign">{t('add_pc')}</h1>
  <p class="muted">{t('add_pc_hint')}</p>
  <label>
    {t('who_plays')}
    <input class="field" bind:value={name} maxlength="40" required autocomplete="off" />
  </label>
  <button class="button main" disabled={busy || !name.trim()}>{t('next')}</button>
</form>

<style>
  form {
    display: grid;
    justify-items: start;
    gap: 16px;
    max-width: 480px;
    margin: 0 auto;
    padding: 96px 24px 24px;
  }
  h1 {
    font-size: 40px;
  }
  label {
    display: grid;
    gap: 8px;
    width: 100%;
    margin-top: 8px;
    font-weight: 500;
  }
  @media (max-width: 759px) {
    form {
      padding: 24px 12px;
    }
  }
</style>
