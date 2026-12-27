// Checks the installed Windows program through its own window (WebView2 remote debugging).
// Usage: node tests/installed.mjs <MonsterFX.exe> <output folder>
import { spawn } from 'node:child_process'
import { existsSync, mkdirSync, statSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'
const { chromium } = createRequire(import.meta.url)('playwright')
const exe = resolve(process.argv[2]), out = resolve(process.argv[3])
mkdirSync(out, { recursive: true })
const app = spawn(exe, [], { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9333' }, stdio: 'ignore' })
let exited = null
app.on('exit', (c) => (exited = c))
let bad = 0
const lines = [], ok = (n, v, x = '') => { if (!v) bad++; const l = `${v ? 'ok   ' : 'FAIL '} ${n} ${x ? JSON.stringify(x) : ''}`; lines.push(l); console.log(l) }
let b, why
for (let i = 0; i < 60 && !b; i++) { await new Promise((r) => setTimeout(r, 1000)); b = await chromium.connectOverCDP('http://127.0.0.1:9333')
    .catch((e) => { why = String(e).slice(0, 500); return null }); if (exited !== null) break }
ok('the program starts and shows its window', !!b, b ? '' : { exited, why })
if (b) {
  let p
  for (let i = 0; i < 60 && !p; i++) { p = b.contexts().flatMap((c) => c.pages()).find((x) => x.url().includes('tauri')); if (!p) await new Promise((r) => setTimeout(r, 500)) }
  if (!p) { ok('the window has a page', false); app.kill(); process.exit(1) }
  p.setDefaultTimeout(30000)
  const errs = []
  p.on('pageerror', (e) => errs.push(e.message))
  const shot = (n) => p.screenshot({ path: join(out, n + '.png') }).catch((e) => console.log('no picture', String(e).slice(0, 100)))
  const rpc = (c, a = {}) => p.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke('rpc', { cmd: c, args: a }), [c, a])
  const until = async (f, ms) => { const e = Date.now() + ms; for (;;) { const v = await f(); if (v || Date.now() > e) return v; await new Promise((r) => setTimeout(r, 300)) } }
  const step = async (n, f) => { try { await f() } catch (e) { ok(n, false, String(e).slice(0, 400)); await shot('failed ' + n) } }
  await step('welcome', async () => { await p.getByText('Welcome to MonsterFX').waitFor(); await shot('1 welcome'); await p.getByRole('button', { name: 'Skip' }).click(); ok('welcome screen', true) })
  await step('sample', async () => { await p.getByRole('button', { name: 'Open the sample project' }).click(); await p.locator('[data-clip]').first().waitFor(); ok('the installed sample project opens', true); await until(async () => !(await rpc('project')).missing?.length, 5000); await new Promise((r) => setTimeout(r, 6000)); await shot('2 editor') })
  const stats = await rpc('stats').catch((e) => String(e)); writeFileSync(join(out, 'stats.json'), JSON.stringify(stats, null, 1)); ok('graphics start', !!stats.gpu, { gpu: stats.gpu, error: stats.gpu_error, frame: stats.preview })
  await step('edit', async () => { const n = async () => (await rpc('project')).project.tracks.flatMap((t) => t.clips).length, a = await n(); await p.locator('.rail button', { hasText: 'Text' }).click(); await p.locator('aside .pic').first().click(); ok('a title can be added', await until(async () => (await n()) === a + 1, 8000)); await new Promise((r) => setTimeout(r, 4000)); await shot('3 title'); await p.keyboard.press('Control+z'); ok('undo', await until(async () => (await n()) === a, 8000)) })
  await step('play', async () => { const t = () => p.locator('.tc').textContent(), a = await t(); await p.locator('.playb').click(); await new Promise((r) => setTimeout(r, 3000)); await p.locator('.playb').click(); ok('playback runs', (await t()) !== a, await t()) })
  await step('export', async () => {
    const f = join(out, 'installed.mp4')
    await rpc('edit', { cmds: [{ op: 'set_export', patch: { container: 'mp4', codec: 'h264', encoder: 'software', width: 426, height: 240 } }], label: 'Export' })
    await rpc('export', { settings: { ...(await rpc('project')).project.export, range: [0, 705600000 * 3] }, path: f })
    const j = await until(async () => (await rpc('jobs')).find((j) => j.kind === 'export' && j.state !== 'running'), 150000)
    ok('export finishes and is verified', j?.state === 'done' && existsSync(f) && statSync(f).size > 10000, j?.detail?.report ?? j)
  })
  await step('arabic', async () => { await rpc('settings_set', { patch: { language: 'ar' } }); await new Promise((r) => setTimeout(r, 2500)); await shot('4 arabic'); ok('Arabic interface', (await p.evaluate(() => document.documentElement.dir)) === 'rtl'); await rpc('settings_set', { patch: { language: 'en' } }) })
  ok('no interface errors', !errs.length, errs)
  await rpc('project_save', {}).catch(() => {})
  await p.evaluate(() => window.__TAURI_INTERNALS__.invoke('quit')).catch(() => {})
  ok('the program closes', await until(() => exited !== null, 15000))
}
writeFileSync(join(out, 'installed.txt'), lines.join('\n') + '\n')
if (exited === null) app.kill()
process.exit(bad ? 1 : 0)
