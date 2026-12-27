// Every interface sentence and catalogue name must have an Arabic translation.
import { readFileSync, readdirSync, statSync, existsSync } from 'node:fs'
import { join, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'
const root = join(dirname(fileURLToPath(import.meta.url)), 'src')
const files = (d) => readdirSync(d).flatMap((f) => (statSync(join(d, f)).isDirectory() ? files(join(d, f)) : [join(d, f)]))
const AR = JSON.parse(readFileSync(join(root, 'lib/ar.json'), 'utf8'))
const SKIP = new Set(['Enter', 'Escape', 'Space', 'Delete', 'Backspace', 'Home', 'End', 'Tab', 'Period', 'Comma', 'Slash', 'Minus', 'Equal', 'Authorization', 'English', 'Media', 'Cpu'])
const need = new Map()
const add = (s, f) => s && !need.has(s) && need.set(s, f)
for (const f of files(root)) {
  if (!/\.(svelte|ts)$/.test(f)) continue
  const t = readFileSync(f, 'utf8')
  // Direct calls, and sentences in the tables that feed T() indirectly.
  for (const m of t.matchAll(/\bT\(\s*(?:[^'"`()]*\?\s*)?(['"])((?:\\.|(?!\1).)*)\1(?:\s*:\s*(['"])((?:\\.|(?!\3).)*)\3)?/g)) { add(m[2].replace(/\\'/g, "'"), f); if (m[4]) add(m[4].replace(/\\'/g, "'"), f) }
  // Tables and ternaries reach T() through a variable, so any sentence-like literal counts.
  const code = f.endsWith('.svelte') ? t.replace(/<style[\s\S]*?<\/style>/g, '') : t
  for (const m of code.matchAll(/(['"])((?:\\.|(?!\1)[^\n<>{}=])+)\1/g)) { const s = m[2].replace(/\\'/g, "'"); if (/^[A-Z][a-z]+([ ,.?!].*)?$/.test(s) && !SKIP.has(s)) add(s, f) }
}
const extra = join(root, 'lib/catalogue.json')
if (existsSync(extra)) for (const s of JSON.parse(readFileSync(extra, 'utf8'))) add(s, 'catalogue')
const low = new Set(Object.keys(AR).map((k) => k.toLowerCase()))
const missing = [...need].filter(([s]) => !(s in AR) && !low.has(s.toLowerCase()))
const holes = Object.entries(AR).filter(([k, v]) => (k.match(/\{\d\}/g) ?? []).sort().join() !== (v.match(/\{\d\}/g) ?? []).sort().join())
if (process.argv.includes('--list')) console.log(JSON.stringify(missing.map((m) => m[0])))
else if (missing.length || holes.length) { console.error(`${missing.length} sentences without Arabic, ${holes.length} with wrong placeholders`); for (const [s, f] of missing.slice(0, 60)) console.error(' ', s, ' ', f.replace(root, '')); for (const [k] of holes) console.error('  placeholder:', k); process.exit(1) }
else console.log(`${need.size} sentences, all translated`)
