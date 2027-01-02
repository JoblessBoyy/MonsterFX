<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S, end, secs, ticks } from '../lib/store.svelte'
  import { N, T } from '../lib/i18n.svelte'
  import * as ly from '../lib/layers.svelte'
  import { L, type Prop, type Row } from '../lib/layers.svelte'
  import { ask } from '../lib/ask.svelte'
  import { droppable, track as follow, type Payload } from '../lib/drag.svelte'
  import { action, hint } from '../lib/actions.svelte'
  import { TPS, type Clip, type KeyRef, type Track } from '../lib/types'
  import { clipMenu } from '../lib/menus.svelte'
  import Icon from './Icon.svelte'
  import ClipArt from './ClipArt.svelte'
  import Scrub from './Scrub.svelte'
  import KeyLane from './KeyLane.svelte'
  const TOP = 62
  let sc: HTMLElement, sx = $state(0), vw = $state(800), vh = $state(200), sy = $state(0)
  let ghost = $state<{ track: string | null; t: number; d: number; ok: boolean } | null>(null), snapAt = $state<number | null>(null), rub = $state<{ x: number; y: number; w: number; h: number } | null>(null)
  /** Clips while they are being dragged: id to new position. */
  let mv = $state.raw<Map<string, { start: number; duration: number; track: string }>>(new Map())
  const px = $derived(S.zoom), X = (t: number) => secs(t) * px
  const easy = $derived(S.mode === 'easy'), opt = $derived(S.settings.timeline ?? {})
  const h = $derived(opt.row ?? 28), th = (t: Track) => (t.kind === 'video' || t.kind === 'audio' ? h : Math.min(h, 40))
  // ---- columns ----
  let headLive = $state<number | null>(null)
  const HEAD = $derived(Math.round(st.clamp(headLive ?? (opt.outline || (easy ? 330 : opt.columns === 'both' || !opt.columns ? 590 : 470)), 250, Math.max(250, vw * (easy ? 0.5 : 0.56)))))
  const cols = $derived<'both' | 'switches' | 'modes' | 'none'>(easy ? 'none' : (opt.columns ?? 'both') === 'both' && HEAD < 520 ? 'modes' : (opt.columns ?? 'both'))
  const sw = $derived(cols === 'both' || cols === 'switches'), mo = $derived(cols === 'both' || cols === 'modes'), side = $derived((sw ? 52 : 0) + (mo ? 212 : 0))
  function split(e: PointerEvent) { e.preventDefault(); e.stopPropagation(); const v = HEAD; follow(e, (dx) => (headLive = v + dx), (m) => { if (m) void st.set({ timeline: { outline: HEAD } }); headLive = null }) }
  const nextCols = () => st.set({ timeline: { columns: cols === 'both' ? 'switches' : cols === 'switches' ? 'modes' : HEAD < 520 ? 'switches' : 'both' } })
  const nextRow = () => st.set({ timeline: { row: h < 36 ? 46 : h < 60 ? 72 : 28 } })

  // ---- rows ----
  const list = $derived<Row[]>(ly.rows(S.viewTracks, th))
  const tops = $derived.by(() => { let y = 0; return list.map((r) => { const a = y; y += r.h; return a }) })
  const y0 = () => sc.querySelector<HTMLElement>('.rows')!.getBoundingClientRect().top
  const rowIx = (y: number) => { const v = y - y0(); let i = tops.findIndex((t, j) => v < t + list[j].h); return i < 0 ? list.length - 1 : i }
  const rowOf = (y: number): Row | undefined => list[rowIx(y)]
  const S0 = (c: Clip) => mv.get(c.id)?.start ?? c.start
  const tint = (t: Track | null) => t?.color || (t ? `var(--t-${t.kind})` : 'var(--fg3)')
  const total = $derived(Math.max(X(S.duration) + vw * 0.6, vw - HEAD))
  const vis = (c: Clip) => { const m = mv.get(c.id), s = m?.start ?? c.start, d = m?.duration ?? c.duration; return X(s + d) > sx - 80 && X(s) < sx + vw }
  const readonly = $derived(!!(S.draft && S.draftShown))
  $effect(() => { st.onTimeAt((x) => Math.max(0, ticks((x - sc.getBoundingClientRect().left - HEAD + sc.scrollLeft) / px))) })
  const timeAt = (x: number) => Math.max(0, ticks((x - sc.getBoundingClientRect().left - HEAD + sc.scrollLeft) / px))

  // ---- zoom and scrolling ----
  function zoomTo(z: number, atX?: number) {
    const a = atX === undefined ? Math.min(Math.max(X(S.t) - sx, 0), vw - HEAD) : atX - sc.getBoundingClientRect().left - HEAD
    const s = (sc.scrollLeft + a) / px
    S.zoom = st.clamp(z, 0.5, 2000)
    requestAnimationFrame(() => { if (sc) sc.scrollLeft = s * S.zoom - a })
  }
  const fitAll = () => { if (S.duration && sc) { S.zoom = st.clamp((vw - HEAD - 40) / secs(S.duration), 0.5, 2000); sc.scrollLeft = 0 } }
  $effect(() => { addEventListener('fit-timeline', fitAll); return () => removeEventListener('fit-timeline', fitAll) })
  let fitted = ''
  $effect(() => { const id = S.project?.id; if (id && id !== fitted && S.duration && vw > 300) { fitted = id; requestAnimationFrame(fitAll) } })
  function wheel(e: WheelEvent) { if (e.ctrlKey || e.metaKey) { e.preventDefault(); zoomTo(S.zoom * Math.exp(-e.deltaY * 0.0018), e.clientX) } else if (e.shiftKey && !e.deltaX) { e.preventDefault(); sc.scrollLeft += e.deltaY } }
  $effect(() => { sc.addEventListener('wheel', wheel, { passive: false }); return () => sc.removeEventListener('wheel', wheel) })
  $effect(() => { if (S.playing && S.settings.timeline?.follow) { const x = X(S.t); if (x > sc.scrollLeft + vw - HEAD - 30 || x < sc.scrollLeft) sc.scrollLeft = Math.max(0, x - 40) } })

  // ---- ruler ----
  const step = $derived([1 / 30, 0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800].find((s) => s * px >= 74) ?? 3600)
  const marks = $derived.by(() => { const a = Math.floor(sx / px / step), b = Math.ceil((sx + vw) / px / step), o: number[] = []; for (let i = Math.max(0, a); i <= b; i++) o.push(i * step); return o })
  const lab = (s: number) => (step < 1 ? st.timecode(ticks(s)).slice(3) : st.clock(s))
  function scrub(e: PointerEvent) {
    if (e.button) return
    if (S.playing) void st.pause()
    const go = (x: number) => st.seek(snap(timeAt(x), [], false) ?? timeAt(x))
    go(e.clientX)
    follow(e, (_a, _b, m) => go(m.clientX), () => (snapAt = null))
  }

  // ---- snapping ----
  function snap(t: number, skip: string[], head = true): number | null {
    if (!S.settings.timeline?.snap) return null
    let best: number | null = null, d = ticks(8 / px)
    const at = (x: number) => { const e = Math.abs(x - t); if (e < d) { d = e; best = x } }
    at(0)
    if (head) at(st.snapFrame(S.t))
    for (const m of S.project?.markers ?? []) at(m.t)
    for (const tr of S.tracks) for (const c of tr.clips) if (!skip.includes(c.id)) { at(c.start); at(end(c)) }
    if (S.settings.timeline?.beats) for (const b of beats) { if (b.t > t + d) break; at(b.t) }
    snapAt = best
    return best
  }
  /** Beats of analysed music, in timeline time (constant speed only; ramps use markers). */
  const beats = $derived(S.viewTracks.filter((t) => !t.muted).flatMap((t) => t.clips).flatMap((c) => { const a = c.content.type === 'media' ? S.project?.beats[c.content.media_id] : null; return !a || c.reverse || c.speed_ramp?.length ? [] : a.beats.filter((b) => b.t >= c.source_in && b.t < c.source_in + c.duration * c.speed).map((b) => ({ ...b, t: c.start + (b.t - c.source_in) / c.speed })) }).sort((a, b) => a.t - b.t))

  // ---- clip dragging ----
  const audio = (t: Track | undefined) => t?.kind === 'audio'
  const rowAt = (y: number): Track | undefined => { const r = rowOf(y); return r ? (r.k === 'folder' ? r.tracks[0] : S.tracks.find((t) => t.id === r.t!.id)) : S.tracks.at(-1) }
  function grab(e: PointerEvent, c: Clip, whole?: string[]) {
    if (e.button || readonly) return
    e.stopPropagation()
    const add = e.ctrlKey || e.metaKey || e.shiftKey, was = S.sel.includes(c.id)
    if (whole) { S.sel = st.withGroups(whole); S.keySel = [] } else if (!was || add) st.select(c.id, add)
    else { S.keySel = []; S.layers = [] }
    if (S.tracks.find((t) => t.clips.includes(c))?.locked) return
    const ids = st.withGroups(S.sel), items = S.tracks.flatMap((t, i) => t.clips.filter((x) => ids.includes(x.id)).map((x) => ({ c: x, i, t }))), from = S.tracks.findIndex((t) => t.clips.includes(c)), min = Math.min(...items.map((x) => x.c.start))
    follow(e, (dx, _dy, m) => {
      let by = st.snapFrame(ticks(dx / px))
      // Either end of the grabbed clip may snap.
      const a = snap(c.start + by, ids), at = snapAt, b = snap(end(c) + by, ids)
      const da = a === null ? Infinity : Math.abs(a - c.start - by), db = b === null ? Infinity : Math.abs(b - end(c) - by)
      if (da <= db && a !== null) { by = a - c.start; snapAt = at } else if (b !== null) by = b - end(c)
      by = Math.max(-min, by)
      const to = rowAt(m.clientY), dr = to ? S.tracks.indexOf(to) - from : 0
      const ok = items.every((x) => { const t = S.tracks[x.i + dr]; return t && !t.locked && audio(t) === audio(x.t) })
      mv = new Map(items.map((x) => [x.c.id, { start: x.c.start + by, duration: x.c.duration, track: S.tracks[ok ? x.i + dr : x.i].id }]))
    }, async (moved, u) => {
      snapAt = null
      if (!moved) { if (was && !add) st.select(c.id); mv = new Map(); return }
      const moves = [...mv].map(([id, m]) => ({ id, track_id: m.track, start: Math.round(m.start) }))
      if (moves.some((m) => { const o = S.clips.get(m.id); return o && (o.start !== m.start || !S.tracks.find((t) => t.id === m.track_id)?.clips.includes(o)) })) await st.edit({ op: 'move_clips', moves, mode: u.altKey ? 'overwrite' : S.settings.timeline?.ripple || u.shiftKey ? 'insert' : 'free' })
      mv = new Map()
    })
  }
  function trim(e: PointerEvent, c: Clip, edge: 'start' | 'end') {
    if (e.button || readonly) return
    e.stopPropagation()
    st.select(c.id)
    const tr = S.tracks.find((t) => t.clips.includes(c))!
    if (tr.locked) return
    const one = st.frameTicks(1), m = st.mediaOf(c), bound = !!m && m.kind !== 'image' && !c.freeze && !c.speed_ramp?.length
    const back = bound && !c.reverse ? c.start - Math.floor(c.source_in / c.speed) : bound ? end(c) - Math.floor((m!.duration - c.source_in) / c.speed) : 0
    const fwd = bound && !c.reverse ? c.start + Math.floor((m!.duration - c.source_in) / c.speed) : bound ? end(c) + Math.floor(c.source_in / c.speed) : Infinity
    let t = edge === 'start' ? c.start : end(c)
    follow(e, (dx) => {
      const o = edge === 'start' ? c.start : end(c)
      t = st.snapFrame(o + ticks(dx / px))
      t = snap(t, [c.id]) ?? t
      t = edge === 'start' ? st.clamp(t, Math.max(0, back), end(c) - one) : st.clamp(t, c.start + one, fwd)
      mv = new Map([[c.id, edge === 'start' ? { start: t, duration: end(c) - t, track: tr.id } : { start: c.start, duration: t - c.start, track: tr.id }]])
    }, async (moved, u) => { snapAt = null; if (moved) await st.edit({ op: 'trim_clip', id: c.id, edge, t: Math.round(t), ripple: !!S.settings.timeline?.ripple !== u.altKey }); mv = new Map() })
  }
  function fade(e: PointerEvent, c: Clip, k: 'fade_in' | 'fade_out') {
    if (e.button || readonly) return
    e.stopPropagation()
    const v0 = c.audio[k]
    follow(e, (dx) => st.patchClip(c, { audio: { [k]: Math.round(st.clamp(v0 + ticks(dx / px) * (k === 'fade_in' ? 1 : -1), 0, c.duration)) } }, 'Fade', 'fade'), () => st.seal())
  }
  // ---- keyframes ----
  let kd = $state(0)
  const keyX = (c: Clip, q: Prop, t: number) => X(S0(c) + t + (ly.picked(c, q, t) ? kd : 0))
  const toggleKeys = (l: KeyRef[], add: boolean) => { const has = l.every((k) => S.keySel.some((x) => ly.same(x, k))); S.keySel = add ? (has ? S.keySel.filter((x) => !l.some((k) => ly.same(x, k))) : [...S.keySel.filter((x) => !l.some((k) => ly.same(x, k))), ...l]) : has ? S.keySel : l }
  function dragKeys(e: PointerEvent, c: Clip, l: KeyRef[], t: number) {
    if (e.button || readonly) return
    e.stopPropagation()
    const add = e.ctrlKey || e.metaKey || e.shiftKey
    if (!S.sel.includes(c.id)) S.sel = [c.id]
    toggleKeys(l, add)
    if (!S.keySel.length || S.tracks.find((x) => x.clips.includes(c))?.locked) return
    const lo = Math.max(...S.keySel.map((k) => -k.t)), hi = Math.min(...S.keySel.map((k) => S.clips.get(k.clip)!.duration - k.t))
    follow(e, (dx) => { const to = st.snapFrame(c.start + t + ticks(dx / px)); kd = st.clamp((snap(to, []) ?? to) - c.start - t, lo, hi) }, async (moved) => {
      snapAt = null
      if (moved && kd) await ly.moveKeys(S.keySel, kd)
      else if (!moved && !add) { S.keySel = l; void st.seek(c.start + t) }
      kd = 0
    })
  }
  function keyMenu(e: MouseEvent, c: Clip, q: Prop, t: number) {
    const l = ly.refs(c, q, t)
    if (!l.every((k) => S.keySel.some((x) => ly.same(x, k)))) S.keySel = l
    const now = st.keyAt(l[0])?.ease, on = S.keySel
    st.menu(e, [
      ...ly.EASES.map(([v, n]) => ({ label: T(n), on: now === v, run: () => ly.easeKeys(on, v) })), null,
      { label: T('Go to keyframe'), run: () => st.seek(c.start + t) },
      { label: T('Select all keyframes of {0}', q.name), run: () => (S.keySel = ly.refs(c, q)) },
      { label: T('Copy'), key: 'Ctrl+C', run: () => { S.keySel = on; st.copy() } }, { label: T('Show graph'), on: L.graphs.includes(gkey(c, q)), run: () => graph(c, q) }, null,
      { label: T('Remove keyframe'), key: 'Delete', danger: true, run: () => { S.keySel = on; void st.remove() } },
    ])
  }
  const gkey = (c: Clip, q: Prop) => list.find((r) => r.k === 'prop' && r.c.id === c.id && r.q.id === q.id && r.q.e?.id === q.e?.id)?.key ?? ''
  const graph = (c: Clip, q: Prop) => { const k = gkey(c, q); if (k) L.graphs = L.graphs.includes(k) ? L.graphs.filter((x) => x !== k) : [...L.graphs, k] }
  /** All animated properties of the selected layers, as one switch. */
  function graphs() {
    if (L.graphs.length) { L.graphs = []; return }
    const l = S.selected.filter((c) => ly.allTimes(c).length)
    if (!l.length) return st.toast('Add a keyframe first: click the stopwatch next to a property.')
    L.reveal = { ...L.reveal, ...Object.fromEntries(l.map((c) => [c.id, 'keys' as const])) }
    L.graphs = l.flatMap((c) => ly.groups(c).flatMap((g) => g.props.filter((q) => ly.keyed(c, q)).map((q) => `c:${c.id}:${g.id}:${q.id}`)))
  }
  const keyTimes = (c: Clip) => ly.allTimes(c)
  const typeIcon = (c: Clip | null, t: Track) => { const k = c?.content.type; return !c ? (t.kind === 'audio' ? 'music' : t.kind === 'text' ? 'text' : t.kind === 'adjustment' ? 'sliders' : 'layers') : k === 'media' ? ({ video: 'film', image: 'image', audio: 'music' } as any)[st.mediaOf(c)?.kind ?? 'video'] : ({ text: 'text', adjustment: 'sliders', sequence: 'nest', overlay: 'wand', solid: 'solid', placeholder: 'import' } as any)[k!] ?? 'film' }

  // ---- choosing and reordering layers ----
  let ins = $state<{ y: number; at: number; into: string | null } | null>(null)
  function pick(e: MouseEvent, r: Row) {
    if (r.k !== 'layer') return
    if (r.c && r.key.startsWith('s:')) { st.select(r.c.id, e.ctrlKey || e.metaKey || e.shiftKey); return }
    const t = r.t!, l = list.filter((x) => x.k === 'layer' && x.key.startsWith('t:')).map((x) => x.t!.id)
    let ids = [t.id]
    if (e.shiftKey && S.trackSel && l.includes(S.trackSel)) { const a = l.indexOf(S.trackSel), b = l.indexOf(t.id); ids = l.slice(Math.min(a, b), Math.max(a, b) + 1) }
    else if (e.ctrlKey || e.metaKey) { const now = S.layers.length ? S.layers : S.tracks.filter((x) => x.clips.some((c) => S.sel.includes(c.id))).map((x) => x.id); ids = now.includes(t.id) ? now.filter((x) => x !== t.id) : [...now, t.id] }
    if (!e.shiftKey) S.trackSel = t.id
    choose(ids)
  }
  /** Layers with one clip select it; layers with many are only marked, so Delete cannot empty them by accident. */
  function choose(ids: string[]) { S.keySel = []; S.layers = ids; S.sel = st.withGroups(S.tracks.filter((t) => ids.includes(t.id) && t.clips.length === 1).map((t) => t.clips[0].id)) }
  function dragRow(e: PointerEvent, r: Row) {
    if (e.button || readonly || (e.target as HTMLElement).closest('button,input,select')) return
    const own = r.k === 'folder' ? r.tracks : r.k === 'layer' && r.key.startsWith('t:') ? [r.t!] : []
    if (!own.length) return
    const from = S.tracks.findIndex((t) => t.id === own[0].id), n = own.length
    follow(e, (_x, _y, m) => {
      const i = rowIx(m.clientY), o = list[i], v = m.clientY - y0() - tops[i], tr = o.k === 'folder' ? o.tracks[0] : o.t!, first = S.tracks.findIndex((t) => t.id === tr.id)
      if (o.k === 'folder' && r.k !== 'folder' && !own[0].folder && v > 5) { ins = { y: tops[i], at: first, into: o.id }; return }
      // Below an open layer means below everything it shows.
      let last = i
      while (list[last + 1] && list[last + 1].k !== 'folder' && list[last + 1].t?.id === tr.id) last++
      let after = o.k !== 'folder' && (o.key !== 't:' + tr.id || v > o.h / 2), at = first + (after ? 1 : 0)
      if (r.k === 'folder') while (at > 0 && S.tracks[at]?.folder && S.tracks[at - 1].folder?.id === S.tracks[at].folder!.id) { at++; after = true }
      ins = { y: after ? tops[last] + list[last].h : tops[i], at, into: null }
    }, async (moved) => {
      const d = ins
      ins = null
      if (!moved || !d) return
      if (d.into) { const f = S.tracks.find((t) => t.folder?.id === d.into)!.folder; await st.edit([{ op: 'move_track', id: own[0].id, index: from < d.at ? d.at - 1 : d.at }, { op: 'update_track', id: own[0].id, patch: { folder: f } }], 'Group layers'); return }
      if (d.at >= from && d.at <= from + n) { if (own[0].folder && r.k === 'layer' && d.at === from + 1) return; return }
      await st.edit([...own.map((t, k) => ({ op: 'move_track', id: t.id, index: d.at < from ? d.at + k : d.at - 1 })), ...(r.k === 'folder' ? own.map((t) => ({ op: 'update_track', id: t.id, patch: { folder: t.folder } })) : [])], 'Reorder tracks')
    })
  }
  async function rename(r: Row) {
    if (r.k === 'folder') { const v = await ask({ title: T('Rename group'), input: r.name }); if (v) void st.edit(r.tracks.map((t) => ({ op: 'update_track', id: t.id, patch: { folder: { id: r.id, name: v } } })), 'Rename'); return }
    if (r.k !== 'layer') return
    if (r.c && r.c.content.type !== 'text') { const v = await ask({ title: T('Rename layer'), input: r.c.name }); if (v) void st.patchClip(r.c, { name: v }, 'Rename') }
    else if (r.c) { st.select(r.c.id); S.tab = 'text' }
    else { const v = await ask({ title: T('Rename track'), input: r.t!.name }); if (v) void upd(r.t!, { name: v }) }
  }
  function folderMenu(e: MouseEvent, r: Row & { k: 'folder' }) {
    st.menu(e, [{ label: T('Rename'), run: () => rename(r) }, { label: T('Select all clips'), run: () => (S.sel = r.tracks.flatMap((t) => t.clips.map((c) => c.id))) }, { label: T('Ungroup layers'), run: () => st.unfolder(r.id) }, null, { label: T('Label colour'), sub: colours(r.tracks) }])
  }
  const all = (l: Track[], patch: any) => st.edit(l.map((t) => ({ op: 'update_track', id: t.id, patch })))
  const PAL = [['#b04a4a', 'Red'], ['#b8733a', 'Orange'], ['#a08a2c', 'Yellow'], ['#3f8f5a', 'Green'], ['#2f8a94', 'Teal'], ['#4166c4', 'Blue'], ['#7a55d0', 'Violet'], ['#b04a90', 'Pink'], ['#6b7080', 'Grey']]
  const colours = (l: Track[]) => [{ label: T('Automatic'), on: !l[0].color, run: () => all(l, { color: '' }) }, ...PAL.map(([c, n]) => ({ label: T(n), on: l[0].color === c, run: () => all(l, { color: c }) }))]

  // ---- parent ----
  let whip = $state<{ x: number; y: number; x1: number; y1: number; to: string | null } | null>(null)
  const follows = (c: Clip, id: string): boolean => { for (let p = c.parent, i = 0; p && i < 64; p = S.clips.get(p.id)?.parent, i++) if (p.id === id) return true; return false }
  const canLead = (o: Clip, c: Clip) => o.id !== c.id && st.visual(o) && !follows(o, c.id)
  const setParent = (c: Clip, id: string | null) => st.edit({ op: 'set_parent', clip_id: c.id, parent_id: id, t: Math.round(S.t) }, id ? 'Set parent' : 'Remove parent')
  const named = (c: Clip) => `${ly.numberOf(c.id)}. ${ly.label(c)}`
  function parentMenu(e: MouseEvent, c: Clip) {
    let l = [...S.clips.values()].filter((o) => canLead(o, c))
    if (l.length > 30) l = l.filter((o) => o.id === c.parent?.id || (o.start < end(c) && end(o) > c.start)).slice(0, 40)
    st.menu(e, [{ label: T('None'), on: !c.parent, run: () => c.parent && setParent(c, null) }, null, ...l.map((o) => ({ label: named(o), on: c.parent?.id === o.id, run: () => setParent(c, o.id) }))])
  }
  function whipDown(e: PointerEvent, c: Clip) {
    if (e.button || readonly) return
    e.preventDefault(); e.stopPropagation()
    const r = sc.getBoundingClientRect(), b = (e.currentTarget as HTMLElement).getBoundingClientRect(), x = b.left + b.width / 2 - r.left, y = b.top + b.height / 2 - r.top
    let to: Clip | undefined
    follow(e, (_x, _y, m) => {
      const o = rowOf(m.clientY), t = o?.t
      to = o && 'c' in o && o.c ? o.c : t?.clips.find((k) => S.t >= k.start && S.t < end(k)) ?? t?.clips[0]
      if (to && !canLead(to, c)) to = undefined
      whip = { x, y, x1: m.clientX - r.left, y1: m.clientY - r.top, to: to?.id ?? null }
    }, (moved) => { whip = null; if (moved && to) void setParent(c, to.id) })
  }
  // ---- switches ----
  const fxOn = (l: Clip[]) => l.some((c) => c.effects.some((e) => e.enabled))
  const fxAll = (l: Clip[]) => { const on = !fxOn(l); void st.edit(l.flatMap((c) => c.effects.map((e) => ({ op: 'update_effect', clip_id: c.id, effect_id: e.id, enabled: on }))), on ? 'Effects on' : 'Effects off') }
  const canReverse = (c: Clip | null) => !!c && !c.freeze && ['video', 'audio'].includes(st.mediaOf(c)?.kind ?? '')
  const mode = (l: Clip[]) => (l.length && l.every((c) => c.blend === l[0].blend) ? l[0].blend : '')

  // ---- work area ----
  const wa = $derived({ a: S.inOut.a ?? 0, b: S.inOut.b ?? S.duration })
  function work(e: PointerEvent, k: 'a' | 'b' | 'm') {
    if (e.button || !S.duration) return
    e.stopPropagation()
    const o = { ...wa }, one = st.frameTicks(1)
    follow(e, (dx) => {
      const d = ticks(dx / px), at = (t: number) => { const v = st.snapFrame(t); return snap(v, []) ?? v }
      if (k === 'a') S.inOut = { a: st.clamp(at(o.a + d), 0, o.b - one), b: o.b }
      else if (k === 'b') S.inOut = { a: o.a, b: st.clamp(at(o.b + d), o.a + one, S.duration) }
      else { const by = st.clamp(st.snapFrame(d), -o.a, S.duration - o.b); S.inOut = { a: o.a + by, b: o.b + by } }
    }, () => { snapAt = null; if (S.inOut.a === 0 && S.inOut.b === S.duration) S.inOut = { a: null, b: null } })
  }
  async function goTo() {
    const v = await ask({ title: T('Go to time'), input: st.timecode(S.t), hint: T('Hours:minutes:seconds:frames, or seconds') })
    if (!v) return
    const n = v.trim().split(/[:;]/).map(Number), f = Math.round(st.fpsOf(S.fps))
    if (n.some((x) => !Number.isFinite(x))) return st.toast('That is not a time.', 'warning')
    if (n.length === 1) return st.seek(ticks(n[0]))
    const [fr, s = 0, m = 0, hr = 0] = n.reverse()
    st.seek(st.frameTicks(((hr * 60 + m) * 60 + s) * f + fr))
  }
  // ---- tabs ----
  let tabs = $state.raw<string[]>([])
  $effect(() => { if (S.scope && !tabs.includes(S.scope)) tabs = [...tabs, S.scope] })
  const open = $derived(tabs.flatMap((id) => { const s = S.project?.sequences.find((x) => x.id === id); return s ? [s] : [] }))
  const shut = async (id: string) => { if (S.scope === id) await st.setScope(null); tabs = tabs.filter((x) => x !== id) }

  // ---- empty space: seek or rubber band ----
  function empty(e: PointerEvent) {
    if (e.button) return
    const r = sc.getBoundingClientRect(), base = e.shiftKey ? S.sel : []
    follow(e, (_x, _y, m) => {
      const x0 = Math.min(e.clientX, m.clientX), x1 = Math.max(e.clientX, m.clientX), y0r = Math.min(e.clientY, m.clientY), y1 = Math.max(e.clientY, m.clientY)
      rub = { x: x0 - r.left, y: y0r - r.top, w: x1 - x0, h: y1 - y0r }
      const a = timeAt(x0), b = timeAt(x1)
      const hit: string[] = [], keys: KeyRef[] = [], top = y0()
      list.forEach((r, i) => {
        const t0 = top + tops[i]
        if (t0 + r.h <= y0r || t0 >= y1) return
        if (r.k === 'layer') hit.push(...(r.many || !r.c ? r.t!.clips : [r.c]).filter((c) => end(c) > a && c.start < b).map((c) => c.id))
        else if (r.k === 'prop') keys.push(...ly.refs(r.c, r.q).filter((k) => r.c.start + k.t >= a && r.c.start + k.t <= b))
      })
      S.keySel = keys
      if (keys.length) { S.sel = [...new Set([...base, ...keys.map((k) => k.clip)])]; return }
      S.sel = [...new Set([...base, ...hit])]
    }, (moved) => { rub = null; if (!moved) { S.sel = base; S.keySel = []; S.layers = []; st.seek(timeAt(e.clientX)) } })
  }

  // ---- drops from the library ----
  const isAudio = (p: Payload) => p.kind === 'media' && !!p.ids?.every((id) => S.project?.media.find((m) => m.id === id)?.kind === 'audio')
  const span = (p: Payload) => (p.kind === 'media' ? (p.ids ?? []).reduce((a, id) => a + (S.project?.media.find((m) => m.id === id)?.duration || ticks(5)), 0) : ticks(4))
  /** On the layer list the layer itself is the target; on the time side the clip under the pointer. */
  function clipUnder(x: number, y: number) {
    const r = rowOf(y), t = timeAt(x)
    if (r && 'c' in r && r.c && (r.k !== 'layer' || x < sc.getBoundingClientRect().left + HEAD)) return r.c
    return rowAt(y)?.clips.find((c) => t >= c.start && t < end(c))
  }
  function over(p: Payload, x: number, y: number) {
    const t = timeAt(x), tr = rowAt(y)
    if (['effect', 'transition', 'stack'].includes(p.kind)) { const c = clipUnder(x, y); ghost = c && tr && st.visual(c) ? { track: tr.id, t: c.start, d: c.duration, ok: true } : null; return }
    const s = snap(st.snapFrame(t), []) ?? st.snapFrame(t)
    ghost = { track: tr && !tr.locked && audio(tr) === isAudio(p) ? tr.id : null, t: s, d: span(p), ok: true }
  }
  function drop(p: Payload, x: number, y: number) {
    const t = timeAt(x), g = ghost
    ghost = null; snapAt = null
    const c = clipUnder(x, y)
    if (p.kind === 'effect') { if (c && st.visual(c)) void st.addEffect(p.id!, p.data, [c]); return }
    if (p.kind === 'stack') { if (c && st.visual(c)) void st.addStack(p.data, [c]); return }
    if (p.kind === 'transition') { if (c && st.visual(c)) void st.addTransition(p.id!, p.data, c, t - c.start < c.duration / 2 ? 'start' : 'end'); return }
    // Media dropped on a template slot fills it.
    if (p.kind === 'media' && c?.content.type === 'placeholder') { void st.edit({ op: 'replace_media', id: c.id, media_id: p.ids![0] }); return }
    const at = g?.t ?? t, tr = g?.track ?? null
    if (p.kind === 'media') void st.addMedia(p.ids!, tr, at)
    else if (p.kind === 'overlay') void st.addOverlay(p.id!, p.data, {}, at, tr)
    else if (p.kind === 'text') void st.addText(p.data, at, tr)
    else if (p.kind === 'adjustment') void st.addClip(st.makeClip({ type: 'adjustment' }, T('Adjustment'), at, ticks(5)), tr)
    else if (p.kind === 'solid') void st.addClip(st.makeClip({ type: 'solid', color: p.data }, T('Colour'), at, ticks(5)), tr)
  }

  // ---- tracks and markers ----
  const upd = (t: Track, patch: any) => st.edit({ op: 'update_track', id: t.id, patch })
  function trackMenu(e: MouseEvent, t: Track) {
    const i = S.tracks.indexOf(t)
    st.menu(e, [
      { label: T('Rename track'), run: async () => { const v = await ask({ title: T('Rename track'), input: t.name }); if (v) void upd(t, { name: v }) } },
      { label: T('Label colour'), sub: colours([t]) },
      ...(t.folder ? [{ label: T('Take out of the group'), run: () => { const l = S.tracks.filter((x) => x.folder?.id === t.folder!.id); void st.edit([{ op: 'move_track', id: t.id, index: S.tracks.indexOf(l.at(-1)!) }, { op: 'update_track', id: t.id, patch: { folder: null } }], 'Ungroup layers') } }] : []),
      { label: T('Group layers'), key: 'Ctrl+Alt+G', run: () => { if (!S.layers.includes(t.id)) choose([t.id]); void st.folder() } },
      { label: T('Move up'), off: i === 0, run: () => st.edit({ op: 'move_track', id: t.id, index: i - 1 }) },
      { label: T('Move down'), off: i === S.tracks.length - 1, run: () => st.edit({ op: 'move_track', id: t.id, index: i + 1 }) },
      { label: T('Select all clips'), off: !t.clips.length, run: () => (S.sel = t.clips.map((c) => c.id)) },
      null,
      { label: T('Delete track'), danger: true, off: S.tracks.length < 2, run: () => st.edit({ op: 'remove_track', id: t.id }) },
    ])
  }
  function addTrack(e: MouseEvent) { st.menu(e, ([['video', 'Video track'], ['overlay', 'Overlay track'], ['text', 'Text track'], ['adjustment', 'Adjustment track'], ['audio', 'Audio track']] as const).map(([k, l]) => ({ label: T(l), run: () => st.edit({ op: 'add_track', kind: k }) }))) }
  function markerDown(e: PointerEvent, m: any) {
    if (e.button) return
    e.stopPropagation()
    follow(e, (dx) => st.live('mk:' + m.id, { op: 'update_marker', id: m.id, t: Math.max(0, st.snapFrame(m.t + ticks(dx / px))) }, 'Move marker'), (moved) => { if (moved) void st.seal(); else st.seek(m.t) })
  }
  const markerMenu = (e: MouseEvent, m: any) => st.menu(e, [
    { label: T('Rename'), run: async () => { const v = await ask({ title: T('Marker name'), input: m.label }); if (v !== null) void st.edit({ op: 'update_marker', id: m.id, label: v }) } },
    ...['#8b5cf6', '#3b82f6', '#10b981', '#f59e0b', '#ef4444'].map((c, i) => ({ label: T(['Violet', 'Blue', 'Green', 'Amber', 'Red'][i]), on: m.color === c, run: () => st.edit({ op: 'update_marker', id: m.id, color: c }) })),
    null, { label: T('Delete marker'), danger: true, run: () => st.edit({ op: 'remove_marker', id: m.id }) }, { label: T('Delete all beat markers'), run: () => st.edit({ op: 'clear_markers', kinds: ['beat', 'downbeat', 'drop', 'section'] }) },
  ])
  const color = (m: any) => m.color || ({ beat: 'var(--fg3)', downbeat: 'var(--info)', drop: '#e145c8', section: 'var(--ok)' } as any)[m.kind] || 'var(--accent2)'
  const label = ly.label
  const toolbar = ['split', 'delete', 'duplicate', 'freeze', 'speed', 'folder', 'nest', 'marker'] as const, icons: Record<string, string> = { split: 'split', delete: 'trash', duplicate: 'copy', freeze: 'image', speed: 'clock', folder: 'folder', nest: 'nest', marker: 'marker' }
