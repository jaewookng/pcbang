<script lang="ts">
  import { duration } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import type { Face } from '../lib/types'
  import Ask from './Ask.svelte'
  import { guard } from './guard.svelte'

  type Props = { face: Face; act: (work: Promise<unknown>) => Promise<boolean>; show: (text: string) => void }
  let { face, act, show }: Props = $props()

  let code = $state('')
  let busy = $state(false)
  async function use(event: SubmitEvent) {
    event.preventDefault()
    busy = true
    const work = guard.do('code', { code })
    if (await act(work)) {
      show(t('code_worked', { time: duration((await work).minutes ?? 0) }))
      code = ''
    }
    busy = false
  }
</script>

<div class="more scroll">
  <section>
    <h1 class="sign">{t('more_time')}</h1>
    <Ask {face} {act} />
  </section>
  <section>
    <h2>{t('have_code')}</h2>
    <form onsubmit={use}>
      <input class="field sign" bind:value={code} inputmode="numeric" maxlength="6" placeholder="0000" aria-label={t('code')} autocomplete="off" />
      <button class="button main" disabled={busy || code.replace(/\D/g, '').length < 4 || !face.online}>{t('use_code')}</button>
    </form>
  </section>
</div>

<style>
  .more {
    display: grid;
    align-content: center;
    gap: 48px;
    width: min(560px, 100% - 64px);
    height: 100%;
    margin: 0 auto;
    padding: 32px 0;
  }
  section {
    display: grid;
    gap: 16px;
  }
  h1 {
    font-size: 40px;
  }
  h2 {
    font-size: 17px;
    font-weight: 500;
  }
  form {
    display: flex;
    gap: 8px;
  }
  .field {
    width: 160px;
    height: 56px;
    font-size: 32px;
    letter-spacing: 0.08em;
  }
  .button {
    min-height: 56px;
  }
</style>
