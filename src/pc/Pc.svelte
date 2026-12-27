<script lang="ts">
  // The window on a PC. It is there for whoever plays: how much time is left, the games, snacks, and a line to the
  // adult at the counter.
  import { onMount } from 'svelte'
  import { spoken } from '../lib/format'
  import { lang, t, useFamilyLanguage } from '../lib/i18n.svelte'
  import { explain, why } from '../lib/problem'
  import { gameName } from '../lib/signs'
  import { chime, say } from '../lib/sound.svelte'
  import { app, guard, type News, type Stop } from './guard.svelte'
  import Home from './Home.svelte'
  import Notice from './Notice.svelte'
  import SetUp from './SetUp.svelte'
  import Staying from './Staying.svelte'
  import Strip from './Strip.svelte'
  import { whyNot } from './words'

  const face = $derived(guard.face)
  let strip = $state(false)
  let staying = $state(false)
  let stop = $state.raw<Stop>()
  let refused = $state('')
  let toast = $state('')
  let toastTimer: ReturnType<typeof setTimeout>
  let slow = $state(false)

  onMount(() => {
    void guard.listen(hear)
    setTimeout(() => (slow = true), 3000)
  })
  $effect(() => void app.setMode(strip ? 'strip' : 'window'))
  $effect(() => void app.speak(lang.code === 'ko'))
  $effect(() => {
    if (face?.language) useFamilyLanguage(face.language)
  })

  addEventListener('wanted', () => (strip = staying = false))
  addEventListener('closing', () => {
    if (localStorage.getItem('stays') === 'known') void hide()
    else [strip, staying] = [false, true]
  })
  async function hide() {
    ;[strip, staying, stop] = [false, false, undefined]
    await app.hide()
  }

  function show(text: string, seconds = 6) {
    toast = text
    clearTimeout(toastTimer)
    toastTimer = setTimeout(() => (toast = ''), seconds * 1000)
  }
  /** Spoken as well, because a game in full screen hides anything that is drawn here. */
  function tell(text: string, seconds?: number, aloud = text) {
    show(text, seconds)
    chime()
    say(aloud)
  }

  function hear(news: News) {
    if (news.type === 'say') return tell(`${t('counter')}: ${news.text}`, 15, news.text)
    if (news.type === 'looked') return show(t('was_looked_at'), 10)
    if (news.type === 'joined') return (refused = '')
    if (news.type === 'let_go') return show(t('was_let_go'), 10)
    if (news.type === 'refused') return (refused = why(news.error, { wait: news.wait }))
    const game = gameName({ id: news.game, name: news.name })
    if (news.type === 'started') {
      if (news.how === 'opened') {
        stop = undefined
        return
      }
      strip = false
      return show(t(news.how === 'usual' ? 'open_as_usual' : 'would_not_start', { game }), 15)
    }
    if (news.type === 'closed') return tell(t('was_closed', { game }), 10)
    if (news.type === 'stuck') return tell(t('was_stuck', { game }), 15)
    if (news.type === 'not_now') {
      ;[strip, stop] = [false, news]
      return
    }
    // A game that may be open is not interrupted by one that may not.
    const words = whyNot(news.why, face!, game)
    if (face!.games.length) tell(words, 10)
    else {
      ;[strip, staying, stop] = [false, false, news]
      chime()
      say(words)
    }
  }

  // Warns before the time runs out, while somebody plays.
  let warned = Infinity
  $effect(() => {
    const left = face?.play === 'yes' && face.games.some((g) => g.counts) ? face.left! : Infinity
    const mark = [1, 5, 10].find((m) => left <= m * 60) ?? Infinity
    if (mark < warned) tell(t(face!.hours ? 'late_in' : 'left_for', { time: spoken(mark) }))
    warned = mark
  })
  let closing = false
  $effect(() => {
    const now = face?.closing != null && face.games.length > 0
    if (now && !closing) tell(t('closes_soon', { game: gameName(face!.games.at(-1)!) }), 10)
    else if (!now && closing && face?.play !== 'no') toast = '' // there is more time after all
    closing = now
  })

  /** Something that goes to the counter. Whatever it says to that is shown. */
  async function act(work: Promise<unknown>): Promise<boolean> {
    try {
      await work
      return true
    } catch (error) {
      show(explain(error))
      return false
    }
  }

  async function launch(id: string) {
    const game = face!.wall.find((g) => g.id === id)
    const allowed = face!.play !== 'no' && game?.treat !== 'never'
    if (game?.game !== false && (allowed || game?.treat === 'free')) {
      // First the strip, then the game. The other way round, the strip could take the keyboard from it.
      strip = true
      await app.setMode('strip')
    }
    guard.say({ type: 'open', game: id })
  }
  async function shrink() {
    strip = true
    await app.setMode('strip')
    await app.back()
  }
</script>

{#if guard.gone && (face || slow)}
  <main class="nobody">
    <h1 class="sign">{t('no_guard')}</h1>
    <p>{t('no_guard_hint')}</p>
  </main>
{:else if !face}
  <main class="nobody"></main>
{:else if face.mine}
  <SetUp {face} {refused} clear={() => (refused = '')} />
{:else if strip}
  <Strip {face} {toast} {act} open={() => (strip = false)} />
{:else}
  <Home {face} {act} {launch} {show} {shrink} {refused} clear={() => (refused = '')} />
  {#if stop}<Notice {face} {stop} {act} open={() => launch(stop!.game)} close={() => (stop = undefined)} />{/if}
  {#if staying}
    <Staying
      close={(known) => {
        if (known) localStorage.setItem('stays', 'known')
        void hide()
      }}
    />
  {/if}
{/if}
{#if toast && !strip}<p class="toast" role="status">{toast}</p>{/if}

<style>
  /* Not at the bottom, where the fields are */
  .toast {
    top: 24px;
    right: 24px;
    bottom: auto;
    left: auto;
    max-width: min(520px, calc(100vw - 48px));
    transform: none;
  }
  .nobody {
    display: grid;
    align-content: center;
    gap: 16px;
    width: min(560px, 100% - 64px);
    height: 100%;
    margin: 0 auto;
  }
  h1 {
    font-size: 40px;
    line-height: 1.2;
  }
</style>
