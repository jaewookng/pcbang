// The Windows app on a real Windows PC: install it, open the counter on an iPad with the PIN, sell a
// code and type it in, order snacks, find and start games, use other windows meanwhile, close it, update and remove.
// For GitHub's machines, because it installs the app and uses the mouse and the keyboard. Run it with
// `node e2e/windows.mjs <installer.exe>` after `npm run tauri build`.
import assert from 'node:assert/strict'
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { dirname, join } from 'node:path'
import { stripVTControlCharacters } from 'node:util'
import { chromium, webkit } from 'playwright-core'

const app = join(process.env.ProgramFiles, 'PC Bang', 'pcbang.exe')
const charmap = join(process.env.SystemRoot, 'System32', 'charmap.exe')
const log = () => {
  const file = join(process.env.APPDATA, 'app.pcbang.shell', 'server.log')
  return existsSync(file) ? readFileSync(file, 'utf8').slice(-1500) : 'no log'
}
const said = []
const step = (text) => (said.push(text), console.log(`  ${text}`))
const pause = (ms) => new Promise((done) => setTimeout(done, ms))
const stopwatch = (from = Date.now()) => () => Math.round((Date.now() - from) / 100) / 10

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

// ---- what Windows says ----------------------------------------------------------------------

const helper = (...args) => JSON.parse(execFileSync('python', [join(import.meta.dirname, 'windows.py'), ...args.map(String)], { encoding: 'utf8' }))
const look = () => helper('look')
const press = (...keys) => helper('press', ...keys)
/** Edge greets a new user in a window without a title. */
const named = ({ title, program }) => title || program
const shows = (title) => look().windows.some((w) => title.test(named(w)))
/** Its title is no help, because the browser that plays the iPad has the same one. */
const appWindow = (state = look()) => state.windows.find((w) => w.kind === 'Tauri Window')
const describe = ({ front, screen }) =>
  `${front.program || 'nothing'} "${front.title}" (${front.kind}) at ${front.at}${front.maximized ? ', maximized' : ''}${front.on_top ? ', on top' : ''}, screen ${screen}`
/** Waits for a window to be in front, and says which one is if it does not come. */
const front = (what, test, seconds) =>
  until(`${what} is in front`, () => {
    const state = look()
    assert.ok(test(state.front), describe(state))
    return true
  }, seconds)
const inFront = (title, seconds) => front(title, (window) => title.test(named(window)), seconds)
const appInFront = () => front('the app', (window) => window.kind === 'Tauri Window')

const ours = () => helper('programs')
const server = () => ours().find((p) => p.path.endsWith('python.exe'))
const end = (id) => spawnSync('taskkill', ['/pid', String(id), '/f'])
const ended = () => until('the app and its server have ended', () => !ours().length, 10)

/** Without administrator rights, as on any PC. */
const open = () => spawnSync('runas', ['/trustlevel:0x20000', `"${app}"`])

/** Starts the app and returns its page. */
async function start() {
  open()
  const view = await until('the app shows a page', () => chromium.connectOverCDP('http://127.0.0.1:9222'), 40)
  const page = await until('a page in the app', () => view.contexts()[0]?.pages()[0])
  page.setDefaultTimeout(15_000)
  return page
}

const registry = (key, values) => {
  for (const [name, value] of Object.entries(values)) execFileSync('reg', ['add', key, '/v', name, '/d', value, '/f'])
}
const startsWithWindows = () =>
  /pcbang\.exe/i.test(['HKCU', 'HKLM'].map((where) => spawnSync('reg', ['query', `${where}\\Software\\Microsoft\\Windows\\CurrentVersion\\Run`], { encoding: 'utf8' }).stdout).join())

// ---- games ------------------------------------------------------------------------------------

/** Stands in for a launcher and for the game that it opens a second later. The title says what it was told. */
const LAUNCHER = `
using System.Diagnostics;
using System.Windows.Forms;
static class Launcher {
  static void Main(string[] told) {
    string words = string.Join(" ", told);
    if (told.Length > 0 && told[0] != "game") {
      System.Threading.Thread.Sleep(1000);
      Process.Start(Application.ExecutablePath, "game " + words);
    } else {
      string name = System.IO.Path.GetFileName(Application.ExecutablePath);
      Application.Run(new Form { Text = (name + " " + words).Trim(), WindowState = FormWindowState.Maximized });
    }
  }
}`

