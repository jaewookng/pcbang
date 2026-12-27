// What the stories share: the real server, browsers for the adults and the PCs, and a report at the end. It needs the
// server's .venv and Chrome, or Edge on Windows, which is the engine the Windows app uses too. Adults have Safari's
// engine if `npx playwright-core install webkit` has fetched it, or else the same as the PCs.
import { spawn } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { stripVTControlCharacters } from 'node:util'
import { chromium, webkit } from 'playwright-core'

const windows = process.platform === 'win32'
const folder = join(import.meta.dirname, '..', 'server')
const python = process.env.PYTHON ?? join(folder, windows ? '.venv/Scripts/python.exe' : '.venv/bin/python')

/** GitHub shows this form on the page of the run. */
const annotation = (text) => '::error::' + stripVTControlCharacters(text).replaceAll('%', '%25').replaceAll('\r', '').replaceAll('\n', '%0A')

export const step = (name) => console.log(`  ${name}`)
export const ipad = { viewport: { width: 1180, height: 796 }, hasTouch: true, isMobile: true }
export const phone = { viewport: { width: 390, height: 664 }, hasTouch: true, isMobile: true, deviceScaleFactor: 2 }

/** Plays `story` with everything that it starts, puts it all away again and ends the program. */
export async function perform(port, story) {
  const top = mkdtempSync(join(tmpdir(), 'pcbang-'))
  const programs = []
  let log = ''
  const problems = []
  let browser, safari

  /** A program of this story, which ends with it at the latest. */
  function run(file, args, options = {}) {
    const program = spawn(file, args, options)
    programs.push(program)
    for (const out of [program.stdout, program.stderr]) out?.on('data', (d) => (log += d))
    program.on('error', (e) => (log += e))
    program.over = new Promise((done) => program.on('exit', done))
    return program
  }

  async function until(what, test, seconds = 15) {
    for (const end = Date.now() + seconds * 1000; Date.now() < end; ) {
      const value = await test()
      if (value) return value
      await new Promise((r) => setTimeout(r, 50))
    }
    throw new Error(`timed out: ${what}\n${log.slice(-3000)}`)
  }

  /** The real server, once it answers. */
  async function serve(...args) {
    const server = run(python, ['-m', 'pcbang', '--port', String(port), '--host', '127.0.0.1', ...args], { cwd: folder })
    await until('server', () => fetch(`http://127.0.0.1:${port}/api/ping`).then((r) => r.ok, () => false))
    return server
  }

  /** Every screen gets a browser profile of its own, as if it were another device. */
  async function open(url, options) {
    const context = await (options.hasTouch ? safari : browser).newContext({ locale: 'en-US', ...options })
    await context.addInitScript(() => (window.print = () => (window.printed = document.querySelector('.paper')?.textContent ?? ''))) // the real one waits for somebody
    const page = await context.newPage()
    page.setDefaultTimeout(8000)
    page.on('pageerror', (e) => problems.push(`${url}: ${e.stack}`))
    page.on('console', (m) => m.type() === 'error' && !/status of 4\d\d|ERR_CONNECTION_REFUSED|could(n't| not) connect|WebSocket/i.test(m.text()) && problems.push(`${url}: ${m.text()}`))
    await page.goto(url)
    return page
  }

  /** A picture, if somebody wants to look at them: `SHOTS=folder npm run story`. */
  const shot = async (page, name) => process.env.SHOTS && page.screenshot({ path: join(process.env.SHOTS, `${name}.png`) })

  try {
    browser = await chromium.launch({ channel: windows ? 'msedge' : 'chrome' })
    safari = existsSync(webkit.executablePath()) ? await webkit.launch() : browser
    step(`the counter runs in ${safari.browserType().name()} ${safari.version()}, the PCs in ${browser.version()}`)
    await story({ top, run, serve, open, until, shot, log: () => log })
  } catch (e) {
    problems.unshift(e.stack)
    const shots = join(import.meta.dirname, 'failed')
    mkdirSync(shots, { recursive: true })
    const pages = [...new Set([safari, browser])].flatMap((b) => b?.contexts() ?? []).flatMap((c) => c.pages())
    for (const [i, page] of pages.entries()) await page.screenshot({ path: join(shots, `${port}-${i}.png`) }).catch(() => {})
  }
  for (const program of programs) program.kill('SIGKILL')
  await browser?.close()
  if (safari !== browser) await safari?.close()
  await Promise.all(programs.map((p) => p.exitCode ?? p.signalCode ?? p.over))
  rmSync(top, { recursive: true, force: true, maxRetries: 5 })
  for (const p of problems) console.log(process.env.GITHUB_ACTIONS ? annotation(p) : p)
  process.exit(problems.length ? 1 : 0)
}
