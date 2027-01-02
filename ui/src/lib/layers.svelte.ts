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
/** `text.size` is the title, `overlay.x` the overlay, `in.x` and `out.x` the transitions. */
const split = (p: string) => { const i = Math.max(0, p.indexOf('.')); return !i ? (['', p] as const) : [p.slice(0, i), p.slice(i + 1)] as const }
const edgeOf = (c: Clip, w: string): any => (w === 'in' ? c.transition_in : w === 'out' ? c.transition_out : null)
const owner = (c: Clip, w: string): FxDef | undefined => (w === 'overlay' && c.content.type === 'overlay' ? st.def('overlay', c.content.overlay_id) : edgeOf(c, w) ? st.def('transition', edgeOf(c, w).kind) : undefined)
/** How far an entrance, exit or transition has come by itself, and the command part that turns it into keyframes. */
export const progress: Record<string, string> = { 'text.in': 'text.in', 'text.out': 'text.out', 'in.progress': 'in', 'out.progress': 'out' }
function inner(c: Clip, p: string): Param {
  const [w, n] = split(p), t = c.content.type === 'text' ? c.content.text : null
  if (progress[p]) {
    const len = p === 'text.in' ? t?.anim_in.duration : p === 'text.out' ? t?.anim_out.duration : edgeOf(c, w)?.duration, at = local(c)
    return len ? st.clamp(w === 'out' || n === 'out' ? 1 - (c.duration - at) / len : at / len, 0, 1) : 0
  }
  if (w === 'text') return n === 'in_amount' ? t.anim_in.amount : n === 'out_amount' ? t.anim_out.amount : t[n]
  return (w === 'overlay' ? c.content.params : edgeOf(c, w)?.params)?.[n] ?? owner(c, w)?.params.find((x) => x.id === n)?.default ?? 0
}
/** Limits of anything on a clip that accepts keyframes, as Clip::key_range in the engine. */
export function range(c: Clip, p: string): [number, number] {
  const own = S.boot.clip_props.find((x: any) => x[0] === p)
  if (own) return [own[1], own[2]]
  const [w, n] = split(p), r = w === 'text' ? S.boot.text_props.find((x: any) => x[0] === n) : null, d = owner(c, w)?.params.find((x) => x.id === n)
  return r ? [r[1], r[2]] : d ? [d.min, d.max] : [0, 1]
}
const TEXT: [string, string, number, string?][] = [['size', 'Size', 96], ['letter_spacing', 'Letter spacing', 0], ['word_spacing', 'Word spacing', 0], ['line_spacing', 'Line spacing', 1.2], ['lens', 'Lens', 0, '%'], ['scatter', 'Scatter words', 0, '%'], ['gradient_angle', 'Gradient angle', 90], ['stroke_width', 'Outline', 0], ['shadow_opacity', 'Shadow', 0, '%'], ['shadow_blur', 'Shadow blur', 12], ['shadow_x', 'Shadow X', 0], ['shadow_y', 'Shadow Y', 4], ['shadow_scale', 'Shadow size', 1, '%'], ['glow', 'Glow', 0], ['glow_radius', 'Glow size', 24], ['extrude', '3D depth', 0], ['extrude_angle', 'Depth angle', 45], ['box_opacity', 'Box', 0, '%'], ['box_padding', 'Padding', 20], ['box_radius', 'Corners', 12]]
const MOVES: [string, string][] = [['in', 'In: progress'], ['in_amount', 'In: amount'], ['out', 'Out: progress'], ['out_amount', 'Out: amount'], ['loop_amount', 'While on screen: amount']]
export function nameOf(c: Clip, p: string): string {
  const [w, n] = split(p)
  if (!w) return N(p)
  if (w === 'text') return T(MOVES.find((x) => x[0] === n)?.[1] ?? TEXT.find((x) => x[0] === n)?.[1] ?? n)
  const d = owner(c, w)
  return `${w === 'overlay' ? '' : N(d?.name ?? '') + ': '}${n === 'progress' ? T('Progress') : N(d?.params.find((x) => x.id === n)?.name ?? n)}`
}
/** One number of a clip as a property of its own. */
export function single(c: Clip, p: string, def = 0, pct = false): Prop { const [a, b] = range(c, p); return { id: p, name: nameOf(c, p), unit: pct ? '%' : '', parts: [part(p, a, b, def, pct ? 100 : 1, 0, pct ? 0 : b - a > 50 ? 1 : 2, pct ? 1 : b - a > 400 ? 1 : (b - a) / 400)] } }
const fxProps = (c: Clip, w: string): Prop[] => (owner(c, w)?.params ?? []).filter((x) => x.kind !== 'asset').map((x) => (x.kind === 'num' ? { ...single(c, `${w}.${x.id}`, x.default as number), name: N(x.name) } : { id: `${w}.${x.id}`, name: N(x.name), unit: '', parts: [], kind: x.kind as 'color' | 'choice', choices: x.choices }))
export const base = (c: Clip, e: Effect | undefined, p: string): Param => (e ? (p === 'intensity' ? e.intensity : (e.params[p] ?? st.def('effect', e.effect)?.params.find((x) => x.id === p)?.default ?? 0)) : p.includes('.') ? inner(c, p) : p === 'volume' || p === 'pan' ? c.audio[p] : c.transform[p])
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
    const t = c.content.type === 'text' ? c.content.text : null
    if (t) {
      const on = { in: t.anim_in.kind, in_amount: t.anim_in.kind, out: t.anim_out.kind, out_amount: t.anim_out.kind, loop_amount: t.anim_loop } as Record<string, string>
      o.push({ id: 'ta', name: T('Text animation'), open: true, props: MOVES.filter(([n]) => on[n] !== 'none').map(([n, l]) => ({ ...single(c, 'text.' + n, 1, n === 'in' || n === 'out'), name: T(l) })) })
      o.push({ id: 'ts', name: T('Text style'), open: false, props: TEXT.map(([n, l, d, u]) => ({ ...single(c, 'text.' + n, d, !!u), name: T(l) })) })
    }
    if (c.content.type === 'overlay') o.push({ id: 'ov', name: T('Overlay'), open: true, props: fxProps(c, 'overlay') })
    for (const w of ['in', 'out']) if (edgeOf(c, w)) o.push({ id: 'tr' + w, name: `${T('Transition')}: ${N(owner(c, w)?.name ?? '')}`, open: true, props: [{ ...single(c, w + '.progress', 1, true), name: T('Progress') }, ...fxProps(c, w)] })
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
const plain = (c: Clip, e: Effect | undefined, v: Record<string, Param>): Cmd[] => {
  if (!e) {
    const patch: any = {}, edges: Record<string, any> = {}
    for (const [p, x] of Object.entries(v)) {
      const [o, n] = split(p)
      if (progress[p]) continue
      if (o === 'text') { const a = n === 'in_amount' ? 'anim_in' : n === 'out_amount' ? 'anim_out' : null, old = patch.content?.text ?? {}; patch.content = { text: a ? { ...old, [a]: { amount: x } } : { ...old, [n]: x } }; continue }
      if (o === 'overlay') { patch.content = { params: { ...patch.content?.params, [n]: x } }; continue }
      if (o) { edges[o] = { ...edges[o], [n]: x }; continue }
      const w = p === 'volume' || p === 'pan' ? 'audio' : 'transform'; patch[w] = { ...patch[w], [p]: x }
    }
    return [...(Object.keys(patch).length ? [{ op: 'patch_clip', id: c.id, patch }] : []), ...Object.entries(edges).map(([w, x]) => ({ op: 'set_transition', clip_id: c.id, edge: w === 'in' ? 'start' : 'end', transition: { ...edgeOf(c, w), params: { ...edgeOf(c, w).params, ...x } } }))]
  }
  const { intensity, ...params } = v
  return [{ op: 'update_effect', clip_id: c.id, effect_id: e.id, ...(intensity !== undefined ? { intensity } : {}), ...(Object.keys(params).length ? { params } : {}) }]
}
const place = (c: Clip) => st.clamp(local(c), 0, c.duration)
export function put(c: Clip, q: Prop, v: Record<string, Param>) {
  const cmds: Cmd[] = [], free: Record<string, Param> = {}
  const many = !q.e && !q.id.includes('.') && S.sel.includes(c.id) ? S.selected.filter((x) => st.visual(x) === st.visual(c)) : [c]
  if (many.length > 1 && q.parts.length) {
    // The same change on every selected layer: by the same amount for position, to the same value otherwise.
    for (const x of many) { const own: Record<string, Param> = {}; for (const [p, n] of Object.entries(v)) { const part = q.parts.find((a) => a.p === p)!, to = p === 'x' || p === 'y' ? st.clamp(val(x, undefined, p) + (n as number) - val(c, undefined, p), part.min, part.max) : n, l = keysOf(x, undefined, p); if (l.length) { const k = near(l, place(x)); cmds.push({ op: 'set_keyframe', clip_id: x.id, prop: p, t: k?.t ?? place(x), v: to, ease: k?.ease ?? 'ease_in_out' }) } else own[p] = to } if (Object.keys(own).length) cmds.push(...plain(x, undefined, own)) }
  } else {
    for (const [p, x] of Object.entries(v)) { const l = keysOf(c, q.e, p); if (l.length) { const k = near(l, place(c)); cmds.push({ op: 'set_keyframe', ...ref(c, q, p), t: k?.t ?? place(c), v: x, ease: k?.ease ?? 'ease_in_out' }) } else free[p] = x }
    // Setting how far an automatic animation has come turns it into keyframes first.
    for (const p of Object.keys(free)) if (!q.e && progress[p]) cmds.push({ op: 'animation_keys', clip_id: c.id, part: progress[p], on: true }, { op: 'set_keyframe', clip_id: c.id, prop: p, t: place(c), v: free[p], ease: 'linear' })
    if (Object.keys(free).length) cmds.push(...plain(c, q.e, free))
  }
  st.live(`l:${c.id}:${q.e?.id ?? ''}:${q.id}`, cmds, q.e ? 'Change effect' : /^text|^overlay/.test(q.id) ? (q.id[0] === 't' ? 'Change title' : 'Change overlay') : q.id.includes('.') ? 'Transition' : q.id === 'volume' || q.id === 'pan' ? 'Sound' : 'Transform')
}
/** The stopwatch: start animating with a keyframe here, or drop all keyframes and keep the value of now. */
export function stopwatch(c: Clip, q: Prop) {
  if (!q.e && progress[q.id]) return st.edit({ op: 'animation_keys', clip_id: c.id, part: progress[q.id], on: !keyed(c, q) })
  if (keyed(c, q)) return st.edit([...q.parts.filter((x) => keysOf(c, q.e, x.p).length).map((x) => ({ op: 'clear_keyframes', ...ref(c, q, x.p) })), ...plain(c, q.e, Object.fromEntries(q.parts.map((x) => [x.p, val(c, q.e, x.p)])))], 'Remove keyframes')
  return st.edit(q.parts.map((x) => ({ op: 'set_keyframe', ...ref(c, q, x.p), t: place(c), v: val(c, q.e, x.p), ease: 'ease_in_out' })), 'Add keyframe')
}
export function toggleKey(c: Clip, q: Prop) {
  if (!q.e && progress[q.id] && !keyed(c, q)) return stopwatch(c, q)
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
  return st.edit([...clear, ...(g.e ? [{ op: 'update_effect', clip_id: c.id, effect_id: g.e.id, intensity: 1, params: st.defaults(g.def!) }] : plain(c, undefined, Object.fromEntries(ps.map((x) => [x.p, x.def]))))], g.e ? 'Reset effect' : g.id === 'xf' ? 'Reset transform' : 'Reset')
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
