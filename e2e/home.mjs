// One evening at home, through the real screens and the real server: the PC that runs the server, another one that
// joins it, and an iPad that watches both. This script plays the Windows app: it tells the server how the PCs are
// doing and notes what the pages ask for. Run it with `npm run story` after `npm run build`.
import assert from 'node:assert/strict'
import { request } from 'node:http'
import { perform, step } from './stage.mjs'

const port = 8795
const OVERWATCH = { id: 'overwatch', name: '' }
const HADES = { id: 'steam-1145350', name: 'Hades II' }

/** What runs in the page before anything else: the functions of the app. */
function app(programs) {
  globalThis.isTauri = true
  globalThis.calls = []
  globalThis.__TAURI_INTERNALS__ = {
    invoke: async (name, args) => {
      calls.push([name, args])
      return name === 'installed' ? programs : name === 'about' ? { host: true, at: '', autostart: true } : undefined
    },
  }
}
const PROGRAMS = [{ ...OVERWATCH, game: true }, { ...HADES, game: true }, { id: 'discord', name: '', game: false }]

class Pc {
  now = { idle: 0, level: 6, games: [], closing: null, cpu: 24, memory: 41, battery: null, plugged: null, delay: 8 }
  events = []
  told = {} // what the server answered last

  /** `host`: the name in the address. The server takes whoever comes as 127.0.0.1 for the PC that it runs on. */
  constructor(name, host, key) {
    this.headers = { host: `${host}:${port}`, 'content-type': 'application/json', ...(key && { cookie: `pcbang_seat=${key}` }) }
    this.hello = { name, version: '0.4.0', up: 5400, crashes: [] }
  }

  post(path, body) {
    return new Promise((done, failed) => {
      const sent = request({ host: '127.0.0.1', port, path: `/api/seat/${path}`, method: 'POST', headers: this.headers }, (reply) => {
        let text = ''
        reply.on('data', (d) => (text += d)).on('end', () => (reply.statusCode === 200 ? done(JSON.parse(text)) : failed(new Error(`${path}: ${reply.statusCode} ${text}`))))
      })
      sent.on('error', failed)
      sent.end(JSON.stringify(body))
    })
  }

  async pulse() {
    const { events, hello } = this
    ;[this.events, this.hello] = [[], null]
    this.told = await this.post('pulse', { ...this.now, events, hello })
  }

  start() {
    this.beat = setInterval(() => this.pulse().catch(() => {}), 500)
    return this.pulse()
  }
  stop = () => clearInterval(this.beat)
}

