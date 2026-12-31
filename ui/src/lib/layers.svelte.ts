// The layer list of the timeline: which rows exist, what each property is worth now, and keyframes.
import * as st from './store.svelte'
import { S, end } from './store.svelte'
import { match, N, T } from './i18n.svelte'
import { interp } from './ease'
import type { Clip, Cmd, Effect, FxDef, Key, KeyRef, Param, Track } from './types'

/** One number of a property. Shown value = stored value * k + off. */
export type Part = { p: string; k: number; off: number; min: number; max: number; def: number; dec: number; step: number }
export type Prop = { id: string; name: string; unit: string; parts: Part[]; link?: boolean; e?: Effect; kind?: 'color' | 'choice'; choices?: string[] }
export type Group = { id: string; name: string; props: Prop[]; e?: Effect; def?: FxDef; open: boolean }
export type Reveal = 'keys' | 'position' | 'scale' | 'rotation' | 'opacity' | 'effects'
export type Row = { key: string; h: number; depth: number; t: Track | null } & (
  | { k: 'folder'; id: string; name: string; tracks: Track[]; open: boolean }
  | { k: 'layer'; c: Clip | null; many: boolean; n: string; open: boolean }
  | { k: 'group'; c: Clip; g: Group; open: boolean }
  | { k: 'prop' | 'graph'; c: Clip; q: Prop }
)
class Layers {
  /** Twirled rows that differ from their usual state. */
  open = $state.raw<Record<string, boolean>>({})
  reveal = $state.raw<Record<string, Reveal>>({})
  graphs = $state.raw<string[]>([])
  unlinked = $state.raw<string[]>([])
  query = $state('')
}
export const L = new Layers()
export const LINE = 24, GRAPH = 112

// ---- values ----
export const base = (c: Clip, e: Effect | undefined, p: string): Param => (e ? (p === 'intensity' ? e.intensity : (e.params[p] ?? st.def('effect', e.effect)?.params.find((x) => x.id === p)?.default ?? 0)) : p === 'volume' || p === 'pan' ? c.audio[p] : c.transform[p])
export const keysOf = (c: Clip, e: Effect | undefined, p: string): Key[] => (e ? e.keyframes : c.keyframes)?.[p] ?? []
export const local = (c: Clip) => Math.round(S.t) - c.start
export const val = (c: Clip, e: Effect | undefined, p: string): number => { const k = keysOf(c, e, p); return k.length ? interp(k, local(c)) : (base(c, e, p) as number) }
export const near = (l: Key[], at: number) => l.find((k) => Math.abs(k.t - at) < 1e6)
export const keyed = (c: Clip, q: Prop) => q.parts.some((x) => keysOf(c, q.e, x.p).length)
/** Times at which a property has a keyframe, and how it moves on from there. */
export function keyTimes(c: Clip, q: Prop): { t: number; ease: any }[] {
  const m = new Map<number, any>()
  for (const x of q.parts) for (const k of keysOf(c, q.e, x.p)) if (!m.has(k.t)) m.set(k.t, k.ease)
  return [...m].map(([t, ease]) => ({ t, ease })).sort((a, b) => a.t - b.t)
}
export const allTimes = (c: Clip, only?: Effect | 'clip'): number[] => {
  const l = [...(only && only !== 'clip' ? [] : Object.values(c.keyframes ?? {})), ...(only === 'clip' ? [] : only ? [only] : c.effects).flatMap((e) => Object.values(e.keyframes ?? {}))]
  return [...new Set(l.flatMap((k) => k.map((x) => x.t)))]
}

