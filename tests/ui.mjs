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
const tab = (t) => p.locator('nav[aria-label=Workspaces] button', { hasText: t }).first().click(), rail = (t) => p.locator('.rail button', { hasText: t }).click(), sel = (id) => p.locator(`[data-clip="${id}"]`).click({ position: { x: 60, y: 13 } })
const drag = async (a, b) => { await p.mouse.move(...a); await p.mouse.down(); await p.mouse.move(a[0] + (b[0] - a[0]) / 3, a[1] + (b[1] - a[1]) / 3, { steps: 4 }); await p.mouse.move(...b, { steps: 8 }); await wait(100); await p.mouse.up() }

await p.goto(`http://127.0.0.1:${PORT}`)
await step('welcome tour opens', async () => ok('welcome tour opens', await until(() => p.getByText('Welcome to MonsterFX').isVisible())))
await rpc('settings_set', { patch: { welcome: { tour: false }, timeline: { snap: false } } })
await rpc('project_open', { path: file })
await p.reload(); await p.locator('[data-clip]').first().waitFor()
const all = await clips(), at = (n) => all.filter((c) => c.name === n), first = at('Shot 1.mp4')[0], second = at('Shot 2.mp4')[0], last = at('Shot 1.mp4')[1]
const get = async (id) => (await clips()).find((c) => c.id === id), box = (id) => p.locator(`[data-clip="${id}"]`).boundingBox()
await step('move a clip to another track and undo', async () => { const r = await box(last.id); await drag([r.x + 150, r.y + 13], [r.x + 210, r.y + 41]); ok('move a clip to another track', await until(async () => { const c = await get(last.id); return c.start > last.start && c.track !== last.track })); await p.keyboard.press('Control+z'); ok('undo the move', await until(async () => (await get(last.id)).start === last.start)) })
await step('trim', async () => { const r = await box(first.id); await drag([r.x + r.width - 3, r.y + 13], [r.x + r.width - 80, r.y + 13]); ok('trim by dragging the edge', await until(async () => (await get(first.id)).duration < first.duration)); await p.keyboard.press('Control+z'); await wait(300) })
await step('split', async () => { const r = await p.locator('.ruler').boundingBox(); await p.mouse.click(r.x + (await p.locator('.corner').boundingBox()).width + 156, r.y + 8); await sel(first.id); await wait(300); const n = (await clips()).length; await p.keyboard.press('s'); ok('split with S', await until(async () => (await clips()).length === n + 1)); await p.keyboard.press('Control+z'); ok('undo the split', await until(async () => (await clips()).length === n)) })
await step('effect', async () => { await sel(second.id); await rail('Effects'); await p.locator('aside input[type=search]').first().fill('vignette'); await p.locator('aside').first().getByText('Vignette', { exact: true }).click(); ok('add an effect', await until(async () => (await get(second.id)).effects.some((e) => e.effect === 'vignette'))) })
await step('keyframe', async () => { await p.locator('.insp').getByText('Clip', { exact: true }).click(); await p.getByRole('button', { name: /Add keyframe at playhead/ }).first().click(); ok('add a keyframe', await until(async () => Object.keys((await get(second.id)).keyframes ?? {}).length > 0)) })
await step('drag overlay', async () => { await rail('Overlays'); await wait(600); const a = await p.locator('aside .pic').first().boundingBox(), t = await p.getByText('Video 2', { exact: true }).boundingBox(), n = (await clips()).length; await drag([a.x + 40, a.y + 30], [900, t.y + 8]); ok('drag an overlay to the timeline', await until(async () => (await clips()).length === n + 1)) })
await step('transition', async () => { await sel(second.id); await rail('Transitions'); await wait(400); await p.locator('aside .pic').nth(2).click(); ok('add a transition', await until(async () => !!(await get(second.id)).transition_in)) })
await step('title', async () => { await rail('Text'); await wait(500); await p.locator('aside .pic').first().click(); await p.locator('.insp textarea').first().fill('مرحبا بالعالم Hello'); ok('add and edit a mixed-language title', await until(async () => (await clips()).some((c) => c.content.text?.text === 'مرحبا بالعالم Hello'))) })
// Animations are keyframes: they come with the title and the transition, and move like any other.
await step('animation keyframes', async () => {
  const id = (await clips()).find((c) => c.content.text?.text === 'مرحبا بالعالم Hello').id, c = () => get(id), ins = p.locator('.insp'), slider = (n) => ins.locator('.num-f', { has: p.getByRole('slider', { name: n, exact: true }) }).first()
  ok('a new title brings keyframes for its animations', Object.keys((await c()).keyframes).filter((k) => k.startsWith('text.')).join() === 'text.in,text.out', (await c()).keyframes)
  ok('a new transition does too', (await get(second.id)).keyframes['in.progress']?.length === 2)
  const pick = ins.locator('label', { hasText: /^In/ }).locator('select').first()
  for (const k of ['swoop', 'decode', 'evaporate', 'tear', 'slam']) { await pick.selectOption(k); await until(async () => (await c()).content.text.anim_in.kind === k) }
  ok('choose another animation', (await c()).content.text.anim_in.kind === 'slam' && (await c()).keyframes['text.in'].length === 2)
  const len = ins.locator('.num-f', { has: p.getByRole('textbox', { name: /^Length/ }) }).first().getByRole('textbox'); await len.fill('1.5'); await len.press('Enter')
  ok('the length slider moves the keyframe', await until(async () => (await c()).keyframes['text.in'].at(-1).t === 1.5 * TPS), (await c()).keyframes['text.in'])
  await slider('Size').getByRole('button', { name: /Add keyframe/ }).click(); ok('a title number gets a keyframe', await until(async () => (await c()).keyframes['text.size']?.length === 1))
  await p.locator(`[data-clip="${id}"]`).click({ position: { x: 20, y: 13 } }); await p.keyboard.press('u')
  const k = p.locator(`[data-prop="${id}:text.in"] .key`).nth(1); ok('the timeline shows the animation', await until(() => k.isVisible()))
  const m = await k.boundingBox(), x = m.x + m.width / 2, y = m.y + m.height / 2; await drag([x, y], [x + 50, y]); ok('drag it to slow the animation down', await until(async () => { const q = await c(); return q.keyframes['text.in'].at(-1).t > 1.5 * TPS && q.content.text.anim_in.duration === q.keyframes['text.in'].at(-1).t }), (await c()).keyframes['text.in'])
  await p.keyboard.press('u')
})
// The layer list: properties, keyframes, parents and groups.
const layer = (n) => p.locator('.ly:not(.sub) .hd', { hasText: n }).first(), prop = (id, q) => p.locator(`[data-prop="${id}:${q}"]`), mid = (r) => [r.x + r.width / 2, r.y + r.height / 2], tracks = async () => (await rpc('project')).project.tracks
await step('layers', async () => {
  const id = 'uitest', id2 = 'uitest2', solid = (id, start) => ({ op: 'add_clip', clip: { id, name: id === 'uitest' ? 'Red box' : 'Blue box', start, duration: 8 * TPS, content: { type: 'solid', color: '#ff0000' } } })
  await rpc('edit', { cmds: [{ op: 'add_track', kind: 'video', index: 0, id: 'ta' }, { op: 'add_track', kind: 'video', index: 1, id: 'tb' }, { ...solid(id, 0), track_id: 'ta' }, { ...solid(id2, 0), track_id: 'tb' }], label: 'Test layers' }); await p.reload(); await layer('Red box').waitFor(); await wait(500)
  const at = async (s) => { await rpc('settings_set', { patch: { timeline: { snap: false } } }); await p.locator('.big').click(); await p.locator('.ask input').fill(String(s)); await p.keyboard.press('Enter'); await wait(250) }
  await layer('Red box').locator('.tw').click(); await at(1); await prop(id, 'rotation').getByRole('button', { name: /Animate/ }).click(); await at(4)
  await prop(id, 'rotation').getByRole('spinbutton').click(); await wait(50); await p.keyboard.type('90'); await p.keyboard.press('Enter')
  const keys = async () => (await get(id)).keyframes?.rotation ?? []
  ok('stopwatch and typed value make two keyframes', await until(async () => { const k = await keys(); return k.length === 2 && k[0].t === TPS && k[1].v === 90 && k[1].t === 4 * TPS }), await keys())
  const k = mid(await prop(id, 'rotation').locator('.key').nth(1).boundingBox()); await drag(k, [k[0] - 60, k[1]]); ok('drag a keyframe', await until(async () => (await keys())[1]?.t < 3.9 * TPS))
  await prop(id, 'rotation').locator('.key').first().click({ button: 'right' }); await p.getByRole('menuitem', { name: 'Hold' }).click(); ok('easing from the keyframe menu', await until(async () => (await keys())[0].ease === 'hold'))
  await prop(id, 'rotation').locator('.key').nth(1).click(); await p.keyboard.press('Delete'); ok('Delete removes the keyframe, not the layer', await until(async () => (await keys()).length === 1))
  await prop(id, 'rotation').getByRole('button', { name: /Animate/ }).click(); ok('stopwatch off removes the keyframes', await until(async () => !(await keys()).length))
  await layer('Red box').locator('.tw').click()
  const a = mid(await layer('Blue box').locator('.wh').boundingBox()), t = await layer('Red box').boundingBox(); await drag(a, [t.x + 200, t.y + 12]); ok('drag the pick-whip to set a parent', await until(async () => (await get(id2)).parent?.id === id))
  await layer('Red box').click(); await layer('Blue box').click({ modifiers: ['Control'] }); await p.keyboard.press('Control+Alt+g'); ok('group layers', await until(async () => { const t = await tracks(); return t[0].folder && t[0].folder.id === t[1].folder?.id }))
  await p.locator('.fo .tw').click(); ok('close the group', await until(async () => !(await layer('Red box').count()))); await p.locator('.fo .tw').click()
  await layer('Blue box').locator('select').selectOption('screen'); ok('blend mode in the layer list', await until(async () => (await get(id2)).blend === 'screen'))
  await rpc('edit', { cmds: [{ op: 'remove_track', id: 'ta' }, { op: 'remove_track', id: 'tb' }], label: 'Remove test layers' }); await p.reload(); await p.locator('[data-clip]').first().waitFor()
})
await step('playback', async () => { const a = await p.locator('.tc').textContent(); await p.locator('.playb').click(); await wait(1800); const c = await p.locator('.tc').textContent(); await p.locator('.playb').click(); ok('playback moves the time', a !== c) })
await step('save and reopen', async () => { await p.keyboard.press('Control+s'); ok('save', await until(async () => !(await rpc('project')).dirty)); const x = JSON.stringify((await rpc('project')).project.tracks); await rpc('project_open', { path: file }); ok('reopens exactly as saved', JSON.stringify((await rpc('project')).project.tracks) === x) })
await step('beat edit', async () => { await p.reload(); await tab('Audio'); const n = (await clips()).length; await p.getByRole('button', { name: 'Preview edit' }).click(); await p.getByText(/proposed change/).waitFor(); ok('beat edit waits for approval', (await clips()).length === n); await p.getByRole('button', { name: 'Apply', exact: true }).first().click(); ok('beat edit applies', await until(async () => (await clips()).length > n)); await tab('Edit'); await p.keyboard.press('Control+z'); ok('beat edit is one undo step', await until(async () => (await clips()).length === n)) })
await step('ai connection', async () => { await p.keyboard.press('Control+,'); await p.locator('nav[aria-label=Settings] button', { hasText: 'AI providers' }).click(); await p.locator('button', { hasText: 'FreeLLMAPI' }).first().click(); await p.locator('#cu').fill('http://127.0.0.1:3917/v1'); await p.locator('#ck').fill(KEY); await p.getByRole('button', { name: 'Save and test' }).click(); await p.getByText('This connection works.').waitFor(); ok('connection test passes', true); ok('actual model and provider are shown', (await p.locator('dl').first().innerText()).includes('groq')); ok('the key never comes back', !JSON.stringify(await rpc('ai')).includes(KEY)) })
await step('ai edit', async () => { const n = (await clips()).length; await tab('Monster AI'); await p.locator('textarea').fill('Add an Arabic title at 5 seconds'); await p.keyboard.press('Enter'); await p.getByText(/proposed change/).waitFor(); ok('AI edit waits for approval', (await clips()).length === n); await p.getByRole('button', { name: 'Apply' }).last().click(); ok('AI edit applies', await until(async () => (await clips()).length === n + 1)); await p.locator('header [aria-label^="Undo"]').click(); ok('AI edit is one undo step', await until(async () => (await clips()).length === n)) })
await step('stock', async () => { await p.reload(); await tab('Stock'); await p.locator('.l .it').first().waitFor(); ok('stock shows only drawn scenes', (await p.locator('.l .it').count()) === 12); const n = (await clips()).length; await p.getByRole('button', { name: 'Add at playhead' }).click(); ok('add a stock scene', await until(async () => (await clips()).some((c) => c.content.overlay_id === 'stock_branches' || c.content.overlay_id?.startsWith('stock_')) && (await clips()).length === n + 1)); await p.keyboard.press('Control+z'); await wait(300); await tab('Overlays'); await wait(500); ok('overlays no longer list stock', !(await p.locator('.l').innerText()).includes('Staring Eye')) })
await step('lyric video', async () => {
  const before = await clips(); await tab('Typography'); await p.getByRole('button', { name: 'Lyric video' }).click(); const build = p.locator('.go button'), box = p.getByRole('textbox', { name: 'Lyrics' })
  await box.fill('HELLO NIGHT\n\nمن اسوء / ل اسوء'); ok('building waits for the timing', await build.isDisabled())
  await rpc('seek', { t: 0 }).catch(() => {}); await p.getByRole('button', { name: 'Tap along' }).click(); await p.locator('.hit').waitFor()
  for (let i = 0; i < 6; i++) { await wait(330); await p.keyboard.press('Space') }
  await p.locator('.hit').waitFor({ state: 'detached' }); ok('tapping times every word', (await p.locator('.ln').count()) === 2); ok('tapping stops playback by itself', await until(async () => !(await p.locator('.hit').count())))
  await build.click(); const words = async () => (await clips()).filter((c) => c.content.text?.word_mode === 'appear')
  ok('build a lyric video', await until(async () => (await words()).length === 2), await words())
  const a = await words(), T0 = a[0].content.text.word_times; ok('words keep their tapped times', T0.length === 2 && T0[1] > T0[0] && a[1].start > a[0].start, a.map((c) => c.content.text.word_times))
  await wait(400); await p.locator('.st button', { hasText: 'Dark Streaks' }).click(); await build.click()
  ok('one style changes every line', await until(async () => { const w = await words(); return w.length === 2 && w.every((c) => c.content.text.font_arabic === 'Cairo' && c.content.text.font_latin === 'Montserrat') })); if (shots) { await wait(900); await p.screenshot({ path: join(shots, 'lyrics-built.png') }) }
  await p.locator('.ln > button').first().click(); const w2 = p.locator('.wd input').nth(1), v2 = +(await w2.inputValue()) + 0.1; await w2.fill(v2.toFixed(2)); await w2.press('Tab'); await build.click(); ok('edit the time of a word', await until(async () => { const c = (await words())[0]; return Math.abs((c.start + c.content.text.word_times[1]) / TPS - v2) < 0.05 && c.content.text.font_arabic === 'Cairo' })); await p.locator('header').getByRole('button', { name: /^Undo/ }).click(); await until(async () => { const c = (await words())[0]; return (c.start + c.content.text.word_times[1]) / TPS < v2 - 0.05 })
  await p.locator('header').getByRole('button', { name: /^Undo/ }).click(); ok('undo brings the earlier style back', await until(async () => (await words()).every((c) => c.content.text.font_arabic === 'Lalezar')))
  await p.locator('header').getByRole('button', { name: /^Undo/ }).click(); ok('a second undo removes the lyric video', await until(async () => (await clips()).length === before.length))
})
await step('lyric template', async () => {
  await rpc('project_save'); await p.reload(); await tab('Templates'); await p.locator('.it', { hasText: 'Color Whip Lyrics' }).first().click()
  const box = p.getByRole('textbox', { name: 'Lyrics' }); await box.waitFor(); ok('a lyric template opens with its words', (await box.inputValue()).includes('SAY IT'))
  const lines = async () => (await clips()).filter((c) => c.content.text?.word_mode === 'appear' && c.track === 'Words')
  const n = (await lines()).length; await box.fill('NEW WORDS\nكلمات / جديدة'); await p.getByRole('button', { name: /Spread/ }).first().click(); await p.locator('.go button').click()
  ok('its words can be replaced in the same style', n === 6 && await until(async () => { const l = await lines(); return l.length === 2 && l[0].content.text.text === 'NEW WORDS' && l[1].content.text.font_arabic === 'Lalezar' }), await lines())
  if (shots) { await wait(1500); await p.screenshot({ path: join(shots, 'lyric-template-open.png') }) }
  await rpc('project_open', { path: file }); await p.reload(); await p.locator('[data-clip]').first().waitFor()
})
await step('studios', async () => { for (const t of ['Effects', 'Transitions', 'Overlays', 'Stock', 'Typography', 'Media', 'Templates']) { await tab(t); await wait(700) } ok('every studio opens', true) })
await step('export', async () => {
  const out = join(tmp, 'out.mp4')
  await rpc('edit', { cmds: [{ op: 'set_export', patch: { container: 'mp4', codec: 'h264', encoder: 'software', width: 426, height: 240 } }], label: 'Export' })
  await p.reload(); await p.locator('header').getByRole('button', { name: 'Export' }).click(); await p.locator('.sum').getByRole('button', { name: 'Export' }).click()
  await p.locator('[data-first]').fill(out); await p.keyboard.press('Enter')
  await p.getByText('Checked: length').waitFor({ timeout: 90000 }); ok('export finishes and is verified', existsSync(out) && statSync(out).size > 50000)
})
await step('arabic', async () => { await rpc('settings_set', { patch: { language: 'ar' } }); await p.reload(); await wait(1200); ok('Arabic interface runs right to left', (await p.evaluate(() => document.documentElement.dir)) === 'rtl' && (await p.locator('header nav').innerText()).includes('تحرير')); if (shots) { await p.locator('header nav button', { hasText: 'الخطوط' }).click(); await wait(500); await p.getByRole('button', { name: 'فيديو كلمات' }).click(); await wait(1500) } })
errs.delete([...errs].find((e) => e.startsWith('poster')))
ok('no interface errors', !errs.size, [...errs])
await b.close(); srv.kill(); ai.close(); rmSync(tmp, { recursive: true, force: true })
console.log(bad ? `${bad} failed` : 'all passed'); process.exit(bad ? 1 : 0)