const standIn = join(process.env.TEMP, 'launcher.exe')

/** Builds it and starts it once: the very first start of a program can take Windows long. Returns the seconds. */
async function buildStandIn() {
  const source = join(process.env.TEMP, 'launcher.cs')
  writeFileSync(source, LAUNCHER)
  execFileSync(join(process.env.SystemRoot, 'Microsoft.NET', 'Framework', 'v4.0.30319', 'csc.exe'), ['/nologo', '/target:winexe', `/out:${standIn}`, source])
  const took = stopwatch()
  spawn(standIn, ['once'])
  await until('the stand-in for games runs', () => shows(/^launcher\.exe game once$/), 90)
  spawnSync('taskkill', ['/im', 'launcher.exe', '/f'])
  return took()
}

const elsewhere = 'C:\\Other games'
const uninstall = 'Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall'

/** Leaves the traces of launchers and games that are installed in unusual places. */
function installGames() {
  const put = (file, text) => {
    mkdirSync(dirname(file), { recursive: true })
    text === undefined ? copyFileSync(standIn, file) : writeFileSync(file, text)
  }
  put(join(elsewhere, 'Steam', 'steam.exe'))
  put(join(elsewhere, 'Steam', 'steamapps', 'libraryfolders.vdf'), `"libraryfolders"\n{\n\t"1"\n\t{\n\t\t"path"\t\t"C:\\\\Other games\\\\Library"\n\t}\n}\n`)
  put(join(elsewhere, 'Library', 'steamapps', 'appmanifest_730.acf'), '')
  registry('HKCU\\Software\\Valve\\Steam', { SteamPath: 'c:/other games/steam' })
  put(join(elsewhere, 'Battle.net', 'Battle.net.exe'))
  registry(`HKLM\\Software\\WOW6432Node\\${uninstall.slice('Software\\'.length)}\\Battle.net`, {
    UninstallString: '"C:\\ProgramData\\Battle.net\\Agent\\Blizzard Uninstaller.exe" --lang=enUS --uid=battle.net --displayname="Battle.net"',
    InstallLocation: join(elsewhere, 'Battle.net'),
  })
  put(join(elsewhere, 'Riot Client', 'RiotClientServices.exe'))
  put(join(process.env.ProgramData, 'Riot Games', 'RiotClientInstalls.json'), JSON.stringify({ rc_default: 'C:/Other games/Riot Client/RiotClientServices.exe' }))
  registry(`HKCU\\${uninstall}\\Riot Game valorant.live`, { InstallLocation: 'C:/Other games/Riot Client' })
  registry(`HKCU\\${uninstall}\\Riot Game league_of_legends.live`, { InstallLocation: 'C:/Other games/removed long ago' })
  put(join(process.env.LOCALAPPDATA, 'Discord', 'Update.exe'))
}
const GAMES = [
  ['VALORANT', /^RiotClientServices\.exe game --launch-product=valorant --launch-patchline=live$/],
  ['Overwatch', /^Battle\.net\.exe game --exec=launch Pro$/],
  ['Counter-Strike 2', /^steam\.exe game -applaunch 730$/],
  ['Steam', /^steam\.exe$/],
  ['Discord', /^Update\.exe game --processStart Discord\.exe$/],
  ['Web browser', /Edge$|^msedge\.exe$/],
]

// ---- the evening --------------------------------------------------------------------------------

let ipad, page

/** A click of the real mouse, which Windows counts as a person using the program. */
async function click(locator) {
  await locator.click({ trial: true }) // only waits until it is in sight and stands still
  const { x, y, width, height } = await locator.boundingBox()
  const [left, top] = appWindow().inside
  return helper('click', Math.round(left + x + width / 2), Math.round(top + y + height / 2))
}
/** The PIN of the counter and its addresses, from the bottom of the sign-in screen. */
async function counterAt() {
  await page.locator('dl.counter dd').nth(1).waitFor()
  const all = await page.locator('dl.counter dd').allTextContents()
  return [all.pop(), ...all]
}
async function typeCode(code) {
  await page.getByLabel('Code', { exact: true }).fill(code)
  await page.keyboard.press('Enter')
}
const button = (name) => page.getByRole('button', { name, exact: true })
const board = (name) => page.locator('.board', { hasText: new RegExp(`^\\s*${name.replaceAll(' ', '\\s')}\\s*$`) })
const boards = async () => (await page.locator('.signs .board').allTextContents()).map((text) => text.trim().replace(/\s+/g, ' '))

