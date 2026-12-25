// The Windows app on a real Windows PC: install it, make the PC a seat, try to get out of the lock,
// sell time from an iPad, play, and leave. For GitHub's machines, because it installs the app and
// takes the screen. Run it with `node e2e/windows.mjs <installer.exe>` after `npm run tauri build`.
import assert from 'node:assert/strict'
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { stripVTControlCharacters } from 'node:util'
import { chromium, webkit } from 'playwright-core'

const root = join(import.meta.dirname, '..')
const python = join(root, 'server', '.venv', 'Scripts', 'python.exe')
const app = join(process.env.ProgramFiles, 'PC Bang', 'pcbang.exe')
const edge = join(process.env['ProgramFiles(x86)'], 'Microsoft', 'Edge', 'Application', 'msedge.exe')
const system = (program) => join(process.env.SystemRoot, 'System32', program)
const data = join(mkdtempSync(join(tmpdir(), 'pcbang-')), 'pcbang.db')
const said = []
const step = (text) => (said.push(text), console.log(`  ${text}`))
const pause = (ms) => new Promise((done) => setTimeout(done, ms))

async function until(what, test, seconds = 15) {
  let last
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await pause(100)) {
    try {
      const value = await test()
      if (value) return value
    } catch (e) {
      last = e
    }
  }
  throw new Error(`waited ${seconds} s: ${what}. ${last?.message ?? ''}`)
}

const helper = (...args) => JSON.parse(execFileSync(python, [join(import.meta.dirname, 'windows.py'), ...args], { encoding: 'utf8' }))
const look = () => helper('look')
const press = (...keys) => helper('press', ...keys)
const shows = (title) => look().windows.some((w) => title.test(w.title))
const describe = ({ front, screen }) => `${front.program || 'nothing'} "${front.title}" (${front.kind}) at ${front.at}${front.on_top ? ', on top' : ''}, screen ${screen}`

/** A click of the real mouse, which Windows counts as a person using the program. */
async function click(locator) {
  await locator.scrollIntoViewIfNeeded()
  const { x, y, width, height } = await locator.boundingBox()
  return helper('click', String(Math.round(x + width / 2)), String(Math.round(y + height / 2)))
}

function locks(state, after) {
  const { front, screen } = state
  assert.ok(front.program === 'pcbang.exe' && front.on_top && String(front.at) === `0,0,${screen}`, `after ${after}, in front is ${describe(state)}`)
}

/** Notes a problem and goes on, so that one run finds them all. */
async function check(what, test) {
  try {
    await test()
  } catch (e) {
    said.push(`PROBLEM with ${what}: ${stripVTControlCharacters(e.message)}`)
    console.log(said.at(-1))
    process.exitCode = 1
  }
}

let server, log = ''
function serve() {
  server = spawn('cmd', ['/d', '/c', join(root, 'start-server.bat'), '--data', data], { cwd: tmpdir() })
  for (const out of [server.stdout, server.stderr]) out.on('data', (d) => (log += d))
}
const stop = (pid) => spawnSync('taskkill', ['/pid', String(pid), '/t', '/f'])
const answers = () => fetch('http://127.0.0.1:8787/api/ping').then((r) => r.ok)

let running
async function start() {
  running = spawn(app)
  const view = await until('the app shows a page', () => chromium.connectOverCDP('http://127.0.0.1:9222'), 40)
  const page = await until('a page in the app', () => view.contexts()[0]?.pages()[0])
  page.setDefaultTimeout(15_000)
  return page
}

