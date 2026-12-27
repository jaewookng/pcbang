<script lang="ts">
  import { clock } from '../lib/clock.svelte'
  import { t } from '../lib/i18n.svelte'
  import Messages from '../lib/Messages.svelte'
  import type { Seat } from '../lib/types'
  import { desk } from './desk.svelte'

  let { seat }: { seat: Seat } = $props()

  // Whoever has this open sees what comes in.
  $effect(() => {
    if (seat.unread && !document.hidden) void desk.act(`seats/${seat.number}/read`)
  })
  const send = async (text: string) => !!(await desk.act(`seats/${seat.number}/say`, { text }))
</script>

<section>
  <p class="muted">{t('talk_hint', { name: seat.name })}</p>
  <Messages messages={seat.messages} mine={(m) => !!m.sender} by={(m) => (m.sender && m.sender !== desk.me?.login ? m.sender : '')} now={clock.now} {send} />
</section>

<style>
  section {
    display: grid;
    gap: 16px;
    max-width: 640px;
  }
</style>
