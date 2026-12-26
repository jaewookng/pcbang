// The game rule, the monitor and other PCs: games only open through the app and with a code, everything else is free to
// use, blue screens turn up on the iPad, and the PC becomes a seat at another one that Tailscale knows.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { dirname, join } from 'node:path'
import * as pc from './pc.mjs'
import { app, board, button, check, click, page, step, until } from './pc.mjs'

const overwatch = pc.file('--exec=launch Pro')
const cs2 = pc.file('-applaunch 730')
const hades = pc.file('-applaunch 1145350')
const fortnite = pc.file('com.epicgames.launcher://apps/fn%3A4fe75bbc%3AFortnite?action=launch&silent=true')
const wallpaper = join(pc.elsewhere, 'Library', 'steamapps', 'common', 'wallpaper_engine', 'wallpaper64.exe')

/** Opens a program without PC Bang, as with a shortcut on the desktop. */
const shortcut = (file, told = '') => pc.run(`"${file}" ${told}`.trim())
const gone = (file, seconds = 12) => until(`${file} is closed`, () => !pc.runs(file), seconds)
/** Whether these are still open after longer than it takes to close a game. */
async function stay(...files) {
  await pc.pause(9000)
  for (const file of files) assert.ok(pc.runs(file), `${file} was closed`)
}

/** Writes down a blue screen as Windows does after the restart, and the report that names the driver later on. */
function blueScreen() {
  const events = [
    ['BugCheck', 0x400003e9, 'Error', ['0x00000133 (0x0000000000000001, 0x0000000000001e00, 0xfffff80123456789, 0x0000000000000000)', 'C:\\Windows\\MEMORY.DMP', '00000000-0000-0000-0000-000000000000']],
    ['Windows Error Reporting', 1001, 'Information', ['0x133_ISR_nvlddmkm!unknown_function', '0', 'BlueScreen', 'Not available', '0', '133', '1', '1e00', '0', '0', '10_0_26100', '0_0', '256_1', '', '', '', '', '0', '', '2', '']],
  ]
  const write = ([source, id, kind, words]) =>
    `[Diagnostics.EventLog]::WriteEvent('${source}', [Diagnostics.EventInstance]::new(${id}, 0, '${kind}'), [object[]]@(${words.map((word) => `'${word}'`)}))`
  execFileSync('powershell', ['-Command', `$ErrorActionPreference = 'Stop'; ${events.map(write).join('; ')}`])
}

const OTHER = '100.101.102.103'
/** Another PC with a PC bang of its own, as far as this one can tell. Returns its server and its PIN. */
async function otherPc() {
  const status = { Peer: { x: { HostName: 'OTHER-PC', OS: 'windows', TailscaleIPs: [OTHER], Online: true } } }
  pc.build(`static class Tailscale { static void Main() { System.Console.WriteLine(${JSON.stringify(JSON.stringify(status))}); } }`, join(process.env.ProgramFiles, 'Tailscale', 'tailscale.exe'), 'exe')
  const data = join(process.env.TEMP, 'other.db')
  const server = spawn(pc.python, ['-B', '-m', 'pcbang', '--seat', '7', '--host', OTHER, '--port', '8787', '--data', data], { cwd: dirname(pc.python) })
  let said = ''
  for (const out of [server.stdout, server.stderr]) out.on('data', (part) => (said += part))
  const pin = await until('the other server', () => said.match(/PIN for the counter is\s+(\d{6})/)?.[1] ?? assert.fail(said), 40)
  await until('it answers', () => fetch(`http://${OTHER}:8787/api/ping`).then((reply) => reply.ok, () => assert.fail(said)))
  return { server, pin }
}

