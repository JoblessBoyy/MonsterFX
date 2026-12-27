// Collects everything the installer carries besides the program: FFmpeg, licence texts and the sample project.
// Usage: node scripts/prepare.mjs [path to an unpacked FFmpeg Windows build]
import { execFileSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
const root = join(dirname(fileURLToPath(import.meta.url)), '..'), v = join(root, 'vendor')
const NAME = 'ffmpeg-n8.1-latest-win64-gpl-shared-8.1', URL_ = `https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/${NAME}.zip`
const run = (c, a, o = {}) => execFileSync(c, a, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'inherit'], ...o })

const only = process.argv[2] === '--ffmpeg' // just FFmpeg, for npm start
let ff = only ? '' : process.argv[2]
if (!ff) {
  const dl = join(root, 'target', 'ffmpeg')
  ff = join(dl, NAME)
  if (!existsSync(ff)) { mkdirSync(dl, { recursive: true }); run('curl', ['-fL', '--retry', '4', '-o', join(dl, 'ffmpeg.zip'), URL_]); run(process.platform === 'win32' ? 'C:\\Windows\\System32\\tar.exe' : 'unzip', process.platform === 'win32' ? ['-xf', join(dl, 'ffmpeg.zip'), '-C', dl] : ['-q', join(dl, 'ffmpeg.zip'), '-d', dl]) }
}
for (const d of ['ffmpeg', 'licenses']) { rmSync(join(v, d), { recursive: true, force: true }); mkdirSync(join(v, d), { recursive: true }) }
for (const f of readdirSync(join(ff, 'bin'))) if (f !== 'ffplay.exe') copyFileSync(join(ff, 'bin', f), join(v, 'ffmpeg', f))
if (only) process.exit(0)

const L = join(v, 'licenses')
copyFileSync(join(root, 'LICENSE'), join(L, 'MonsterFX (GPL-3.0).txt'))
copyFileSync(join(ff, 'LICENSE.txt'), join(L, 'FFmpeg (GPL-3.0).txt'))
copyFileSync(join(root, 'docs', 'THIRD-PARTY.md'), join(L, 'Third party.txt'))
for (const f of readdirSync(join(root, 'assets', 'fonts', 'licenses'))) copyFileSync(join(root, 'assets', 'fonts', 'licenses', f), join(L, 'Font - ' + f))
// Rust crates, each with its own licence text, only those that are part of the Windows program.
const meta = JSON.parse(run('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', 'x86_64-pc-windows-msvc']))
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n])), seen = new Set(), walk = (id) => { if (seen.has(id)) return; seen.add(id); for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) walk(d.pkg) }
walk(meta.packages.find((p) => p.name === 'monsterfx').id)
const texts = new Map()
let out = 'Rust libraries in MonsterFX\n\n'
for (const p of meta.packages.filter((p) => seen.has(p.id) && p.source).sort((a, b) => a.name.localeCompare(b.name))) {
  out += `${p.name} ${p.version}  ${p.license ?? 'see its files'}  ${p.repository ?? ''}\n`
  const dir = dirname(p.manifest_path)
  for (const f of readdirSync(dir)) if (/^(licen[cs]e|copying|notice)/i.test(f)) { try { const t = readFileSync(join(dir, f), 'utf8').trim(); texts.set(t, [...(texts.get(t) ?? []), p.name]) } catch {} }
}
for (const [t, who] of texts) out += `\n${'='.repeat(78)}\n${who.join(', ')}\n${'='.repeat(78)}\n${t}\n`
writeFileSync(join(L, 'Rust libraries.txt'), out)
writeFileSync(join(L, 'Svelte and Tauri (MIT).txt'), ['svelte/LICENSE.md', '@tauri-apps/api/LICENSE_MIT'].map((f) => join(root, 'node_modules', f)).filter(existsSync).map((f) => readFileSync(f, 'utf8')).join('\n\n'))
if (!existsSync(join(v, 'sample')) || !readdirSync(join(v, 'sample')).some((f) => f.endsWith('.mfx'))) { rmSync(join(v, 'sample'), { recursive: true, force: true }); run('cargo', ['run', '--release', '-q', '-p', 'mfx-dev', '--', 'sample', join(v, 'sample')], process.platform === 'win32' ? { env: { MFX_FFMPEG_DIR: join(v, 'ffmpeg'), ...process.env } } : {}) }
// The sample finds its media beside it; the path on the build machine is of no use to anyone.
const sample = join(v, 'sample', readdirSync(join(v, 'sample')).find((f) => f.endsWith('.mfx'))), doc = JSON.parse(readFileSync(sample, 'utf8'))
for (const m of doc.media) m.path = m.rel_path
writeFileSync(sample, JSON.stringify(doc))
console.log('ready:', readdirSync(v).map((d) => `${d} (${readdirSync(join(v, d)).length})`).join(', '))
