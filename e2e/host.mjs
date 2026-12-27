// A server with a proxy in front of it that takes care of the encryption, as compose.yaml sets it up: an adult starts a
// family there, and a PC joins it from elsewhere. For a server that nobody has set up yet, after `cargo build -p
// pcbang-guard` in src-tauri: node e2e/host.mjs https://play.example.com CODE
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const [at, setUpCode] = process.argv.slice(2)
const { origin, protocol } = new URL(at)
const app = join(import.meta.dirname, '..', 'src-tauri')
const folder = mkdtempSync(join(tmpdir(), 'pcbang-'))

let cookie = ''
async function post(path, body = {}) {
  const answer = await fetch(new URL(`/api/${path}`, at), { method: 'POST', headers: { 'content-type': 'application/json', origin, cookie }, body: JSON.stringify(body) })
  const text = await answer.text()
  assert.equal(answer.status, 200, `${path}: ${text}`)
  return { answer, words: JSON.parse(text) }
}

async function until(what, test, seconds = 20) {
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await new Promise((r) => setTimeout(r, 5))) {
    try {
      const value = test()
      if (value) return value
    } catch {}
  }
  throw new Error(`timed out: ${what}`)
}

/** Keeps the last of each kind of message. */
function line(url, headers) {
  const [socket, last] = [new WebSocket(url, { headers }), {}]
  socket.onmessage = ({ data }) => {
    const words = JSON.parse(data)
    last[words.type] = words
  }
  return { socket, last, open: until(url, () => socket.readyState === WebSocket.OPEN) }
}

const { answer } = await post('set-up', { code: setUpCode, login: 'Sejin', password: 'kimchi stew', family: 'Home', zone: 'Asia/Seoul', language: 'en' })
const cookies = answer.headers.getSetCookie()
if (protocol === 'https:') assert.ok(cookies.every((one) => /; Secure/i.test(one)) && answer.headers.has('strict-transport-security'), `${cookies}`)
cookie = cookies.map((one) => one.split(';')[0]).join('; ')
const { number, code } = (await post('seats', { name: 'Min' })).words

const guard = spawn(process.env.GUARD ?? join(app, 'target/debug/pcbang-guard'), ['--dev', '--folder', folder, '--games', join(app, 'games.json')], { stdio: ['ignore', 'ignore', 'inherit'] })
try {
  const desk = await until('the guard', () => JSON.parse(readFileSync(join(folder, 'door.json'), 'utf8')))
  const pc = line(`ws://127.0.0.1:${desk.port}/${desk.word}/1`)
  await pc.open
  pc.socket.send(JSON.stringify({ type: 'join', at, code }))
  await until('the PC has joined', () => assert.ok(!pc.last.refused, JSON.stringify(pc.last.refused)) ?? (pc.last.face.online && pc.last.face.seat === number))
  const counter = line(`${origin.replace('http', 'ws')}/ws/counter`, { cookie, origin })
  await until('the counter sees it', () => counter.last.live.pcs[number].online)
  const before = pc.last.face.day.allow
  const tapped = performance.now()
  await post(`seats/${number}/time`, { minutes: 15 })
  await until('the PC knows of more time', () => pc.last.face.day.allow === before + 900)
  console.log(`  ${origin}: a family, a PC that joined with a code, and 15 minutes more that it knew of after ${Math.round(performance.now() - tapped)} ms`)
} finally {
  guard.kill()
  rmSync(folder, { recursive: true, force: true })
}
process.exit()
