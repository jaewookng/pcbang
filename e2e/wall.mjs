// The window on a real Windows PC: it is one like any other, finds the launchers and games that are there, opens them,
// shrinks to a strip on top of them without taking the keyboard, and goes next to the clock when it is closed.
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { join } from 'node:path'
import * as pc from './on-windows.mjs'
import { board, button, check, click, page, step, until } from './on-windows.mjs'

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
  await click(button('Open PC Bang'))
  await page.locator('.strip').waitFor({ state: 'detached' })
  await asBefore(window)
}

/** The right button on the icon next to the clock, and then the last line of the menu that comes up. */
function exitFromMenu() {
  const { windows } = pc.helper('icon', 'right')
  const [x, y, width, height] = windows.find((w) => w.kind === '#32768').at
  pc.helper('click', Math.round(x + width / 2), Math.round(y + (height * 3) / 4))
}

await pc.perform(async () => {
  const before = pc.press('win+r')
  pc.press('esc')
  step(`without the app, Win+R brings up: ${pc.describe(before)}. The stand-in for games takes ${await pc.buildStandIn()} s the first time`)
  pc.lookInside()
  pc.install()
  const started = pc.stopwatch()
  await pc.start()
  await page.getByText('Which counter does this PC belong to?').waitFor({ timeout: 60_000 })
  const took = started()
  const { addresses } = await pc.setUp()
  const adult = await pc.phone(addresses[0])
  await adult.allow(240)
  await page.getByText('of 4 h').waitFor()
  const first = pc.look()
  await check('the window', pc.whole)
  step(`installed. The window came after ${took} s: ${pc.describe(first)}`)

  // Every way out of the window works.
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

  await check('a PC without games', async () => assert.deepEqual(await pc.boards(), ['Microsoft Edge']))
  pc.installGames()
  await button('Snacks').click()
  await button('Games').click()
  await board('Overwatch').waitFor()
  await check('the wall', async () => assert.deepEqual(await pc.boards(), [...pc.GAMES, ...pc.PROGRAMS].map(([name]) => name)))
  const full = pc.appWindow()
  for (const [name, title] of [...pc.GAMES, ...pc.PROGRAMS]) {
    const game = pc.GAMES.some(([one]) => one === name)
    const took = pc.stopwatch()
    await click(board(name))
    if (name === 'Fortnite') {
      await pc.inFront(/^FortniteLauncher\.exe$/, 40)
      await pc.pause(2000) // until the app has seen that this one has the keyboard
      const { front } = await click(page.locator('.strip .time')) // after that, Windows does not give it to the game
      await check('the strip while a game is loading', () => assert.equal(front.kind, 'Tauri Window', pc.named(front)))
    }
    await pc.inFront(title, 40)
    const playing = pc.look()
    const seconds = took()
    await pc.pause(1000)
    await check(`the keyboard in ${name}`, () => assert.match(pc.named(pc.look().front), title))
    if (!game) {
      step(`${name} after ${seconds} s: ${pc.describe(playing)}`)
      await pc.again()
      continue
    }
    const small = await pc.strip()
    step(`${name} after ${seconds} s: ${pc.describe(playing)}. The strip is at ${small.inside}`)
    if (name === 'VALORANT') {
      const drag = (by, to) => {
        const [x, y, width, height] = pc.appWindow().inside
        const [fromX, fromY] = [x + Math.round(width * 0.45), y + Math.round(height / 2)]
        return pc.appWindow(pc.helper('drag', fromX, fromY, fromX + by, to ?? fromY + 200)).inside
      }
      await check('where the strip is', () => assert.ok(playing.screen[0] - small.inside[0] - 296 < 30 && Math.abs(small.inside[1] - 96) < 12, `${small.inside}`))
      await check('moving the strip', async () => {
        // The page may be too busy to hear of the mouse in the first moment.
        const moved = await until('it moves at all', () => [drag(-300)].find((at) => String(at) !== String(small.inside)), 10)
        assert.ok(Math.abs(moved[0] - small.inside[0] + 300) < 12 && Math.abs(moved[1] - small.inside[1] - 200) < 12, `${small.inside} to ${moved}`)
      })
      drag(0, 0)
      await check('the strip at the top of the screen', pc.strip)
      await check('the game on the phone', () => adult.getByText(/^VALORANT, /).first().waitFor())
    }
    await check(`going back from ${name}`, () => home(full))
  }
  await check('the games stay open next to each other', () => assert.deepEqual(['VALORANT-Win64-Shipping.exe', 'Overwatch.exe', 'cs2.exe', 'Hades2.exe', 'FortniteClient-Win64-Shipping.exe'].filter((file) => !pc.runs(file)), []))

  pc.endAll('Overwatch.exe')
  await until('Overwatch is closed', () => !pc.runs('Overwatch.exe'))
  pc.installOverwatchOnSteam()
  await button('Snacks').click()
  await button('Games').click()
  const fromSteam = () => spawnSync('powershell', ['-Command', '(Get-Process Overwatch).Path'], { encoding: 'utf8' }).stdout
  await pc.pause(5000) // until the guard has looked again
  await click(board('Overwatch'))
  await pc.inFront(/^Overwatch\.exe$/, 40)
  await check('where Overwatch comes from', () => assert.match(fromSteam(), /steamapps\\common\\Overwatch/))
  await pc.strip()
  await pc.again()
  await check('starting it a second time while it is the strip', pc.whole)
  step('Overwatch comes from Steam if it is there. Starting the app again brings the window back')

  const placed = pc.appWindow(pc.helper('place', 60, 30, 900, 620))
  pc.ordinary(placed, first.free)
  await until('the page follows', () => pc.fills(placed).then(() => true), 5)
  await click(button('Back to the game'))
  await pc.strip()
  await check('the way back to a game that fills the screen', () => pc.inFront(/^Overwatch\.exe$/, 5))
  await click(button('Call the counter'))
  await check('the game after a click on the strip', () => pc.inFront(/^Overwatch\.exe$/, 5))
  await adult.getByText('Min calls you').first().waitFor()
  await check('a smaller window', () => home(placed))
  step('called the counter from the strip, and the game kept the keyboard')

  // One of the games does not close when it is asked to.
  pc.endAll('Overwatch.exe', 'cs2.exe', 'VALORANT-Win64-Shipping.exe', 'FortniteClient-Win64-Shipping.exe', 'Hades2.exe')
  await until('all games are closed', () => !pc.runs('Hades2.exe') && !pc.runs('cs2.exe'))
  pc.put(`${pc.FILES['Hades II']}.stubborn`, '')
  await click(board('Hades II'))
  await pc.inFront(/^Hades2\.exe$/, 40)
  await pc.strip()
  await adult.getByText(/^Hades II, /).first().waitFor() // one that opens at the same moment is closed at once
  assert.equal(await adult.act('stop'), 200)
  const over = pc.stopwatch()
  await until('the game is closed', () => !pc.runs('Hades2.exe'), 120)
  const seconds = over()
  await check('a game that does not close by itself', () => assert.ok(seconds > 70 && seconds < 95, `${seconds} s`))
  await check('other programs', () => assert.ok(pc.runs('steam.exe') && pc.runs('Update.exe') && pc.runs('msedge.exe')))
  assert.equal(await adult.act('resume'), 200)
  step(`an adult stopped the games. One that did not close when asked was ended after ${seconds} s. Steam, Discord and the browser stayed open`)

  await pc.again()
  await check('the window after that', () => asBefore(placed))
  pc.helper('tell', 'close')
  await page.getByRole('heading', { name: 'PC Bang stays next to the clock' }).waitFor()
  await click(button('Got it'))
  await pc.hidden(5)
  await pc.again()
  await check('opening it again', () => asBefore(placed))
  pc.helper('tell', 'close')
  await check('closing it a second time', () => pc.hidden(5))
  pc.helper('icon', 'left')
  await check('the icon next to the clock', () => asBefore(placed))
  pc.press('alt+f4')
  await check('Alt+F4', () => pc.hidden(5))
  exitFromMenu()
  await until('the window has ended', () => !pc.ours('\\pcbang.exe').length)
  await check('the services', () => assert.deepEqual([pc.GUARD, pc.COUNTER].map((name) => pc.service(name).state), ['RUNNING', 'RUNNING']))
  await pc.pause(12_000) // whoever exits it has it closed
  await check('exiting', () => assert.equal(pc.ours('\\pcbang.exe').length, 0))
  await pc.start('--hidden') // as the guard does it when somebody signs in
  await page.locator('.clock').waitFor()
  await check('starting without a window', () => assert.equal(pc.appWindow(), undefined))
  await pc.again()
  await check('its first window', pc.whole)
  step('closing the window: explained once, then it is just hidden. The icon next to the clock brings it back or exits it, and the services go on')
})
