<script lang="ts">
  import { Trash2 } from '@lucide/svelte'
  import { get, post } from '../lib/api'
  import { dayAndTime } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { explain } from '../lib/problem'
  import Switch from '../lib/Switch.svelte'
  import type { Adult, Family } from '../lib/types'
  import { desk } from './desk.svelte'
  import Link from './Link.svelte'

  const house = $derived(desk.house!)
  const zones = Intl.supportedValuesOf('timeZone')

  let name = $state('')
  $effect(() => void (name = house.family.name))
  let snack = $state('')
  let link = $state.raw<{ code: string; until: number; adult?: number }>()
  let familyLink = $state.raw<{ code: string; until: number; adult?: number }>()
  let [old, fresh] = $state(['', ''])
  let families = $state.raw<Family[]>()

  const invite = async (kind: string, adult?: number) => {
    const made = await desk.act('invites', { kind, adult })
    return made && { ...made, adult }
  }
  const others = async () => {
    if (desk.me?.owner) families = await get('families').catch(() => families)
  }
  // Whoever has used a link is in the list now.
  const count = $derived(house.adults.length)
  $effect(() => {
    count
    link = undefined
  })
  $effect(() => void others())

  async function saveName(event: SubmitEvent) {
    event.preventDefault()
    await desk.act('family', { name })
  }
  async function addSnack(event: SubmitEvent) {
    event.preventDefault()
    const wanted = snack
    snack = '' // the next one can be typed right away
    if (!(await desk.act('snacks', { name: wanted }))) snack ||= wanted
  }
  async function remove(adult: Adult) {
    if (await desk.ask(t('remove_adult_sure', { name: adult.login }), t('remove'))) await desk.act(`adults/${adult.id}/remove`)
  }
  async function savePassword(event: SubmitEvent) {
    event.preventDefault()
    try {
      await post('password', { old, new: fresh })
      ;[old, fresh] = ['', '']
      desk.tell(t('password_saved'))
      desk.line.open()
    } catch (error) {
      desk.tell(explain(error))
    }
  }
  async function dismiss(family: Family) {
    if (!(await desk.ask(t('remove_family_sure', { name: family.name }), t('remove')))) return
    await desk.act(`families/${family.id}/remove`)
    await others()
  }
  async function signOut() {
    await desk.act('sign-out')
    desk.leave()
  }
</script>