</script>
<!-- svelte-ignore a11y_no_static_element_interactions -->
{#snippet bar(c: Clip, t: Track, rh: number, main: boolean)}
  {#if vis(c)}
    {@const m = mv.get(c.id)}{@const w = Math.max(3, X(m?.duration ?? c.duration))}{@const left = X(m?.start ?? c.start)}
    <div class="cl" class:sel={S.sel.includes(c.id)} class:moving={!!m} class:slot={c.content.type === 'placeholder'} class:miss={c.content.type === 'media' && S.missing.has(c.content.media_id)} style:--c={tint(t)} style:left="{HEAD + left}px" style:width="{w}px" role="button" tabindex="-1" aria-label={label(c)} title="{label(c)}  {st.timecode(c.duration)}" data-clip={main ? c.id : undefined} data-layer={main ? undefined : c.id}
      onpointerdown={(e) => grab(e, c)} ondblclick={() => { if (c.content.type === 'sequence') void st.setScope(c.content.sequence_id); else if (c.content.type === 'text') S.tab = 'text' }} oncontextmenu={(e) => { if (!S.sel.includes(c.id)) st.select(c.id); clipMenu(e, c) }}>
      {#if w > 10 && (rh > 36 || t.kind === 'audio')}<ClipArt clip={c} width={w} height={rh - 4} from={Math.max(0, sx - left)} view={vw} {px} sound={t.kind === 'audio'} />{/if}
      {#if w > 26}<span class="ti"><b class="cut">{label(c)}</b>{#if c.speed !== 1 || c.speed_ramp?.length}<u class="num">{c.speed_ramp?.length ? T('Ramp') : c.speed.toFixed(2).replace(/\.?0+$/, '') + '×'}</u>{/if}{#if c.reverse}<u>{T('Reversed')}</u>{/if}{#if c.effects.length && w > 90}<u>{T('{0} fx', c.effects.length)}</u>{/if}</span>{/if}
      {#if c.transition_in}<button class="tx" style:width="{Math.min(w, X(c.transition_in.duration))}px" title={st.def('transition', c.transition_in.kind)?.name} aria-label={T('Transition')} onclick={(e) => { e.stopPropagation(); st.select(c.id); S.tab = 'clip' }} oncontextmenu={(e) => st.menu(e, [{ label: T('Remove transition'), danger: true, run: () => st.edit({ op: 'set_transition', clip_id: c.id, edge: 'start', transition: null }) }])}></button>{/if}
      {#if c.transition_out}<button class="tx r" style:width="{Math.min(w, X(c.transition_out.duration))}px" title={st.def('transition', c.transition_out.kind)?.name} aria-label={T('Transition')} onclick={(e) => { e.stopPropagation(); st.select(c.id); S.tab = 'clip' }}></button>{/if}
      {#if w > 14}<i class="ed" onpointerdown={(e) => trim(e, c, 'start')}></i><i class="ed r" onpointerdown={(e) => trim(e, c, 'end')}></i>{/if}
      {#if S.sel.includes(c.id) && st.hasSound(c) && w > 60}<i class="fd" style:left="{X(c.audio.fade_in)}px" title={T('Fade in')} onpointerdown={(e) => fade(e, c, 'fade_in')}></i><i class="fd" style:left="{w - X(c.audio.fade_out)}px" title={T('Fade out')} onpointerdown={(e) => fade(e, c, 'fade_out')}></i>{/if}
      {#if S.sel.includes(c.id)}{#each keyTimes(c) as k (k)}<i class="ky" style:left="{X(k)}px"></i>{/each}{/if}
    </div>
  {/if}
{/snippet}
{#snippet flag(on: boolean, icon: string, off: string, run: () => void, a: string, b: string, cls = '')}<button class="fl {cls}" class:on aria-pressed={on} onclick={(e) => { e.stopPropagation(); run() }} title={on ? a : b} aria-label={on ? a : b}>{#if on}<Icon n={icon} s={13} />{:else}<Icon n={off} s={13} />{/if}</button>{/snippet}
{#snippet av(l: Track[])}
  {@const pic = l.some((t) => t.kind !== 'audio')}{@const snd = l.some((t) => t.kind === 'video' || t.kind === 'audio')}
  <span class="av">
    <span class="q">{#if pic}{@render flag(l.some((t) => !t.hidden), 'eye', 'noeye', () => all(l, { hidden: l.some((t) => !t.hidden) }), T('Hide layer'), T('Show layer'))}{/if}</span>
    <span class="q">{#if snd}{@render flag(l.some((t) => !t.muted), 'sound', 'mute', () => all(l, { muted: l.some((t) => !t.muted) }), T('Mute'), T('Unmute'))}{/if}</span>
    {#if !easy}<span class="q">{@render flag(l.some((t) => t.solo), 'solo', 'soloff', () => all(l, { solo: !l.some((t) => t.solo) }), T('Solo is on'), T('Solo'), 'dimoff')}</span>{/if}
    <span class="q">{@render flag(l.every((t) => t.locked), 'lock', 'unlock', () => all(l, { locked: !l.every((t) => t.locked) }), T('Unlock layer'), T('Lock layer'), 'dimoff')}</span>
  </span>
{/snippet}
{#snippet tw(now: boolean, run: () => void, name: string)}<button class="tw" class:dn={now} aria-expanded={now} aria-label={T('Show or hide what is inside {0}', name)} onclick={(e) => { e.stopPropagation(); run() }}><Icon n="right" s={12} /></button>{/snippet}
<section class="tl" class:easy dir="ltr" aria-label={T('Timeline')}>
  <div class="bar2">
    <div class="tabs" role="tablist" aria-label={T('Open timelines')}>
      <button role="tab" class="tab" class:on={!S.scope} aria-selected={!S.scope} onclick={() => S.scope && st.setScope(null)}><i style:background="var(--accent2)"></i><span class="cut" dir="auto">{S.scope ? T('Main timeline') : (S.project?.name ?? T('Main timeline'))}</span></button>
      {#each open as s (s.id)}<span class="tab" class:on={S.scope === s.id}><button role="tab" class="cut" aria-selected={S.scope === s.id} dir="auto" onclick={() => S.scope !== s.id && st.setScope(s.id)}><i style:background="var(--t-overlay)"></i>{s.name}</button><button class="cx" aria-label={T('Close {0}', s.name)} onclick={() => shut(s.id)}><Icon n="x" s={11} /></button></span>{/each}
    </div>
    <span class="end"></span>
    {#if S.keySel.length || S.sel.length > 1}<span class="mut sm cnt">{S.keySel.length ? T('{0} keyframes selected', new Set(S.keySel.map((k) => `${k.clip}${k.e}${k.t}${k.p.replace(/^scale_./, 's').replace(/^[xy]$/, 'p')}`)).size) : T('{0} selected', S.sel.length)}</span>{/if}
    {#each toolbar as a}<button class="ib" onclick={action(a).run} disabled={action(a).when && !action(a).when!()} title={hint(a)} aria-label={hint(a)}><Icon n={icons[a]} s={16} /></button>{/each}
    <span class="sep"></span>
    <button class="ib" class:on={!!L.graphs.length} onclick={graphs} title={T('Graph editor')} aria-label={T('Graph editor')} aria-pressed={!!L.graphs.length}><Icon n="graph" s={16} /></button>
    <button class="ib" class:on={opt.snap} onclick={action('snap').run} title={hint('snap')} aria-label={hint('snap')} aria-pressed={!!opt.snap}><Icon n="magnet" s={16} /></button>
    <button class="ib" class:on={opt.ripple} onclick={action('ripple').run} title={hint('ripple')} aria-label={hint('ripple')} aria-pressed={!!opt.ripple}><Icon n="ripple" s={16} /></button>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="sc" style:--head="{HEAD}px" style:--side="{side}px" bind:this={sc} bind:clientWidth={vw} bind:clientHeight={vh} onscroll={() => { sx = sc.scrollLeft; sy = sc.scrollTop }} use:droppable={{ over, drop, out: () => { ghost = null; snapAt = null } }}>
    <div class="in2" style:width="{total + HEAD}px">
      <div class="ruler" onpointerdown={scrub}>
        <div class="corner" onpointerdown={(e) => e.stopPropagation()}>
          <div class="now"><button class="big num" title={T('Go to time')} aria-label="{T('Go to time')}, {st.timecode(S.t)}" onclick={goTo}>{st.timecode(S.t)}</button><span class="num fr">{String(st.frameAt(S.t)).padStart(5, '0')} ({+st.fpsOf(S.fps).toFixed(2)} fps)</span>
            <label class="find"><Icon n="search" s={13} /><input type="search" bind:value={L.query} placeholder={T('Find layers and properties')} aria-label={T('Find layers and properties')} dir="auto" /></label></div>
          <div class="cols"><span class="av"><span class="q" title={T('Picture')}><Icon n="eye" s={12} /></span><span class="q" title={T('Sound')}><Icon n="sound" s={12} /></span>{#if !easy}<span class="q" title={T('Solo')}><Icon n="solo" s={12} /></span>{/if}<span class="q" title={T('Lock')}><Icon n="lock" s={12} /></span></span><span class="lb" title={T('Label colour')}><Icon n="tag" s={12} /></span><span class="n">#</span><span class="grow cut">{T('Layer name')}</span>
            {#if sw}<span class="cs"><span class="q fx" title={T('Effects on or off')}>fx</span><span class="q" title={T('Reverse')}><Icon n="reset" s={12} /></span></span>{/if}{#if mo}<span class="cm">{T('Mode')}</span><span class="cp">{T('Parent')}</span>{/if}</div>
          <i class="grip" onpointerdown={split} ondblclick={() => st.set({ timeline: { outline: 0 } })} title={T('Drag to resize, double-click to reset')}></i>
        </div>
        <i class="phh" style:left="{HEAD + X(S.t)}px"></i>
        {#each marks as s (s)}<span class="mk" style:left="{HEAD + s * px}px">{lab(s)}</span>{/each}
        {#if opt.beats}{#each beats.filter((b) => { const x = X(b.t); return x > sx - 5 && x < sx + vw && (px > 24 || b.downbeat) }) as b}<i class="bt" class:down={b.downbeat} style:left="{HEAD + X(b.t)}px"></i>{/each}{/if}
        {#if S.duration}<div class="wa" class:set={S.inOut.a !== null || S.inOut.b !== null} style:left="{HEAD + X(wa.a)}px" style:width="{Math.max(4, X(wa.b - wa.a))}px" title={T('Work area: looping and export can use this part. Double-click to use everything.')} onpointerdown={(e) => work(e, 'm')} ondblclick={() => (S.inOut = { a: null, b: null })}><i onpointerdown={(e) => work(e, 'a')}></i><i class="r" onpointerdown={(e) => work(e, 'b')}></i></div>{/if}
        {#each S.project?.markers ?? [] as m (m.id)}{#if X(m.t) > sx - 20 && X(m.t) < sx + vw}<button class="mark" style:left="{HEAD + X(m.t)}px" style:color={color(m)} title={m.label || T('Marker')} aria-label={m.label || T('Marker')} onpointerdown={(e) => markerDown(e, m)} oncontextmenu={(e) => markerMenu(e, m)}><Icon n="marker" s={13} fill />{#if m.label && px > 10}<em>{m.label}</em>{/if}</button>{/if}{/each}
      </div>
      <div class="rows" onpointerdown={empty}>
        {#each list as r (r.key)}
          {#if r.k === 'folder'}
            <div class="tr fo" style:height="{r.h}px" data-folder={r.id}>
              <div class="hd" class:into={ins?.into === r.id} inert={readonly} onpointerdown={(e) => { e.stopPropagation(); dragRow(e, r) }} onclick={() => choose(r.tracks.map((t) => t.id))} ondblclick={() => rename(r)} oncontextmenu={(e) => folderMenu(e, r)}>
                {@render av(r.tracks)}<span class="lb"></span><span class="n"></span>
                <span class="nm grow">{@render tw(r.open, () => ly.twirl('f:' + r.id, r.open), r.name)}<Icon n="folder" s={14} /><b class="cut" dir="auto">{r.name}</b><span class="dim sm num">{r.tracks.length}</span></span>
              </div>
              {#each r.tracks as t, i}{#if t.clips.length}{@const a = Math.min(...t.clips.map(S0))}{@const b = Math.max(...t.clips.map((c) => S0(c) + c.duration))}<i class="sum" style:--c={tint(t)} style:left="{HEAD + X(a)}px" style:width="{X(b - a)}px" style:top="{3 + (i * (r.h - 7)) / r.tracks.length}px" style:height="{Math.max(2, (r.h - 7) / r.tracks.length - 1)}px"></i>{/if}{/each}
              {#if r.tracks.some((t) => t.clips.length)}{@const cs = r.tracks.flatMap((t) => t.clips)}{@const a = Math.min(...cs.map(S0))}<div class="sumall" title={T('Drag to move the whole group')} style:left="{HEAD + X(a)}px" style:width="{X(Math.max(...cs.map((c) => S0(c) + c.duration)) - a)}px" onpointerdown={(e) => grab(e, cs[0], cs.map((c) => c.id))}></div>{/if}
            </div>
          {:else if r.k === 'layer'}
            {@const t = r.t!}{@const main = r.key.startsWith('t:')}{@const cs = r.c ? [r.c] : t.clips}{@const pic = t.kind !== 'audio'}
            <div class="tr ly" class:sub={!main} class:off={(pic && t.hidden) || (!pic && t.muted)} class:lock={t.locked} style:height="{r.h}px" data-track={main ? t.id : undefined}>
              <div class="hd" class:sel={r.c ? S.sel.includes(r.c.id) || (main && S.layers.includes(t.id)) : S.layers.includes(t.id)} class:aim={!!whip?.to && !!r.c && r.c.id === whip.to} inert={readonly} onpointerdown={(e) => { e.stopPropagation(); dragRow(e, r) }} onclick={(e) => { if (!(e.target as HTMLElement).closest('button,select')) pick(e, r) }} oncontextmenu={(e) => { if (main) trackMenu(e, t); else { st.select(r.c!.id); clipMenu(e, r.c!) } }}>
                {#if main}{@render av([t])}{:else}<span class="av"></span>{/if}
                <button class="lb" title={T('Label colour')} aria-label={T('Label colour')} onclick={(e) => st.menu(e, colours([t]))}><i style:background={tint(t)}></i></button>
                <span class="n num">{r.n}</span>
                <span class="nm grow" style:padding-left="{r.depth * 14}px" title={r.c && main ? `${ly.label(r.c)} (${t.name})` : undefined} ondblclick={(e) => { if (!(e.target as HTMLElement).closest('button')) void rename(r) }}>
                  {#if cs.length}{@render tw(r.open, () => (r.c ? ly.twirl('c:' + r.c.id, r.open, r.c.id) : ly.twirl('t:' + t.id, r.open)), r.c ? ly.label(r.c) : t.name)}{:else}<span class="tw"></span>{/if}
                  {#if r.c?.content.type === 'solid'}<i class="so" style:background={r.c.content.color}></i>{:else}<Icon n={typeIcon(r.c, t)} s={13} />{/if}
                  <b class="cut" dir="auto">{r.c ? ly.label(r.c) : t.name}</b>{#if r.many}<span class="dim sm num">{t.clips.length}</span>{/if}
                  {#if r.c?.group}<span class="lk" title={T('Linked with other clips')}><Icon n="link" s={11} /></span>{/if}
                </span>
                {#if sw}<span class="cs"><span class="q">{#if cs.some((c) => c.effects.length)}<button class="fl fx" class:on={fxOn(cs)} aria-pressed={fxOn(cs)} title={T('Effects on or off')} aria-label={T('Effects on or off')} onclick={() => fxAll(cs)}>fx</button>{/if}</span><span class="q">{#if canReverse(r.c)}<button class="fl dimoff" class:on={r.c!.reverse} aria-pressed={r.c!.reverse} title={T('Reverse')} aria-label={T('Reverse')} onclick={() => st.edit({ op: 'set_reverse', id: r.c!.id, reverse: !r.c!.reverse })}><Icon n="reset" s={12} /></button>{/if}</span></span>{/if}
                {#if mo}<span class="cm">{#if pic && cs.length}<select aria-label={T('Blend mode')} value={mode(cs)} onchange={(e) => { const v = e.currentTarget.value; if (v) void st.edit(cs.map((c) => ({ op: 'patch_clip', id: c.id, patch: { blend: v } })), 'Blend mode') }}>{#if !mode(cs)}<option value="">-</option>{/if}{#each S.boot.blend_modes as b}<option value={b}>{N(b)}</option>{/each}</select>{/if}</span>
                  <span class="cp">{#if pic && r.c && r.c.content.type !== 'adjustment'}{@const c = r.c}{@const pa = c.parent ? S.clips.get(c.parent.id) : null}<button class="wh" title={T('Drag onto the layer to follow')} aria-label={T('Drag onto the layer to follow')} onpointerdown={(e) => whipDown(e, c)}><Icon n="whip" s={14} /></button><button class="pa" aria-label={T('Parent')} onclick={(e) => parentMenu(e, c)}><span class="cut grow" dir="auto">{pa ? named(pa) : T('None')}</span><Icon n="down" s={10} /></button>{/if}</span>{/if}
              </div>
              {#each main ? [...t.clips.filter((c) => !mv.has(c.id) || mv.get(c.id)!.track === t.id), ...S.tracks.flatMap((o) => (o.id === t.id ? [] : o.clips.filter((c) => mv.get(c.id)?.track === t.id)))] : cs as c (c.id)}{@render bar(c, t, r.h, main)}{/each}
              {#if main && ghost?.track === t.id}<div class="gh" style:left="{HEAD + X(ghost.t)}px" style:width="{X(ghost.d)}px"></div>{/if}
            </div>
          {:else if r.k === 'group'}
            {@const c = r.c}{@const g = r.g}
            <div class="tr pr" style:height="{r.h}px">
              <div class="hd" inert={readonly || r.t!.locked} onpointerdown={(e) => e.stopPropagation()} onclick={() => { if (g.e) { st.select(c.id); S.tab = 'effects' } }}>
                <span class="av">{#if g.e}{@const e = g.e}<span class="q">{@render flag(e.enabled, 'fxon', 'fxoff', () => st.edit({ op: 'update_effect', clip_id: c.id, effect_id: e.id, enabled: !e.enabled }, e.enabled ? 'Effects off' : 'Effects on'), T('Turn effect off'), T('Turn effect on'))}</span>{/if}</span><span class="lb"></span><span class="n"></span>
                <span class="nm grow" style:padding-left="{r.depth * 14}px">{@render tw(r.open, () => ly.twirl(r.key, r.open), g.name)}<span class="cut">{g.name}</span></span>
                <span class="vals"><button class="rs" onclick={(e) => { e.stopPropagation(); void ly.reset(c, g) }}>{T('Reset')}</button>{#if g.e}<button class="fl" aria-label={T('Remove')} title={T('Remove')} onclick={(e) => { e.stopPropagation(); void st.edit({ op: 'remove_effect', clip_id: c.id, effect_id: g.e!.id }, 'Remove effect') }}><Icon n="trash" s={12} /></button>{/if}</span>
              </div>
              {#if !r.open}{#each [...new Set(g.props.flatMap((q) => ly.keyTimes(c, q).map((k) => k.t)))] as k (k)}<i class="dot" style:left="{HEAD + X(S0(c) + k)}px"></i>{/each}{/if}
            </div>
          {:else if r.k === 'prop'}
            {@const c = r.c}{@const q = r.q}{@const ks = ly.keyTimes(c, q)}{@const on = ks.length > 0}{@const here = on && ly.near(ks as any, ly.local(c))}
            <div class="tr pr" class:odd={S.sel.includes(c.id)} style:height="{r.h}px" data-prop="{c.id}:{q.e ? q.e.id + ':' : ''}{q.id}">
              <div class="hd" inert={readonly || r.t!.locked} onpointerdown={(e) => e.stopPropagation()}>
                <span class="av nav">{#if on}<button class="fl" aria-label={T('Previous keyframe')} title={T('Previous keyframe')} onclick={() => ly.jump(c, q, -1)}><Icon n="left" s={12} /></button><button class="fl kf" class:on={!!here} aria-label={here ? T('Remove keyframe') : T('Add keyframe at playhead')} title={here ? T('Remove keyframe') : T('Add keyframe at playhead')} onclick={() => ly.toggleKey(c, q)}><Icon n="diamond" s={12} fill={!!here} /></button><button class="fl" aria-label={T('Next keyframe')} title={T('Next keyframe')} onclick={() => ly.jump(c, q, 1)}><Icon n="right" s={12} /></button>{/if}</span><span class="lb"></span><span class="n"></span>
                <span class="nm grow" style:padding-left="{r.depth * 14 + 4}px">
                  {#if q.parts.length}<button class="fl sw" class:on aria-pressed={on} aria-label="{T('Animate')}: {q.name}" title={on ? T('Remove all keyframes of this property') : T('Animate: add the first keyframe')} onclick={() => ly.stopwatch(c, q)}><Icon n="stopwatch" s={13} /></button>{:else}<span class="fl"></span>{/if}
                  {#if on}<button class="fl gr" class:on={L.graphs.includes(r.key)} aria-pressed={L.graphs.includes(r.key)} aria-label={T('Show graph')} title={T('Show graph')} onclick={() => graph(c, q)}><Icon n="graph" s={12} /></button>{/if}
                  <span class="cut" dir="auto">{q.name}</span>
                </span>
                <span class="vals">
                  {#if q.kind === 'color'}<input type="color" aria-label={q.name} value={ly.base(c, q.e, q.id) as string} oninput={(e) => ly.put(c, q, { [q.id]: e.currentTarget.value })} onchange={() => st.seal()} />
                  {:else if q.kind === 'choice'}<select aria-label={q.name} value={ly.base(c, q.e, q.id)} onchange={(e) => { ly.put(c, q, { [q.id]: e.currentTarget.value }); void st.seal() }}>{#each q.choices ?? [] as o}<option value={o}>{N(o)}</option>{/each}</select>
                  {:else}
                    {#if q.link}{@const un = L.unlinked.includes(c.id)}<button class="fl" class:on={!un} aria-pressed={!un} aria-label={T('Keep proportions')} title={T('Keep proportions')} onclick={() => (L.unlinked = un ? L.unlinked.filter((x) => x !== c.id) : [...L.unlinked, c.id])}><Icon n="link" s={12} /></button>{/if}
                    {#each q.parts as x, i}{@const v = ly.val(c, q.e, x.p)}{#if i}<span class="dim">,</span>{/if}<Scrub label={q.parts.length > 1 ? `${q.name} ${q.link ? (i ? T('Height') : T('Width')) : i ? 'Y' : 'X'}` : q.name} value={v * x.k + x.off} min={x.min * x.k + x.off} max={x.max * x.k + x.off} step={x.step} dec={x.dec} unit={i === q.parts.length - 1 ? q.unit : ''} oninput={(n) => {
                      const to = (n - x.off) / x.k
                      if (q.link && !L.unlinked.includes(c.id)) { const o = q.parts[1 - i], a = ly.val(c, q.e, x.p), b = ly.val(c, q.e, o.p); ly.put(c, q, { [x.p]: to, [o.p]: a > 1e-3 ? st.clamp((to * b) / a, o.min, o.max) : to }) } else ly.put(c, q, { [x.p]: to })
                    }} onend={() => void st.seal()} />{/each}
                  {/if}
                </span>
              </div>
              {#if vis(c)}<i class="ex" style:left="{HEAD + X(S0(c))}px" style:width="{X(mv.get(c.id)?.duration ?? c.duration)}px"></i>{/if}
              {#if ks.length > 1}<i class="kl" style:left="{HEAD + X(S0(c) + ks[0].t)}px" style:width="{X(ks.at(-1)!.t - ks[0].t)}px"></i>{/if}
              {#each ks as k (k.t)}<button class="key {ly.shape(k.ease)}" class:sel={ly.picked(c, q, k.t)} style:left="{HEAD + keyX(c, q, k.t)}px" aria-label="{T('Keyframe')} {q.name} {st.timecode(c.start + k.t)}" title={st.timecode(c.start + k.t)} onpointerdown={(e) => dragKeys(e, c, ly.refs(c, q, k.t), k.t)} oncontextmenu={(e) => keyMenu(e, c, q, k.t)}><i></i></button>{/each}
            </div>
          {:else}
            <div class="tr pr gph" style:height="{r.h}px"><div class="hd" onpointerdown={(e) => e.stopPropagation()}><span class="av"></span><span class="lb"></span><span class="n"></span><span class="nm grow dim sm" style:padding-left="{r.depth * 14 + 24}px">{T('Drag points to change time and value. Right-click for easing.')}</span></div>
              <KeyLane c={r.c} q={r.q} {px} H={r.h - 1} left={HEAD + X(S0(r.c))} onmenu={(e, t) => keyMenu(e, r.c, r.q, t)} /></div>
          {/if}
        {/each}
        {#if L.query && !list.length}<p class="mut none">{T('Nothing matches "{0}".', L.query)}</p>{/if}
        {#if ghost && !ghost.track}<div class="tr" style:height="28px"><div class="hd"><span class="av"></span><span class="nm mut">{T('New layer')}</span></div><div class="gh" style:left="{HEAD + X(ghost.t)}px" style:width="{X(ghost.d)}px"></div></div>{/if}
        {#if ins && !ins.into}<div class="ins" style:top="{ins.y - 1}px"></div>{/if}
      </div>
      {#if !S.duration}<div class="hint" style:width="{vw - HEAD}px" style:left="{HEAD}px"><p class="mut">{T('Drag media, titles or overlays here to start.')}</p><button class="btn pri" onclick={() => st.importMedia()}><Icon n="import" />{T('Import media')}</button></div>{/if}
      {#if snapAt !== null}<div class="sn" style:left="{HEAD + X(snapAt)}px"></div>{/if}
      <div class="ph" style:left="{HEAD + X(S.t)}px"></div>
    </div>
  </div>
  {#if rub}<div class="rb" style:left="{rub.x}px" style:top="{rub.y + 35}px" style:width="{rub.w}px" style:height="{rub.h}px"></div>{/if}
  {#if whip}<svg class="whip" aria-hidden="true"><line x1={whip.x} y1={whip.y + 35} x2={whip.x1} y2={whip.y1 + 35} class:ok={!!whip.to} /><circle cx={whip.x1} cy={whip.y1 + 35} r="4" /></svg>{/if}
  <div class="foot">
    <div class="row" style:width="{HEAD}px"><button class="btn quiet sm" onclick={addTrack} title={T('Add an empty layer')}><Icon n="plus" s={13} />{T('Layer')}</button><button class="ib sm" onclick={nextRow} title={T('Layer height')} aria-label={T('Layer height')}><Icon n="rows" s={14} /></button>{#if !easy}<button class="btn quiet sm tog" onclick={nextCols}>{T('Toggle switches / modes')}</button>{/if}</div>
    <button class="ib sm" onclick={() => zoomTo(S.zoom / 1.4)} title={hint('zoom_out')} aria-label={hint('zoom_out')}><Icon n="hills" s={12} /></button>
    <input class="zm" type="range" aria-label={T('Timeline zoom')} min="0" max="100" value={(Math.log(S.zoom / 0.5) / Math.log(4000)) * 100} style:--p="{(Math.log(S.zoom / 0.5) / Math.log(4000)) * 100}%" oninput={(e) => zoomTo(0.5 * 4000 ** (e.currentTarget.valueAsNumber / 100))} />
    <button class="ib sm" onclick={() => zoomTo(S.zoom * 1.4)} title={hint('zoom_in')} aria-label={hint('zoom_in')}><Icon n="hills" s={18} /></button>
    <button class="btn quiet sm" onclick={fitAll} title={hint('zoom_fit')}>{T('Fit')}</button>
  </div>
</section>
<style>
  .tl { display: flex; flex-direction: column; height: 100%; min-height: 0; background: var(--s1); position: relative; overflow: hidden; --val: #f0a04b } :global([data-theme='light']) .tl { --val: #a34a00 }
  .bar2 { display: flex; align-items: center; gap: 1px; padding: 0 6px 0 0; height: 35px; border-bottom: 1px solid var(--line); flex: none; background: var(--bg) } .sep { width: 1px; height: 18px; background: var(--line2); margin: 0 5px; flex: none } .bar2 .ib { width: 28px; height: 28px } .cnt { white-space: nowrap; padding: 0 8px }
  .tabs { display: flex; min-width: 0; align-self: stretch; overflow: hidden } .tab { display: flex; align-items: center; gap: 7px; padding: 0 12px; font-size: 12px; color: var(--fg3); border-right: 1px solid var(--line); max-width: 210px; min-width: 60px; border-top: 2px solid transparent } .tab.on { background: var(--s1); color: var(--fg); border-top-color: var(--accent) } .tab i { width: 9px; height: 9px; border-radius: 2px; flex: none; display: inline-block; margin-inline-end: 7px } .tab > i { margin: 0 } .cx { color: var(--fg3); display: grid; place-items: center; width: 18px; height: 18px; border-radius: 4px } .cx:hover { background: var(--s3); color: var(--fg) }
  .sc { flex: 1; overflow: auto; min-height: 0; position: relative } .in2 { position: relative; min-height: 100% }
  .ruler { position: sticky; top: 0; height: 62px; background: var(--s2); border-bottom: 1px solid var(--line); z-index: 7; font-size: 11px; color: var(--fg3); font-variant-numeric: tabular-nums }
  .corner { position: sticky; left: 0; width: var(--head); height: 61px; background: var(--s2); z-index: 6; border-right: 1px solid var(--line2) }
  .now { height: 39px; display: flex; align-items: center; gap: 10px; padding: 0 8px 0 10px } .big { font-size: 19px; line-height: 1; color: var(--val); white-space: nowrap; font-weight: 600 } .big:hover { filter: brightness(1.15) } .fr { white-space: nowrap; font-size: 11px }
  .find { display: flex; align-items: center; gap: 5px; margin-left: auto; background: var(--bg); border: 1px solid var(--line2); border-radius: 5px; padding: 0 6px; height: 24px; flex: 0 1 210px; min-width: 60px } .find input { background: none; border: 0; outline: none; width: 100%; min-width: 0; font-size: 12px } .find:focus-within { border-color: var(--accent) }
  .cols { display: flex; align-items: center; height: 22px; border-top: 1px solid var(--line); background: var(--s3); color: var(--fg2) } .cols .cm, .cols .cp { padding-left: 6px }
  .grip { position: absolute; right: -4px; top: 0; bottom: 0; width: 8px; cursor: col-resize; z-index: 3 } .grip:hover { background: var(--accent) }
  .av { display: flex; flex: none; padding-left: 4px; box-sizing: content-box; width: 84px } .q { width: 21px; height: 20px; display: grid; place-items: center; flex: none; border-right: 1px solid color-mix(in srgb, var(--line) 70%, transparent) }
  .lb { width: 20px; flex: none; display: grid; place-items: center; height: 100% } .lb i { width: 11px; height: 11px; border-radius: 2px; box-shadow: inset 0 0 0 1px #0005 } .n { width: 30px; flex: none; text-align: center; font-size: 11px; color: var(--fg3) }
  .nm { display: flex; align-items: center; gap: 5px; min-width: 0; height: 100% } .nm b { font-weight: 400 } .nm > :global(svg) { flex: none; color: var(--fg3) } .so { width: 11px; height: 11px; border-radius: 2px; flex: none; margin: 0 1px } .lk { color: var(--fg3); display: grid }
  .tw { width: 16px; height: 18px; display: grid; place-items: center; flex: none; color: var(--fg3) } .tw:hover { color: var(--fg) } .tw.dn { rotate: 90deg }
  .cs { width: 52px; flex: none; display: flex; padding-left: 5px } .cm { width: 92px; flex: none } .cp { width: 120px; flex: none; display: flex; align-items: center; gap: 2px; padding-right: 4px } .fx { font: italic 700 11px Inter, sans-serif }
  .hd select { width: calc(100% - 4px); height: 20px; background: var(--bg); border: 1px solid var(--line); border-radius: 4px; font-size: 11px; padding: 0 2px } .wh { width: 20px; height: 20px; display: grid; place-items: center; color: var(--fg3); cursor: crosshair; flex: none } .wh:hover { color: var(--accent2) } .pa { display: flex; align-items: center; gap: 3px; flex: 1; min-width: 0; height: 20px; background: var(--bg); border: 1px solid var(--line); border-radius: 4px; font-size: 11px; padding: 0 4px 0 6px } .pa:hover, .hd select:hover { border-color: var(--line2) }
  .fl { width: 20px; height: 20px; display: grid; place-items: center; border-radius: 4px; color: var(--fg3); flex: none } button.fl:hover { background: var(--s4); color: var(--fg) } .fl.on { color: var(--fg2) } .fl.dimoff:not(.on) { opacity: .45 } .fl.dimoff:hover { opacity: 1 } .dimoff.on, .sw.on, .gr.on, .kf.on { color: var(--accent2) } .fx.on { color: var(--fg) } .fx:not(.on) { opacity: .5; text-decoration: line-through } .cols .fx { opacity: 1; text-decoration: none }
  .easy .av { width: 64px } .rows { position: relative }
  .tr { position: relative; border-bottom: 1px solid var(--line) } .off .cl { opacity: .35 } .lock .cl { filter: saturate(.35) }
  .hd { position: sticky; left: 0; width: var(--head); height: 100%; background: var(--s2); z-index: 5; border-right: 1px solid var(--line2); display: flex; align-items: center; font-size: 12px; overflow: hidden } .ly .hd.sel { background: color-mix(in srgb, var(--accent) 26%, var(--s2)) } .ly .hd:hover:not(.sel) { background: var(--s3) } .hd.aim, .hd.into { box-shadow: inset 0 0 0 2px var(--accent2) } .off .nm { opacity: .55 }
  .fo { background: color-mix(in srgb, var(--accent) 6%, var(--s1)) } .fo .hd { background: var(--s3) } .fo b { font-weight: 600 } .sub .hd { background: color-mix(in srgb, var(--s2) 60%, var(--s1)) }
  .pr { background: color-mix(in srgb, var(--bg) 45%, var(--s1)); border-bottom-color: color-mix(in srgb, var(--line) 60%, transparent) } .pr .hd { background: var(--s1); color: var(--fg2) } .nav { justify-content: center }
  .vals { display: flex; align-items: center; gap: 5px; flex: none; min-width: max(var(--side), 132px); padding-left: 6px; overflow: hidden } .vals select { max-width: 130px } .vals input[type='color'] { width: 34px; height: 18px; padding: 0; border: 1px solid var(--line2); border-radius: 3px; background: none } .rs { color: var(--val); font-size: 12px } .rs:hover { text-decoration: underline }
  .ex { position: absolute; top: 0; bottom: 0; background: #ffffff08; pointer-events: none } .kl { position: absolute; top: 50%; height: 1px; background: var(--fg3); opacity: .55; pointer-events: none }
  .key { position: absolute; top: 50%; width: 16px; height: 18px; translate: -50% -50%; display: grid; place-items: center; z-index: 2; cursor: ew-resize; touch-action: none } .key i { width: 11px; height: 11px; background: var(--fg2) } .key:hover i { background: var(--fg) } .key.sel i { background: var(--accent2); box-shadow: none; scale: 1.15 }
  .lin i, .more i { clip-path: polygon(50% 0, 100% 50%, 50% 100%, 0 50%) } .ease i { clip-path: polygon(0 0, 100% 0, 60% 50%, 100% 100%, 0 100%, 40% 50%) } .hold i { width: 9px; height: 9px } .more i { clip-path: none; border-radius: 50% }
  .dot { position: absolute; top: 50%; width: 5px; height: 5px; border-radius: 50%; background: var(--fg3); translate: -50% -50%; pointer-events: none }
  .sum { position: absolute; background: var(--c); border-radius: 1px; pointer-events: none } .sumall { position: absolute; top: 2px; bottom: 2px; border: 1px solid var(--line2); border-radius: 3px; cursor: grab } .sumall:hover { border-color: var(--accent2) }
  .ins { position: absolute; left: 0; right: 0; height: 2px; background: var(--accent2); z-index: 8; pointer-events: none } .none { position: sticky; left: 0; padding: 14px; width: var(--head) }
  .mk { position: absolute; top: 0; height: 26px; padding: 2px 0 0 5px; border-left: 1px solid var(--line2); pointer-events: none; white-space: nowrap }
  .bt { position: absolute; top: 20px; width: 1px; height: 5px; background: var(--fg3); pointer-events: none } .bt.down { top: 17px; height: 8px; width: 2px; background: var(--info) }
  .wa { position: absolute; top: 27px; height: 13px; background: var(--s4); border-radius: 3px; cursor: grab } .wa.set { background: color-mix(in srgb, var(--accent) 55%, var(--s4)) } .wa i { position: absolute; left: 0; top: 0; bottom: 0; width: 7px; background: var(--accent2); border-radius: 3px 0 0 3px; cursor: ew-resize } .wa i.r { left: auto; right: 0; border-radius: 0 3px 3px 0 }
  .mark { position: absolute; bottom: 2px; translate: -50% 0; height: 16px; display: flex; align-items: center; z-index: 2 } .mark em { position: absolute; left: 14px; font-style: normal; font-size: 11px; background: var(--s2); padding: 0 4px; border-radius: 4px; white-space: nowrap; color: var(--fg2) }
  .cl { position: absolute; top: 1px; bottom: 1px; background: color-mix(in srgb, var(--c) 72%, #000); border-radius: 3px; overflow: hidden; color: #fff; box-shadow: inset 0 0 0 1px #ffffff1f; outline-offset: -2px } .cl:hover { box-shadow: inset 0 0 0 1px #ffffff66 }
  .cl.sel { box-shadow: inset 0 0 0 2px #fff } .cl.moving { opacity: .85; z-index: 3; box-shadow: 0 6px 18px #000a, inset 0 0 0 2px #fff } .slot { background: repeating-linear-gradient(135deg, #ffffff14 0 8px, #ffffff08 8px 16px), var(--s3); border: 1px dashed var(--fg3); color: var(--fg) } .miss { background: repeating-linear-gradient(135deg, #7f1d3a 0 8px, #5b1529 8px 16px) }
  .ti { position: absolute; left: 0; right: 0; top: 0; padding: 1px 7px; display: flex; gap: 6px; align-items: center; font-size: 11px; background: linear-gradient(#0008, #0000); pointer-events: none; height: 100%; max-height: 24px } .ti b { font-weight: 400 } .ti u { text-decoration: none; background: #0009; padding: 0 5px; border-radius: 4px; white-space: nowrap }
  .slot .ti { background: none } .ed { position: absolute; left: 0; top: 0; bottom: 0; width: 7px; cursor: ew-resize } .ed.r { left: auto; right: 0 } .cl:hover .ed, .cl.sel .ed { background: #ffffffb3; width: 5px }
  .tx { position: absolute; left: 0; top: 0; bottom: 0; background: linear-gradient(to bottom right, #0000 49%, #fff 50%, #ffffff55 51%); border-right: 1px solid #fff9; min-width: 6px } .tx.r { left: auto; right: 0; background: linear-gradient(to top right, #0000 49%, #fff 50%, #ffffff55 51%); border: 0; border-left: 1px solid #fff9 }
  .fd { position: absolute; top: 2px; width: 10px; height: 10px; translate: -50% 0; border-radius: 50%; background: #fff; border: 2px solid #111; cursor: ew-resize } .ky { pointer-events: none; position: absolute; bottom: 4px; width: 7px; height: 7px; translate: -50% 0; rotate: 45deg; background: #fde68a; border: 1px solid #0009 }
  .gh { position: absolute; top: 2px; bottom: 2px; border: 2px dashed var(--accent2); background: color-mix(in srgb, var(--accent) 25%, transparent); border-radius: 5px; pointer-events: none }
  .ph { position: absolute; top: 0; bottom: 0; width: 1px; background: #ff5c5c; z-index: 4; pointer-events: none; min-height: 100% }
  .phh { position: absolute; top: 13px; width: 13px; height: 13px; translate: -6px 0; background: #ff5c5c; clip-path: polygon(0 0, 100% 0, 100% 55%, 50% 100%, 0 55%); z-index: 3; pointer-events: none }
  .sn { position: absolute; top: 62px; bottom: 0; width: 1px; background: #fde68a; z-index: 4; pointer-events: none }
  .rb { position: absolute; border: 1px solid var(--accent2); background: color-mix(in srgb, var(--accent) 18%, transparent); pointer-events: none; z-index: 8 } .hint { position: sticky; display: grid; justify-items: center; gap: 10px; padding: 18px; left: 0 }
  .whip { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; z-index: 9 } .whip line { stroke: var(--fg3); stroke-width: 2 } .whip line.ok { stroke: var(--accent2) } .whip circle { fill: var(--accent2) }
  .foot { display: flex; align-items: center; gap: 4px; height: 27px; border-top: 1px solid var(--line); background: var(--s2); flex: none; padding-right: 8px } .foot .btn.sm { min-height: 22px; font-size: 12px; padding: 0 8px } .foot .row { gap: 2px; padding: 0 6px; flex: none } .tog { margin-left: auto; color: var(--fg2) } .zm { width: 170px }
</style>
