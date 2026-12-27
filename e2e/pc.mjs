// One afternoon at one PC: the guard, the server, the window on the PC and the phone of an adult, all of them real.
// Only the games are not. It runs on a Mac or on Linux, where the guard works with stand-ins: `npm run story` after
// `npm run build` and, in src-tauri, `cargo build -p pcbang-guard --bins --examples`. What Windows itself does is in
// windows.mjs and wall.mjs.
import assert from 'node:assert/strict'
import { chmodSync, copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { createServer } from 'vite'
import { ipad, perform, phone, step } from './stage.mjs'

const port = 8796
const app = join(import.meta.dirname, '..', 'src-tauri')
const guard = process.env.GUARD ?? join(app, 'target/debug/pcbang-guard')
const waits = join(dirname(guard), 'examples', 'waits')

await perform(port, async ({ top, run, serve, open, until, shot }) => {
  // Four games and one program that is none. Each of them only waits to be ended.
  const games = join(top, 'games')
  const place = (name, file = name) => join(games, name, `${file}.exe`)
  const wall = []
  for (const [id, name, game] of [['overwatch', 'Overwatch', true], ['minecraft', 'Minecraft', true], ['stardew', 'Stardew Valley', true], ['roblox', 'Roblox', true], ['browser', 'Browser', false]]) {
    const path = place(name)
    mkdirSync(dirname(path), { recursive: true })
    copyFileSync(waits, path)
    chmodSync(path, 0o755)
    wall.push({ id, name, game, path, ...(game && { programs: [`${name}.exe`] }) })
  }
  const list = join(top, 'games.json')
  writeFileSync(list, JSON.stringify(wall))
  const play = (name) => run(place(name), [])
  const ended = (program, seconds) => until('the game is ended', () => program.exitCode !== null || program.signalCode !== null, seconds)
  const runs = (program) => program.exitCode === null && program.signalCode === null

  // The service. On a real PC, Windows starts it.
  const folder = join(top, 'guard')
  mkdirSync(folder)
  writeFileSync(join(folder, 'setup.txt'), 'open sesame')
  const guardian = () => run(guard, ['--dev', '--folder', folder, '--games', list], { env: { ...process.env, PCBANG_GAMES: games, PCBANG_HOME_PORT: String(port) } })
  guardian()
  const desk = JSON.parse(await until('the door of the guard', () => {
    try {
      return readFileSync(join(folder, 'door.json'), 'utf8')
    } catch {}
  }))
  const vite = await createServer({ root: join(import.meta.dirname, '..'), server: { port: 5173, strictPort: false }, logLevel: 'error' })
  await vite.listen()
  const screen = `${vite.resolvedUrls.local[0].replace('127.0.0.1', 'localhost')}pc.html?desk=${encodeURIComponent(`ws://127.0.0.1:${desk.port}/${desk.word}/1`)}`

  try {
    const pc = await open(screen, { viewport: { width: 1100, height: 680 } })
    const before = play('Overwatch')
    await pc.getByText('Which counter does this PC belong to?').waitFor()
    await shot(pc, 'pc-set-up')
    await new Promise((r) => setTimeout(r, 2500))
    assert.ok(runs(before), 'a PC that belongs to nobody has no rules')
    before.kill()

    // The counter runs on this PC, and one adult starts it
    const home = () => serve('--home', '--setup', join(folder, 'setup.txt'), '--data', join(top, 'pcbang.db'))
    let server = await home()
    await pc.getByRole('tab', { name: 'Start one on this PC' }).click()
    await pc.getByLabel('Your name').fill('Sejin')
    await pc.getByLabel('Password').fill('kimchi stew')
    await pc.getByLabel('Who plays here?').fill('Min')
    await pc.getByRole('button', { name: 'Start' }).click()
    await pc.getByText('Seat').or(pc.locator('.seat')).first().waitFor()
    assert.equal(await pc.locator('.seat').textContent(), '7')
    step('set up on the PC itself, which is seat 7')

    const adult = await open(`http://127.0.0.1:${port}/`, phone)
    await adult.getByLabel('Name').fill('Sejin')
    await adult.getByLabel('Password').fill('kimchi stew')
    await adult.getByRole('button', { name: 'Sign in' }).tap()
    await adult.getByRole('button', { name: /Min/ }).tap()
    const act = (path, body = {}) => adult.evaluate(async ([path, body]) => (await fetch(`/api/seats/7/${path}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) })).status, [path, body])
    const always = Array(7).fill({ minutes: 60, from: 0, to: 29 * 60 })
    assert.equal(await act('plan', { limits: true, week: always }), 200)
    await pc.getByText('of 1 h').waitFor()
    await pc.locator('.board').nth(4).waitFor()
    await shot(pc, 'pc-games')
    step('an hour a day, and the wall shows what this PC has')

    const direct = play('Minecraft')
    await ended(direct, 4)
    await pc.getByRole('heading', { name: 'Open Minecraft here' }).waitFor()
    await shot(pc, 'pc-elsewhere')
    const browser = play('Browser')
    await pc.getByRole('button', { name: 'Open Minecraft' }).click()
    await pc.locator('.strip').waitFor()
    const good = play('Minecraft')
    await pc.locator('.strip').getByText('Time left today').waitFor()
    await adult.getByText(/^Minecraft, /).first().waitFor()
    await new Promise((r) => setTimeout(r, 2500))
    assert.ok(runs(good) && runs(browser))
    await shot(pc, 'pc-strip')
    await shot(adult, 'phone-playing')
    step('a game opened elsewhere is ended, the same game from PC Bang runs, and other programs are left alone')

    // While something allowed is open, another one does not get in the way
    await ended(play('Roblox'), 4)
    await pc.locator('.strip').waitFor()
    assert.ok(runs(good))

    // Nobody can get rid of the rules by getting rid of the rest: no window, no server
    const url = pc.url()
    await pc.goto('about:blank')
    server.kill('SIGKILL')
    await server.over
    await ended(play('Roblox'), 4)
    assert.ok(runs(good), 'what was allowed goes on')
    await pc.goto(url)
    await pc.locator('.clock').waitFor()
    await pc.getByText('Counter is away').waitFor()
    await shot(pc, 'pc-away')
    server = await home()
    await pc.getByText('Counter is away').waitFor({ state: 'detached', timeout: 60_000 })
    step('the rules hold with the window closed and the counter gone')

    // Snacks and wishes
    await adult.getByRole('button', { name: 'Settings' }).tap()
    for (const snack of ['Gimbap', 'Banana milk']) {
      await adult.getByPlaceholder('New snack').fill(snack)
      await adult.getByRole('button', { name: 'Add', exact: true }).tap()
      await adult.getByText(snack, { exact: true }).waitFor()
    }
    await adult.getByRole('button', { name: 'Back' }).tap()
    await pc.getByRole('button', { name: 'Snacks' }).click()
    await pc.getByRole('button', { name: 'One more Gimbap' }).click()
    await pc.getByRole('button', { name: 'One more Banana milk' }).click()
    await pc.getByRole('button', { name: 'One more Banana milk' }).click()
    await shot(pc, 'pc-snacks')
    await pc.getByRole('button', { name: 'Order' }).click()
    await adult.getByText('Min would like').waitFor()
    await adult.getByRole('button', { name: 'On its way' }).tap()
    await pc.getByText('On its way', { exact: true }).waitFor()
    await shot(pc, 'pc-order')
    step('snacks ordered on the PC and accepted on the phone')

    // The time is used up while a game is open. The phone shows this seat, and what waits is on top of it
    await adult.getByRole('button', { name: /Min/ }).last().tap()
    assert.equal(await act('time', { minutes: -60 }), 200)
    await pc.getByText(/closes in a minute|until Minecraft closes/).first().waitFor()
    await shot(pc, 'pc-closing')
    await pc.getByRole('button', { name: 'More time' }).first().click()
    await pc.getByLabel('What for?').fill('One more night, then I sleep')
    await pc.getByRole('button', { name: 'Ask for 30 min' }).click()
    await adult.getByText('Min asks for 30 min').waitFor()
    await shot(adult, 'phone-asked')
    await adult.getByRole('button', { name: 'Give 15 min' }).tap()
    await pc.getByText('You got 15 min more').waitFor()
    await shot(pc, 'pc-got-time')
    assert.ok(runs(good), 'the extra time came before the game was closed')
    step('time ran out, more was asked for and given')

    // A code from a label
    await adult.getByRole('button', { name: 'Codes' }).tap()
    await adult.getByRole('button', { name: 'Code for 1 h' }).tap()
    const code = (await adult.locator('.label').getAttribute('aria-label')).match(/code (\d+)/)[1]
    await adult.getByRole('button', { name: 'Print label' }).tap()
    assert.match(await adult.evaluate(() => window.printed), new RegExp(code))
    await pc.getByPlaceholder('0000').fill(code)
    await pc.getByRole('button', { name: 'Use it' }).click()
    await pc.getByText('The code is good for 1 h').waitFor()
    step('a code from the counter added an hour')

    // Stopped for today: the game gets its minute, then it is closed
    await adult.getByRole('button', { name: 'Stop games for today' }).tap()
    await pc.getByRole('button', { name: 'Games', exact: true }).click()
    await pc.getByText(/An adult has stopped games until/).first().waitFor()
    await shot(pc, 'pc-stopped')
    await pc.locator('.board[aria-label="Overwatch"]').click()
    await pc.getByRole('heading', { name: 'Overwatch cannot open now' }).waitFor()
    await adult.getByRole('button', { name: 'Allow games again' }).tap()
    await pc.getByRole('heading', { name: 'Overwatch can open now' }).waitFor()
    await pc.getByText('Minecraft closes in a minute').waitFor({ state: 'detached', timeout: 2000 })
    await shot(pc, 'pc-can-open')
    await pc.getByRole('button', { name: 'Not now' }).click()
    await pc.getByText(/of 1 h/).first().waitFor()
    assert.ok(runs(good))

    await adult.getByRole('button', { name: 'Messages' }).tap()
    await adult.getByPlaceholder('Write a message').fill('Dinner is ready')
    await adult.getByRole('button', { name: 'Send' }).tap()
    await pc.getByText('Counter: Dinner is ready').waitFor()
    await pc.getByRole('button', { name: /^Messages/ }).click()
    await shot(pc, 'pc-talk')
    await pc.getByRole('button', { name: 'What the counter sees' }).click()
    await shot(pc, 'pc-sees')
    step('stopped, allowed again, and a message read out')

    // The counter lets the PC go, and nothing is left of the rules
    await adult.getByRole('button', { name: 'PC', exact: true }).tap()
    await shot(adult, 'phone-pc')
    await adult.getByRole('button', { name: 'Let this PC go' }).tap()
    await adult.getByRole('dialog').getByRole('button', { name: 'Let this PC go' }).tap()
    await pc.getByText('Which counter does this PC belong to?').waitFor()
    const free = play('Roblox')
    await new Promise((r) => setTimeout(r, 2500))
    assert.ok(runs(free) && runs(good) && runs(browser))
    step('let go, and every game is free')

    // Another counter, or the same one: with an address and a code
    await adult.getByLabel('Who plays here?').fill('Hana')
    await adult.getByRole('button', { name: 'Next' }).tap()
    const door = (await adult.locator('strong.sign').textContent()).trim()
    await shot(adult, 'phone-join')
    await pc.getByRole('tab', { name: 'Join a counter' }).click()
    await pc.getByLabel('Address of the counter').fill(`127.0.0.1:${port}`)
    await pc.getByLabel('Code', { exact: true }).fill('ABCD EFGH')
    await pc.getByRole('button', { name: 'Join', exact: true }).click()
    await pc.getByText('That code is wrong or too old').waitFor()
    await pc.getByLabel('Code', { exact: true }).fill(door.toLowerCase())
    await pc.getByRole('button', { name: 'Join', exact: true }).click()
    await pc.locator('.clock').waitFor()
    assert.equal(await pc.locator('.who').textContent(), 'Hana')
    await adult.getByText('On, no game is open').or(adult.getByText('On, but nobody is there')).or(adult.getByText('Roblox, just now')).first().waitFor()
    step('joined again with a code, after a wrong one')
  } finally {
    await vite.close()
  }
})
