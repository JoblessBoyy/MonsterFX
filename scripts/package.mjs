// Copies the installer to release/ and builds the portable ZIP. Usage: node scripts/package.mjs [target]
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
const root = join(dirname(fileURLToPath(import.meta.url)), '..'), rel = join(root, 'target', process.argv[2] ?? 'x86_64-pc-windows-gnu', 'release'), out = join(root, 'release')
const { version } = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')), name = `MonsterFX_${version}_x64-portable`
mkdirSync(out, { recursive: true })
// The build folder can still hold installers of earlier versions.
const mine = (f) => f.includes(`_${version}_`)
for (const f of readdirSync(join(rel, 'bundle', 'nsis'))) if (f.endsWith('.exe') && mine(f)) copyFileSync(join(rel, 'bundle', 'nsis', f), join(out, f))
const dir = join(out, name)
rmSync(dir, { recursive: true, force: true }); rmSync(dir + '.zip', { force: true }); mkdirSync(dir)
copyFileSync(join(rel, 'MonsterFX.exe'), join(dir, 'MonsterFX.exe'))
if (existsSync(join(rel, 'WebView2Loader.dll'))) copyFileSync(join(rel, 'WebView2Loader.dll'), join(dir, 'WebView2Loader.dll'))
for (const d of ['ffmpeg', 'licenses', 'sample']) cpSync(join(root, 'vendor', d), join(dir, d), { recursive: true })
execFileSync(...(process.platform === 'win32' ? ['C:\\Windows\\System32\\tar.exe', ['-a', '-cf', name + '.zip', name]] : ['zip', ['-qr9', name + '.zip', name]]), { cwd: out, stdio: 'inherit' })
rmSync(dir, { recursive: true })
writeFileSync(join(out, 'SHA256SUMS.txt'), readdirSync(out).filter((f) => /\.(exe|zip)$/.test(f) && mine(f)).map((f) => createHash('sha256').update(readFileSync(join(out, f))).digest('hex') + '  ' + f + '\n').join(''))
console.log(readFileSync(join(out, 'SHA256SUMS.txt'), 'utf8'))
