// The Windows app on a real Windows PC: install it, set it up, try to get out of the lock, sell time
// from an iPad, play, leave, update and remove. For GitHub's machines, because it installs the app and
// takes the screen. Run it with `node e2e/windows.mjs <installer.exe>` after `npm run tauri build`.
import assert from 'node:assert/strict'
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import { join } from 'node:path'
import { stripVTControlCharacters } from 'node:util'
import { chromium, webkit } from 'playwright-core'

const root = join(import.meta.dirname, '..')
const app = join(process.env.ProgramFiles, 'PC Bang', 'pcbang.exe')
const edge = join(process.env['ProgramFiles(x86)'], 'Microsoft', 'Edge', 'Application', 'msedge.exe')
const system = (program) => join(process.env.SystemRoot, 'System32', program)
const log = () => {
  const file = join(process.env.APPDATA, 'app.pcbang.shell', 'server.log')
  return existsSync(file) ? readFileSync(file, 'utf8').slice(-1500) : 'no log'
}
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

const helper = (...args) => JSON.parse(execFileSync('python', [join(import.meta.dirname, 'windows.py'), ...args], { encoding: 'utf8' }))
const look = () => helper('look')
const press = (...keys) => helper('press', ...keys)
const shows = (title) => look().windows.some((w) => title.test(w.title))
/** Its title is no help, because the browser that plays the iPad has the same one. */
const appWindow = (state) => state.windows.find((w) => w.kind === 'Tauri Window')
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

/** Windows are listed from the front to the back. */
const taskbarIsHidden = () => until('the taskbar is behind the lock', () => {
  const kinds = look().windows.map((w) => w.kind)
  return kinds.indexOf('Tauri Window') < kinds.indexOf('Shell_TrayWnd')
}, 3)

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

const ours = () => helper('programs')
const server = () => ours().find((p) => p.path.endsWith('python.exe'))
const end = (id) => spawnSync('taskkill', ['/pid', String(id), '/f'])

/** Starts the app without administrator rights, as on any PC, and returns its page. */
async function start() {
  spawnSync('runas', ['/trustlevel:0x20000', `"${app}"`])
  const view = await until('the app shows a page', () => chromium.connectOverCDP('http://127.0.0.1:9222'), 40)
  const page = await until('a page in the app', () => view.contexts()[0]?.pages()[0])
  page.setDefaultTimeout(15_000)
  return page
}

/** For one user if they set the app up themselves, for everyone if an administrator did. */
function startsWithWindows() {
  const runs = ['HKCU', 'HKLM'].map((where) => spawnSync('reg', ['query', `${where}\\Software\\Microsoft\\Windows\\CurrentVersion\\Run`], { encoding: 'utf8' }).stdout)
  return /pcbang\.exe/i.test(runs.join())
}