// ---- properties ----
const part = (p: string, min: number, max: number, def: number, k = 1, off = 0, dec = 1, step = 1): Part => ({ p, min, max, def, k, off, dec, step })
export function groups(c: Clip): Group[] {
  const o: Group[] = [], w = S.project?.settings.width ?? 1920, h = S.project?.settings.height ?? 1080
  if (st.visual(c)) {
    const op: Prop = { id: 'opacity', name: T('Opacity'), unit: '%', parts: [part('opacity', 0, 1, 1, 100, 0, 0)] }
    if (c.content.type === 'adjustment') o.push({ id: 'xf', name: T('Transform'), open: true, props: [op] })
    else {
      o.push({ id: 'xf', name: T('Transform'), open: true, props: [
        { id: 'position', name: T('Position'), unit: '', parts: [part('x', -5, 5, 0, w, w / 2), part('y', -5, 5, 0, h, h / 2)] },
        { id: 'scale', name: T('Scale'), unit: '%', link: true, parts: [part('scale_x', 0, 50, 1, 100), part('scale_y', 0, 50, 1, 100)] },
        { id: 'rotation', name: T('Rotation'), unit: '°', parts: [part('rotation', -36000, 36000, 0)] }, op] })
      if (S.mode !== 'easy') o.push({ id: 'crop', name: T('Crop'), open: false, props: ([['crop_l', 'Left'], ['crop_t', 'Top'], ['crop_r', 'Right'], ['crop_b', 'Bottom']] as const).map(([p, l]) => ({ id: p, name: T(l), unit: '%', parts: [part(p, 0, 0.99, 0, 100)] })) })
    }
    for (const e of c.effects) {
      const d = st.def('effect', e.effect)
      if (!d) continue
      o.push({ id: e.id, name: N(d.name), open: true, e, def: d, props: [
        ...d.params.filter((x) => x.kind !== 'asset').map((x): Prop => {
          const span = x.max - x.min
          return x.kind === 'num' ? { id: x.id, name: N(x.name), unit: '', e, parts: [part(x.id, x.min, x.max, x.default as number, 1, 0, span > 50 ? 1 : 2, span > 400 ? 1 : span / 400)] } : { id: x.id, name: N(x.name), unit: '', e, parts: [], kind: x.kind as 'color' | 'choice', choices: x.choices }
        }),
        { id: 'intensity', name: T('Strength'), unit: '%', e, parts: [part('intensity', 0, 1, 1, 100, 0, 0)] }] })
    }
  }
  if (st.hasSound(c)) o.push({ id: 'au', name: T('Sound'), open: !st.visual(c), props: [{ id: 'volume', name: T('Volume'), unit: ' dB', parts: [part('volume', -60, 24, 0, 1, 0, 1, 0.25)] }, { id: 'pan', name: T('Pan'), unit: '', parts: [part('pan', -1, 1, 0, 100, 0, 0)] }] })
  return o
}

// ---- rows ----
export const isOpen = (k: string, d = false) => L.open[k] ?? d
export const label = (c: Clip) => (c.content.type === 'placeholder' ? T('Drop media: {0}', c.content.label) : c.content.type === 'text' ? c.content.text.text.replace(/\s+/g, ' ').trim() || c.name : c.name)
export const layerName = (t: Track) => (t.clips.length === 1 ? label(t.clips[0]) : t.name)
/** What twirling a track opens: its only clip, or the list of its clips. */
export const layerKey = (t: Track) => (t.clips.length === 1 ? 'c:' + t.clips[0].id : 't:' + t.id)
export function twirl(key: string, now: boolean, clip?: string) {
  if (clip && L.reveal[clip]) { const { [clip]: _, ...rest } = L.reveal; L.reveal = rest }
  L.open = { ...L.open, [key]: !now }
}
function shown(g: Group, q: Prop, c: Clip, r: Reveal | undefined) { return !r || (r === 'keys' ? keyed(c, q) : r === 'effects' ? !!q.e : g.id === 'xf' && q.id === r) }
export function rows(tracks: Track[], h: (t: Track) => number): Row[] {
  const o: Row[] = [], find = L.query.trim()
  let n = 0, folder: string | null = null, shut = false
  const inside = (t: Track, c: Clip, depth: number) => {
    const r = L.reveal[c.id], gs = groups(c), hit = find && !match(find, label(c), t.name)
    if (!r && !hit && !isOpen('c:' + c.id)) return
    for (const g of gs) {
      const props = g.props.filter((q) => shown(g, q, c, r) && (!hit || match(find, q.name, g.name)))
      if (!props.length) continue
      const key = `c:${c.id}:${g.id}`, open = !!r || !!hit || isOpen(key, g.open)
      if (!r || r === 'effects') o.push({ k: 'group', key, h: LINE, depth, t, c, g, open })
      if (open) for (const q of props) {
        o.push({ k: 'prop', key: `${key}:${q.id}`, h: LINE, depth: depth + (r && r !== 'effects' ? 0 : 1), t, c, q })
        if (L.graphs.includes(`${key}:${q.id}`) && keyed(c, q)) o.push({ k: 'graph', key: `${key}:${q.id}:graph`, h: GRAPH, depth, t, c, q })
      }
    }
  }
  tracks.forEach((t, i) => {
    n++
    if (t.folder && t.folder.id !== folder) {
      const l: Track[] = []
      for (let j = i; tracks[j]?.folder?.id === t.folder.id; j++) l.push(tracks[j])
      const open = !!find || isOpen('f:' + t.folder.id, true)
      if (!find || l.some((x) => seen(x, find))) o.push({ k: 'folder', key: `f:${t.folder.id}:${t.id}`, h: LINE + 2, depth: 0, t: null, id: t.folder.id, name: t.folder.name, tracks: l, open })
      shut = !open
    }
    folder = t.folder?.id ?? null
    if ((folder && shut) || (find && !seen(t, find))) return
    const depth = folder ? 1 : 0, one = t.clips.length === 1 ? t.clips[0] : null, open = one ? !!L.reveal[one.id] || isOpen('c:' + one.id) : isOpen('t:' + t.id) || t.clips.some((c) => L.reveal[c.id])
    o.push({ k: 'layer', key: 't:' + t.id, h: h(t), depth, t, c: one, many: t.clips.length > 1, n: String(n), open })
    if (one) inside(t, one, depth + 1)
    else if (open) t.clips.forEach((c, j) => {
      const mine = !!L.reveal[c.id] || isOpen('c:' + c.id)
      if (!isOpen('t:' + t.id) && !mine) return
      o.push({ k: 'layer', key: 's:' + c.id, h: LINE, depth: depth + 1, t, c, many: false, n: `${n}.${j + 1}`, open: mine })
      inside(t, c, depth + 2)
    })
  })
  return o
}
const seen = (t: Track, q: string) => match(q, t.name) || t.clips.some((c) => match(q, label(c)) || groups(c).some((g) => g.props.some((p) => match(q, p.name, g.name))))
/** Numbers as shown in the list, for naming a parent. */
export const numberOf = (id: string) => { let r = ''; S.tracks.forEach((t, i) => { const j = t.clips.findIndex((c) => c.id === id); if (j >= 0) r = t.clips.length === 1 ? `${i + 1}` : `${i + 1}.${j + 1}` }); return r }
export function reveal(what: Reveal) {
  const l = S.selected.length ? S.selected : S.layers.flatMap((id) => S.tracks.find((t) => t.id === id)?.clips ?? [])
  if (!l.length) return st.toast('Select a layer first.')
  const same = l.every((c) => L.reveal[c.id] === what)
  const n = { ...L.reveal }
  for (const c of l) if (same) delete n[c.id]; else n[c.id] = what
  L.reveal = n
  if (!same && what === 'keys' && !l.some((c) => allTimes(c).length)) st.toast('These layers have no keyframes yet.')
  if (!same && what === 'effects' && !l.some((c) => c.effects.length)) st.toast('These layers have no effects yet.')
}

