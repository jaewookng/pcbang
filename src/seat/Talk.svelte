<script lang="ts">
  import { timeOfDay } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import type { Message } from '../lib/types'

  let { messages, act }: { messages: Message[]; act: (path: string, body?: unknown) => Promise<boolean> } = $props()
  let text = $state('')
  let list: HTMLElement

  $effect(() => {
    messages.length
    list.scrollTop = list.scrollHeight
  })

  async function send(event: SubmitEvent) {
    event.preventDefault()
    if (await act('say', { body: text })) text = ''
  }
</script>

<div class="talk">
  <h1 class="sign">{t('messages')}</h1>
  <div class="list scroll" bind:this={list} aria-live="polite">
    {#each messages as m (m.id)}
      <p class={{ mine: m.sender === 'seat' }}>
        <span>{m.kind === 'call' ? t('staff_called') : m.body}</span>
        <time class="muted">{timeOfDay(m.at)}</time>
      </p>
    {:else}
      <p class="muted none">{t('no_messages')}</p>
    {/each}
  </div>
  <form onsubmit={send}>
    <!-- svelte-ignore a11y_autofocus -->
    <input class="field" autofocus maxlength="200" bind:value={text} placeholder={t('write_message')} aria-label={t('write_message')} />
    <button class="button main" disabled={!text.trim()}>{t('send')}</button>
  </form>
</div>

<style>
  .talk {
    display: grid;
    grid-template-rows: auto 1fr auto;
    gap: 24px;
    width: min(640px, 100% - 64px);
    height: 100%;
    margin: 0 auto;
    padding: 40px 0;
  }
  h1 {
    font-size: 40px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .list p:first-child {
    margin-top: auto;
  }
  .list p {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }
  .list span {
    max-width: 80%;
    padding: 8px 16px;
    border-radius: 10px;
    background: var(--raised);
  }
  .mine {
    flex-direction: row-reverse;
  }
  .list .mine span {
    background: var(--ink);
    color: var(--signal-ink);
  }
  time {
    font-size: 13px;
  }
  form {
    display: flex;
    gap: 8px;
  }
  .button {
    min-height: 48px;
  }
</style>
