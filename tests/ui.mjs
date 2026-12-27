// Drives the interface in Chromium against the real engine and a mock AI server.
// Usage: node tests/ui.mjs [path to mfx-dev]     Needs Playwright with Chromium.
import { spawn } from 'node:child_process'
import { existsSync, mkdtempSync, readdirSync, rmSync, statSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { KEY, mock } from './mock-ai.mjs'
const { chromium } = createRequire(import.meta.url)('playwright')
const root = join(dirname(fileURLToPath(import.meta.url)), '..'), bin = process.argv[2] ?? join(root, 'target/release/mfx-dev'), tmp = mkdtempSync(join(tmpdir(), 'mfx-ui-')), PORT = 4197, TPS = 705600000
const shots = process.env.SHOTS
const run = (...a) => new Promise((r, x) => spawn(bin, a, { stdio: 'ignore' }).on('exit', (c) => (c ? x(new Error('sample failed')) : r())))
await run('sample', join(tmp, 'Sample'))
const file = join(tmp, 'Sample', readdirSync(join(tmp, 'Sample')).find((f) => f.endsWith('.mfx')))
const ai = await mock(3917), srv = spawn(bin, ['serve', String(PORT), join(tmp, 'data')], { stdio: 'ignore' })
await new Promise((r) => setTimeout(r, 1500))
const b = await chromium.launch(), p = await b.newPage({ viewport: { width: 1440, height: 860 } })
p.setDefaultTimeout(9000)
let bad = 0
const errs = new Set()
p.on('pageerror', (e) => errs.add(e.message)); p.on('response', async (r) => { if (r.status() >= 400) errs.add(`${r.url().split('/').pop()}: ${await r.text().catch(() => '')}`) })
const ok = (n, v, x = '') => { if (!v) bad++; console.log(v ? 'ok   ' : 'FAIL ', n, v ? '' : JSON.stringify(x)) }
const step = async (n, f) => { try { await f() } catch (e) { ok(n, false, String(e).slice(0, 300)) } if (shots) await p.screenshot({ path: join(shots, n.replace(/\W+/g, '-') + '.png') }).catch(() => {}) }
const rpc = (c, a = {}) => p.evaluate(async ([c, a]) => { const r = await fetch('/rpc/' + c, { method: 'POST', body: JSON.stringify(a) }); if (!r.ok) throw new Error(await r.text()); return r.json() }, [c, a])
const wait = (ms) => p.waitForTimeout(ms), clips = async () => (await rpc('project')).project.tracks.flatMap((t) => t.clips.map((c) => ({ ...c, track: t.name })))
const until = async (f, ms = 8000) => { const e = Date.now() + ms; for (;;) { const v = await f(); if (v || Date.now() > e) return v; await wait(120) } }
const tab = (t) => p.locator('nav[aria-label=Workspaces] button', { hasText: t }).first().click(), rail = (t) => p.locator('.rail button', { hasText: t }).click(), sel = (id) => p.locator(`[data-clip="${id}"]`).click({ position: { x: 60, y: 25 } })
const drag = async (a, b) => { await p.mouse.move(...a); await p.mouse.down(); await p.mouse.move(a[0] + (b[0] - a[0]) / 3, a[1] + (b[1] - a[1]) / 3, { steps: 4 }); await p.mouse.move(...b, { steps: 8 }); await wait(100); await p.mouse.up() }

await p.goto(`http://127.0.0.1:${PORT}`)
await step('welcome tour opens', async () => ok('welcome tour opens', await until(() => p.getByText('Welcome to MonsterFX').isVisible())))
await rpc('settings_set', { patch: { welcome: { tour: false }, timeline: { snap: false } } })
await rpc('project_open', { path: file })
await p.reload(); await p.locator('[data-clip]').first().waitFor()
const all = await clips(), at = (n) => all.filter((c) => c.name === n), first = at('Shot 1.mp4')[0], second = at('Shot 2.mp4')[0], last = at('Shot 1.mp4')[1]
const get = async (id) => (await clips()).find((c) => c.id === id), box = (id) => p.locator(`[data-clip="${id}"]`).boundingBox()
await step('move a clip to another track and undo', async () => { const r = await box(last.id); await drag([r.x + 150, r.y + 25], [r.x + 210, r.y + 85]); ok('move a clip to another track', await until(async () => { const c = await get(last.id); return c.start > last.start && c.track !== last.track })); await p.keyboard.press('Control+z'); ok('undo the move', await until(async () => (await get(last.id)).start === last.start)) })
await step('trim', async () => { const r = await box(first.id); await drag([r.x + r.width - 3, r.y + 25], [r.x + r.width - 80, r.y + 25]); ok('trim by dragging the edge', await until(async () => (await get(first.id)).duration < first.duration)); await p.keyboard.press('Control+z'); await wait(300) })
await step('split', async () => { const r = await p.locator('.ruler').boundingBox(); await p.mouse.click(r.x + 148 + 156, r.y + 8); await sel(first.id); await wait(300); const n = (await clips()).length; await p.keyboard.press('s'); ok('split with S', await until(async () => (await clips()).length === n + 1)); await p.keyboard.press('Control+z'); ok('undo the split', await until(async () => (await clips()).length === n)) })
await step('effect', async () => { await sel(second.id); await rail('Effects'); await p.locator('aside input[type=search]').first().fill('vignette'); await p.locator('aside').first().getByText('Vignette', { exact: true }).click(); ok('add an effect', await until(async () => (await get(second.id)).effects.some((e) => e.effect === 'vignette'))) })
await step('keyframe', async () => { await p.locator('.insp').getByText('Clip', { exact: true }).click(); await p.getByRole('button', { name: /Add keyframe at playhead/ }).first().click(); ok('add a keyframe', await until(async () => Object.keys((await get(second.id)).keyframes ?? {}).length > 0)) })
await step('drag overlay', async () => { await rail('Overlays'); await wait(600); const a = await p.locator('aside .pic').first().boundingBox(), t = await p.getByText('Video 2', { exact: true }).boundingBox(), n = (await clips()).length; await drag([a.x + 40, a.y + 30], [700, t.y + 15]); ok('drag an overlay to the timeline', await until(async () => (await clips()).length === n + 1)) })
await step('transition', async () => { await sel(second.id); await rail('Transitions'); await wait(400); await p.locator('aside .pic').nth(2).click(); ok('add a transition', await until(async () => !!(await get(second.id)).transition_in)) })
await step('title', async () => { await rail('Text'); await wait(500); await p.locator('aside .pic').first().click(); await p.locator('.insp textarea').first().fill('مرحبا بالعالم Hello'); ok('add and edit a mixed-language title', await until(async () => (await clips()).some((c) => c.content.text?.text === 'مرحبا بالعالم Hello'))) })
await step('playback', async () => { const a = await p.locator('.tc').textContent(); await p.locator('.playb').click(); await wait(1800); const c = await p.locator('.tc').textContent(); await p.locator('.playb').click(); ok('playback moves the time', a !== c) })
await step('save and reopen', async () => { await p.keyboard.press('Control+s'); ok('save', await until(async () => !(await rpc('project')).dirty)); const x = JSON.stringify((await rpc('project')).project.tracks); await rpc('project_open', { path: file }); ok('reopens exactly as saved', JSON.stringify((await rpc('project')).project.tracks) === x) })
await step('beat edit', async () => { await p.reload(); await tab('Audio'); const n = (await clips()).length; await p.getByRole('button', { name: 'Preview edit' }).click(); await p.getByText(/proposed change/).waitFor(); ok('beat edit waits for approval', (await clips()).length === n); await p.getByRole('button', { name: 'Apply', exact: true }).first().click(); ok('beat edit applies', await until(async () => (await clips()).length > n)); await tab('Edit'); await p.keyboard.press('Control+z'); ok('beat edit is one undo step', await until(async () => (await clips()).length === n)) })
await step('ai connection', async () => { await p.keyboard.press('Control+,'); await p.locator('nav[aria-label=Settings] button', { hasText: 'AI providers' }).click(); await p.locator('button', { hasText: 'FreeLLMAPI' }).first().click(); await p.locator('#cu').fill('http://127.0.0.1:3917/v1'); await p.locator('#ck').fill(KEY); await p.getByRole('button', { name: 'Save and test' }).click(); await p.getByText('This connection works.').waitFor(); ok('connection test passes', true); ok('actual model and provider are shown', (await p.locator('dl').first().innerText()).includes('groq')); ok('the key never comes back', !JSON.stringify(await rpc('ai')).includes(KEY)) })
await step('ai edit', async () => { const n = (await clips()).length; await tab('Monster AI'); await p.locator('textarea').fill('Add an Arabic title at 5 seconds'); await p.keyboard.press('Enter'); await p.getByText(/proposed change/).waitFor(); ok('AI edit waits for approval', (await clips()).length === n); await p.getByRole('button', { name: 'Apply' }).last().click(); ok('AI edit applies', await until(async () => (await clips()).length === n + 1)); await p.locator('header [aria-label^="Undo"]').click(); ok('AI edit is one undo step', await until(async () => (await clips()).length === n)) })
await step('studios', async () => { for (const t of ['Effects', 'Transitions', 'Overlays', 'Typography', 'Media', 'Templates']) { await tab(t); await wait(700) } ok('every studio opens', true) })
await step('export', async () => {
  const out = join(tmp, 'out.mp4')
  await rpc('edit', { cmds: [{ op: 'set_export', patch: { container: 'mp4', codec: 'h264', encoder: 'software', width: 426, height: 240 } }], label: 'Export' })
  await p.reload(); await p.locator('header').getByRole('button', { name: 'Export' }).click(); await p.locator('.sum').getByRole('button', { name: 'Export' }).click()
  await p.locator('[data-first]').fill(out); await p.keyboard.press('Enter')
  await p.getByText('Checked: length').waitFor({ timeout: 90000 }); ok('export finishes and is verified', existsSync(out) && statSync(out).size > 50000)
})
await step('arabic', async () => { await rpc('settings_set', { patch: { language: 'ar' } }); await p.reload(); await wait(1200); ok('Arabic interface runs right to left', (await p.evaluate(() => document.documentElement.dir)) === 'rtl' && (await p.locator('header nav').innerText()).includes('تحرير')) })
errs.delete([...errs].find((e) => e.startsWith('poster')))
ok('no interface errors', !errs.size, [...errs])
await b.close(); srv.kill(); ai.close(); rmSync(tmp, { recursive: true, force: true })
console.log(bad ? `${bad} failed` : 'all passed'); process.exit(bad ? 1 : 0)
