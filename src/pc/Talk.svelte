<script lang="ts">
  import { BellRing } from '@lucide/svelte'
  import { clock } from '../lib/clock.svelte'
  import { t } from '../lib/i18n.svelte'
  import Messages from '../lib/Messages.svelte'
  import type { Face } from '../lib/types'
  import { guard } from './guard.svelte'

  let { face, act }: { face: Face; act: (work: Promise<unknown>) => Promise<boolean> } = $props()

  const messages = $derived(face.view.messages ?? [])
  const unread = $derived(messages.some((m) => m.sender && !m.seen))
  $effect(() => {
    if (unread && face.online) guard.do('read').catch(() => {})
  })
</script>

<div class="page">
  <header>
    <h1 class="sign">{t('messages')}</h1>
    <button class="button" disabled={!face.online} onclick={() => act(guard.do('call'))}><BellRing size={18} />{t('call_counter')}</button>
  </header>
  {#if !face.online}<p class="muted">{t('counter_away')}</p>{/if}
  <Messages {messages} mine={(m) => !m.sender} by={(m) => m.sender} now={clock.now} focus send={(text) => act(guard.do('say', { text }))} />
</div>

<style>
  .page {
    --talk: 100%;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    gap: 24px;
    width: min(640px, 100% - 64px);
    height: 100%;
    margin: 0 auto;
    padding: 32px 0;
  }
  .page:has(> .muted) {
    grid-template-rows: auto auto minmax(0, 1fr);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h1 {
    font-size: 40px;
  }
</style>
