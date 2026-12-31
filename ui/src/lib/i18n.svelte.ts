import AR from './ar.json'
const ar = AR as Record<string, string>
class L { lang = $state('en') }
const l = new L()
export function setLang(v: string) { l.lang = v }
let low: Map<string, string> | null = null, patterns: [RegExp, string][] | null = null
function lookup(s: string): string {
  const x = ar[s]
  if (x !== undefined) return x
  low ??= new Map(Object.entries(ar).map(([k, v]) => [k.toLowerCase(), v]))
  const y = low.get(s.toLowerCase()) ?? low.get(s.replaceAll('_', ' ').toLowerCase())
  if (y !== undefined) return y
  // Messages from the engine arrive with their values filled in.
  patterns ??= Object.entries(ar).filter(([k]) => k.replace(/\{\d\}/g, '').trim().length > 3 && k.includes('{0}')).sort((a, b) => b[0].replace(/\{\d\}/g, '').length - a[0].replace(/\{\d\}/g, '').length)
    .map(([k, v]) => [new RegExp('^' + k.split(/\{\d\}/).map((p) => p.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('(.+?)') + '$', 's'), v])
  if (s.length < 600) for (const [re, v] of patterns) { const m = re.exec(s); if (m) return v.replace(/\{(\d)\}/g, (_, i) => m[+i + 1] ?? '') }
  return s
}
/** Interface text. The English sentence is the key; {0} is replaced by the first argument. */
export function T(s: string, ...a: any[]): string {
  const t = l.lang === 'ar' && s ? lookup(s) : s
  const r = a.length ? t.replace(/\{(\d)\}/g, (_, i) => String(a[+i] ?? '')) : t
  if (l.lang === 'ar') return r
  // English singular and plural.
  return r.replace(/(\d+) clip\(s\)/, (_, n) => `${n} ${n === '1' ? 'clip' : 'clips'}`).replace(/\b1 ((?:proposed |selected |media |new )?)(change|clip|item|file|edit|slot|project|preset|frame|keyframe|effect)s\b/g, '1 $1$2')
}
/** Names that come from the engine's catalogue. */
export const N = (s: string): string => (l.lang === 'ar' ? T(s) : pretty(s))
const pretty = (s: string) => (/^[a-z0-9_ ]+$/.test(s) && s.length > 2 ? (/^(rgb|vhs|crt|hdr|led|jpeg|dslr|cmyk|hsl|lut)$/.test(s) ? s.toUpperCase() : s.replaceAll('_', ' ').replace(/^./, (c) => c.toUpperCase())) : s)
export const date = (ms: number) => new Date(ms).toLocaleString(l.lang === 'ar' ? 'ar' : 'en-GB', { dateStyle: 'medium', timeStyle: 'short' })
/** Arabic letters that people type interchangeably count as equal, and marks are ignored. */
const fold = (s: string) => s.toLowerCase().normalize('NFKD').replace(/[\u0300-\u036f\u064b-\u065f\u0670\u0640]/g, '').replace(/[أإآٱ]/g, 'ا').replace(/ى/g, 'ي').replace(/ة/g, 'ه')
export const match = (q: string, ...in_: string[]) => { const t = fold(in_.join(' ')); return fold(q).split(/\s+/).every((w) => t.includes(w)) }
