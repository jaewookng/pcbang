<script lang="ts">
  // The door: to sign in, to set up a new counter, or to follow an invitation.
  import { onMount } from 'svelte'
  import { get, post, Problem } from '../lib/api'
  import { lang, t } from '../lib/i18n.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { explain } from '../lib/problem'
  import type { Ping } from '../lib/types'

  let { done }: { done: () => void } = $props()

  type Door = 'sign_in' | 'set_up' | 'at_the_pc' | 'family' | 'adult' | 'password' | 'over'
  let door = $state<Door>()
  let demo = $state(false)
  let to = $state('') // the family that somebody is invited to
  let [code, login, password, family] = $state(['', '', '', ''])
  let problem = $state('')
  let busy = $state(false)

  const invite = () => /^#invite=([\w-]+)$/.exec(location.hash)?.[1]

  async function look() {
    problem = ''
    try {
      const link = invite()
      if (link) {
        const found = await get(`invite?code=${encodeURIComponent(link)}`)
        ;[door, to, login] = [found.kind, found.family ?? '', found.login ?? '']
        return
      }
      const ping: Ping = await get('ping')
      demo = ping.demo
      if (demo) [login, password] = ['demo', 'demo1234']
      door = ping.claimed ? 'sign_in' : ping.home ? 'at_the_pc' : 'set_up'
    } catch (error) {
      if (error instanceof Problem && error.code === 'invite_over') door = 'over'
      else problem = explain(error)
    }
  }
  onMount(() => {
    void look()
    addEventListener('hashchange', look)
    return () => removeEventListener('hashchange', look)
  })

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    busy = true
    problem = ''
    const more = { login, password, zone: Intl.DateTimeFormat().resolvedOptions().timeZone, language: lang.code }
    try {
      if (door === 'sign_in') await post('sign-in', { login, password })
      else if (door === 'set_up') await post('set-up', { ...more, code, family })
      else await post('invite', { ...more, code: invite(), family })
      history.replaceState(null, '', '/')
      done()
    } catch (error) {
      problem = explain(error)
    }
    busy = false
  }
  const title = $derived.by(() => {
    if (door === 'adult') return t('enter_adult', { family: to })
    if (door === 'password') return t('enter_password', { name: login })
    return door === 'family' || door === 'set_up' ? t('enter_family') : ''
  })
</script>

<main class="scroll">
  <p class="sign board">PC Bang</p>
  {#if door === 'at_the_pc'}
    <h1 class="sign">{t('nobodys_counter')}</h1>
    <p class="muted">{t('nobodys_counter_hint')}</p>
    <button class="button" onclick={look}>{t('look_again')}</button>
  {:else if door === 'over'}
    <h1 class="sign">{t('invite_over')}</h1>
    <p class="muted">{t('invite_over_hint')}</p>
    <button class="button" onclick={() => (location.hash = '')}>{t('sign_in')}</button>
  {:else if door}
    {#if title}<h1 class="sign">{title}</h1>{/if}
    {#if door === 'set_up'}<p class="muted">{t('set_up_hint')}</p>{/if}
    <form onsubmit={submit}>
      {#if door === 'set_up'}
        <label>{t('set_up_code')}<input class="field" bind:value={code} required autocomplete="one-time-code" autocapitalize="off" spellcheck="false" /></label>
      {/if}
      <label>{t(door === 'sign_in' || door === 'password' ? 'name' : 'your_name')}<input class="field" bind:value={login} required readonly={door === 'password'} maxlength="40" autocomplete="username" autocapitalize="off" spellcheck="false" /></label>
      <label>{t('password')}<input class="field" type="password" bind:value={password} required minlength={door === 'sign_in' ? undefined : 8} autocomplete={door === 'sign_in' ? 'current-password' : 'new-password'} />{#if door !== 'sign_in'}<small class="muted">{t('password_hint')}</small>{/if}</label>
      {#if door === 'set_up' || door === 'family'}
        <label>{t('family_name')}<input class="field" bind:value={family} maxlength="40" autocomplete="off" /></label>
      {/if}
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
      <button class="button main big" disabled={busy}>{t(door === 'sign_in' ? 'sign_in' : door === 'password' ? 'save' : 'start')}</button>
    </form>
  {:else if problem}
    <p class="problem" role="alert">{problem}</p>
    <button class="button" onclick={look}>{t('look_again')}</button>
  {/if}
  <footer><LanguageSwitch /></footer>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 16px;
    width: min(400px, 100% - 48px);
    height: 100%;
    margin: 0 auto;
    padding: max(48px, 16vh) 0 24px;
  }
  .board {
    margin-bottom: 16px;
    padding: 16px 24px 14px;
    border-radius: 4px;
    background: var(--signal);
    color: var(--signal-ink);
    font-size: 56px;
  }
  h1 {
    font-size: 28px;
    line-height: 1.25;
  }
  form {
    display: grid;
    gap: 16px;
    width: 100%;
  }
  label {
    display: grid;
    gap: 8px;
    font-weight: 500;
  }
  small {
    font-weight: 400;
  }
  footer {
    margin: auto 0 0 -8px;
    padding-top: 24px;
  }
</style>