/** One like any other: with a title bar, not over the taskbar and not on top of the rest. */
function ordinary(window, screen) {
  assert.ok(!window.on_top && !window.minimized && window.inside[1] - window.at[1] > 20, JSON.stringify(window))
  assert.ok(window.inside[1] + window.inside[3] < screen[1] - 30, `${window.inside} covers the taskbar, screen ${screen}`)
}

/** The page takes a moment to follow its window. */
const fills = async (window) => assert.deepEqual(await page.evaluate(() => [innerWidth, innerHeight]), window.inside.slice(2), 'what the page fills')

async function strip() {
  await page.locator('.dock').waitFor()
  return until('the window is the strip', async () => {
    const window = appWindow()
    assert.ok(window.on_top && !window.maximized && String(window.inside.slice(2)) === '296,80', JSON.stringify(window))
    await fills(window)
    return window
  }, 5)
}

/** From the strip back to the window, which has to be as it was. */
async function home(as) {
  await click(button('Open the home screen'))
  await page.locator('.dock').waitFor({ state: 'detached' })
  await until('the window is as it was', async () => {
    const { front } = look()
    assert.deepEqual([front.kind, front.at, front.maximized, front.on_top], ['Tauri Window', as.at, as.maximized, false])
    await fills(as)
    return true
  }, 5)
}

