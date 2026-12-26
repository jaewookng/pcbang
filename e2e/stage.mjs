// What the stories share: the real server, browsers for the iPad and the PCs, and a report at the end. It needs the
// server's .venv and Chrome, or Edge on Windows, which is the engine the Windows app uses too. The iPad has Safari's
// engine if `npx playwright-core install webkit` has fetched it, or else the same as the PCs.
import { spawn } from 'node:child_process'
import { existsSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { stripVTControlCharacters } from 'node:util'
import { chromium, webkit } from 'playwright-core'

const windows = process.platform === 'win32'
const folder = join(import.meta.dirname, '..', 'server')
const python = process.env.PYTHON ?? join(folder, windows ? '.venv/Scripts/python.exe' : '.venv/bin/python')

/** GitHub shows this form on the page of the run. */
const annotation = (text) => '::error::' + stripVTControlCharacters(text).replaceAll('%', '%25').replaceAll('\r', '').replaceAll('\n', '%0A')

export const step = (name) => console.log(`  ${name}`)

/** Runs `story` with a server that was started with `args`, and ends the program. */
export async function perform(port, args, story) {
  const server = spawn(python, ['-m', 'pcbang', '--data', ':memory:', '--port', String(port), '--host', '127.0.0.1', ...args], { cwd: folder })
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
  async function open(url, options) {
    const context = await (options.hasTouch ? safari : browser).newContext({ locale: 'en-US', ...options })
    await context.addInitScript(() => (window.print = () => (window.printed = true))) // the real one waits for somebody
    if (options.script) await context.addInitScript(options.script.run, options.script.with)
    const page = await context.newPage()
    page.setDefaultTimeout(8000)
    page.on('pageerror', (e) => problems.push(`${url}: ${e.stack}`))
    page.on('console', (m) => m.type() === 'error' && !/status of 4\d\d|ERR_CONNECTION_REFUSED|could(n't| not) connect|WebSocket/i.test(m.text()) && problems.push(`${url}: ${m.text()}`))
    await page.goto(url)
    return page
  }

  try {
    await until('server', () => fetch(`http://127.0.0.1:${port}/api/ping`).then((r) => r.ok, () => false))
    browser = await chromium.launch({ channel: windows ? 'msedge' : 'chrome', args: ['--host-resolver-rules=MAP *.test 127.0.0.1'] })
    safari = existsSync(webkit.executablePath()) ? await webkit.launch() : browser
    step(`the counter runs in ${safari.browserType().name()} ${safari.version()}, the seats in ${browser.version()}`)
    await story({ open, until, server, log: () => log })
  } catch (e) {
    problems.unshift(e.stack)
    const shots = join(import.meta.dirname, 'failed')
    mkdirSync(shots, { recursive: true })
    const pages = [...new Set([safari, browser])].flatMap((b) => b?.contexts() ?? []).flatMap((c) => c.pages())
    for (const [i, page] of pages.entries()) await page.screenshot({ path: join(shots, `${port}-${i}.png`) }).catch(() => {})
  }
  server.kill()
  await browser?.close()
  if (safari !== browser) await safari?.close()
  for (const p of problems) console.log(process.env.GITHUB_ACTIONS ? annotation(p) : p)
  process.exit(problems.length ? 1 : 0)
}
