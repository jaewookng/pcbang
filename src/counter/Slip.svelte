<script lang="ts">
  import { ArrowRightLeft, Pause, Play, Plug, Printer, Unplug, X } from '@lucide/svelte'
  import { get } from '../lib/api'
  import { codeOf, countdown, duration, hoursMinutes, money, timeOfDay } from '../lib/format'
  import { pick, t, type Key } from '../lib/i18n.svelte'
  import { gameName } from '../lib/names'
  import { leftOf, playedOf } from '../lib/time'
  import type { FloorSeat, Member, Message, Method, Session } from '../lib/types'
  import { desk } from './desk.svelte'
  import Label from './Label.svelte'
  import SellTime from './SellTime.svelte'

  const seat = $derived(desk.seat)
  const s = $derived(seat?.session)
  const pc = $derived(desk.monitor?.pcs.find((pc) => pc.seat === seat?.id))
  const food = $derived(seat ? desk.unpaidFood(seat.id) : [])

  let who = $state('')
  let found = $state.raw<Member[]>([])
  let talk = $state.raw<Message[]>([])
  let reply = $state('')
  let replyField = $state<HTMLInputElement>()
  let list = $state<HTMLElement>()
  let pairing = $state<{ code: string; until: number }>()

  $effect(() => {
    desk.selected
    who = reply = ''
    found = []
    pairing = undefined
  })

  // Reload the conversation when the seat changes, someone else sits down or a message comes in.
  $effect(() => {
    const id = seat?.id
    seat?.unread.length
    s?.id
    if (id === undefined || seat?.for_show) return
    void get(`counter/seats/${id}/messages`).then((messages) => id === desk.selected && (talk = messages), () => {})
  })
  $effect(() => {
    talk
    if (list) list.scrollTop = list.scrollHeight
  })
  $effect(() => {
    if (desk.replying) replyField?.focus()
  })

  // Search members while typing, ignoring answers that come back too late.
  $effect(() => {
    const query = who.trim()
    if (!query) {
      found = []
      return
    }
    const timer = setTimeout(async () => {
      const members: Member[] = await get(`counter/members?q=${encodeURIComponent(query)}`).catch(() => [])
      if (query === who.trim()) found = members.slice(0, 5)
    }, 150)
    return () => clearTimeout(timer)
  })

  function status(seat: FloorSeat, s: Session | null | undefined): Key {
    if (!s) return seat.online ? 'ready' : 'pc_off'
    if (!seat.online) return 'connection_lost'
    if (s.state === 'settling') return 'wants_to_pay'
    if (s.state === 'expired') return 'held'
    return s.state === 'paused' ? 'paused' : s.away ? 'away' : 'playing'
  }

  const seatAct = (what: string, body?: unknown) => desk.act(`seats/${seat!.id}/${what}`, body)

  async function end(method: Method) {
    if (!s || !seat) return
    if (!s.due && !(await desk.ask(t('end_now_sure', { seat: seat.id }), t('end_now')))) return
    await seatAct('settle', { method })
  }

  /** Another PC that joined is no seat here any more, until it asks again. */
  async function letGo() {
    if (await desk.ask(t('let_go_sure', { seat: seat!.id }), t('let_go'))) await seatAct('let-go')
  }

  async function send(event: SubmitEvent) {
    event.preventDefault()
    if (!(await seatAct('say', { body: reply }))) return
    reply = ''
    talk = await get(`counter/seats/${seat!.id}/messages`)
  }
</script>