const PASSWORD = '4821'
let ipad, page
try {
  const before = press('win+r')
  press('esc')
  step(`without the app, Win+R brings up: ${describe(before)}`)

  assert.equal(spawnSync(process.argv[2], ['/S']).status, 0)
  assert.ok(existsSync(app), 'installed')
  const rule = () => spawnSync('netsh', ['advfirewall', 'firewall', 'show', 'rule', 'name=PC Bang', 'verbose'], { encoding: 'utf8' }).stdout
  await check('the firewall', () => assert.match(rule(), /LocalSubnet[^]*8787[^]*PC Bang\\server\\python\.exe[^]*Allow/))
  // Lets this script look into the app.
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

  await page.locator('input[type=password]').fill(PASSWORD)
  const clicked = Date.now()
  await page.getByRole('button', { name: 'Save and lock this PC' }).click()
  await page.getByText('This seat is free').waitFor({ timeout: 90_000 })
  const took = Math.round((Date.now() - clicked) / 1000)
  await until('the lock covers the screen', () => (locks(look(), 'locking'), true))
  await check('the taskbar', taskbarIsHidden)
  const address = await until('the lock screen says where the counter is', async () => (await page.locator('.notices').textContent()).match(/http:\S+:8787/)?.[0])
  assert.ok(!address.includes('127.0.0.1'), address)
  step(`set up in ${took} s and locked: ${describe(look())}. The server is ${server().path}`)

  ipad = existsSync(webkit.executablePath()) ? await webkit.launch() : await chromium.launch({ channel: 'msedge' })
  const counter = await (await ipad.newContext({ viewport: { width: 1180, height: 796 }, hasTouch: true, isMobile: true, locale: 'en-US' })).newPage()
  counter.setDefaultTimeout(15_000)
  await counter.goto(address)
  await counter.locator('input[type=password]').fill(PASSWORD)
  await counter.keyboard.press('Enter')
  const slip = counter.locator('.seat')
  await slip.getByText('Ready').waitFor() // the real seat comes up by itself
  const others = await counter.locator('.tile.on').count()
  await check('the other seats', () => assert.ok(others > 8 && others < 35, `${others} in use`))
  step(`the iPad opened the counter at the address on the lock screen. ${others} made-up customers`)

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
  await check('the taskbar after that', taskbarIsHidden)
  step('opened other things over the lock')

  await slip.getByRole('button', { name: /1 h/ }).tap()
  await slip.getByRole('button', { name: 'Card' }).tap()
  await page.locator('.signs .board').first().waitFor()
  await pause(500)
  const home = look()
  await check('the home screen', () => assert.ok(home.front.program === 'pcbang.exe' && !home.front.on_top, describe(home)))
  await check('keys at the home screen', () => assert.notEqual(press('win+r').front.program, 'pcbang.exe'))
  step(`an hour sold on the iPad opened the PC: ${describe(home)}. Back from another window: ${describe(press('esc'))}`)

  await page.getByRole('button', { name: 'Use the desktop' }).click()
  await page.locator('.dock').waitFor()
  await check('the desktop', () => until('only the strip is left', () => {
    const { front, windows } = look()
    return appWindow({ windows }).at[2] < 400 && front.program !== 'pcbang.exe'
  }, 5))
  const desktop = look()
  await page.getByRole('button', { name: 'Open the home screen' }).click()
  await page.locator('.signs .board').first().waitFor()
  step(`the desktop can be used while time runs: in front is ${describe(desktop)}`)

  const games = [['StarCraft', /Character Map/], ['League of Legends', /About Windows/], ['Web browser', /InPrivate/]]
  for (const [name, title] of games) {
    await click(page.locator('.board').filter({ hasText: new RegExp(name.replaceAll(' ', '\\s'), 'i') }))
    await until(`${title} opens`, () => shows(title))
    await page.locator('.dock').waitFor()
    await pause(700)
    const playing = look()
    await check(`the keyboard in ${title}`, () => assert.match(playing.front.title, title))
    const strip = appWindow(playing)
    await check('the strip', () => assert.ok(strip.on_top && strip.at[2] < 400 && strip.at[3] < 120, JSON.stringify(strip)))
    if (name === 'StarCraft') {
      const [x, y, width, height] = strip.at
      const [fromX, fromY] = [x + Math.round(width * 0.45), y + Math.round(height / 2)]
      const after = helper('drag', String(fromX), String(fromY), String(fromX - 300), String(fromY + 200))
      const moved = appWindow(after)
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

  end(server().id)
  await page.getByText('No connection to the counter').waitFor()
  await check('the lock without a server', () => locks(press('win'), 'the server crashed'))
  await page.getByText('No connection to the counter').waitFor({ state: 'detached', timeout: 40_000 })
  await slip.getByText('Ready').waitFor()
  step('the server crashed and came back, and so did the seat and the iPad')

  await page.getByRole('button', { name: 'Staff' }).click()
  await page.locator('dialog input').fill(PASSWORD)
  await page.getByRole('button', { name: 'Unlock' }).click()
  await page.getByRole('button', { name: 'Exit to Windows' }).click()
  await check('leaving', () => until('the app and its server have ended', () => !ours().length, 10))
  await check('keys after leaving', () => assert.notEqual(press('win+r').front.program, 'pcbang.exe'))
  press('esc')
  await check('Windows starts without the app', () => assert.ok(!startsWithWindows()))
  step('left with the counter password. Nothing runs any more, and nothing starts with Windows')

  page = await start()
  await page.getByText('This seat is free').waitFor({ timeout: 40_000 })
  await check('starting again', () => until('locked from the start', () => (locks(look(), 'starting again'), true)))
  await counter.locator('header dl').getByText('₩1,500').waitFor()
  step('started again: locked at once, and the iPad is back by itself with the sales from before')

  assert.equal(spawnSync(process.argv[2], ['/S']).status, 0)
  await check('updating', () => until('the old one has ended', () => !ours().length, 10))
  step('installed again over the running app')

  // Something else sits on the port, so the server cannot start.
  const taken = createServer().listen(8787, '0.0.0.0')
  page = await start()
  await page.getByRole('button', { name: 'Staff' }).waitFor()
  await check('starting without a server', () => until('locked', () => (locks(look(), 'starting without a server'), true)))
  await page.getByRole('button', { name: 'Staff' }).click()
  await page.locator('input[type=password]').fill('1111')
  await page.getByRole('button', { name: 'Unlock' }).click()
  await page.getByText('Wrong password').waitFor()
  await page.locator('input[type=password]').fill(PASSWORD)
  await page.getByRole('button', { name: 'Unlock' }).click()
  await page.getByText('Set up this PC').waitFor()
  await pause(500)
  await check('the window for setting up', () => assert.equal(appWindow(look()).on_top, false))
  helper('close')
  await check('closing that window', () => until('the app has ended', () => !ours().length, 10))
  step('without a server the password still opens the lock, and the window can be closed')

  page = await start()
  await page.getByRole('button', { name: 'Staff' }).click()
  await page.locator('input[type=password]').fill(PASSWORD)
  await page.getByRole('button', { name: 'Unlock' }).click()
  await page.getByText('Set up this PC').waitFor()
  await page.locator('input[type=password]').fill('new password')
  await page.locator('input[type=checkbox]').check()
  await page.getByRole('button', { name: 'Save and lock this PC' }).click()
  await page.getByText('The first time can take a minute').waitFor()
  taken.close()
  await page.getByText('This seat is free').waitFor({ timeout: 40_000 })
  await counter.locator('input[type=password]').fill('new password')
  await counter.keyboard.press('Enter')
  await slip.getByText('Ready').waitFor()
  await check('starting with Windows', () => assert.ok(startsWithWindows()))
  step('the port is free: locked, with a new password, and from now on it starts with Windows')

  spawnSync(join(app, '..', 'uninstall.exe'), ['/S'])
  await check('removing', () => until('its folder is gone', () => !existsSync(join(app, '..')) && !ours().length, 30))
  await check('the firewall after removing', () => until('the rule is gone', () => !/8787/.test(rule())))
  await check('Windows after removing', () => until('nothing starts with Windows', () => !startsWithWindows()))
  step('removed')
} catch (e) {
  let state = ''
  try {
    state = JSON.stringify(look())
  } catch {}
  said.push(`FAILED ${stripVTControlCharacters(e.stack)}\nscreen: ${state}\npage: ${await page?.evaluate(() => `${location} ${document.body.innerText}`).catch((x) => x.message)}\nserver: ${log()}`)
  console.log(said.at(-1))
  process.exitCode = 1
}
for (const program of ours()) end(program.id)
await ipad?.close()
if (process.env.GITHUB_ACTIONS) {
  // Shown on the page of the run, which cuts long texts off.
  for (const part of said.join('\n').match(/[^]{1,3000}/g)) {
    console.log(`::${process.exitCode ? 'error' : 'notice'}::${part.replaceAll('%', '%25').replaceAll('\r', '').replaceAll('\n', '%0A')}`)
  }
}
process.exit()
