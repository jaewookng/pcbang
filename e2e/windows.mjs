// The app from day to day: install it, open the counter on an iPad with the PIN, sell a code and type it in, order
// snacks, find and start games, use other windows meanwhile, close the window, exit, update and remove.
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { createServer } from 'node:http'
import { join } from 'node:path'
import * as pc from './pc.mjs'
import { app, board, button, check, click, page, step, until } from './pc.mjs'

const charmap = join(process.env.SystemRoot, 'System32', 'charmap.exe')

/** Waits until the app is in front, and its window where it was and as large. */
const asBefore = (window) =>
  until('the window is as it was', async () => {
    const { front } = pc.look()
    assert.deepEqual([front.kind, front.at, front.maximized, front.on_top], ['Tauri Window', window.at, window.maximized, false])
    await pc.fills(window)
    return true
  }, 5)

/** From the strip back to the window. */
async function home(window) {
  await click(button('Open the home screen'))
  await page.locator('.dock').waitFor({ state: 'detached' })
  await asBefore(window)
}

/** The right button on the icon next to the clock, and then the last line of the menu that comes up. */
function exitFromMenu() {
  const { windows } = pc.helper('icon', 'right')
  const [x, y, width, height] = windows.find((w) => w.kind === '#32768').at
  pc.helper('click', Math.round(x + width / 2), Math.round(y + (height * 5) / 6))
}

