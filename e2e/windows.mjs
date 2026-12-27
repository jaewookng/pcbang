// The rules on a real Windows PC, and whether anybody gets around them: games opened elsewhere, the window ended, no
// counter, an account without rights that tries to stop the service, and the service itself ended by force. Then an
// adult's day with it, an update, and the way to get rid of it. With the installer of an older version as a second
// argument, that one is there first.
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import * as pc from './on-windows.mjs'
import { app, board, button, check, click, COUNTER, data, ends, FILES, folder, GUARD, page, play, step, until } from './on-windows.mjs'

const older = process.argv[3]
const hades = FILES['Hades II']
const other = FILES['Counter-Strike 2']
const heading = (name) => page.getByRole('heading', { name })
const firewall = () => spawnSync('netsh', ['advfirewall', 'firewall', 'show', 'rule', 'name=PC Bang', 'verbose'], { encoding: 'utf8' }).stdout

await pc.perform(async () => {
  step(`the stand-in for games takes ${await pc.buildStandIn()} s the first time`)
  pc.installGames()
  pc.lookInside()
  if (older) {
    pc.install(older)
    pc.open()
    await until('the older version runs with its server', () => pc.ours('python.exe').length, 90)
    await until('it starts with Windows', pc.autostart)
  }

  pc.install()
  await pc.running(GUARD)
  await check('what is left of the older version', () => {
    assert.deepEqual(pc.ours('python.exe'), [], 'its server')
    assert.ok(!existsSync(join(folder, 'server', 'venue.toml')), 'its files')
  })
  await check('the firewall', () => {
    const text = firewall()
    for (const part of ['LocalSubnet', '100.64.0.0/10', '8787', 'PC Bang\\server\\python.exe', 'Allow']) assert.ok(text.includes(part), `no ${part} in ${text}`)
  })
  await check('the services', () => {
    const config = (name) => spawnSync('sc.exe', ['qc', name], { encoding: 'utf8' }).stdout
    assert.match(config(GUARD), /AUTO_START[^]*LocalSystem/)
    assert.match(config(COUNTER), /DEMAND_START[^]*LocalService/)
    assert.equal(pc.service(COUNTER).state, 'STOPPED')
  })
  await pc.start()
  await heading('Which counter does this PC belong to?').waitFor({ timeout: 60_000 })
  await check('the first window', pc.whole)
  await check('starting with Windows the old way', () => until('the entry is gone', () => !pc.autostart()))
  const before = play(hades)
  await pc.pause(4000)
  await check('a game before the PC belongs to anybody', () => assert.ok(before.runs()))
  pc.endAll('Hades2.exe')
  step(`installed${older ? ' over the older version, which was running' : ''}: ${pc.describe(pc.look())}. No rules yet`)

  const { addresses, seconds } = await pc.setUp()
  const address = addresses[0]
  for (const one of addresses) assert.match(one, /^http:\/\/(?!127\.)[\d.]+:8787$/)
  const adult = await pc.phone(address)
  await adult.allow(60)
  await page.getByText('of 1 h').waitFor()
  await check('the wall', () => until('the games are there', async () => assert.ok((await pc.boards()).includes('Hades II')) ?? true))
  step(`this PC is a counter and seat 7 after ${seconds} s, and an adult has signed in on a phone. An hour a day`)

  // ---- around the rules ------------------------------------------------------------------------

  /** Opens a game that may not be open like this, and returns the seconds until it is gone. */
  const ended = async (path = hades) => ends(play(path), 6)
  const first = await ended()
  await heading('Open Hades II here').waitFor()
  await check('the window after that', () => pc.appInFront(5))
  const all = []
  for (let i = 0; i < 6; i++) all.push(await ended())
  await check('trying again and again', () => assert.ok(Math.max(...all) < 3, `${all}`))
  step(`Hades II opened without PC Bang: gone after ${first} s, and after ${all} s when it was opened again and again`)

  pc.helper('tell', 'close')
  await heading('PC Bang stays next to the clock').waitFor()
  await click(button('Got it'))
  await pc.hidden(5)
  const closed = await ended(other)
  await check('the window comes up for that', () => pc.appInFront(8))
  await heading('Open Counter-Strike 2 here').waitFor()
  spawnSync('taskkill', ['/f', '/im', 'pcbang.exe'])
  await until('the window is gone', () => !pc.ours('\\pcbang.exe').length)
  const killed = await ended()
  await pc.attach()
  await heading('Open Hades II here').waitFor()
  await check('the window after it was ended', () => pc.appInFront(5))
  step(`with the window closed: gone after ${closed} s. With the app ended in the Task Manager: after ${killed} s, and the window came back to say why`)

  await pc.stop(COUNTER)
  const away = await ended()
  await page.getByText('Counter is away').waitFor()
  await pc.startAgain(COUNTER)
  await page.getByText('Counter is away').waitFor({ state: 'detached', timeout: 60_000 })
  step(`without the counter: gone after ${away} s. It reconnected by itself`)

  const guard = pc.service(GUARD).id
  const tries = {
    'stop it': `sc stop ${GUARD}`,
    'turn it off': `sc config ${GUARD} start= disabled`,
    'remove it': `sc delete ${GUARD}`,
    'end it': `taskkill /f /pid ${guard}`,
    'ask it to stop': `start /wait "" "${folder}\\pcbang-guard.exe" stop`,
    'ask it to forget': `start /wait "" "${folder}\\pcbang-guard.exe" reset`,
    'move it away': `move /y "${folder}\\pcbang-guard.exe" C:\\Users\\Public\\guard.exe`,
    'move its folder': `move "${data}" "${data} 2"`,
    'read what it keeps': `dir "${data}\\guard"`,
    'read what the counter keeps': `dir "${data}\\counter"`,
    'make a list of games': `copy /y nul "${data}\\games.json"`,
  }
  const lines = Object.entries(tries).flatMap(([name, line]) => [`${line} >nul 2>&1`, `echo ${name}: %errorlevel%`])
  await check('an account without rights', () => {
    const uninstall = ['set __COMPAT_LAYER=RunAsInvoker', `start "" "${folder}\\uninstall.exe" /S`, 'ping -n 9 127.0.0.1 >nul'] // or else Windows asks for the password of an administrator
    const said = pc.asKid('whoami /groups | find "S-1-5-32-544" >nul && echo this is an administrator', ...lines, ...uninstall)
    assert.ok(!said.includes('administrator'), said)
    for (const name of Object.keys(tries)) assert.match(said, new RegExp(`^${name}: (?!0\\b)-?\\d+`, 'm'), `${name}\n${said}`)
    assert.deepEqual(pc.service(GUARD), { state: 'RUNNING', id: guard })
    assert.ok(existsSync(join(folder, 'pcbang-guard.exe')) && !existsSync(join(data, 'games.json')))
  })
  await check('a game in another account', () => {
    const took = pc.stopwatch()
    const said = pc.asKid(`start /wait "" "${hades}"`, 'echo it ended with %errorlevel%')
    assert.ok(said.trim() === 'it ended with 1' && took() < 10, `${said} after ${took()} s`)
  })
  step(`an account without rights cannot ${Object.keys(tries).join(', ')} or uninstall it. A game that it opens is ended too`)

  spawnSync('taskkill', ['/f', '/pid', String(guard)])
  const back = pc.stopwatch()
  await until('the service is back', () => pc.service(GUARD).state === 'RUNNING' && pc.service(GUARD).id !== guard, 20)
  const returned = back()
  await pc.pause(1500) // whatever is open when it starts is taken as it is
  const crashed = await ended(other)
  await page.locator('.home').waitFor()
  await page.getByText('Counter is away').waitFor({ state: 'detached', timeout: 60_000 })
  step(`the service, ended by force as only an administrator can, was back after ${returned} s. A game was gone after ${crashed} s`)

  // ---- an evening ------------------------------------------------------------------------------

  if (await page.locator('dialog').count()) await page.keyboard.press('Escape')
  const charmap = spawn(join(process.env.SystemRoot, 'System32', 'charmap.exe'))
  await until('another program', () => pc.shows(/Character Map/))
  await pc.again()
  await click(board('Hades II'))
  await pc.inFront(/^Hades2\.exe$/, 40)
  await pc.strip()
  await adult.getByText(/^Hades II, /).first().waitFor()
  await pc.pause(3000)
  await check('a game from PC Bang', () => assert.ok(pc.runs('Hades2.exe')))
  const second = await ended(other)
  await check('the window while a game may be open', () => assert.match(pc.look().front.title, /^Hades2\.exe$/))
  step(`Hades II opened in PC Bang and stayed. Counter-Strike 2, opened without it meanwhile, was gone after ${second} s and nothing came up in front of Hades II`)

  assert.equal(await adult.act('time', { minutes: -60 }), 200)
  await page.locator('.strip').getByText('until the game closes').waitFor()
  const over = pc.stopwatch()
  await until('the game closes', () => !pc.runs('Hades2.exe'), 90)
  const goodbye = over()
  await check('the minute before that', () => assert.ok(goodbye > 50 && goodbye < 70, `${goodbye} s`))
  await check('another program at that time', () => assert.ok(charmap.exitCode === null))
  await pc.again()
  await page.getByText('No games right now').waitFor()
  await click(board('Hades II'))
  await page.getByRole('dialog').getByRole('button', { name: 'Ask for 30 min' }).click()
  await adult.getByText('Min asks for 30 min').waitFor()
  await adult.getByRole('button', { name: 'Give 15 min' }).tap()
  await heading('Hades II can open now').waitFor()
  await click(button('Open Hades II'))
  await pc.inFront(/^Hades2\.exe$/, 40)
  step(`the time was up: the game had ${goodbye} s to finish, then it was closed and nothing else was. After 15 minutes more from the phone, it opened again`)

  // ---- an update, and the end ------------------------------------------------------------------

  const signedIn = () => adult.evaluate(async () => (await (await fetch('/api/me')).json()).login)
  pc.install()
  await pc.running(GUARD)
  await pc.running(COUNTER)
  await check('a game that may be open, after an update', () => assert.ok(pc.runs('Hades2.exe')))
  await pc.pause(1500)
  const updated = await ended(other)
  await pc.attach()
  await page.locator('.clock').waitFor()
  await until('the phone is still signed in', async () => (await signedIn()) === 'Sejin', 60)
  pc.endAll('Hades2.exe')
  step(`updated while a game was open. The rules went on: a game was gone after ${updated} s. The phone is still signed in`)

  const uninstall = () => spawnSync(join(folder, 'uninstall.exe'), ['/S'])
  uninstall()
  await pc.pause(8000)
  await check('an uninstaller that nobody has allowed', () => {
    assert.ok(existsSync(app) && pc.service(GUARD).state === 'RUNNING' && pc.service(COUNTER).state === 'RUNNING')
  })
  const still = await ended(other)
  assert.equal(await adult.act('let-go'), 200)
  await until('the PC belongs to nobody', () => heading('Which counter does this PC belong to?').isVisible())
  const free = play(hades)
  await pc.pause(4000)
  await check('a game once the PC was let go', () => assert.ok(free.runs()))
  step(`the uninstaller did nothing while the PC belonged to the counter, and a game was gone after ${still} s. Once the counter had let the PC go, games were free`)

  uninstall()
  await check('removing', () => until('the folder and the services are gone', () => !existsSync(folder) && pc.service(GUARD).state === 'none' && pc.service(COUNTER).state === 'none', 60))
  await check('what is left', () => assert.ok(!existsSync(join(data, 'guard')) && existsSync(join(data, 'counter')), 'only what the counter knows'))
  await check('the firewall after removing', () => assert.doesNotMatch(firewall(), /8787/))
  await check('a game after removing', () => assert.ok(free.runs()))
  charmap.kill()
  step('removed')
})