{#if !seat}
  <div class="none">
    <h2 class="sign">{t('pick_a_seat')}</h2>
    <p class="muted">{t('pick_a_seat_hint')}</p>
  </div>
{:else}
  <section class="slip">
    <header>
      <h2 class="sign">{seat.id}</h2>
      <div>
        <p class="state">{t(status(seat, s))}</p>
        <p class="muted">{pc?.games.length ? gameName(pc.games.at(-1)!, desk.venue) : pc?.name || pick(desk.zone(seat.id)?.name ?? { en: '', ko: '' })}</p>
      </div>
      <button class="close" aria-label={t('back')} onclick={() => (desk.selected = undefined)}><X size={18} /></button>
    </header>

    {#if s}
      <p class="row"><span class="muted">{t('customer')}</span><span>{s.ticket ? t('guest_n', { code: codeOf(s.ticket) }) : s.guest ? t('guest') : s.name}</span></p>
      <p class="row"><span class="muted">{t('started')}</span><span>{timeOfDay(s.started_at)}</span></p>
      <p class="row"><span class="muted">{t('played')}</span><span>{hoursMinutes(playedOf(s))}</span></p>
      {#if s.mode === 'prepaid'}
        <p class="row"><span class="muted">{t('left')}</span><b>{countdown(leftOf(s))}</b></p>
        {#if s.ends_at}<p class="row"><span class="muted">{t('ends')}</span><span>{timeOfDay(s.ends_at)}</span></p>{/if}
      {:else}
        <p class="row"><span class="muted">{t('play_time')}</span><span>{money(s.charge)}</span></p>
      {/if}
      {#each food as order (order.id)}
        {#each order.lines as line (line.item)}
          <p class="row"><span class="muted">{pick(line.name)}{line.qty > 1 ? ` × ${line.qty}` : ''}</span><span>{money(line.price * line.qty)}</span></p>
        {/each}
      {/each}
      <p class="row total"><span>{t('amount_due')}</span><span>{money(s.due)}</span></p>
    {/if}

    {#if seat.for_show}
      <p class="muted show">{t('only_for_show')}</p>
    {:else if s}
      {#if s.due}
        <h3>{t('take_and_end')}</h3>
        <div class="pay">
          <button class="button main" onclick={() => end('card')}>{t('card')}</button>
          <button class="button main" onclick={() => end('cash')}>{t('cash')}</button>
        </div>
      {:else}
        <button class="button main wide" onclick={() => end('cash')}>{t('end_now')}</button>
      {/if}

      {#if s.mode === 'prepaid'}
        <h3>{t('sell_time')}</h3>
        {#key s.id}<SellTime free sell={(minutes, method) => desk.act(`members/${s.account}/time`, { minutes, method })} />{/key}
      {/if}
    {:else}
      {#if seat.ticket && desk.label}
        {const account = $derived(seat.ticket.account)}
        <div class="ticket">
          <Label {...desk.label} />
          <p class="muted">{t('code_waits')}</p>
          <button class="button main" onclick={() => print()}><Printer size={16} />{t('print_label')}</button>
          <button class="button" onclick={() => seatAct('member', { account })}>{t('start_now')}</button>
        </div>
      {/if}
      <h3>{t('sell_time')}</h3>
      {#key seat.id}<SellTime sell={(minutes, method) => seatAct('guest', { minutes, method })} />{/key}
      <button class="button wide" onclick={() => seatAct('guest', { minutes: null })}>
        {t('postpaid')}<span class="muted">{t('postpaid_rate', { price: money(desk.zone(seat.id)?.per_hour ?? 0) })}</span>
      </button>
      <h3>{t('start_member')}</h3>
      <input class="field" bind:value={who} placeholder={t('find_member')} aria-label={t('find_member')} autocomplete="off" spellcheck="false" />
      {#each found as m (m.id)}
        <button class="found row" onclick={() => seatAct('member', { account: m.id })}>
          <span>{m.name} <span class="muted">{m.login}</span></span><span>{m.seat ? t('seat_n', { seat: m.seat }) : duration(Math.floor(m.left / 60))}</span>
        </button>
      {/each}
    {/if}
  </section>

  {#if !seat.for_show}
    <div class="actions">
      {#if s}
        {#if s.state === 'paused'}
          <button class="button" onclick={() => seatAct('resume')}><Play size={16} />{t('resume')}</button>
        {:else if s.state === 'settling'}
          <button class="button" onclick={() => seatAct('resume')}><Play size={16} />{t('reopen')}</button>
        {:else if s.state === 'active'}
          <button class="button" onclick={() => seatAct('pause')}><Pause size={16} />{t('pause')}</button>
        {/if}
        {#if s.state !== 'settling' && (!desk.home || desk.real.length > 1)}<button class="button" onclick={() => (desk.moving = seat.id)}><ArrowRightLeft size={16} />{t('move')}</button>{/if}
        {#if s.ticket}<button class="button" onclick={() => print()}><Printer size={16} />{t('print_label')}</button>{/if}
      {/if}
      {#if !seat.online && !desk.home}
        <button class="button" onclick={async () => (pairing = await desk.act('pairing-code'))}><Plug size={16} />{t('pair_pc')}</button>
      {/if}
      {#if desk.home && pc && !pc.host}
        <button class="button" onclick={letGo}><Unplug size={16} />{t('let_go')}</button>
      {/if}
    </div>
    {#if pairing}
      <p class="sign code">{pairing.code}</p>
      <p class="muted">{t('pair_code_is')}</p>
    {/if}

    {#if s}
      <section class="talk">
        <div class="scroll" bind:this={list} aria-live="polite">
          {#each talk.filter((m) => m.at >= s.started_at) as m (m.id)}
            <p class={{ mine: m.sender === 'counter' }}>{m.kind === 'call' ? t('staff_called') : m.body} <time class="muted">{timeOfDay(m.at)}</time></p>
          {/each}
        </div>
        <form onsubmit={send}>
          <input class="field" maxlength="200" bind:this={replyField} bind:value={reply} placeholder={t('write_message')} aria-label={t('write_message')} />
          <button class="button" disabled={!reply.trim()}>{t('send')}</button>
        </form>
      </section>
    {/if}
  {/if}
{/if}

<style>
  .show {
    margin-top: 16px;
  }
  .none {
    display: grid;
    gap: 12px;
    padding: 8px;
  }
  .none h2 {
    font-size: 28px;
  }
  .slip {
    padding: 16px;
    font-size: 14px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-bottom: 12px;
    border-bottom: 2px solid var(--paper-ink);
  }
  header h2 {
    font-size: 48px;
  }
  .state {
    font-size: 15px;
    font-weight: 700;
  }
  .close {
    align-self: flex-start;
    display: grid;
    place-items: center;
    width: max(28px, var(--tap));
    height: max(28px, var(--tap));
    margin: -4px -4px 0 auto;
    border-radius: 4px;
    color: var(--paper-ink-2);
  }
  .slip .row {
    padding: 6px 0;
  }
  .slip .total {
    margin-top: 0;
    padding: 12px 0 8px;
    font-size: 20px;
  }
  h3 {
    margin: 16px 0 8px;
    font-weight: 700;
  }
  .ticket {
    display: grid;
    gap: 4px;
    margin-top: 16px;
  }
  .ticket .muted {
    margin: 4px 0 8px;
  }
  .wide {
    width: 100%;
    margin-top: 4px;
  }
  .wide .muted {
    font-weight: 400;
  }
  .pay {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
  }
  .slip .field {
    height: max(40px, var(--tap));
    padding: 0 12px;
  }
  .found {
    width: 100%;
    min-height: var(--tap);
    text-align: left;
  }
  @media (hover: hover) {
    .found:hover {
      background: var(--paper-2);
    }
  }

  .actions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    margin-top: 12px;
  }
  .actions .button {
    padding: 0 8px;
    font-size: 14px;
  }
  .code {
    margin-top: 24px;
    font-size: 56px;
    letter-spacing: 0.04em;
    color: var(--signal);
  }
  .talk {
    display: grid;
    gap: 12px;
    margin-top: 16px;
  }
  .talk .scroll {
    display: grid;
    gap: 8px;
    max-height: 200px;
    font-size: 14px;
  }
  .talk p {
    justify-self: start;
    max-width: 90%;
    padding: 6px 12px;
    border-radius: 8px;
    background: var(--raised);
  }
  .talk .mine {
    justify-self: end;
    background: var(--raised-2);
  }
  time {
    font-size: 12px;
  }
  form {
    display: flex;
    gap: 4px;
  }
  form .field {
    height: max(40px, var(--tap));
    padding: 0 12px;
  }
</style>