try {
  const before = press('win+r')
  press('esc')
  step(`without the app, Win+R brings up: ${describe(before)}. The stand-in for games takes ${await buildStandIn()} s the first time`)

  assert.equal(spawnSync(process.argv[2], ['/S']).status, 0)
  assert.ok(existsSync(app), 'installed')
  const rule = () => spawnSync('netsh', ['advfirewall', 'firewall', 'show', 'rule', 'name=PC Bang', 'verbose'], { encoding: 'utf8' }).stdout
  await check('the firewall', () => {
    const text = rule()
    for (const part of ['LocalSubnet', '100.64.0.0/10', '8787', 'PC Bang\\server\\python.exe', 'Allow'])
      assert.ok(text.includes(part), `no ${part} in ${text}`)
  })
  // Lets this script look into the app.
  registry('HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments', { 'pcbang.exe': '--remote-debugging-port=9222' })

  const started = stopwatch()
  page = await start()
  await page.getByText('This seat is free').waitFor({ timeout: 90_000 })
  const took = started()
  const [pin, address, ...others] = await counterAt() // this machine may have a virtual network card, too
  for (const one of [address, ...others]) assert.match(one, /^http:\/\/(?!127\.)[\d.]+:8787$/)
  assert.match(pin, /^\d{6}$/)
  await check('the seat', async () => assert.equal(await page.locator('.plate').getAttribute('aria-label'), 'Seat 7'))
  const first = look()
  await check('the window', () => (assert.ok(first.front.maximized && first.front.kind === 'Tauri Window', describe(first)), ordinary(first.front, first.screen)))
  step(`installed, and seat 7 was there after ${took} s: ${describe(first)}. The server is ${server().path}`)

  ipad = existsSync(webkit.executablePath()) ? await webkit.launch() : await chromium.launch({ channel: 'msedge' })
  const counter = await (await ipad.newContext({ viewport: { width: 1180, height: 796 }, hasTouch: true, isMobile: true, locale: 'en-US' })).newPage()
  counter.setDefaultTimeout(15_000)
  const slip = counter.locator('.seat')
  const rail = counter.locator('.rail')
  const enter = async (what) => {
    await counter.getByLabel('PIN').fill(what)
    await counter.keyboard.press('Enter')
  }
  await counter.goto(address)
  await enter(pin === '123456' ? '654321' : '123456')
  await counter.getByText('The PIN is wrong').waitFor()
  await enter(pin)
  await slip.getByText('Ready').waitFor() // the seat of the app comes up by itself
  assert.equal(await slip.locator('h2').textContent(), '7')
  const crowd = await counter.locator('.tile.on').count()
  await check('the other seats', () => assert.ok(crowd > 8 && crowd < 35, `${crowd} in use`))
  await check('the PIN once the iPad is there', () => page.locator('dl.counter').waitFor({ state: 'detached' }))
  step(`the iPad opened the counter with the PIN, which then left the screen of the PC. ${crowd} made-up customers`)

  // Nobody has signed in yet, and still every way out of the window works.
  await check('Win+R', () => assert.notEqual(press('win+r').front.program, 'pcbang.exe'))
  press('esc')
  spawn(charmap)
  await until('Character Map runs', () => shows(/Character Map/))
  helper('front', 'Character Map')
  await inFront(/Character Map/)
  await pause(3000)
  await check('another program', () => assert.match(look().front.title, /Character Map/))
  await check('Alt+Tab', async () => {
    press('alt+tab')
    await appInFront()
    press('alt+tab')
    await inFront(/Character Map/)
  })
  await check('minimizing', () => assert.ok(appWindow(helper('tell', 'minimize')).minimized))
  open()
  await check('starting it a second time', async () => {
    await appInFront()
    assert.ok(look().front.maximized, describe(look()))
  })
  spawnSync('taskkill', ['/im', 'charmap.exe', '/f'])
  step(`switched to another program and back, minimized it and opened it again: ${describe(look())}`)

  /** Sells an hour on the iPad and returns the code once it is on the label. */
  const sell = async (method) => {
    await slip.getByRole('button', { name: /1 h/ }).tap()
    const [sold] = await Promise.all([counter.waitForResponse(/seats\/7\/guest$/), slip.getByRole('button', { name: method }).tap()])
    const code = (await sold.json()).ticket.slice(1)
    await slip.getByRole('img', { name: `Seat 7, Code ${code}, 1 h` }).waitFor()
    return code
  }
  const opened = await sell('Card')
  await typeCode(opened === '0000' ? '1111' : '0000')
  await page.getByText('This code does not work').waitFor()
  await typeCode(opened)
  await board('Web browser').waitFor()
  await check('a PC without games', async () => assert.deepEqual(await boards(), ['Web browser']))
  installGames()
  await button('Order food').click()
  await check('the menu', async () => {
    const edge = (await page.locator('.side').boundingBox()).x
    for (const kind of await page.locator('.board section').all()) {
      const { x, width } = await kind.boundingBox()
      assert.ok(x + width <= edge, `${await kind.locator('h2').textContent()} is out of sight`)
    }
  })
  await click(page.locator('.dish', { hasText: 'Fries' }))
  await click(page.locator('.dish', { hasText: 'Cola' }))
  await click(button('Send order'))
  await counter.locator('.back').tap() // to the list, which is behind the slip of the seat
  await rail.getByText('Fries').waitFor()
  await rail.getByRole('button', { name: 'Start making' }).tap()
  await page.getByText('Being made').first().waitFor()
  await rail.getByRole('button', { name: 'Served' }).tap()
  await page.getByText('Served').waitFor()
  await rail.getByRole('button', { name: 'Card' }).tap()
  await rail.getByText('Orders, calls and messages').waitFor()
  step(`an hour sold on the iPad and started at the seat with the code ${opened}. Fries and cola ordered, made, served and paid`)

  await button('Games').click()
  await board('Overwatch').waitFor()
  await check('the wall', async () => assert.deepEqual(await boards(), GAMES.map(([name]) => name)))
  const full = appWindow()
  for (const [name, title] of GAMES) {
    const took = stopwatch()
    await click(board(name))
    await inFront(title, 40)
    const playing = look()
    const seconds = took()
    await pause(1000)
    await check(`the keyboard in ${name}`, () => assert.match(named(look().front), title))
    const small = await strip()
    step(`${name} after ${seconds} s: ${describe(playing)}. The strip is at ${small.inside}`)
    if (name === 'VALORANT') {
      const drag = (by, to) => {
        const [x, y, width, height] = appWindow().inside
        const [fromX, fromY] = [x + Math.round(width * 0.45), y + Math.round(height / 2)]
        return appWindow(helper('drag', fromX, fromY, fromX + by, to ?? fromY + 200)).inside
      }
      await check('where the strip is', () => assert.ok(playing.screen[0] - small.inside[0] - 296 < 30 && Math.abs(small.inside[1] - 96) < 12, `${small.inside}`))
      const moved = drag(-300)
      await check('moving the strip', () => assert.ok(Math.abs(moved[0] - small.inside[0] + 300) < 12 && Math.abs(moved[1] - small.inside[1] - 200) < 12, `${small.inside} to ${moved}`))
      drag(0, 0)
      await check('the strip at the top of the screen', strip)
    }
    await check(`going back from ${name}`, () => home(full))
  }
  writeFileSync(join(elsewhere, 'Library', 'steamapps', 'appmanifest_2357570.acf'), '')
  await click(board('Overwatch'))
  await inFront(/^steam\.exe game -applaunch 2357570$/, 40)
  await strip()
  open()
  await check('starting it a second time while it is the strip', async () => {
    await page.locator('.dock').waitFor({ state: 'detached' })
    await appInFront()
    assert.ok(look().front.maximized, describe(look()))
  })
  step('Overwatch comes from Steam if it is there. Starting the app again brings the window back')

  const placed = appWindow(helper('place', 60, 30, 900, 620))
  ordinary(placed, first.screen)
  await until('the page follows', () => fills(placed).then(() => true), 5)
  await click(button('Back to game'))
  await strip()
  await check('a smaller window', () => home(placed))
  await button('Back to game').click()
  await counter.locator('.tile[aria-label="Seat 7"]').tap()
  await slip.getByRole('button', { name: 'End session' }).tap()
  await counter.locator('dialog').getByRole('button', { name: 'End session' }).tap()
  await page.locator('.dock').getByText('This seat is free').waitFor()
  await check('the strip after the session', strip)
  await check('games after the session', () => assert.ok(GAMES.every(([, title]) => shows(title))))
  await check('going back after the session', () => home(placed))
  await page.getByRole('heading', { name: 'This seat is free' }).waitFor()
  await check('the label after the session', () => slip.getByRole('img', { name: new RegExp(`^Seat 7, Code ${opened}, 5\\d min$`) }).waitFor())
  step('the session ended on the iPad. The window stayed where it was, and so did the games. The rest of the hour is on the label')

  end(server().id)
  await page.getByText('No connection to the counter').waitFor()
  await page.getByText('No connection to the counter').waitFor({ state: 'detached', timeout: 40_000 })
  await slip.getByText('Ready').waitFor()
  step('the server crashed and came back, and so did the seat and the iPad')

  const code = await sell('Cash')
  await slip.getByRole('button', { name: 'Start now' }).tap()
  await board('Overwatch').waitFor()
  helper('tell', 'close')
  await ended()
  await check('games after closing', () => assert.ok(GAMES.every(([, title]) => shows(title))))
  await counter.getByText('No connection to the counter').waitFor()
  await check('Windows starts without the app', () => assert.ok(!startsWithWindows()))
  page = await start()
  await page.getByText(`Code 7-${code}`).waitFor({ timeout: 40_000 })
  await counter.locator('header dl').getByText('₩8,500').waitFor() // two hours, fries and cola
  await counter.context().close()
  await button('Step away').click()
  await check('the address and the PIN', async () => assert.deepEqual(await counterAt(), [pin, address, ...others]))
  await typeCode(code)
  await board('Overwatch').waitFor()
  step('closed in the middle of a session. Opened again: the time, the PIN, the iPad and the sales are all there')

  await button('Use the desktop').click()
  await strip()
  assert.equal(spawnSync(process.argv[2], ['/S']).status, 0)
  await check('updating', ended)
  // Or Windows 11 asks in the middle of the screen whether the network may reach this script.
  spawnSync('netsh', ['advfirewall', 'firewall', 'add', 'rule', 'name=Older server', 'dir=in', 'action=allow', `program=${process.execPath}`])
  const taken = createServer((_, reply) => reply.end('{"app":"pcbang","version":"0.1.0"}')).listen(8787, '0.0.0.0')
  page = await start()
  await page.getByText('Something else is in the way').waitFor()
  taken.close()
  taken.closeAllConnections()
  await page.getByText(`Code 7-${code}`).waitFor({ timeout: 40_000 })
  await check('the window after an update', () => until('it is maximized', () => appWindow().maximized))
  step('installed again over the running app. Then an older server was in the way, and once it was gone the seat came up')

  await appInFront()
  press('alt+f4')
  await check('Alt+F4', ended)
  open()
  await until('the app runs', server)
  spawnSync(join(app, '..', 'uninstall.exe'), ['/S'])
  await check('removing', () => until('its folder is gone', () => !existsSync(join(app, '..')) && !ours().length, 30))
  await check('the firewall after removing', () => until('the rule is gone', () => !/8787/.test(rule())))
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
