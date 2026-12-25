// One evening through the real screens and the real server: pairing, joining, paying, eating, leaving.
// Run it with `npm run story` after `npm run build`. It needs the server's .venv and Chrome, or Edge
// on Windows, which is the engine the Windows app uses too. The counter is an iPad, with Safari's
// engine if `npx playwright-core install webkit` has fetched it, or else with the same as the seats.
import { spawn } from 'node:child_process'
import { existsSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { stripVTControlCharacters } from 'node:util'
import assert from 'node:assert/strict'
import { chromium, webkit } from 'playwright-core'

const windows = process.platform === 'win32'
const folder = join(import.meta.dirname, '..', 'server')
const python = process.env.PYTHON ?? join(folder, windows ? '.venv/Scripts/python.exe' : '.venv/bin/python')
const port = 8794
// Not `localhost`: browsers trust that name more than the LAN address that seats use.
const base = `http://counter.test:${port}`

const server = spawn(python, ['-m', 'pcbang', '--data', ':memory:', '--port', String(port), '--host', '127.0.0.1'], { cwd: folder })
let log = ''
server.stdout.on('data', (d) => (log += d))
server.stderr.on('data', (d) => (log += d))
server.on('error', (e) => (log += e))

async function until(what, test) {
  for (let i = 0; i < 150; i++) {
    const value = await test()
    if (value) return value
    await new Promise((r) => setTimeout(r, 100))
  }
  throw new Error(`timed out: ${what}\n${log}`)
}

let browser, safari
const problems = []

/** Every screen gets a browser profile of its own, as if it were another PC. */
async function open(path, options) {
  const context = await (options.hasTouch ? safari : browser).newContext({ locale: 'en-US', ...options })
  await context.addInitScript(() => (window.print = () => (window.printed = true))) // the real one waits for somebody
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  page.on('pageerror', (e) => problems.push(`${path}: ${e.stack}`))
  page.on('console', (m) => m.type() === 'error' && !/status of 4\d\d|ERR_CONNECTION_REFUSED|WebSocket/.test(m.text()) && problems.push(`${path}: ${m.text()}`))
  await page.goto((options.hasTouch ? `http://127.0.0.1:${port}` : base) + path)
  return page
}
const step = (name) => console.log(`  ${name}`)

/** GitHub shows this form on the page of the run. */
const annotation = (text) => '::error::' + stripVTControlCharacters(text).replaceAll('%', '%25').replaceAll('\r', '').replaceAll('\n', '%0A')

try {
  const password = (await until('password', () => log.match(/password is\s+(\S+)/)))[1]
  await until('server', () => fetch(`http://127.0.0.1:${port}/api/ping`).then((r) => r.ok, () => false))
  browser = await chromium.launch({ channel: windows ? 'msedge' : 'chrome', args: ['--host-resolver-rules=MAP counter.test 127.0.0.1'] })
  safari = existsSync(webkit.executablePath()) ? await webkit.launch() : browser
  console.log(`  the counter runs in ${safari.browserType().name()} ${safari.version()}, the seats in ${browser.version()}`)

  const counter = await open('/counter', { viewport: { width: 1180, height: 796 }, hasTouch: true, isMobile: true })
  const tile = (n) => counter.locator(`.tile[aria-label="Seat ${n}"]`)
  const slip = counter.locator('.seat')
  const rail = counter.locator('.rail')
  const back = counter.locator('.back') // to the list, which is behind the slip of the seat that was picked
  const tab = (name) => counter.locator('nav').getByRole('button', { name })
  await counter.fill('input[type=password]', 'wrong')
  await counter.keyboard.press('Enter')
  await counter.getByText('Wrong password').waitFor()
  await counter.fill('input[type=password]', password)
  await counter.keyboard.press('Enter')
  await tile(3).waitFor()
  step('counter: wrong password refused, first-start password accepted')

  await tile(3).tap()
  await slip.getByText('PC off').waitFor()
  await slip.getByRole('button', { name: 'Pair PC' }).tap()
  const code = (await slip.locator('.code').textContent()).trim()
  const seat = async (n) => {
    const p = await open('/seat', { viewport: { width: 1366, height: 768 } })
    await p.getByPlaceholder('Seat number').fill(String(n))
    await p.getByPlaceholder('Code').fill(code)
    await p.getByRole('button', { name: 'Pair' }).click()
    await p.getByText('This seat is free').waitFor()
    return p
  }
  const [three, five] = [await seat(3), await seat(5)]
  await slip.getByText('Ready').waitFor()
  step('two seats paired with one code, counter sees them online')

  await three.getByRole('button', { name: 'Become a member' }).click()
  await three.getByPlaceholder('Name').fill('Mina')
  await three.getByPlaceholder('Member ID').fill('Mina')
  await three.getByPlaceholder('Password').fill('ramen123')
  await three.getByRole('button', { name: 'Become a member' }).click()
  await three.getByText('You are a member now').waitFor()
  await three.getByRole('button', { name: /3 h/ }).click()
  await three.getByRole('radio', { name: 'Cash' }).click()
  await three.getByRole('button', { name: 'Ask the counter' }).click()
  await three.getByText('Staff are on the way').waitFor()
  await counter.locator('.back.news').tap()
  await rail.getByText('3 h of play').waitFor()
  await rail.getByText('Mina').waitFor()
  await new Promise((r) => setTimeout(r, 990 - (Date.now() % 1000))) // as a second turns, a clock that lags shows 3:00:01
  await rail.getByRole('button', { name: 'Cash' }).tap()
  await three.locator('.signs .board').first().waitFor()
  assert.match(await three.locator('.time .digits').getAttribute('aria-label'), /^(3:00:00|2:59:\d\d)$/)
  step('joined, bought 3 h, PC opened once staff took the cash')

  assert.equal(await three.evaluate(() => isSecureContext), false)
  assert.equal(await three.getByRole('button', { name: 'Back to game' }).count(), 0)
  await three.locator('.signs .board').first().click()
  await three.locator('.dock').waitFor()
  await three.getByRole('button', { name: 'Open the home screen' }).click()
  await three.getByRole('button', { name: 'Back to game' }).click()
  await three.locator('.dock').waitFor()
  await three.locator('.dock button').last().click()
  await three.locator('.signs .board').first().waitFor()
  step('game started, home opened over it, and back to the game')

  await three.getByRole('button', { name: 'Order food' }).click()
  await three.locator('.dish', { hasText: 'Cheese ramen' }).click()
  await three.locator('.dish', { hasText: 'Cola' }).click()
  await three.getByRole('button', { name: 'One more Cola' }).click()
  await three.locator('.slip').getByRole('radio', { name: 'Cash' }).click()
  await three.getByRole('radio', { name: '₩10,000' }).click()
  await three.getByPlaceholder('Note for the kitchen').fill('No green onion')
  await three.getByRole('button', { name: 'Send order' }).click()
  await three.getByText('Received').waitFor()
  await rail.getByText('Cash ₩10,000, bring ₩1,500').waitFor()
  await rail.getByText('No green onion').waitFor()
  await rail.getByRole('button', { name: 'Start making' }).tap()
  await three.getByText('Being made').first().waitFor()
  await rail.getByRole('button', { name: 'Served' }).tap()
  await three.getByText('Served').waitFor()
  await rail.getByRole('button', { name: 'Cash' }).tap()
  await rail.getByText('Orders, calls and messages').waitFor()
  step('ramen ordered, made, served and paid')

  await three.getByRole('button', { name: 'Messages' }).click()
  await three.getByPlaceholder('Message').fill('My headset is broken')
  await three.keyboard.press('Enter')
  await rail.getByText('My headset is broken').waitFor()
  await rail.getByRole('button', { name: 'Reply' }).tap()
  await slip.getByPlaceholder('Message').fill('Bringing a new one')
  await counter.keyboard.press('Enter')
  await three.locator('.list').getByText('Bringing a new one').waitFor()
  await three.locator('.toast').getByText('Bringing a new one').waitFor()
  await back.tap()
  await rail.getByText('Orders, calls and messages').waitFor()
  step('message answered')

  await three.getByRole('button', { name: 'Step away' }).click()
  await three.getByText('Mina will be right back').waitFor()
  await three.getByPlaceholder('Password').fill('nope')
  await three.keyboard.press('Enter')
  await three.locator('.problem').waitFor()
  await three.getByPlaceholder('Password').fill('ramen123')
  await three.keyboard.press('Enter')
  await three.locator('.signs .board').first().waitFor()
  step('stepped away and came back')

  await tile(3).tap()
  await slip.getByRole('button', { name: 'Pause clock' }).tap()
  await three.getByText('The clock is stopped').waitFor()
  await slip.getByRole('button', { name: 'Resume clock' }).tap()
  await three.getByText('Until').waitFor()
  await slip.getByRole('button', { name: 'Move' }).tap()
  await tile(5).tap()
  await five.locator('.signs .board').first().waitFor()
  await three.getByText('This seat is free').waitFor()
  step('paused, resumed, moved from 3 to 5')

  const asMember = async (at) => {
    await at.getByRole('tab', { name: 'Member' }).click()
    await at.getByPlaceholder('Member ID').fill('mina')
    await at.getByPlaceholder('Password').fill('ramen123')
    await at.keyboard.press('Enter')
  }

  await tab('Menu').tap()
  await counter.getByRole('switch', { name: /Fries/ }).tap()
  await five.getByRole('button', { name: 'Order food' }).click()
  await five.locator('.out', { hasText: 'Fries' }).getByText('Sold out').waitFor()
  step('sold out at the counter, struck through at the seat')

  await five.getByRole('button', { name: 'End session' }).first().click()
  await five.getByText(/stay on your account/).waitFor()
  await five.locator('main').getByRole('button', { name: 'End session' }).click()
  await five.getByText('This seat is free').waitFor()
  await asMember(three)
  await three.locator('.signs .board').first().waitFor()
  await asMember(five)
  await five.getByText('You are still signed in at seat 3').waitFor()
  await five.getByRole('button', { name: 'Move here' }).click()
  await five.locator('.signs .board').first().waitFor()
  await three.getByText('This seat is free').waitFor()
  step('time kept on the account, signed in again, moved by themselves')

  await tab('Floor').tap()
  await tile(3).tap()
  await slip.getByRole('button', { name: /Pay later/ }).tap()
  await three.getByText('Time played').waitFor()
  await slip.getByText('Take payment and end').waitFor()
  await three.getByRole('button', { name: 'End session' }).first().click()
  await three.locator('main').getByRole('button', { name: 'End session' }).click()
  await three.getByText('Please pay at the counter').waitFor()
  await back.tap()
  await rail.getByRole('button', { name: 'Card' }).tap()
  await three.getByText('This seat is free').waitFor()
  step('postpaid guest left and paid')

  await tile(3).tap()
  await slip.getByRole('button', { name: /1 h/ }).tap()
  await slip.getByRole('button', { name: 'Card' }).tap()
  const label = await slip.getByRole('img', { name: /^Seat 3, Code \d{4}, 1 h$/ }).getAttribute('aria-label')
  const digits = label.match(/\d{4}/)[0]
  await tile(3).getByText(digits).waitFor()
  await slip.getByRole('button', { name: 'Print label' }).tap()
  await counter.waitForFunction(() => window.printed)
  await counter.emulateMedia({ media: 'print' })
  const paper = () => [...document.querySelectorAll('#app > *')].filter((e) => e.checkVisibility()).map((e) => e.firstElementChild.ariaLabel)
  assert.deepEqual(await counter.evaluate(paper), [label])
  await counter.emulateMedia({ media: null })
  step('an hour sold: its code is on the counter and all that is printed, and nothing has started yet')

  const typeCode = async (typed) => {
    await three.getByLabel('Code', { exact: true }).fill(typed)
    await three.keyboard.press('Enter')
  }
  await typeCode(digits === '0000' ? '1111' : '0000')
  await three.getByText('This code does not work').waitFor()
  await typeCode(digits)
  await three.getByText(`Code 3-${digits}`).waitFor()
  await slip.getByText(`Guest 3-${digits}`).waitFor()
  await slip.getByRole('button', { name: 'End session' }).tap()
  await counter.locator('dialog').getByRole('button', { name: 'End session' }).tap()
  await three.getByText('This seat is free').waitFor()
  await slip.getByRole('img', { name: `Seat 3, Code ${digits}` }).waitFor()
  await typeCode(`3-${digits}`)
  await three.getByText(`Code 3-${digits}`).waitFor()
  step('the code opened the seat, and once more after the session had ended early')

  await tab('Members').tap()
  await counter.getByPlaceholder('Name or ID').fill('min')
  await counter.locator('tbody tr', { hasText: 'Mina' }).tap()
  await counter.getByPlaceholder('At least 6 characters').fill('newpass1')
  await counter.getByRole('button', { name: 'Save' }).tap()
  await counter.getByText('Saved').waitFor()
  await counter.locator('.slip').getByRole('button', { name: /1 h/ }).tap()
  await counter.locator('.slip').getByRole('button', { name: 'Free time' }).tap()
  await counter.locator('.slip .total').getByText('3 h 5').waitFor()
  step('password changed, free hour given')

  await tab('Sales').tap()
  // 4,000 time + 8,500 food + 1,000 postpaid + 1,500 guest
  await counter.locator('.slip .sum').getByText('₩15,000').waitFor()
  await counter.locator('tbody tr', { hasText: 'Food' }).getByRole('button', { name: 'Void' }).tap()
  await counter.locator('dialog').getByRole('button', { name: 'Void' }).tap()
  await counter.locator('.slip .sum').getByText('₩6,500').waitFor()
  step('sales add up, and a void takes the money back out')

  await counter.reload()
  // Some browsers need no touch for sound or have none, and then the button is gone before anyone can tap it.
  await counter.getByRole('button', { name: 'Tap here to hear' }).tap({ timeout: 3000 }).catch(() => {})
  await counter.locator('.silent').waitFor({ state: 'detached' })
  await tile(3).tap()
  await slip.getByText('Sell time').waitFor()
  assert.equal(await rail.isVisible(), false)
  for (const [width, height] of [[820, 1156], [1600, 900]]) {
    await counter.setViewportSize({ width, height })
    await rail.waitFor()
    assert.ok((await slip.isVisible()) && !(await back.isVisible()))
    assert.ok(await counter.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${width} wide`)
  }
  step('opened again, still signed in: one tap for sound. Held upright, slip and list are both there')

  await three.getByRole('button', { name: '한국어' }).click()
  await three.getByRole('button', { name: '먹거리 주문' }).waitFor()
  assert.equal(await three.evaluate(() => document.documentElement.lang), 'ko')
  server.kill('SIGTERM')
  await three.getByText('카운터와 연결이 끊겼습니다').waitFor()
  await counter.getByText('No connection to the counter').waitFor()
  step('server stopped: both screens say so')
} catch (e) {
  problems.unshift(e.stack)
  const shots = join(import.meta.dirname, 'failed')
  mkdirSync(shots, { recursive: true })
  const pages = [...new Set([safari, browser])].flatMap((b) => b?.contexts() ?? []).flatMap((c) => c.pages())
  for (const [i, page] of pages.entries()) await page.screenshot({ path: join(shots, `${i}.png`) }).catch(() => {})
}
server.kill()
await browser?.close()
if (safari !== browser) await safari?.close()
for (const p of problems) console.log(process.env.GITHUB_ACTIONS ? annotation(p) : p)
process.exit(problems.length ? 1 : 0)