await perform(port, ['--seat', '7'], async ({ open, until, server }) => {
  const size = { viewport: { width: 1366, height: 689 }, script: { run: app, with: PROGRAMS } }
  const asked = (page, name) => page.evaluate((name) => calls.filter((c) => c[0] === name).map((c) => c[1]), name)
  const typeCode = async (page, code) => {
    await page.getByLabel('Code', { exact: true }).fill(code)
    await page.keyboard.press('Enter')
  }

  const desktop = new Pc('DESKTOP', '127.0.0.1')
  await desktop.start()
  const seven = await open(`http://127.0.0.1:${port}/seat`, size)
  await seven.getByText('This seat is free').waitFor()
  const pin = (await seven.locator('dl.counter dd').last().textContent()).trim()
  assert.match(pin, /^\d{6}$/)
  await seven.getByRole('button', { name: 'Discord' }).click()
  assert.deepEqual(await asked(seven, 'launch'), [{ game: 'discord' }])
  assert.equal(await seven.getByRole('button', { name: 'Overwatch' }).count(), 0)
  await seven.getByRole('button', { name: 'This PC' }).click()
  await seven.getByRole('button', { name: 'Join another PC' }).click()
  await until('it is asked for', async () => (await asked(seven, 'choose')).length === 1)
  await seven.keyboard.press('Escape')
  step('without a code: other programs open, games are not even offered, and this PC can join another one')

  const ipad = await open(`http://127.0.0.1:${port}/counter`, { viewport: { width: 1180, height: 796 }, hasTouch: true, isMobile: true })
  const tab = (name) => ipad.locator('nav').getByRole('button', { name })
  const watch = (seat) => ipad.locator(`section[aria-label="Seat ${seat}"]`)
  const history = ipad.locator('.day ol')
  const slip = ipad.locator('.seat')
  await ipad.getByLabel('PIN').fill(pin)
  await ipad.keyboard.press('Enter')
  await watch(7).getByRole('heading', { name: 'At the PC' }).waitFor()
  await watch(7).getByText('24%').waitFor()
  await seven.locator('dl.counter').waitFor({ state: 'detached' })
  step('the iPad opens on the monitor, and the PIN is gone from the PC')

  const key = 'k'.repeat(64)
  const laptop = new Pc('LAPTOP', 'laptop.test', key)
  const knock = (again = false) => laptop.post('knock', { key, name: 'LAPTOP', again })
  await assert.rejects(laptop.pulse(), /401/)
  assert.deepEqual(await knock(), { seat: null, declined: false })
  await ipad.getByText('LAPTOP would like to be a seat').first().waitFor()
  await ipad.getByRole('button', { name: 'No', exact: true }).tap()
  await ipad.locator('.which').waitFor({ state: 'detached' })
  assert.ok((await knock()).declined)
  await knock(true)
  assert.equal(await ipad.locator('.which select').inputValue(), '8')
  await ipad.locator('.which select').selectOption('12')
  await ipad.getByRole('button', { name: 'Let it in' }).tap()
  await until('the yes arrives', async () => (await knock()).seat === 12)
  await laptop.start()
  const twelve = await open(`http://laptop.test:${port}/seat?key=${key}`, size)
  await twelve.getByText('This seat is free').waitFor()
  assert.equal(await twelve.locator('.plate').getAttribute('aria-label'), 'Seat 12')
  assert.ok(!twelve.url().includes('key'), 'the key is gone from the address')
  assert.equal(await twelve.locator('dl.counter').count(), 0)
  await watch(12).getByText('LAPTOP').waitFor()
  step('another PC asked twice, was let in as seat 12 and sees no PIN')

  desktop.events.push({ kind: 'stopped', ...OVERWATCH, why: 'no_code' })
  await seven.evaluate((detail) => dispatchEvent(new CustomEvent('gate', { detail })), { kind: 'stopped', ...OVERWATCH, why: 'no_code' })
  await seven.getByRole('heading', { name: 'Overwatch opens here, with a code' }).waitFor()
  await ipad.getByText('Seat 7 opened Overwatch without a code. It was closed').waitFor()
  await history.getByText('Overwatch was closed: nobody had signed in').waitFor()
  assert.deepEqual([desktop.told.through, desktop.told.session], [true, null])
  step('a game was opened without a code: the PC says where it opens, and the iPad hears of it')

  /** Sells an hour from the monitor and returns the code on the label. */
  const sell = async (seat) => {
    await tab('Monitor').tap()
    await watch(seat).getByRole('button', { name: 'Sell time' }).tap()
    await slip.getByRole('button', { name: /1 h/ }).tap()
    await slip.getByRole('button', { name: 'Card' }).tap()
    return (await slip.getByRole('img', { name: new RegExp(`^Seat ${seat}, Code \\d{4}, 1 h$`) }).getAttribute('aria-label')).match(/\d{4}/)[0]
  }
  const [first, second] = [await sell(7), await sell(12)]
  if (first !== second) {
    await typeCode(twelve, first)
    await twelve.getByText('This code does not work').waitFor()
  }
  await typeCode(seven, first)
  await typeCode(twelve, second)
  await seven.locator('.board', { hasText: 'Hades' }).waitFor()
  await seven.getByRole('button', { name: 'Open Overwatch' }).click() // what they wanted to begin with
  await seven.locator('.dock').waitFor()
  assert.deepEqual((await asked(seven, 'launch')).at(-1), { game: 'overwatch' })
  await until('the app hears that games may open', () => desktop.told.session && laptop.told.session)
  desktop.now = { ...desktop.now, level: 9, games: [{ ...OVERWATCH, open: 4 }] }
  laptop.now = { ...laptop.now, level: 3, games: [{ ...HADES, open: 9 }] }
  await tab('Floor').tap()
  await ipad.locator('.tile[aria-label="Seat 7"]').getByText('Overwatch').waitFor()
  await tab('Monitor').tap()
  await watch(7).getByRole('heading', { name: 'Playing Overwatch' }).waitFor()
  await watch(12).getByRole('heading', { name: 'Playing Hades II' }).waitFor()
  await history.getByText('Overwatch, still open').waitFor()
  await ipad.locator('.day .band.game').nth(1).waitFor({ state: 'attached' })
  step('an hour for each, with a code that only works at its seat. The iPad sees who plays what')

  await seven.getByRole('button', { name: 'Open the home screen' }).click()
  await seven.evaluate(() => (calls.length = 0))
  await seven.getByRole('button', { name: 'Back to game' }).click()
  await until('it leads to the game', async () => (await asked(seven, 'back')).length === 1)
  assert.deepEqual(await seven.evaluate(() => [calls[0], calls.at(-1)[0]]), [['set_mode', { mode: 'strip' }], 'back'])
  await seven.locator('.dock').waitFor()
  step('from the home screen back to the game: first the strip, and then the game gets the keyboard')

  await watch(7).getByRole('button', { name: 'Dinner is ready' }).tap()
  await seven.getByText('Counter: Dinner is ready').waitFor()
  await watch(12).getByLabel('Say something at seat 12').fill('Five more minutes')
  await ipad.keyboard.press('Enter')
  await twelve.getByText('Counter: Five more minutes').waitFor()
  assert.equal(await seven.getByText('Five more minutes').count(), 0)
  await twelve.getByRole('button', { name: 'Call staff' }).click()
  await ipad.locator('.tasks').getByText('Staff called').waitFor()
  await ipad.locator('.tasks').getByRole('button', { name: 'Reply' }).tap()
  assert.ok(await slip.getByPlaceholder('Message').evaluate((field) => field === document.activeElement), 'ready to write')
  await slip.getByPlaceholder('Message').fill('On my way')
  await ipad.keyboard.press('Enter')
  await twelve.getByText('Counter: On my way').waitFor()
  await tab('Monitor').tap()
  step('the iPad says something at one seat or the other, and answers a call')

  await ipad.getByRole('switch', { name: /Games only through PC Bang/ }).tap()
  await until('the rule is off', () => desktop.told.through === false && laptop.told.through === false)
  await ipad.getByRole('switch', { name: /Games only through PC Bang/ }).tap()
  await until('the rule is on', () => desktop.told.through && laptop.told.through)
  await ipad.getByLabel('Mouse and keyboard have been still for').selectOption('5')
  laptop.now = { ...laptop.now, idle: 298, level: 0, games: [] }
  await new Promise((r) => setTimeout(r, 1700)) // the server looks once a second whether a time has just passed
  laptop.now.idle = 302
  await ipad.getByText('Seat 12 has been quiet for 5 minutes').waitFor()
  await watch(12).getByRole('heading', { name: 'Quiet' }).waitFor()
  laptop.now = { ...laptop.now, idle: 0, level: 5 }
  await watch(12).getByRole('heading', { name: 'At the PC' }).waitFor()
  step('the rules reach both PCs, and the iPad rings when nobody moves')

  desktop.hello = { name: 'DESKTOP', version: '0.4.0', up: 60, crashes: [{ at: Math.floor(Date.now() / 1000) - 90, code: 0x133, driver: 'rt640x64.sys' }] }
  await ipad.getByText('Seat 7 is back after a blue screen').waitFor()
  await ipad.getByRole('heading', { name: 'DPC_WATCHDOG_VIOLATION' }).waitFor()
  await ipad.getByText('The report names rt640x64.sys').waitFor()
  step('a blue screen shows its name, the driver and what to do')

  await seven.evaluate(() => dispatchEvent(new Event('wanted')))
  await seven.getByRole('button', { name: 'This PC' }).click()
  await seven.locator('dialog').getByText('What the counter sees right now').waitFor()
  await seven.keyboard.press('Escape')
  await seven.evaluate(() => dispatchEvent(new Event('closing')))
  await seven.getByRole('heading', { name: 'PC Bang stays on' }).waitFor()
  assert.equal((await asked(seven, 'hide')).length, 0)
  await seven.getByRole('button', { name: 'Got it' }).click()
  await seven.evaluate(() => dispatchEvent(new Event('closing')))
  await until('the window goes away', async () => (await asked(seven, 'hide')).length === 2)
  assert.equal(await seven.locator('dialog').count(), 0)
  step('closing the window: explained once, and from then on it just goes away')

  await tab('Floor').tap()
  await ipad.locator('.tile[aria-label="Seat 12"]').tap()
  await slip.getByRole('button', { name: 'End session' }).tap()
  await ipad.locator('dialog').getByRole('button', { name: 'End session' }).tap()
  await twelve.getByText('This seat is free').waitFor()
  await until('games may no longer open there', () => laptop.told.session === null)
  await slip.getByRole('button', { name: 'Remove PC' }).tap()
  await ipad.locator('dialog').getByRole('button', { name: 'Remove PC' }).tap()
  await until('the PC is no longer a seat', async () => (await knock()).declined)
  laptop.stop()
  await assert.rejects(laptop.pulse(), /401/)
  await tab('Monitor').tap()
  await watch(12).waitFor({ state: 'detached' })
  step('the other PC was removed again, and has to be asked before it can come back')

  /** The page loses its line for a moment, and gets this one from the server when it looks for a newer version. */
  const lineBack = async (newest) => {
    await ipad.route('**/counter', (route) => (newest && route.request().resourceType() !== 'document' ? route.fulfill({ contentType: 'text/html', body: newest }) : route.continue()))
    await Promise.all([ipad.waitForResponse('**/counter').then((reply) => reply.finished()), ipad.evaluate(() => dispatchEvent(new Event('online')))])
  }
  await ipad.evaluate(() => (globalThis.old = true))
  await lineBack()
  await new Promise((done) => setTimeout(done, 300))
  assert.ok(await ipad.evaluate(() => globalThis.old))
  await Promise.all([ipad.waitForEvent('load'), lineBack('<script type="module" src="/assets/newer.js"></script>')])
  assert.ok(!(await ipad.evaluate(() => globalThis.old)))
  await watch(7).getByRole('heading', { name: 'Playing Overwatch' }).waitFor()
  step('the PC got a newer version meanwhile: the page on the iPad loads itself again')

  desktop.stop()
  await desktop.post('bye', { why: 'closed' })
  await watch(7).getByRole('heading', { name: 'PC Bang is closed' }).waitFor()
  server.kill('SIGTERM')
  await ipad.getByText('PC Bang was closed on the PC. This page is back as soon as it opens again').waitFor()
  await seven.getByText('No connection to the counter').waitFor()
  step('PC Bang was closed on the PC: the iPad knows why it lost the line')
})