let ipad, page
try {
  serve()
  const password = (await until('the server starts from start-server.bat', () => log.match(/password is\s+(\S+)/), 120))[1]
  await until('the server answers', answers)
  step('start-server.bat set itself up and the server answers')

  const before = press('win+r')
  press('esc')
  step(`without the app, Win+R brings up: ${describe(before)}`)

  assert.equal(spawnSync(process.argv[2], ['/S']).status, 0)
  assert.ok(existsSync(app), 'installed')
  // Lets this script look into the app. Windows ignores the environment variable for it when the app runs as administrator.
  execFileSync('reg', ['add', 'HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments', '/v', 'pcbang.exe', '/d', '--remote-debugging-port=9222', '/f'])
  const own = join(process.env.ProgramData, 'PC Bang')
  mkdirSync(own, { recursive: true })
  const browser = JSON.parse(readFileSync(join(root, 'src-tauri', 'games.json'), 'utf8')).find((g) => g.id === 'browser')
  writeFileSync(join(own, 'games.json'), JSON.stringify([
    { id: 'starcraft', path: '%SystemRoot%\\System32\\charmap.exe' }, // a game that opens at once
    { id: 'lol', path: '%SystemRoot%\\System32\\cmd.exe', args: '/c start winver.exe' }, // a launcher that ends after it has started the game
    { ...browser, args: `${browser.args} --do-not-de-elevate` }, // as an administrator, Edge would start itself again without the rights
  ]))
  spawn(edge, ['--no-startup-window', '--do-not-de-elevate']) // Edge waits in the background on most PCs
  page = await start()
  await page.getByText('Set up this PC').waitFor()
  await pause(500)
  step(`installed and started: ${describe(look())}`)

  await page.getByPlaceholder('192.168.0.10:8787').fill('localhost:8787')
  await page.locator('input[type=password]').fill('4821')
  await page.getByRole('button', { name: 'Save and connect' }).click()
  await page.getByText('Which seat is this?').waitFor()
  await until('the lock covers the screen', () => (locks(look(), 'locking'), true))
  step(`set up as a seat with localhost as the address, and locked: ${describe(look())}`)

  ipad = existsSync(webkit.executablePath()) ? await webkit.launch() : await chromium.launch({ channel: 'msedge' })
  const counter = await (await ipad.newContext({ viewport: { width: 1180, height: 796 }, hasTouch: true, isMobile: true, locale: 'en-US' })).newPage()
  counter.setDefaultTimeout(15_000)
  await counter.goto('http://127.0.0.1:8787')
  await counter.locator('input[type=password]').fill(password)
  await counter.keyboard.press('Enter')
  const slip = counter.locator('.seat')
  await counter.locator('.tile[aria-label="Seat 1"]').tap()
  await slip.getByRole('button', { name: 'Pair PC' }).tap()
  const code = (await slip.locator('.code').textContent()).trim()
  await page.getByPlaceholder('Seat number').fill('1')
  await page.getByPlaceholder('Code').fill(code)
  await page.getByRole('button', { name: 'Pair' }).click()
  await page.getByText('This seat is free').waitFor()
  await slip.getByText('Ready').waitFor()
  step('paired with a code from the iPad, which now shows the seat as ready')

  press('m', 'i', 'n', 'a')
  await check('typing', async () => assert.equal(await page.evaluate(() => document.activeElement.value), 'mina'))
  for (const keys of ['win', 'win+r', 'win+d', 'win+tab', 'win+a', 'alt+tab', 'alt+esc', 'alt+f4', 'alt+space', 'ctrl+esc', 'ctrl+shift+esc']) {
    await check(keys, async () => {
      const state = press(keys)
      if (state.front.program === 'pcbang.exe') return locks(state, keys)
      const back = await until('the lock is in front again', () => (locks(look(), keys), true), 3).then(() => 'came back', () => 'did not come back')
      if (back !== 'came back') press('esc')
      throw new Error(`in front was ${describe(state)}. The lock ${back} by itself`)
    })
  }
  step('typed at the lock screen and tried the keys that lead out')

  // Things that come up without a key: other programs, and what swipes on a touchpad open.
  for (const [what, open] of [
    ['another program', () => spawn(system('charmap.exe'))],
    ['the Start menu', () => said.push(`   opened: ${describe(helper('menu'))}`)],
    ['the overview of all windows', () => said.push(`   swiped: ${describe(helper('swipe'))}`)],
    ['the Settings app', () => spawn(join(process.env.SystemRoot, 'explorer.exe'), ['ms-settings:'])],
  ]) {
    await check(what, async () => {
      open()
      const seen = new Set()
      for (const end = Date.now() + 5000; Date.now() < end; await pause(50)) seen.add(describe(look()))
      said.push(`   ${what}, 5 s: ${[...seen].join(' > ')}`)
      await until('the lock is in front', () => (locks(look(), what), true), 1)
    })
  }
  spawnSync('taskkill', ['/im', 'charmap.exe', '/f'])
  spawnSync('taskkill', ['/im', 'SystemSettings.exe', '/f'])
  step('opened other things over the lock')

  await slip.getByRole('button', { name: /1 h/ }).tap()
  await slip.getByRole('button', { name: 'Card' }).tap()
  await page.locator('.signs .board').first().waitFor()
  await pause(500)
  const home = look()
  await check('the home screen', () => assert.ok(home.front.program === 'pcbang.exe' && !home.front.on_top, describe(home)))
  await check('keys at the home screen', () => assert.notEqual(press('win+r').front.program, 'pcbang.exe'))
  step(`an hour sold on the iPad opened the PC: ${describe(home)}. Back from another window: ${describe(press('esc'))}`)

  const games = [['StarCraft', /Character Map/], ['League of Legends', /About Windows/], ['Web browser', /InPrivate/]]
  for (const [name, title] of games) {
    await click(page.locator('.board').filter({ hasText: new RegExp(name.replaceAll(' ', '\\s'), 'i') }))
    await until(`${title} opens`, () => shows(title))
    await page.locator('.dock').waitFor()
    await pause(700)
    const playing = look()
    await check(`the keyboard in ${title}`, () => assert.match(playing.front.title, title))
    const strip = playing.windows.find((w) => w.title === 'PC Bang')
    await check('the strip', () => assert.ok(strip.on_top && strip.at[2] < 400 && strip.at[3] < 120, JSON.stringify(strip)))
    if (name === 'StarCraft') {
      const [x, y, width, height] = strip.at
      const [fromX, fromY] = [x + Math.round(width * 0.45), y + Math.round(height / 2)]
      const moved = helper('drag', String(fromX), String(fromY), String(fromX - 300), String(fromY + 200)).windows.find((w) => w.title === 'PC Bang')
      await check('moving the strip', () => assert.ok(Math.abs(moved.at[0] - x + 300) < 12 && Math.abs(moved.at[1] - y - 200) < 12, `${strip.at} to ${moved.at}`))
    }
    step(`${name}: ${describe(playing)}. The strip is at ${strip.at}`)
    await page.getByRole('button', { name: 'Open the home screen' }).click()
    await page.locator('.signs .board').first().waitFor()
    await pause(300)
  }

  await slip.getByRole('button', { name: 'End session' }).tap()
  await counter.locator('dialog').getByRole('button', { name: 'End session' }).tap()
  await page.getByText('This seat is free').waitFor()
  await check('locking after a session', () => until('the lock is back', () => (locks(look(), 'the session ended'), true), 5))
  for (const [name, title] of games) await check(`closing ${name}`, () => until('it is closed', () => !shows(title), 5))
  step(`ended on the iPad: ${describe(look())}`)

  stop(server.pid)
  await page.getByText('No connection to the counter').waitFor({ timeout: 40_000 })
  await check('the lock without a server', () => locks(press('win'), 'the server stopped'))
  serve()
  await until('the server answers again', answers, 40)
  await page.getByText('No connection to the counter').waitFor({ state: 'detached' })
  await slip.getByText('Ready').waitFor()
  step('server stopped and started again: seat and iPad are back by themselves')

  await page.getByRole('button', { name: 'Staff' }).click()
  await page.locator('dialog input').fill(password)
  await page.getByRole('button', { name: 'Unlock' }).click()
  const gone = new Promise((done) => running.on('exit', done))
  await page.getByRole('button', { name: 'Exit to Windows' }).click()
  assert.equal(await gone, 0)
  await check('keys after leaving', () => assert.notEqual(press('win+r').front.program, 'pcbang.exe'))
  press('esc')
  // For everyone if an administrator set it up, else for this user.
  const runs = ['HKLM', 'HKCU'].map((where) => spawnSync('reg', ['query', `${where}\\Software\\Microsoft\\Windows\\CurrentVersion\\Run`], { encoding: 'utf8' }).stdout)
  await check('starting with Windows', () => assert.match(runs.join(), /pcbang\.exe/i))
  step(`staff left with the counter password. It starts with Windows: ${runs.join().match(/REG_SZ\s+(.*pcbang.*)/i)?.[1].trim()}`)

  page = await start()
  await page.getByText('This seat is free').waitFor()
  await check('starting again', () => until('locked from the start', () => (locks(look(), 'starting again'), true)))
  step('started again: locked at once, and still paired')
  stop(running.pid)
  await pause(1000)

  stop(server.pid)
  page = await start()
  await page.getByText('Waiting for the counter').waitFor()
  await check('starting without a server', () => until('locked', () => (locks(look(), 'starting without a server'), true)))
  await page.getByRole('button', { name: 'Staff' }).click()
  await page.locator('input[type=password]').fill('1111')
  await page.getByRole('button', { name: 'Unlock' }).click()
  await page.getByText('Wrong PIN').waitFor()
  await page.locator('input[type=password]').fill('4821')
  await page.getByRole('button', { name: 'Unlock' }).click()
  await page.getByText('Set up this PC').waitFor()
  await pause(500)
  await check('the settings', () => assert.equal(look().windows.find((w) => w.title === 'PC Bang').on_top, false))
  step('without a server the PIN opens the settings')
} catch (e) {
  let state = ''
  try {
    state = JSON.stringify(look())
  } catch {}
  said.push(`FAILED ${stripVTControlCharacters(e.stack)}\nscreen: ${state}\npage: ${await page?.evaluate(() => `${location} ${document.body.innerText}`).catch((x) => x.message)}\nserver: ${log.slice(-600).replace(/password is\s+\S+/, '')}`)
  console.log(said.at(-1))
  process.exitCode = 1
}
if (running) stop(running.pid)
if (server) stop(server.pid)
await ipad?.close()
if (process.env.GITHUB_ACTIONS) {
  // Shown on the page of the run, which cuts long texts off.
  for (const part of said.join('\n').match(/[^]{1,3000}/g)) {
    console.log(`::${process.exitCode ? 'error' : 'notice'}::${part.replaceAll('%', '%25').replaceAll('\r', '').replaceAll('\n', '%0A')}`)
  }
}
process.exit()