// ---- changing values ----
const ref = (c: Clip, q: Prop, p: string) => ({ clip_id: c.id, effect_id: q.e?.id, prop: p })
const plain = (c: Clip, e: Effect | undefined, v: Record<string, Param>): Cmd => {
  if (!e) { const patch: any = {}; for (const [p, x] of Object.entries(v)) { const w = p === 'volume' || p === 'pan' ? 'audio' : 'transform'; patch[w] = { ...patch[w], [p]: x } } return { op: 'patch_clip', id: c.id, patch } }
  const { intensity, ...params } = v
  return { op: 'update_effect', clip_id: c.id, effect_id: e.id, ...(intensity !== undefined ? { intensity } : {}), ...(Object.keys(params).length ? { params } : {}) }
}
const place = (c: Clip) => st.clamp(local(c), 0, c.duration)
export function put(c: Clip, q: Prop, v: Record<string, Param>) {
  const cmds: Cmd[] = [], free: Record<string, Param> = {}
  const many = !q.e && S.sel.includes(c.id) ? S.selected.filter((x) => st.visual(x) === st.visual(c)) : [c]
  if (many.length > 1 && q.parts.length) {
    // The same change on every selected layer: by the same amount for position, to the same value otherwise.
    for (const x of many) { const own: Record<string, Param> = {}; for (const [p, n] of Object.entries(v)) { const part = q.parts.find((a) => a.p === p)!, to = p === 'x' || p === 'y' ? st.clamp(val(x, undefined, p) + (n as number) - val(c, undefined, p), part.min, part.max) : n, l = keysOf(x, undefined, p); if (l.length) { const k = near(l, place(x)); cmds.push({ op: 'set_keyframe', clip_id: x.id, prop: p, t: k?.t ?? place(x), v: to, ease: k?.ease ?? 'ease_in_out' }) } else own[p] = to } if (Object.keys(own).length) cmds.push(plain(x, undefined, own)) }
  } else {
    for (const [p, x] of Object.entries(v)) { const l = keysOf(c, q.e, p); if (l.length) { const k = near(l, place(c)); cmds.push({ op: 'set_keyframe', ...ref(c, q, p), t: k?.t ?? place(c), v: x, ease: k?.ease ?? 'ease_in_out' }) } else free[p] = x }
    if (Object.keys(free).length) cmds.push(plain(c, q.e, free))
  }
  st.live(`l:${c.id}:${q.e?.id ?? ''}:${q.id}`, cmds, q.e ? 'Change effect' : q.id === 'volume' || q.id === 'pan' ? 'Sound' : 'Transform')
}
/** The stopwatch: start animating with a keyframe here, or drop all keyframes and keep the value of now. */
export function stopwatch(c: Clip, q: Prop) {
  if (keyed(c, q)) return st.edit([...q.parts.filter((x) => keysOf(c, q.e, x.p).length).map((x) => ({ op: 'clear_keyframes', ...ref(c, q, x.p) })), plain(c, q.e, Object.fromEntries(q.parts.map((x) => [x.p, val(c, q.e, x.p)])))], 'Remove keyframes')
  return st.edit(q.parts.map((x) => ({ op: 'set_keyframe', ...ref(c, q, x.p), t: place(c), v: val(c, q.e, x.p), ease: 'ease_in_out' })), 'Add keyframe')
}
export function toggleKey(c: Clip, q: Prop) {
  const at = place(c), here = q.parts.filter((x) => near(keysOf(c, q.e, x.p), at))
  if (here.length) return st.edit(here.map((x) => ({ op: 'remove_keyframe', ...ref(c, q, x.p), t: near(keysOf(c, q.e, x.p), at)!.t })), 'Remove keyframe')
  return st.edit(q.parts.map((x) => ({ op: 'set_keyframe', ...ref(c, q, x.p), t: at, v: val(c, q.e, x.p), ease: 'ease_in_out' })), 'Add keyframe')
}
export function jump(c: Clip, q: Prop, d: 1 | -1) {
  const l = keyTimes(c, q).map((k) => k.t), at = local(c), t = d > 0 ? l.find((x) => x > at + 1e6) : l.filter((x) => x < at - 1e6).at(-1)
  if (t !== undefined) void st.seek(c.start + t)
}
export function reset(c: Clip, g: Group) {
  const ps = g.props.flatMap((q) => q.parts), clear = ps.filter((x) => keysOf(c, g.e, x.p).length).map((x) => ({ op: 'clear_keyframes', clip_id: c.id, effect_id: g.e?.id, prop: x.p }))
  return st.edit([...clear, g.e ? { op: 'update_effect', clip_id: c.id, effect_id: g.e.id, intensity: 1, params: st.defaults(g.def!) } : plain(c, undefined, Object.fromEntries(ps.map((x) => [x.p, x.def])))], g.e ? 'Reset effect' : 'Reset transform')
}

