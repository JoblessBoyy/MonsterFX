// npm start: gets what is missing, builds what changed and opens MonsterFX.
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, readdirSync, statSync } from 'node:fs'
import { homedir } from 'node:os'
import { delimiter, dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
const root = join(dirname(fileURLToPath(import.meta.url)), '..'), win = process.platform === 'win32', at = Date.now()
const say = (s) => console.log(`[MonsterFX] ${s}`)
const stop = (s) => { console.error(`\n[MonsterFX] ${s}`); process.exit(1) }
// Rust installed a moment ago is not on the PATH of a terminal that was already open.
const env = { ...process.env }, PATH = Object.keys(env).find((k) => k.toUpperCase() === 'PATH') ?? 'PATH'
env[PATH] = [env[PATH], join(homedir(), '.cargo', 'bin')].join(delimiter)
const has = (c, a) => spawnSync(c, a, { env, stdio: 'ignore' }).status === 0
const run = (c, a, o = {}) => new Promise((ok, no) => spawn(c, a, { cwd: root, env, stdio: 'inherit', ...o }).on('error', no).on('exit', (code) => (code === 0 ? ok() : no(new Error(`${[c, ...a].join(' ')} failed`)))))
const newest = (p) => (statSync(p).isDirectory() ? Math.max(0, ...readdirSync(p).filter((f) => f !== 'dist' && f !== 'node_modules').map((f) => newest(join(p, f)))) : statSync(p).mtimeMs)

const ui = async () => {
  if (!existsSync(join(root, 'node_modules', 'vite'))) { say('Installing interface packages'); await run('npm', ['ci', '--no-audit', '--no-fund'], { shell: win }) }
  const page = join(root, 'ui', 'dist', 'index.html')
  if (!existsSync(page) || newest(join(root, 'ui')) > statSync(page).mtimeMs) { say('Building the interface'); await run(process.execPath, [join(root, 'node_modules', 'vite', 'bin', 'vite.js'), 'build', 'ui', '--logLevel', 'warn']) }
}
const ffmpeg = async () => {
  const dir = join(root, 'vendor', 'ffmpeg')
  if (win && existsSync(join(dir, 'ffmpeg.exe'))) env.MFX_FFMPEG_DIR ??= dir
  if (env.MFX_FFMPEG_DIR || has('ffmpeg', ['-version'])) return
  if (!win) stop('FFmpeg is needed. Install it with your package manager, then run npm start again.')
  say('Downloading FFmpeg (about 90 MB, first time only)')
  await run(process.execPath, [join(root, 'scripts', 'prepare.mjs'), '--ffmpeg'])
  env.MFX_FFMPEG_DIR = dir
}

if (!has('cargo', ['--version'])) {
  const installed = join(env.LOCALAPPDATA ?? '', 'MonsterFX', 'MonsterFX.exe')
  if (win && existsSync(installed)) { say('Rust is not installed, so this opens the installed MonsterFX instead of building it.'); spawn(installed, [], { detached: true, stdio: 'ignore' }).unref(); process.exit(0) }
  stop('Rust is needed to build MonsterFX. ' + (win ? 'Install it with these two commands, then run npm start again:\n\n  winget install Microsoft.VisualStudio.2022.BuildTools --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"\n  winget install Rustlang.Rustup\n\nOr install MonsterFX with its installer, which needs none of this.' : 'Get it from https://rustup.rs, then run npm start again.'))
}
try {
  // Compiling the libraries does not depend on the interface, so on a first run all three go on together.
  const target = join(root, 'target', 'start'), exe = join(target, win ? 'MonsterFX.exe' : 'MonsterFX')
  env.TAURI_CONFIG = JSON.stringify({ bundle: { resources: null } })
  const first = !existsSync(exe), cargo = (p) => run('cargo', ['build', '--profile', 'start', '-p', p, ...(first ? [] : ['-q'])])
  if (first) say('First run: building everything takes a few minutes. After that it opens in seconds.')
  await Promise.all([ui(), ffmpeg(), first && cargo('mfx-app')])
  await cargo('monsterfx')
  say(`Ready in ${Math.round((Date.now() - at) / 1000)} s. Opening the window.`)
  if (process.argv.includes('--build-only')) process.exit(0)
  spawn(exe, process.argv.slice(2), { cwd: root, env, stdio: 'inherit' }).on('exit', (c) => process.exit(c ?? 0))
} catch (e) { stop(e.message) }
