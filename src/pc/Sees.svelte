<script lang="ts">
  // Nobody is watched in secret here: whoever plays can read what the counter gets to know.
  import { t } from '../lib/i18n.svelte'
  import { why } from '../lib/problem'
  import type { Face } from '../lib/types'
  import { guard } from './guard.svelte'

  let { face, refused, clear }: { face: Face; refused: string; clear: () => void } = $props()

  const counter = $derived(face.counter?.home ? t('counter_here') : (face.counter?.at ?? ''))
  const trouble = $derived(face.online ? '' : face.trouble ? why(face.trouble) : t('counter_away'))
  let code = $state('')

  function leave(event: SubmitEvent) {
    event.preventDefault()
    clear()
    guard.say({ type: 'leave', code })
    code = ''
  }
</script>

<div class="sees scroll">
  <h1 class="sign">{t('counter_sees')}</h1>
  <div class="two">
    <section>
      <h2>{t('sees_this')}</h2>
      <ul>{#each ['sees_games', 'sees_on', 'sees_busy', 'sees_health', 'sees_talk'] as const as one (one)}<li>{t(one)}</li>{/each}</ul>
    </section>
    <section>
      <h2>{t('sees_not')}</h2>
      <ul>{#each ['not_screen', 'not_typed', 'not_pages', 'not_programs'] as const as one (one)}<li>{t(one)}</li>{/each}</ul>
    </section>
  </div>

  <section>
    <h2>{t('counter')}</h2>
    <p>{counter}{#if trouble}<br /><span class="problem">{trouble}</span>{/if}</p>
    {#if face.counter?.home && face.view.addresses?.length}
      <p class="muted">{t('counter_opens')}</p>
      {#each face.view.addresses as address (address)}<code>{address}</code>{/each}
    {/if}
    <p class="muted">PC Bang {face.version}, {face.pc}</p>
  </section>

  <section>
    <h2>{t('let_this_go')}</h2>
    <p class="muted">{t('let_this_go_hint')}</p>
    <form onsubmit={leave}>
      <input class="field" bind:value={code} inputmode="numeric" maxlength="8" placeholder="000 000" aria-label={t('release_code')} autocomplete="off" />
      <button class="button" disabled={code.replace(/\D/g, '').length < 6}>{t('let_go')}</button>
    </form>
    {#if refused}<p class="problem" role="alert">{refused}</p>{/if}
  </section>
</div>

<style>
  .sees {
    display: grid;
    align-content: start;
    gap: 32px;
    height: 100%;
    max-width: 880px;
    padding: 32px;
  }
  h1 {
    font-size: 40px;
  }
  h2 {
    font-size: 17px;
    font-weight: 500;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 32px;
  }
  section {
    display: grid;
    align-content: start;
    gap: 8px;
  }
  li {
    padding: 6px 0;
    border-bottom: 1px solid var(--line);
    color: var(--ink-2);
  }
  code {
    font: 500 17px/1.5 'Pretendard', sans-serif;
    -webkit-user-select: all;
    user-select: all;
  }
  form {
    display: flex;
    gap: 8px;
  }
  .field {
    width: 160px;
  }
  form .button {
    min-height: 48px;
  }
</style>