// ---- keyframes as things ----
export const refs = (c: Clip, q: Prop, t?: number): KeyRef[] => q.parts.flatMap((x) => keysOf(c, q.e, x.p).filter((k) => t === undefined || k.t === t).map((k) => ({ clip: c.id, e: q.e?.id, p: x.p, t: k.t })))
export const same = (a: KeyRef, b: KeyRef) => a.clip === b.clip && a.e === b.e && a.p === b.p && a.t === b.t
export const picked = (c: Clip, q: Prop, t: number) => S.keySel.some((k) => k.clip === c.id && k.t === t && k.e === q.e?.id && q.parts.some((x) => x.p === k.p))
export async function moveKeys(l: KeyRef[], by: number) {
  const full = l.map((r) => ({ r, k: st.keyAt(r)!, c: S.clips.get(r.clip)! })).filter((x) => x.k), to = (x: (typeof full)[0]) => st.clamp(x.r.t + by, 0, x.c.duration)
  const id = (r: KeyRef) => ({ clip_id: r.clip, effect_id: r.e, prop: r.p })
  if (await st.edit([...full.map((x) => ({ op: 'remove_keyframe', ...id(x.r), t: x.r.t })), ...full.map((x) => ({ op: 'set_keyframe', ...id(x.r), t: to(x), v: x.k.v, ease: x.k.ease }))], 'Move keyframe')) S.keySel = full.map((x) => ({ ...x.r, t: to(x) }))
}
export const easeKeys = (l: KeyRef[], ease: any) => st.edit(l.flatMap((r) => { const k = st.keyAt(r); return k ? [{ op: 'set_keyframe', clip_id: r.clip, effect_id: r.e, prop: r.p, t: r.t, v: k.v, ease }] : [] }), 'Change easing')
export const EASES = [['linear', 'Steady'], ['ease_in_out', 'Smooth'], ['ease_in', 'Start slowly'], ['ease_out', 'End slowly'], ['hold', 'Hold'], ['back', 'Overshoot'], ['bounce', 'Bounce'], ['elastic', 'Elastic']] as const
export const shape = (e: any) => (e === 'linear' ? 'lin' : e === 'hold' ? 'hold' : ['ease_in_out', 'ease_in', 'ease_out'].includes(e) ? 'ease' : 'more')
