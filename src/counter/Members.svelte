<script lang="ts">
  import { get } from '../lib/api'
  import { codeOf, dateOf, duration } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import type { Member } from '../lib/types'
  import { desk } from './desk.svelte'
  import SellTime from './SellTime.svelte'

  const hasKeyboard = matchMedia('(pointer: fine)').matches // on an iPad, focus would call up its keyboard
  let query = $state('')
  let members = $state.raw<Member[]>([])
  let chosen = $state<number | 'new'>()
  let password = $state('')
  let fresh = $state({ name: '', login: '', password: '' })

  const member = $derived(members.find((m) => m.id === chosen))

  // Follows the search box, and the floor too: time runs and people come and go.
  $effect(() => {
    const wanted = query.trim()
    desk.floor
    const timer = setTimeout(() => void load(wanted), 150)
    return () => clearTimeout(timer)
  })

  async function load(wanted: string) {
    const found = await get(`counter/members?q=${encodeURIComponent(wanted)}`).catch(() => undefined)
    if (found && wanted === query.trim()) members = found
  }

  function choose(id: number | 'new') {
    chosen = id
    password = ''
    fresh = { name: '', login: '', password: '' }
  }

  async function add(event: SubmitEvent) {
    event.preventDefault()
    const made = await desk.act('members', fresh)
    if (!made) return
    query = ''
    await load('')
    choose(made.id)
  }

  async function change(event: SubmitEvent) {
    event.preventDefault()
    if (!(await desk.act(`members/${member!.id}/password`, { password }))) return
    password = ''
    desk.show(t('saved'))
  }

  async function sell(minutes: number, method: string) {
    const done = await desk.act(`members/${member!.id}/time`, { minutes, method })
    if (done) await load(query.trim())
    return done
  }
</script>

<div class="members">
  <section>
    <header>
      <h1 class="sign">{t('members')}</h1>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" autofocus={hasKeyboard} bind:value={query} placeholder={t('find_member')} aria-label={t('find_member')} autocomplete="off" spellcheck="false" />
      <button class="button" onclick={() => choose('new')}>{t('add_member')}</button>
    </header>
    <table>
      <thead>
        <tr><th>{t('name')}</th><th>{t('id')}</th><th class="number">{t('left')}</th><th class="number">{t('seat')}</th><th class="number since">{t('member_since')}</th></tr>
      </thead>
      <tbody>
        {#each members as m (m.id)}
          <tr aria-selected={chosen === m.id} onclick={() => choose(m.id)}>
            <td><button onclick={() => choose(m.id)}>{m.guest ? t('guest') : m.name}</button></td>
            <td class="muted">{m.guest ? codeOf(m.login) : m.login}</td>
            <td class="number">{duration(Math.floor(m.left / 60))}</td>
            <td class="number">{m.seat ?? ''}</td>
            <td class="number muted since">{dateOf(m.since)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if !members.length}<p class="muted">{t('no_members')}</p>{/if}
  </section>

  {#if chosen === 'new'}
    <aside class="slip">
      <h2 class="sign">{t('add_member')}</h2>
      <form onsubmit={add}>
        <!-- svelte-ignore a11y_autofocus -->
        <input class="field" autofocus required maxlength="30" bind:value={fresh.name} placeholder={t('name')} aria-label={t('name')} autocomplete="off" />
        <input class="field" required maxlength="20" bind:value={fresh.login} placeholder={t('id')} aria-label={t('id')} autocomplete="off" spellcheck="false" />
        <input class="field" type="password" required minlength="6" bind:value={fresh.password} placeholder={t('password')} aria-label={t('password')} autocomplete="new-password" />
        <button class="button main">{t('save')}</button>
      </form>
    </aside>
  {:else if member}
    <aside class="slip">
      <h2 class="sign">{member.guest ? t('guest_n', { code: codeOf(member.login) }) : member.name}</h2>
      <p class="row total"><span>{t('left')}</span><span>{duration(Math.floor(member.left / 60))}</span></p>
      <h3>{t('sell_time')}</h3>
      {#key member.id}<SellTime free {sell} />{/key}
      {#if !member.guest}
        <h3>{t('new_password')}</h3>
        <form class="inline" onsubmit={change}>
          <input class="field" type="password" required minlength="6" bind:value={password} placeholder={t('password_hint')} aria-label={t('new_password')} autocomplete="new-password" />
          <button class="button">{t('save')}</button>
        </form>
      {/if}
    </aside>
  {/if}
</div>

<style>
  .members {
    display: grid;
    grid-template-columns: minmax(0, 880px) 336px;
    justify-content: center;
    align-items: start;
    gap: 48px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 16px;
  }
  h1 {
    margin-right: auto;
    font-size: 32px;
  }
  header .field {
    width: 240px;
    height: max(40px, var(--tap));
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th {
    height: 40px;
    color: var(--ink-2);
    font-size: 14px;
    font-weight: 400;
    text-align: left;
  }
  td {
    height: 44px;
    border-top: 1px solid var(--line);
  }
  th,
  td {
    padding: 0 12px;
  }
  .number {
    text-align: right;
  }
  tbody tr {
    cursor: pointer;
  }
  @media (hover: hover) {
    tbody tr:hover td {
      background: var(--wall);
    }
  }
  tbody tr[aria-selected='true'] td {
    background: var(--raised);
  }
  .slip {
    position: sticky;
    top: 0;
    padding: 20px;
  }
  h2 {
    margin-bottom: 12px;
    font-size: 28px;
  }
  h3 {
    margin: 20px 0 8px;
    font-weight: 700;
  }
  form {
    display: grid;
    gap: 8px;
  }
  .slip .field {
    height: max(40px, var(--tap));
    padding: 0 12px;
  }
  .inline {
    grid-template-columns: 1fr auto;
  }

  @media (max-width: 1339px) {
    .members {
      grid-template-columns: minmax(0, 1fr) 320px;
      gap: 24px;
    }
  }
  @media (max-width: 1339px) and (orientation: portrait) {
    header {
      flex-wrap: wrap;
    }
    h1 {
      width: 100%;
    }
    header .field {
      flex: 1;
      width: 0;
    }
    .since {
      display: none;
    }
    th,
    td {
      padding: 0 8px;
    }
  }
</style>
