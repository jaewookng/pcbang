// What the stories on a real Windows PC share: what Windows says about the screen, the app and its page, the phone of an
// adult, and stand-ins for launchers and games. They are for GitHub's machines, because they install services, make a
// second account and use the mouse and the keyboard. Run one with `node e2e/windows.mjs <installer.exe>` after
// `npm run tauri build`.
import assert from 'node:assert/strict'
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { stripVTControlCharacters } from 'node:util'
import { chromium, webkit } from 'playwright-core'

const installer = process.argv[2]
export const folder = join(process.env.ProgramFiles, 'PC Bang')
export const app = join(folder, 'pcbang.exe')
export const data = join(process.env.ProgramData, 'PC Bang')
export const [GUARD, COUNTER] = ['PCBangGuard', 'PCBangCounter']

const said = []
export const step = (text) => (said.push(text), console.log(`  ${text}`))
export const pause = (ms) => new Promise((done) => setTimeout(done, ms))
export const stopwatch = (from = Date.now()) => () => Math.round((Date.now() - from) / 100) / 10

export async function until(what, test, seconds = 15) {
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
export async function check(what, test) {
  try {
    await test()
  } catch (e) {
    said.push(`PROBLEM with ${what}: ${stripVTControlCharacters(e.message)}`)
    console.log(said.at(-1))
    process.exitCode = 1
  }
}

/** Plays a story and tells GitHub what came of it. */
export async function perform(story) {
  try {
    await until('the Start menu is closed', () => {
      const open = look().front.kind === 'Windows.UI.Core.CoreWindow' // Windows 11 greets a new user with it
      if (open) press('esc')
      return !open
    })
    await story()
  } catch (e) {
    let state = ''
    try {
      state = JSON.stringify(look())
    } catch {}
    const text = async (p) => p?.evaluate(() => `${location} ${document.body.innerText}`).catch((x) => x.message)
    const phones = await Promise.all((browser?.contexts() ?? []).flatMap((c) => c.pages()).map(text))
    const log = (...file) => (existsSync(join(data, ...file)) ? readFileSync(join(data, ...file), 'utf8').slice(-1200) : 'none')
    const services = [GUARD, COUNTER].map((name) => `${name} ${service(name).state}`)
    said.push(
      `FAILED ${stripVTControlCharacters(e.stack)}\nscreen: ${state}\nservices: ${services}\npage: ${await text(page)}\nphone: ${phones.join('\nanother: ')}\nguard.log: ${log('guard', 'guard.log')}\ncounter.log: ${log('counter', 'counter.log')}\nsetup.log: ${log('setup.log')}`,
    )
    console.log(said.at(-1))
    process.exitCode = 1
  }
  await browser?.close()
  if (process.env.GITHUB_ACTIONS) {
    // Shown on the page of the run, which cuts long texts off.
    for (const part of said.join('\n').match(/[^]{1,3000}/g)) {
      console.log(`::${process.exitCode ? 'error' : 'notice'}::${part.replaceAll('%', '%25').replaceAll('\r', '').replaceAll('\n', '%0A')}`)
    }
  }
  process.exit()
}

// ---- what Windows says ----------------------------------------------------------------------

export const helper = (...args) => JSON.parse(execFileSync('python', [join(import.meta.dirname, 'windows.py'), ...args.map(String)], { encoding: 'utf8' }))
export const look = () => helper('look')
export const press = (...keys) => helper('press', ...keys)
/** Edge greets a new user in a window without a title. */
export const named = ({ title, program }) => title || program
export const shows = (title) => look().windows.some((w) => title.test(named(w)))
/** Its title is no help, because the browser that plays the phone has the same one. Nothing while it is hidden. */
export const appWindow = (state = look()) => state.windows.find((w) => w.kind === 'Tauri Window')
export const describe = ({ front, screen }) =>
  `${front.program || 'nothing'} "${front.title}" (${front.kind}) at ${front.at}${front.maximized ? ', maximized' : ''}${front.on_top ? ', on top' : ''}, screen ${screen}`
/** Waits for a window to be in front, and says which one is if it does not come. */
const front = (what, test, seconds) =>
  until(`${what} is in front`, () => {
    const state = look()
    assert.ok(test(state.front), describe(state))
    return true
  }, seconds)
export const inFront = (title, seconds) => front(title, (window) => title.test(named(window)), seconds)
export const appInFront = (seconds) => front('the app', (window) => window.kind === 'Tauri Window', seconds)
export const hidden = (seconds) => until('the window is hidden', () => !appWindow(), seconds)

/** One like any other: with a title bar, not over the taskbar and not on top of the rest. */
export function ordinary(window, free) {
  const [left, top, width, height] = window.inside
  assert.ok(!window.on_top && !window.minimized && top - window.at[1] > 20, JSON.stringify(window))
  assert.ok(left >= free[0] && top >= free[1] && left + width <= free[2] && top + height <= free[3], `${window.inside} is not within ${free}`)
}

/** Waits until the app is in front and fills the screen down to the taskbar. */
export const whole = () =>
  until('the app fills the screen', () => {
    const state = look()
    const { kind, maximized, inside } = state.front
    const [left, , right, bottom] = state.free
    assert.ok(kind === 'Tauri Window' && maximized, describe(state))
    ordinary(state.front, state.free)
    assert.deepEqual([inside[0], inside[2], inside[1] + inside[3]], [left, right - left, bottom])
    return true
  })

/** What runs from the folder of the app. */
export const ours = (file = '') => helper('programs').filter((p) => p.path.endsWith(file))
export const endAll = (...files) => spawnSync('taskkill', [...files.flatMap((file) => ['/im', file]), '/f'])
/** Whether this program runs, with or without a window. */
export const runs = (file) => spawnSync('tasklist', ['/fi', `imagename eq ${file}`, '/fo', 'csv', '/nh'], { encoding: 'utf8' }).stdout.includes(file)

const sc = (...args) => spawnSync('sc.exe', args, { encoding: 'utf8' })
/** Such as `{ state: 'RUNNING', id: 1234 }`. */
export function service(name) {
  const { stdout } = sc('queryex', name)
  return { state: stdout.match(/STATE\s+: \d+\s+(\w+)/)?.[1] ?? 'none', id: Number(stdout.match(/PID\s+: (\d+)/)?.[1] ?? 0) }
}
export const running = (name, seconds = 30) => until(`${name} runs`, () => service(name).state === 'RUNNING', seconds)
export async function stop(name) {
  sc('stop', name)
  await until(`${name} has stopped`, () => service(name).state === 'STOPPED', 30)
}
export const startAgain = (name) => (sc('start', name), running(name))

export const registry = (key, values) => {
  for (const [name, value] of Object.entries(values)) execFileSync('reg', ['add', key, ...(name ? ['/v', name] : ['/ve']), '/d', value, '/f'])
}
const RUN = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run'
/** The line that Windows starts the app with, if it does. Up to version 0.4. */
export const autostart = () => spawnSync('reg', ['query', RUN, '/v', 'PC Bang'], { encoding: 'utf8' }).stdout.match(/REG_SZ\s+(.*pcbang\.exe.*)/i)?.[1].trim()

/** Runs these lines in an account that is no administrator's, and returns what they print. */
export function asKid(...lines) {
  const [script, out, password] = ['C:\\Users\\Public\\kid.cmd', 'C:\\Users\\Public\\kid.txt', 'Gimbap-4-tea!'] // `net` asks back if it is longer than 14
  if (spawnSync('net', ['user', 'kid']).status) execFileSync('net', ['user', 'kid', password, '/add'])
  writeFileSync(script, ['@echo off', ...lines, ''].join('\r\n'))
  writeFileSync(out, '')
  execFileSync('icacls', ['C:\\Users\\Public', '/grant', 'kid:(OI)(CI)M'])
  const start = `$who = New-Object PSCredential('kid', (ConvertTo-SecureString '${password}' -AsPlainText -Force)); Start-Process cmd.exe -Credential $who -ArgumentList '/c', '${script} > ${out} 2>&1' -WorkingDirectory C:\\Users\\Public -WindowStyle Hidden -Wait`
  const { error, status, stderr } = spawnSync('powershell', ['-NoProfile', '-Command', start], { encoding: 'utf8', timeout: 90_000 })
  const text = readFileSync(out, 'utf8')
  assert.ok(status === 0, `${error?.message ?? stderr}\n${text}`)
  return text
}

// ---- the app ----------------------------------------------------------------------------------

/** The page of the app that runs now. */
export let page

export const install = (setup = installer) => assert.equal(spawnSync(setup, ['/S'], { timeout: 180_000 }).status, 0)
/** Lets this script look into the app. */
export const lookInside = () => registry('HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments', { 'pcbang.exe': '--remote-debugging-port=9222' })
export const open = (...args) => spawn(app, args, { detached: true, stdio: 'ignore' }).unref()

/** Waits for the page of the app, whoever has started it. */
export async function attach(seconds = 40) {
  const view = await until('the app has a page', () => chromium.connectOverCDP('http://127.0.0.1:9222'), seconds)
  page = await until('a page in the app', () => view.contexts()[0]?.pages()[0])
  page.setDefaultTimeout(15_000)
  return page
}
/** Starts the app and returns its page. */
export const start = (...args) => (open(...args), attach())
/** Opens it while it runs, and waits until its window has heard of that. */
export async function again() {
  const heard = page.evaluate(() => new Promise((done) => addEventListener('wanted', () => done(), { once: true })))
  open()
  await heard
}

export const button = (name) => page.getByRole('button', { name, exact: true })
export const board = (name) => page.locator(`.signs .board[aria-label="${name}"]`)
/** Without the one game that Windows 11 comes with. */
export const boards = async () => (await page.locator('.signs .board').evaluateAll((all) => all.map((one) => one.getAttribute('aria-label')))).filter((name) => name !== 'Solitaire')

/** A click of the real mouse, which Windows counts as a person using the program. */
export async function click(locator) {
  await locator.click({ trial: true }) // only waits until it is in sight and stands still
  const { x, y, width, height } = await locator.boundingBox()
  const [left, top] = appWindow().inside
  return helper('click', Math.round(left + x + width / 2), Math.round(top + y + height / 2))
}

/** The page takes a moment to follow its window. */
export const fills = async (window) => assert.deepEqual(await page.evaluate(() => [innerWidth, innerHeight]), window.inside.slice(2), 'what the page fills')

/** Waits until the window is the strip. */
export async function strip() {
  await page.locator('.strip').waitFor()
  return until('the window is the strip', async () => {
    const window = appWindow()
    assert.ok(window.on_top && !window.maximized && String(window.inside.slice(2)) === '296,80', JSON.stringify(window))
    await fills(window)
    return window
  }, 5)
}

/** An adult makes this PC a counter and its first seat. Returns the address for other devices and how long it took. */
export async function setUp() {
  await page.getByRole('tab', { name: 'Start one on this PC' }).click()
  await page.getByLabel('Your name').fill('Sejin')
  await page.getByLabel('Password').fill('kimchi stew')
  await page.getByLabel('Who plays here?').fill('Min')
  const took = stopwatch()
  await button('Start').click()
  await page.locator('.home').waitFor({ timeout: 100_000 })
  const seconds = took()
  await button('What the counter sees').click()
  await page.locator('.sees code').first().waitFor()
  const addresses = await page.locator('.sees code').allTextContents()
  await page.getByRole('button', { name: 'Games', exact: true }).click()
  return { addresses, seconds }
}

// ---- the phone --------------------------------------------------------------------------------

let browser

/** Opens the counter there and signs in. */
export async function phone(address) {
  browser ??= existsSync(webkit.executablePath()) ? await webkit.launch() : await chromium.launch({ channel: 'msedge' })
  const adult = await (await browser.newContext({ viewport: { width: 390, height: 664 }, hasTouch: true, isMobile: true, locale: 'en-US' })).newPage()
  adult.setDefaultTimeout(15_000)
  await adult.goto(address)
  await adult.getByLabel('Name').fill('Sejin')
  await adult.getByLabel('Password').fill('kimchi stew')
  await adult.getByRole('button', { name: 'Sign in' }).tap()
  await adult.getByRole('button', { name: /Min/ }).tap()
  /** What the buttons of the page do, without looking for them. */
  adult.act = (path, body = {}) =>
    adult.evaluate(async ([path, body]) => (await fetch(`/api/seats/7/${path}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) })).status, [path, body])
  /** This much time today, at any hour. */
  adult.allow = async (minutes) => assert.equal(await adult.act('plan', { limits: true, week: Array(7).fill({ minutes, from: 0, to: 29 * 60 }) }), 200)
  return adult
}

// ---- games ------------------------------------------------------------------------------------

export const elsewhere = 'C:\\Other games'
/** What the launchers are told, and what they open then. Fortnite has a launcher of its own, which opens the game. */
const STARTS = {
  '--launch-product=valorant --launch-patchline=live': 'Riot Games\\VALORANT\\live\\ShooterGame\\Binaries\\Win64\\VALORANT-Win64-Shipping.exe',
  '--exec=launch Pro': 'Overwatch\\_retail_\\Overwatch.exe',
  '-applaunch 730': 'Library\\steamapps\\common\\Counter-Strike Global Offensive\\game\\bin\\win64\\cs2.exe',
  '-applaunch 1145350': 'Library\\steamapps\\common\\Hades II\\Ship\\Hades2.exe',
  '-applaunch 2357570': 'Library\\steamapps\\common\\Overwatch\\Overwatch.exe',
  'com.epicgames.launcher://apps/fn%3A4fe75bbc%3AFortnite?action=launch&silent=true': 'Fortnite\\FortniteGame\\Binaries\\Win64\\FortniteLauncher.exe',
  'FortniteLauncher.exe': 'Fortnite\\FortniteGame\\Binaries\\Win64\\FortniteClient-Win64-Shipping.exe',
}
/** The file of a game, for opening it without PC Bang. */
export const FILES = {
  'Hades II': join(elsewhere, STARTS['-applaunch 1145350']),
  'Counter-Strike 2': join(elsewhere, STARTS['-applaunch 730']),
  Overwatch: join(elsewhere, STARTS['--exec=launch Pro']),
}

/** The signs on the wall once these are installed, and the window that each brings up. */
export const GAMES = [
  ['VALORANT', /^VALORANT-Win64-Shipping\.exe$/],
  ['Overwatch', /^Overwatch\.exe$/],
  ['Counter-Strike 2', /^cs2\.exe$/],
  ['Hades II', /^Hades2\.exe$/],
  ['Fortnite', /^FortniteClient-Win64-Shipping\.exe$/],
]
export const PROGRAMS = [
  ['Steam', /^steam\.exe$/],
  ['Discord', /^Update\.exe --processStart Discord\.exe$/],
  ['Microsoft Edge', /Edge$|^msedge\.exe$/],
  ['Wallpaper Engine', /^steam\.exe -applaunch 431960$/], // from Steam, but not a game
]

/** Opens a program the way a double-click does. `lasted` says how long it ran, once it has ended. */
export function play(path, ...args) {
  const took = stopwatch()
  const program = spawn(path, args, { stdio: 'ignore' })
  program.lasted = new Promise((done, failed) => program.on('exit', () => done(took())).on('error', failed))
  program.runs = () => program.exitCode === null && program.signalCode === null
  return program
}
/** Waits until somebody or something has ended it, and says after how many seconds. */
export const ends = async (program, seconds = 6) => {
  const lasted = await Promise.race([program.lasted, pause(seconds * 1000)])
  assert.ok(lasted !== undefined, `it still runs after ${seconds} s`)
  return lasted
}

/** Plays all launchers and games. A launcher opens the game that it is told to, a second later, and a game's own one
 *  shows a window for six seconds before that. Everything else is a window that has its name and what it was told as
 *  a title. One that is stubborn does not close when asked. Overwatch fills the screen: it goes to the taskbar as soon
 *  as it loses the keyboard. */
const STAND_IN = `
using System.Diagnostics;
using System.IO;
using System.Windows.Forms;
static class StandIn {
  static void Main(string[] told) {
    string words = string.Join(" ", told), me = Path.GetFileName(Application.ExecutablePath), starts = @"${elsewhere}\\starts.txt", game = null;
    if (File.Exists(starts))
      foreach (string line in File.ReadAllLines(starts)) {
        string[] parts = line.Split('|');
        if (parts[0] == (words == "" ? me : words)) game = parts[1];
      }
    var window = new Form { Text = (me + " " + words).Trim(), WindowState = FormWindowState.Maximized };
    if (game != null && words != "") {
      System.Threading.Thread.Sleep(1000);
      Process.Start(game);
      return;
    }
    if (game != null) {
      var loading = new Timer { Interval = 6000, Enabled = true };
      loading.Tick += (sender, e) => { loading.Stop(); Process.Start(game); window.Close(); };
    }
    if (File.Exists(Application.ExecutablePath + ".stubborn")) window.FormClosing += (sender, closing) => closing.Cancel = true;
    if (me == "Overwatch.exe") window.Deactivate += (sender, e) => window.WindowState = FormWindowState.Minimized;
    Application.Run(window);
  }
}`
const standIn = join(process.env.TEMP, 'stand-in.exe')

/** Has Windows build a program out of this source. */
function build(source, out) {
  mkdirSync(dirname(out), { recursive: true })
  writeFileSync(`${out}.cs`, source)
  execFileSync(join(process.env.SystemRoot, 'Microsoft.NET', 'Framework', 'v4.0.30319', 'csc.exe'), ['/nologo', '/target:winexe', `/out:${out}`, `${out}.cs`])
}

/** Builds the stand-in and opens it once: the very first start of a program can take Windows long. Returns the seconds. */
export async function buildStandIn() {
  build(STAND_IN, standIn)
  const took = stopwatch()
  spawn(standIn, ['once'])
  await until('the stand-in for games runs', () => shows(/^stand-in\.exe once$/), 90)
  endAll('stand-in.exe')
  return took()
}

export const put = (path, text) => {
  mkdirSync(dirname(path), { recursive: true })
  text === undefined ? copyFileSync(standIn, path) : writeFileSync(path, text)
}
const manifest = (number, name, folder) => put(join(elsewhere, 'Library', 'steamapps', `appmanifest_${number}.acf`), `"AppState"\n{\n\t"appid"\t\t"${number}"\n\t"name"\t\t"${name}"\n\t"StateFlags"\t\t"4"\n\t"installdir"\t\t"${folder}"\n}\n`)
export const installOverwatchOnSteam = () => manifest(2357570, 'Overwatch 2', 'Overwatch')

/** Says what these are, 1 for a game and 2 for another program, the way Steam has kept it since late 2026. */
function steamSays(kinds) {
  const numbers = (...all) => Buffer.from(Uint32Array.from(all).buffer)
  for (const [app, kind] of kinds) {
    let h = app
    h = Math.imul(h ^ (h >>> 16), 0x85ebca6b)
    h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35)
    const shard = (h ^ (h >>> 16)) & 0xff
    const entry = Buffer.concat([Buffer.alloc(37), numbers(kind), Buffer.alloc(22)])
    const all = Buffer.concat([numbers(0x0756442a, 1, shard, 256, 1, 0, 0, 0, 0, 0, 0, app, 0, 9, entry.length), entry])
    put(join(elsewhere, 'Steam', 'appcache', 'appinfo', `appinfo_${shard.toString(16).padStart(2, '0')}.vdf`), all)
  }
}

/** Leaves the traces of launchers and games that are installed in unusual places. */
export function installGames() {
  const uninstall = 'Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall'
  for (const game of Object.values(STARTS)) put(join(elsewhere, game))
  put(join(elsewhere, 'starts.txt'), Object.entries(STARTS).map(([told, game]) => `${told}|${join(elsewhere, game)}`).join('\r\n'))

  put(join(elsewhere, 'Steam', 'steam.exe'))
  put(join(elsewhere, 'Steam', 'steamapps', 'libraryfolders.vdf'), `"libraryfolders"\n{\n\t"1"\n\t{\n\t\t"path"\t\t"C:\\\\Other games\\\\Library"\n\t}\n}\n`)
  manifest(730, 'Counter-Strike 2', 'Counter-Strike Global Offensive')
  manifest(1145350, 'Hades II', 'Hades II')
  manifest(431960, 'Wallpaper Engine', 'wallpaper_engine')
  steamSays([[1145350, 1], [431960, 2]])
  registry('HKCU\\Software\\Valve\\Steam', { SteamPath: 'c:/other games/steam' })

  put(join(elsewhere, 'Battle.net', 'Battle.net.exe'))
  registry(`HKLM\\Software\\WOW6432Node\\${uninstall.slice('Software\\'.length)}\\Battle.net`, {
    UninstallString: '"C:\\ProgramData\\Battle.net\\Agent\\Blizzard Uninstaller.exe" --lang=enUS --uid=battle.net --displayname="Battle.net"',
    InstallLocation: join(elsewhere, 'Battle.net'),
  })

  put(join(elsewhere, 'Riot Client', 'RiotClientServices.exe'))
  put(join(process.env.ProgramData, 'Riot Games', 'RiotClientInstalls.json'), JSON.stringify({ rc_default: 'C:/Other games/Riot Client/RiotClientServices.exe' }))
  registry(`HKCU\\${uninstall}\\Riot Game valorant.live`, { InstallLocation: 'C:/Other games/Riot Games/VALORANT/live' })
  registry(`HKCU\\${uninstall}\\Riot Game league_of_legends.live`, { InstallLocation: 'C:/Other games/removed long ago' })

  put(join(elsewhere, 'Epic Games', 'EpicGamesLauncher.exe'))
  registry('HKLM\\Software\\Classes\\com.epicgames.launcher', { '': 'URL:com.epicgames.launcher', 'URL Protocol': '' })
  registry('HKLM\\Software\\Classes\\com.epicgames.launcher\\shell\\open\\command', { '': `"${join(elsewhere, 'Epic Games', 'EpicGamesLauncher.exe')}" "%1"` })
  put(
    join(process.env.ProgramData, 'Epic', 'EpicGamesLauncher', 'Data', 'Manifests', '0A1B2C.item'),
    JSON.stringify({ AppName: 'Fortnite', DisplayName: 'Fortnite', InstallLocation: join(elsewhere, 'Fortnite'), CatalogNamespace: 'fn', CatalogItemId: '4fe75bbc', AppCategories: ['public', 'games', 'applications'], bIsIncompleteInstall: false }),
  )

  put(join(process.env.LOCALAPPDATA, 'Discord', 'Update.exe'))
}