await pc.perform(async () => {
  execFileSync('netsh', ['interface', 'ipv4', 'add', 'address', 'Loopback Pseudo-Interface 1', OTHER, '255.255.255.255'])
  step(`the stand-in for games takes ${await pc.buildStandIn()} s the first time`)
  pc.installGames()
  pc.put(wallpaper)
  await check('writing down a blue screen', blueScreen)
  pc.install()
  pc.lookInside()

  await pc.start(`"${app}" --hidden`) // as after a restart of the PC
  await page.getByText('This seat is free').waitFor({ timeout: 90_000 })
  const [pin, address] = await pc.counterAt()
  await check('starting without a window', () => assert.equal(pc.appWindow(), undefined))
  const { counter, tab, watch, history, enter, sell } = await pc.openCounter(address)
  await enter(pin)
  await watch(7).getByText(process.env.COMPUTERNAME).waitFor()
  await check('the blue screen', async () => {
    const card = counter.locator('article', { hasText: 'DPC_WATCHDOG_VIOLATION' })
    await card.getByText('0x133').waitFor()
    await card.getByText('The report names nvlddmkm, the NVIDIA graphics driver').waitFor()
    await history.getByText('Blue screen: DPC_WATCHDOG_VIOLATION').waitFor()
  })
  step(`started without a window. The iPad shows how the PC is doing, and its blue screens: ${(await counter.locator('article').allInnerTexts()).join(' | ').replace(/\s+/g, ' ')}`)

  shortcut(cs2, 'stubborn')
  await page.getByRole('heading', { name: 'Counter-Strike 2 opens here, with a code' }).waitFor()
  await gone('cs2.exe')
  await check('the window after that', pc.whole)
  await history.getByText('Counter-Strike 2 was closed: nobody had signed in').waitFor()
  step('without a code, a game is closed even if it does not want to, and the window comes up and says where it opens')

  await check('what is free to use', async () => assert.deepEqual(await page.locator('.free button').allInnerTexts(), ['Steam', 'Discord', 'Web browser', 'Wallpaper Engine']))
  await click(button('Steam'))
  await pc.inFront(/^steam\.exe$/, 40)
  await check('no strip without a code', () => assert.ok(!pc.appWindow().on_top))
  shortcut(wallpaper)
  await pc.inFront(/^wallpaper64\.exe$/)
  shortcut(overwatch)
  await page.getByRole('heading', { name: 'Overwatch opens here, with a code' }).waitFor()
  await gone('Overwatch.exe')
  await check('the window over other programs', pc.whole)
  await check('other programs without a code', () => stay('steam.exe', 'wallpaper64.exe'))
  step('launchers and other programs open without a code and stay open, and only the game closed')

  const code = await sell(7)
  await pc.typeCode(code)
  await click(button('Open Overwatch')) // what somebody wanted to begin with
  await pc.inFront(/^Overwatch\.exe$/, 40)
  await pc.strip()
  shortcut(hades)
  await page.getByText('Hades II only opens from here').waitFor()
  await gone('Hades2.exe')
  await check('the window over the game', pc.whole)
  await check('the game that was opened here', () => assert.ok(pc.runs('Overwatch.exe')))
  pc.endAll('Overwatch.exe')
  await gone('Overwatch.exe')
  shortcut(overwatch)
  await check('a game that starts itself again', () => stay('Overwatch.exe'))
  await tab('Monitor')
  await history.getByText('Hades II was closed: not opened in PC Bang').waitFor()
  await watch(7).getByRole('heading', { name: 'Playing Overwatch' }).waitFor()
  step('with a code, a game has to be opened here once. After that it may start itself again')

  const games = counter.getByRole('switch', { name: /^Games only through PC Bang/ })
  await games.tap()
  await pc.pause(3000) // until the PC has heard of it
  shortcut(fortnite)
  await until('Fortnite runs', () => pc.runs('FortniteClient-Win64-Shipping.exe'))
  await check('games without the rule', () => stay('FortniteClient-Win64-Shipping.exe', 'Overwatch.exe'))
  await games.tap()
  pc.helper('tell', 'sleep')
  await history.getByText('The PC went to sleep').waitFor()
  await history.getByText(/^The signal is back after/).waitFor()
  step('the iPad turned the rule off and on again, and heard that the PC went to sleep and woke up')

  pc.endAll('Overwatch.exe', 'FortniteClient-Win64-Shipping.exe', 'steam.exe', 'wallpaper64.exe')
  const other = await otherPc()
  await pc.again()
  await pc.whole()
  await button('This PC').click()
  await click(button('Join another PC'))
  await click(page.getByRole('button', { name: /^A seat at OTHER-PC/ }))
  await page.getByRole('heading', { name: 'Asking the counter' }).waitFor()
  await check('the counter here', () => counter.getByText('PC Bang was closed on the PC. This page is back as soon as it opens again').waitFor())
  const there = await pc.openCounter(`http://${OTHER}:8787`)
  await there.enter(other.pin)
  await there.counter.getByText(`${process.env.COMPUTERNAME} would like to be a seat`).first().waitFor()
  await there.counter.getByRole('button', { name: 'Let it in' }).tap()
  await page.locator('.plate[aria-label="Seat 8"]').waitFor()
  await there.watch(8).getByText(process.env.COMPUTERNAME).waitFor()
  const second = await there.sell(8)
  await pc.typeCode(second)
  await click(board('Overwatch'))
  await pc.inFront(/^Overwatch\.exe$/, 40)
  await pc.strip()
  await there.tab('Monitor')
  await there.watch(8).getByRole('heading', { name: 'Playing Overwatch' }).waitFor()
  await check('how long the way to the other PC takes', () => there.watch(8).getByText(/\d ms$/).waitFor())
  step('became seat 8 at another PC that Tailscale knows, once the counter there had let it in. Its codes and games work there')

  await there.endSession(8)
  await page.locator('.dock').getByText(/^Until .* closes$/).waitFor()
  await there.slip.getByRole('button', { name: 'Remove PC' }).tap()
  await there.counter.locator('dialog').getByRole('button', { name: 'Remove PC' }).tap()
  await page.getByRole('heading', { name: 'The counter did not let this PC in' }).waitFor()
  await check('the window after that', () => until('it is whole again', () => {
    const window = pc.appWindow()
    return window.maximized && !window.on_top
  }))
  await click(button('Do something else'))
  await click(page.getByRole('button', { name: /^Its own PC bang/ }))
  await page.getByText(`Code 7-${code}`).waitFor({ timeout: 40_000 })
  await watch(7).getByRole('heading', { name: /^(Playing Overwatch|At the PC)$/ }).waitFor()
  step('the other counter removed it. Then it ran its own PC bang again, with the time that was left there')

  other.server.kill()
  pc.helper('tell', 'off')
  await counter.getByText('The PC was turned off. This page is back as soon as it is on again').waitFor()
  await pc.ended()
  step('Windows turned off, and the iPad knew that too')
})
