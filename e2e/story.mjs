// A counter on a server of its own, through the real pages: starting it, letting others in, and an evening with a PC.
// The PC is only a stand-in here. The real one is in pc.mjs. Run it with `npm run story` after `npm run build`.
import assert from 'node:assert/strict'
import { join } from 'node:path'
import { ipad, perform, phone, step } from './stage.mjs'

const port = 8794
const site = `http://127.0.0.1:${port}/`

/** What the guard on a PC says and hears. */
function pcAt(until) {
  const socket = new WebSocket(`ws://127.0.0.1:${port}/ws/pc`)
  const heard = []
  socket.onmessage = (event) => heard.push(JSON.parse(event.data))
  let count = 0
  const pc = {
    say: (type, words = {}) => socket.send(JSON.stringify({ type, ...words })),
    hear: (type, wanted = () => true) => until(`the PC hears ${type}`, () => heard.find((w) => w.type === type && wanted(w))),
    async do(what, words = {}) {
      const id = ++count
      pc.say('do', { id, what, ...words })
      const { type, now, id: _, ...answer } = await pc.hear('done', (w) => w.id === id)
      return answer
    },
    forget: () => heard.splice(0),
    leave: () => socket.close(),
  }
  return pc
}

await perform(port, async ({ top, serve, open, until, shot, log }) => {
  const data = join(top, 'pcbang.db')
  await serve('--data', data)
  const code = (await until('the set-up code', () => /for this code: (\S+)/.exec(log())))[1]

  // Whoever runs the server
  const sejin = await open(site, ipad)
  await sejin.getByLabel('Set-up code').fill('ABCD EFGH')
  await sejin.getByLabel('Your name').fill('Sejin')
  await sejin.getByLabel('Password').fill('kimchi stew')
  await sejin.getByLabel('Name of the family').fill('Han')
  await sejin.getByRole('button', { name: 'Start' }).tap()
  await sejin.getByText('That code is wrong or too old').waitFor()
  await sejin.getByLabel('Set-up code').fill(code)
  await shot(sejin, 'set-up')
  await sejin.getByRole('button', { name: 'Start' }).tap()
  await sejin.getByRole('heading', { name: 'Han' }).waitFor()
  step('a new server belongs to whoever has its code')

  // The first PC
  await sejin.getByLabel('Who plays here?').fill('Min')
  await sejin.getByRole('button', { name: 'Next' }).tap()
  const door = (await sejin.locator('strong.sign').textContent()).trim()
  await shot(sejin, 'join')
  const min = pcAt(until)
  await min.hear('door')
  min.say('join', { code: door, version: '0.5.0', pc: 'DESKTOP-1' })
  const { key } = await min.hear('joined')
  assert.ok(key.length > 20)
  const state = (more = {}) =>
    min.say('state', { idle: 0, level: 4, used: {}, closing: null, admin: false, window: true, locked: false, games: [], cpu: 12, memory: 41, battery: 80, plugged: false, ...more })
  state()
  await sejin.getByText('On, no game is open').first().waitFor()

  // Limits, a game and a code
  await sejin.getByRole('button', { name: 'Hours' }).tap()
  assert.ok((await min.hear('plan')).limits, 'every new seat begins with limits')
  await sejin.getByRole('switch', { name: 'Limit games' }).tap()
  await min.hear('plan', (w) => !w.limits)
  assert.deepEqual(await min.do('ask', { minutes: 30, text: '' }), { error: 'no_limits' })
  min.forget()
  await sejin.getByRole('switch', { name: 'Limit games' }).tap()
  await min.hear('plan', (w) => w.limits)
  await shot(sejin, 'hours')
  await sejin.getByRole('button', { name: 'Codes' }).tap()
  await sejin.getByRole('button', { name: 'Code for 30 min' }).tap()
  const [, label] = /code (\d+)/.exec(await sejin.locator('.label').first().getAttribute('aria-label'))
  await sejin.getByRole('button', { name: 'Print label' }).tap()
  assert.match(await sejin.evaluate(() => window.printed), new RegExp(label))
  assert.deepEqual(await min.do('code', { code: '0000' === label ? '0001' : '0000' }), { error: 'wrong_code' })
  const used = await min.do('code', { code: label })
  assert.ok(used.minutes === 30 || used.error === 'day_over', JSON.stringify(used))
  step('a PC joined with a code, got its hours and used a printed code')

  // Another adult, on a phone
  const seen = []
  const link = async (button) => {
    await sejin.getByRole('button', { name: 'Settings' }).tap()
    await sejin.getByRole('button', { name: button }).tap()
    const field = sejin.getByLabel('Link', { exact: true }).last()
    const url = await until('the link', async () => (await field.count()) && !seen.includes(await field.inputValue()) && field.inputValue())
    seen.push(url)
    return url
  }
  const first = await link('Invite another adult')
  await shot(sejin, 'settings')
  const juno = await open(first, phone)
  await juno.getByText('Join the counter of Han').waitFor()
  await juno.getByLabel('Your name').fill('sejin')
  await juno.getByLabel('Password').fill('tteokbokki')
  await juno.getByRole('button', { name: 'Start' }).tap()
  await juno.getByText('Somebody on this server has that name already').waitFor()
  await juno.getByLabel('Your name').fill('Juno')
  await shot(juno, 'phone-invited')
  await juno.getByRole('button', { name: 'Start' }).tap()
  await juno.getByRole('button', { name: /Min/ }).waitFor()
  assert.equal(juno.url(), site, 'the link does not stay in the address')
  const late = await open(first, phone)
  await late.getByText('This link has been used or is too old').waitFor()
  step('a second adult came in through a link, which works once')

  // An evening
  const now = Math.floor(Date.now() / 1000)
  state({ games: [{ id: 'overwatch', name: 'Overwatch', since: now - 120, counts: true }] })
  await juno.getByText('Overwatch, 2 min').waitFor()
  assert.deepEqual(await min.do('order', { items: { 1: 1 }, text: 'extra egg' }), {})
  assert.deepEqual(await min.do('ask', { minutes: 30, text: 'Ranked' }), {})
  assert.deepEqual(await min.do('say', { text: 'Hello' }), {})
  assert.deepEqual(await min.do('call'), {})
  for (const page of [sejin, juno]) await page.getByText('Min asks for 30 min').waitFor()
  await shot(juno, 'phone-waiting')
  await shot(sejin, 'waiting')
  await juno.getByRole('button', { name: 'Give 15 min' }).tap()
  await sejin.getByText('Min asks for 30 min').waitFor({ state: 'detached' })
  await juno.getByRole('button', { name: 'On its way' }).tap()
  await min.hear('view', (w) => (w.view ?? w).orders?.some((o) => o.state === 'coming'))
  await juno.getByRole('button', { name: 'Answer' }).first().tap()
  await juno.getByPlaceholder('Write a message').fill('Coming')
  await juno.getByRole('button', { name: 'Send' }).tap()
  await min.hear('say', (w) => w.text === 'Coming')
  await juno.locator('.talk').getByText('Coming').waitFor()
  await shot(juno, 'phone-talk')
  step('orders, wishes and words reach both adults, and what one answers is done for the other')

  // A family of their own on the same server
  const noah = await open(await link('Invite another family'), phone)
  await noah.getByText('Your own counter').waitFor()
  await noah.getByLabel('Your name').fill('Noah')
  await noah.getByLabel('Password').fill('bulgogi rice')
  await noah.getByRole('button', { name: 'Start' }).tap()
  await noah.getByText('Who plays here?').waitFor()
  assert.equal(await noah.getByText('Min').count(), 0)
  const theirs = await noah.evaluate(async () => (await fetch('/api/seats/7/story?day=2026-01-01')).status)
  assert.equal(theirs, 404, 'a seat with that number, but not one of theirs')
  await noah.getByRole('button', { name: 'Settings' }).tap()
  await noah.getByRole('button', { name: 'Sign out' }).waitFor()
  assert.equal(await noah.getByText('Families on this server').count(), 0)
  await sejin.reload()
  await sejin.getByRole('button', { name: 'Settings' }).tap()
  await sejin.getByText('Families on this server').scrollIntoViewIfNeeded()
  await sejin.getByText(/^Noah\. PCs: 0/).waitFor()
  step('a second family has a counter of its own and sees nothing of the first')

  // Which program is a game? Somebody has to look, and the PC hears of it
  await sejin.getByRole('button', { name: /Min/ }).last().tap()
  await sejin.getByRole('button', { name: 'Games', exact: true }).tap()
  await sejin.getByRole('button', { name: 'Look what is open' }).tap()
  const { id } = await min.hear('look')
  min.say('programs', { id, programs: [{ file: 'chess.exe', name: 'Chess', game: false }, { file: 'word.exe', name: 'Word', game: false }] })
  await sejin.getByText('Chess').waitFor()
  await shot(sejin, 'look')
  await sejin.getByRole('listitem').filter({ hasText: 'Chess' }).getByRole('button', { name: 'This is a game' }).tap()
  await min.hear('plan', (w) => JSON.stringify(w).includes('chess.exe'))
  step('an adult called a program a game')

  min.leave()
  await sejin.getByText(/^No contact since/).first().waitFor()

  // Signing out, and Korean
  await juno.getByRole('button', { name: 'Settings' }).tap()
  await juno.getByRole('button', { name: '한국어' }).tap()
  await juno.getByRole('button', { name: '로그아웃' }).waitFor()
  await shot(juno, 'phone-settings-ko')
  await juno.getByRole('button', { name: '로그아웃' }).tap()
  await juno.getByRole('button', { name: '로그인' }).waitFor()
  step('signed out')
})