<div class="settings">
  <h1 class="sign">{t('settings')}</h1>

  <section>
    <h2>{t('family')}</h2>
    <form onsubmit={saveName}>
      <label>{t('family_name')}<input class="field" bind:value={name} maxlength="40" required autocomplete="off" /></label>
      <button class="button" disabled={!name.trim() || name === house.family.name}>{t('save')}</button>
    </form>
    <label>
      {t('zone')}
      <select value={house.family.zone} onchange={(e) => desk.act('family', { zone: e.currentTarget.value })}>
        {#each [...new Set([house.family.zone, ...zones])].sort() as zone (zone)}<option value={zone}>{zone.replaceAll('_', ' ')}</option>{/each}
      </select>
      <small class="muted">{t('zone_hint')}</small>
    </label>
    <label>
      {t('language_there')}
      <select value={house.family.language} onchange={(e) => desk.act('family', { language: e.currentTarget.value })}>
        <option value="en">English</option>
        <option value="ko">한국어</option>
      </select>
    </label>
  </section>

  <section>
    <h2>{t('snacks')}</h2>
    <p class="muted">{t('snacks_hint')}</p>
    <ul>
      {#each house.snacks as one (one.id)}
        <li>
          <Switch on={!one.gone} label={one.name} change={(on) => desk.act(`snacks/${one.id}`, { gone: !on })} />
          <button class="drop" aria-label={t('delete_name', { name: one.name })} title={t('delete')} onclick={() => desk.act(`snacks/${one.id}/drop`)}><Trash2 size={18} /></button>
        </li>
      {/each}
    </ul>
    <form onsubmit={addSnack}>
      <input class="field" bind:value={snack} maxlength="40" placeholder={t('new_snack')} aria-label={t('new_snack')} autocomplete="off" />
      <button class="button" disabled={!snack.trim()}>{t('add')}</button>
    </form>
  </section>

  <section>
    <h2>{t('adults')}</h2>
    <p class="muted">{t('adults_hint')}</p>
    <ul>
      {#each house.adults as adult (adult.id)}
        <li class="who">
          <span>{adult.login}{#if adult.id === desk.me?.id}<small class="muted">{t('you')}</small>{/if}</span>
          {#if adult.id !== desk.me?.id}
            <button class="corner" onclick={async () => (link = await invite('password', adult.id))}>{t('password_link')}</button>
            {#if !adult.owner}<button class="corner" onclick={() => remove(adult)}>{t('remove')}</button>{/if}
          {/if}
        </li>
      {/each}
    </ul>
    <button class="button" onclick={async () => (link = await invite('adult'))}>{t('invite_adult')}</button>
    {#if link}{#key link.code}<Link {...link} hint={link.adult ? t('password_link_hint', { name: house.adults.find((a) => a.id === link!.adult)?.login ?? '' }) : t('invite_hint')} />{/key}{/if}
  </section>

  <section>
    <h2>{t('you')}</h2>
    <Switch on={desk.sound} label={t('sound')} hint={t('sound_hint')} change={() => desk.toggleSound()} />
    <form class="password" onsubmit={savePassword}>
      <label>{t('old_password')}<input class="field" type="password" bind:value={old} required autocomplete="current-password" /></label>
      <label>{t('new_password')}<input class="field" type="password" bind:value={fresh} required minlength="8" autocomplete="new-password" /></label>
      <button class="button" disabled={!old || fresh.length < 8}>{t('save')}</button>
    </form>
    <div class="row">
      <button class="button" onclick={signOut}>{t('sign_out')}</button>
      <LanguageSwitch />
    </div>
  </section>

  {#if desk.me?.owner && families}
    <section>
      <h2>{t('families')}</h2>
      <p class="muted">{t('families_hint')}</p>
      <ul>
        {#each families as family (family.id)}
          <li class="who">
            <span>
              {family.name}
              <small class="muted">{[family.adults.map((a) => a.login).join(', '), t('n_pcs', { n: family.seats }), family.seen_at && t('last_seen', { time: dayAndTime(family.seen_at) })].filter(Boolean).join('. ')}</small>
            </span>
            {#if !family.mine}
              <button class="corner" onclick={async () => (familyLink = await invite('password', family.adults[0]?.id))}>{t('password_link')}</button>
              <button class="corner" onclick={() => dismiss(family)}>{t('remove')}</button>
            {/if}
          </li>
        {/each}
      </ul>
      <button class="button" onclick={async () => (familyLink = await invite('family'))}>{t('invite_family')}</button>
      {#if familyLink}{#key familyLink.code}<Link {...familyLink} hint={t(familyLink.adult ? 'password_link_hint' : 'invite_family_hint', { name: families.flatMap((f) => f.adults).find((a) => a.id === familyLink!.adult)?.login ?? '' })} />{/key}{/if}
    </section>
  {/if}
</div>

<style>
  .settings {
    display: grid;
    gap: 40px;
    max-width: 640px;
    margin: 0 auto;
    padding: 24px 32px 64px;
  }
  h1 {
    font-size: 32px;
  }
  h2 {
    font-size: 17px;
    font-weight: 500;
  }
  section {
    display: grid;
    justify-items: start;
    gap: 12px;
  }
  ul,
  form,
  label {
    width: 100%;
  }
  form {
    display: flex;
    align-items: end;
    gap: 8px;
  }
  form .button {
    min-height: 48px;
  }
  label {
    display: grid;
    gap: 8px;
    font-weight: 500;
  }
  small {
    font-size: 13px;
    font-weight: 400;
  }
  select {
    width: 100%;
    height: 48px;
    padding: 0 12px;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: var(--wall);
    color: var(--ink);
    font: inherit;
    font-weight: 400;
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 52px;
    border-bottom: 1px solid var(--line);
  }
  .who span {
    display: grid;
    flex: 1;
    font-weight: 500;
  }
  .drop {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 8px;
    color: var(--ink-3);
  }
  @media (hover: hover) {
    .drop:hover {
      color: var(--ink);
    }
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
  }
  @media (max-width: 759px) {
    .settings {
      padding: 4px 16px 48px;
    }
    .password {
      flex-direction: column;
      align-items: stretch;
    }
  }
</style>