await pc.perform(async () => {
  const before = pc.press('win+r')
  pc.press('esc')
  step(`without the app, Win+R brings up: ${pc.describe(before)}. The stand-in for games takes ${await pc.buildStandIn()} s the first time`)

  pc.install()
  assert.ok(existsSync(app), 'installed')
  const rule = () => spawnSync('netsh', ['advfirewall', 'firewall', 'show', 'rule', 'name=PC Bang', 'verbose'], { encoding: 'utf8' }).stdout
  await check('the firewall', () => {
    const text = rule()
    for (const part of ['LocalSubnet', '100.64.0.0/10', '8787', 'PC Bang\\server\\python.exe', 'Allow']) assert.ok(text.includes(part), `no ${part} in ${text}`)
  })
  pc.lookInside()
  const started = pc.stopwatch()
  await pc.start()
  await page.getByText('This seat is free').waitFor({ timeout: 90_000 })
  const took = started()
  const [pin, address, ...others] = await pc.counterAt() // this machine may have a virtual network card, too
  for (const one of [address, ...others]) assert.match(one, /^http:\/\/(?!127\.)[\d.]+:8787$/)
  assert.match(pin, /^\d{6}$/)
  await check('the seat', async () => assert.equal(await page.locator('.plate').getAttribute('aria-label'), 'Seat 7'))
  const first = pc.look()
  await check('the window', pc.whole)
  await check('starting with Windows', () => assert.equal(pc.autostart(), `"${app}" --hidden`))
  step(`installed, and seat 7 was there after ${took} s: ${pc.describe(first)}. The server is ${pc.server().path}`)

  const { counter, slip, rail, tab, watch, history, enter, sell, endSession } = await pc.openCounter(address)
  await enter(pin === '123456' ? '654321' : '123456')
  await counter.getByText('The PIN is wrong').waitFor()
  await enter(pin)
  await watch(7).getByText(process.env.COMPUTERNAME).waitFor()
  await tab('Floor')
  await slip.getByText('Ready').waitFor() // the seat of the app is picked already
  assert.equal(await slip.locator('h2').textContent(), '7')
  const crowd = await counter.locator('.tile.on').count()
  await check('the other seats', () => assert.ok(crowd > 8 && crowd < 35, `${crowd} in use`))
  await check('the PIN once the iPad is there', () => page.locator('dl.counter').waitFor({ state: 'detached' }))
  step(`the iPad opened the counter with the PIN, which then left the screen of the PC. ${crowd} made-up customers`)

  // Nobody has signed in yet, and still every way out of the window works.
  await check('Win+R', () => assert.notEqual(pc.press('win+r').front.program, 'pcbang.exe'))
  pc.press('esc')
  spawn(charmap)
  await until('Character Map runs', () => pc.shows(/Character Map/))
  pc.helper('front', 'Character Map')
  await pc.inFront(/Character Map/)
  await pc.pause(3000)
  await check('another program', () => assert.match(pc.look().front.title, /Character Map/))
  await check('Alt+Tab', async () => {
    pc.press('alt+tab')
    await pc.appInFront()
    pc.press('alt+tab')
    await pc.inFront(/Character Map/)
  })
  await check('minimizing', () => assert.ok(pc.appWindow(pc.helper('tell', 'minimize')).minimized))
  await pc.again()
  await check('starting it a second time', pc.whole)
  pc.endAll('charmap.exe')
  step(`switched to another program and back, minimized it and opened it again: ${pc.describe(pc.look())}`)

  const opened = await sell(7)
  await pc.typeCode(opened === '0000' ? '1111' : '0000')
  await page.getByText('This code does not work').waitFor()
  await pc.typeCode(opened)
  await board('Web browser').waitFor()
  await check('a PC without games', async () => assert.deepEqual(await pc.boards(), ['Web browser']))
  pc.installGames()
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
  await check('the wall', async () => assert.deepEqual(await pc.boards(), [...pc.GAMES, ...pc.PROGRAMS].map(([name]) => name)))
  await tab('Monitor')
  const full = pc.appWindow()
  for (const [name, title] of [...pc.GAMES, ...pc.PROGRAMS]) {
    const took = pc.stopwatch()
    await click(board(name))
    if (name === 'Fortnite') {
      await pc.inFront(/^FortniteLauncher\.exe$/, 40)
      await pc.pause(2000) // until the app has seen that this one has the keyboard
      const { front } = await click(page.locator('.dock .time')) // after that, Windows does not give it to the game
      await check('the strip while a game is loading', () => assert.equal(front.kind, 'Tauri Window', pc.named(front)))
    }
    await pc.inFront(title, 40)
    const playing = pc.look()
    const seconds = took()
    await pc.pause(1000)
    await check(`the keyboard in ${name}`, () => assert.match(pc.named(pc.look().front), title))
    const small = await pc.strip()
    step(`${name} after ${seconds} s: ${pc.describe(playing)}. The strip is at ${small.inside}`)
    if (name === 'VALORANT') {
      const drag = (by, to) => {
        const [x, y, width, height] = pc.appWindow().inside
        const [fromX, fromY] = [x + Math.round(width * 0.45), y + Math.round(height / 2)]
        return pc.appWindow(pc.helper('drag', fromX, fromY, fromX + by, to ?? fromY + 200)).inside
      }
      await check('where the strip is', () => assert.ok(playing.screen[0] - small.inside[0] - 296 < 30 && Math.abs(small.inside[1] - 96) < 12, `${small.inside}`))
      const moved = drag(-300)
      await check('moving the strip', () => assert.ok(Math.abs(moved[0] - small.inside[0] + 300) < 12 && Math.abs(moved[1] - small.inside[1] - 200) < 12, `${small.inside} to ${moved}`))
      drag(0, 0)
      await check('the strip at the top of the screen', pc.strip)
      await check('the game on the iPad', () => watch(7).getByRole('heading', { name: 'Playing VALORANT' }).waitFor())
    }
    await check(`going back from ${name}`, () => home(full))
  }
  await check('what the iPad knows', async () => {
    for (const [name] of pc.GAMES) await history.getByText(`${name}, still open`).waitFor()
    for (const [name] of pc.PROGRAMS) assert.equal(await history.getByText(name).count(), 0, name)
  })
  pc.endAll('Overwatch.exe')
  await until('Overwatch is closed', () => !pc.runs('Overwatch.exe'))
  pc.installOverwatchOnSteam()
  await click(board('Overwatch'))
  await pc.inFront(/^Overwatch\.exe$/, 40)
  await check('where Overwatch comes from', () => {
    const { stdout } = spawnSync('powershell', ['-Command', '(Get-Process Overwatch).Path'], { encoding: 'utf8' })
    assert.match(stdout, /steamapps\\common\\Overwatch/)
  })
  await pc.strip()
  await pc.again()
  await check('starting it a second time while it is the strip', pc.whole)
  step('Overwatch comes from Steam if it is there. Starting the app again brings the window back')

  const placed = pc.appWindow(pc.helper('place', 60, 30, 900, 620))
  pc.ordinary(placed, first.free)
  await until('the page follows', () => pc.fills(placed).then(() => true), 5)
  await click(button('Back to game'))
  await pc.strip()
  await check('the way back to a game that fills the screen', () => pc.inFront(/^Overwatch\.exe$/, 5))
  await click(button('Call staff'))
  await check('the game after a click on the strip', () => pc.inFront(/^Overwatch\.exe$/, 5))
  await counter.locator('.tasks').getByText('Staff called').waitFor()
  await check('a smaller window', () => home(placed))
  await button('Back to game').click()
  await endSession(7)
  const over = pc.stopwatch()
  await page.locator('.dock').getByText(/^Until .* closes$/).waitFor()
  await check('the strip after the session', pc.strip)
  await check('going back after the session', () => home(placed))
  await page.getByRole('heading', { name: 'This seat is free' }).waitFor()
  await check('the label after the session', () => slip.getByRole('img', { name: new RegExp(`^Seat 7, Code ${opened}, 5\\d min$`) }).waitFor())
  const open = (programs) => {
    const { windows } = pc.look()
    return programs.filter(([, title]) => windows.some((w) => title.test(pc.named(w)))).map(([name]) => name)
  }
  await check('games right after the session', () => assert.equal(open(pc.GAMES).length, pc.GAMES.length, `${open(pc.GAMES)}`))
  await until('the games close', () => !open(pc.GAMES).length, 90)
  const closed = over()
  await check('the minute before that', () => assert.ok(closed > 55 && closed < 80, `${closed} s`))
  await check('other programs after the session', () => assert.equal(open(pc.PROGRAMS).length, pc.PROGRAMS.length, `${open(pc.PROGRAMS)}`))
  step(`the session ended on the iPad. The games closed ${closed} s later and nothing else did. The rest of the hour is on the label`)

  pc.end(pc.server().id)
  await page.getByText('No connection to the counter').waitFor()
  await page.getByText('No connection to the counter').waitFor({ state: 'detached', timeout: 40_000 })
  await slip.getByText('Ready').waitFor()
  step('the server crashed and came back, and so did the seat and the iPad')

  const code = await sell(7, 'Cash')
  await slip.getByRole('button', { name: 'Start now' }).tap()
  await board('Overwatch').waitFor()
  await tab('Monitor')
  pc.helper('tell', 'close')
  await page.getByRole('heading', { name: 'PC Bang stays on' }).waitFor()
  await click(button('Got it'))
  await pc.hidden(5)
  await pc.pause(12_000) // after ten seconds without a word, the iPad would say so
  await check('the monitor while the window is closed', async () => assert.ok(await watch(7).getByRole('heading', { name: 'At the PC' }).isVisible(), await watch(7).innerText()))
  await pc.again()
  await check('opening it again', () => asBefore(placed))
  pc.helper('tell', 'close')
  await check('closing it a second time', () => pc.hidden(5))
  pc.helper('icon', 'left')
  await check('the icon next to the clock', () => asBefore(placed))
  pc.press('alt+f4')
  await check('Alt+F4', () => pc.hidden(5))
  step('closing the window: explained once, then it is just hidden. The iPad keeps watching, and the icon next to the clock brings it back')

  exitFromMenu()
  await pc.ended()
  await counter.getByText('PC Bang was closed on the PC. This page is back as soon as it opens again').waitFor()
  await pc.start(pc.autostart()) // as Windows does it after a restart
  await page.getByText(`Code 7-${code}`).waitFor({ timeout: 40_000 })
  await watch(7).getByRole('heading', { name: 'At the PC' }).waitFor()
  await counter.locator('header dl').getByText('₩8,500').waitFor() // two hours, fries and cola
  await check('starting without a window', () => assert.equal(pc.appWindow(), undefined))
  await pc.again()
  await check('its first window', pc.whole)
  await counter.context().close()
  await button('Step away').click()
  await check('the address and the PIN', async () => assert.deepEqual(await pc.counterAt(), [pin, address, ...others]))
  await pc.typeCode(code)
  await board('Overwatch').waitFor()
  step('exited in the middle of a session, and the iPad knew why. Started like with Windows: no window, and the time, the PIN, the iPad and the sales are all there')

  const withWindows = () => page.getByRole('switch', { name: /^Start with Windows/ })
  await button('This PC').click()
  await withWindows().click()
  await check('not starting with Windows', () => until('the entry is gone', () => !pc.autostart()))
  await page.keyboard.press('Escape')
  await button('Use the desktop').click()
  await pc.strip()
  pc.install()
  await check('updating', pc.ended)
  // Or Windows 11 asks in the middle of the screen whether the network may reach this script.
  spawnSync('netsh', ['advfirewall', 'firewall', 'add', 'rule', 'name=Older server', 'dir=in', 'action=allow', `program=${process.execPath}`])
  const taken = createServer((_, reply) => reply.end('{"app":"pcbang","version":"0.1.0"}')).listen(8787, '0.0.0.0')
  await pc.start()
  await page.getByText('Something else is in the way').waitFor()
  taken.close()
  taken.closeAllConnections()
  await page.getByText(`Code 7-${code}`).waitFor({ timeout: 40_000 })
  await check('the window after an update', () => until('it is maximized', () => pc.appWindow().maximized))
  await check('the choice about starting with Windows after an update', () => assert.equal(pc.autostart(), undefined))
  step('installed again over the running app. Then an older server was in the way, and once it was gone the seat came up')

  await button('This PC').click()
  await withWindows().click()
  await check('starting with Windows again', () => until('the entry is back', pc.autostart))
  await button('Exit PC Bang').click().catch(() => {}) // the page may be gone before it can answer
  await check('exiting from the page', pc.ended)
  pc.open()
  await until('the app runs', pc.server)
  spawnSync(join(app, '..', 'uninstall.exe'), ['/S'])
  await check('removing', () => until('its folder is gone', () => !existsSync(join(app, '..')) && !pc.ours().length, 30))
  await check('the firewall after removing', () => until('the rule is gone', () => !/8787/.test(rule())))
  await check('starting with Windows after removing', () => until('the entry is gone', () => !pc.autostart()))
  step('removed')
})
