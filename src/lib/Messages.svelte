<script lang="ts">
  import { tick } from 'svelte'
  import { lately } from './format'
  import { t } from './i18n.svelte'
  import type { Message } from './types'

  type Props = { messages: Message[]; mine: (m: Message) => boolean; by?: (m: Message) => string; now: number; send: (text: string) => Promise<boolean>; focus?: boolean }
  let { messages, mine, by, now, send, focus = false }: Props = $props()
  let text = $state('')
  let list: HTMLElement

  $effect(() => {
    messages.at(-1)?.id
    void tick().then(() => (list.scrollTop = list.scrollHeight))
  })

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    if (!text.trim()) return
    const wanted = text
    text = '' // so that it cannot be sent twice
    if (!(await send(wanted))) text ||= wanted
  }
</script>

<div class="talk">
  <ol class="scroll" bind:this={list} aria-live="polite">
    {#each messages as m (m.id)}
      <li class={{ mine: mine(m) }}>
        <span>{m.kind === 'call' ? t('called') : m.body}</span>
        <small class="muted">{[by?.(m), lately(m.at, now)].filter(Boolean).join(', ')}</small>
      </li>
    {:else}
      <li class="muted">{t('no_messages')}</li>
    {/each}
  </ol>
  <form onsubmit={submit}>
    <!-- svelte-ignore a11y_autofocus -->
    <input class="field" autofocus={focus} maxlength="500" bind:value={text} placeholder={t('write_message')} aria-label={t('write_message')} autocomplete="off" />
    <button class="button main" disabled={!text.trim()}>{t('send')}</button>
  </form>
</div>

<style>
  .talk {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    gap: 16px;
    min-height: 0;
  }
  ol {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: var(--talk, 420px);
  }
  li:first-child {
    margin-top: auto;
  }
  li {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }
  span {
    max-width: 80%;
    padding: 8px 14px;
    border-radius: 10px;
    background: var(--raised);
    -webkit-user-select: text;
    user-select: text;
  }
  .mine {
    flex-direction: row-reverse;
  }
  .mine span {
    background: var(--ink);
    color: var(--signal-ink);
  }
  small {
    flex: none;
    font-size: 13px;
  }
  form {
    display: flex;
    gap: 8px;
  }
  form .button {
    min-height: 48px;
  }
</style>
