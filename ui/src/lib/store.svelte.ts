// The interface's view of the application. The project itself lives in the engine; this holds the
// latest copy of it and sends commands.
import { ask, confirm } from './ask.svelte'
import { setLang, T } from './i18n.svelte'
import { rpc, shell, forget } from './rpc'
import { TPS, type AudioFx, type Clip, type Cmd, type Doc, type Fps, type FxDef, type Job, type Key, type KeyRef, type Kind, type Media, type Param, type Project, type Ticks, type Track } from './types'

export const WORKSPACES = ['welcome', 'edit', 'media', 'effects', 'transitions', 'overlays', 'stock', 'typography', 'audio', 'templates', 'ai', 'export', 'settings'] as const
export type Ws = (typeof WORKSPACES)[number]
export type Toast = { id: number; level: 'info' | 'ok' | 'warning' | 'error'; text: string; action?: { label: string; run: () => void } }
export type Menu = { x: number; y: number; items: (MenuItem | null)[] }
export type MenuItem = { label: string; run?: () => void; key?: string; off?: boolean; on?: boolean; danger?: boolean; sub?: MenuItem[] }

export const uid = () => crypto.randomUUID().replaceAll('-', '').slice(0, 12)
export const secs = (t: Ticks) => t / TPS
export const ticks = (s: number) => Math.round(s * TPS)
export const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v))
export const fpsOf = (f: Fps) => f.num / f.den

class Store {
  ready = $state(false)
  boot = $state.raw<any>(null)
  settings = $state.raw<any>({})
  ws = $state<Ws>('welcome')
  settingsPage = $state('appearance')
  doc = $state.raw<Doc | null>(null)
  sel = $state.raw<string[]>([])
  trackSel = $state<string | null>(null)
  /** Layers picked in the list, for grouping and moving. */
  layers = $state.raw<string[]>([])
  keySel = $state.raw<KeyRef[]>([])
  keyClip = $state.raw<(KeyRef & { v: number; ease: any })[]>([])
  /** Open compound clip. */
  scope = $state<string | null>(null)
  t = $state(0)
  playing = $state(false)
  rate = $state(1)
  loading = $state(false)
  audioError = $state<string | null>(null)
  peaks = $state.raw<Record<string, number>>({})
  master = $state(0)
  inOut = $state.raw<{ a: Ticks | null; b: Ticks | null }>({ a: null, b: null })
  jobs = $state.raw<Job[]>([])
  toasts = $state.raw<Toast[]>([])
  menu = $state.raw<Menu | null>(null)
  palette = $state(false)
  modal = $state<null | 'new' | 'project' | 'shortcuts' | 'tour' | 'help' | 'backups' | 'speed' | 'recovery'>(null)
  modalData = $state.raw<any>(null)
  draft = $state.raw<any>(null)
  draftShown = $state(true)
  presets = $state.raw<any[]>([])
  favs = $state.raw<Record<string, string[]>>({})
  assets = $state.raw<any[]>([])
  fonts = $state.raw<{ name: string; weights: number[]; arabic: boolean; source: string }[]>([])
  recents = $state.raw<any[]>([])
  recovery = $state.raw<any[]>([])
  proxies = $state.raw<string[]>([])
  encoders = $state.raw<any[] | null>(null)
  left = $state<'media' | 'effects' | 'transitions' | 'overlays' | 'stock' | 'text' | 'audio' | 'templates' | 'favorites' | 'ai'>('media')
  tab = $state<'clip' | 'effects' | 'text' | 'audio' | 'color'>('clip')
  bypass = $state<string | null>(null)
  zoom = $state(60)
  frameMs = $state(0)
  reduced = $state(false)
  issues = $state(false)
  full = $state(false)
  autosaved = $state(0)
  clipboard = $state.raw<{ clips: { clip: Clip; track: string; kind: string }[]; props: Clip | null }>({ clips: [], props: null })
  peaksRev = $state(0)
  aiSignal = $state.raw<any>(null)
  testStep = $state.raw<any>(null)
  dropping = $state(false)

  project = $derived<Project | null>(this.doc?.project ?? null)
  tracks = $derived<Track[]>(this.scope ? (this.project?.sequences.find((s) => s.id === this.scope)?.tracks ?? []) : (this.project?.tracks ?? []))
  /** Beat pattern and the draft are shown on the timeline before they are accepted. */
  viewTracks = $derived<Track[]>(this.draft && this.draftShown && this.draft.project ? (this.draft.scope ? (this.draft.project.sequences.find((s: any) => s.id === this.draft.scope)?.tracks ?? []) : this.draft.project.tracks) : this.tracks)
  fps = $derived<Fps>(this.project?.settings.fps ?? { num: 30, den: 1 })
  duration = $derived(Math.max(0, ...this.viewTracks.map((t) => (t.clips.length ? end(t.clips[t.clips.length - 1]) : 0))))
  clips = $derived(new Map(this.tracks.flatMap((t) => t.clips.map((c) => [c.id, c] as const))))
  selected = $derived(this.sel.map((id) => this.clips.get(id)).filter((c): c is Clip => !!c))
  clip = $derived<Clip | null>(this.selected.at(-1) ?? null)
  mode = $derived<'easy' | 'creator' | 'professional'>(this.settings.mode ?? 'creator')
  missing = $derived(new Set(this.doc?.missing ?? []))
}
export const S = new Store()
export const end = (c: Clip) => c.start + c.duration

// ---- time ----
export const frameLen = () => (TPS * S.fps.den) / S.fps.num
export const frameAt = (t: Ticks) => Math.floor((t + 0.5) / frameLen() + 1e-9)
export const frameTicks = (f: number) => Math.round(f * frameLen())
export const snapFrame = (t: Ticks) => frameTicks(Math.round(t / frameLen()))
export function timecode(t: Ticks, fps = S.fps): string {
  const n = Math.round(fpsOf(fps)), f = Math.floor((t + 0.5) / ((TPS * fps.den) / fps.num) + 1e-9), s = Math.floor(f / n), p = (x: number) => String(x).padStart(2, '0')
  return `${p(Math.floor(s / 3600))}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}:${p(f % n)}`
}
export function clock(s: number): string { const m = Math.floor(s / 60), x = Math.floor(s % 60); return m >= 60 ? `${Math.floor(m / 60)}:${String(m % 60).padStart(2, '0')}:${String(x).padStart(2, '0')}` : `${m}:${String(x).padStart(2, '0')}` }
export const bytes = (n: number) => (n >= 1e9 ? (n / 1e9).toFixed(2) + ' GB' : n >= 1e6 ? (n / 1e6).toFixed(1) + ' MB' : Math.max(1, Math.round(n / 1e3)) + ' KB')

// ---- messages ----
let toastId = 0
export function toast(text: string, level: Toast['level'] = 'info', action?: Toast['action']) {
  text = T(text)
  const id = ++toastId
  S.toasts = [...S.toasts.filter((t) => t.text !== text).slice(-4), { id, level, text, action }]
  setTimeout(() => dismiss(id), level === 'error' ? 12000 : action ? 9000 : 4500)
}
export function dismiss(id: number) { S.toasts = S.toasts.filter((t) => t.id !== id) }
export async function attempt<R>(f: () => Promise<R>): Promise<R | undefined> {
  try { return await f() } catch (e: any) { toast(e.message ?? String(e), 'error') }
}
export function menu(e: MouseEvent, items: (MenuItem | null)[]) { e.preventDefault(); e.stopPropagation(); S.menu = { x: e.clientX, y: e.clientY, items } }

// ---- document ----
function setDoc(d: Doc | null) {
  const was = S.project?.id
  S.doc = d
  if (d?.project.id !== was) { S.sel = []; S.scope = null; S.inOut = { a: null, b: null } }
  else if (S.scope && !d?.project.sequences.some((s) => s.id === S.scope)) setScope(null)
  if (S.sel.some((id) => !S.clips.has(id))) S.sel = S.sel.filter((id) => S.clips.has(id))
  if (S.keySel.length) S.keySel = S.keySel.filter((k) => keyAt(k))
  if (S.layers.length) S.layers = S.layers.filter((id) => S.tracks.some((t) => t.id === id))
  shell.title(d ? `${d.dirty ? '• ' : ''}${d.project.name} - MonsterFX` : 'MonsterFX')
}
export async function reload() { setDoc(await rpc('project')) }

/** One undo step. Returns ids of what was created. */
export async function edit(cmds: Cmd | Cmd[], label?: string, key?: string): Promise<string[] | undefined> {
  const list = Array.isArray(cmds) ? cmds : [cmds]
  if (!list.length) return []
  return attempt(async () => {
    const d = await rpc<Doc>('edit', { cmds: list, label: label ? T(label) : undefined, key, scope: S.scope })
    setDoc(d)
    return d.made
  })
}
/** Continuous edits such as slider drags: only the newest value is sent, merged into one undo step. */
const waiting = new Map<string, { cmds: Cmd[]; label: string }>()
let sending = false
export function live(key: string, cmds: Cmd | Cmd[], label: string) {
  waiting.set(key, { cmds: Array.isArray(cmds) ? cmds : [cmds], label })
  void pump()
}
async function pump() {
  if (sending) return
  sending = true
  while (waiting.size) {
    const [k, v] = waiting.entries().next().value!
    waiting.delete(k)
    await edit(v.cmds, v.label, k)
  }
  sending = false
}
/** The drag ended: the next change starts a new undo step. */
export async function seal() { while (sending || waiting.size) await new Promise((r) => setTimeout(r, 8)); await rpc('seal').catch(() => {}) }
export async function undo() { await attempt(async () => { const d = await rpc<Doc>('undo'); setDoc(d); if (d.label) toast(T('Undid: {0}', T(d.label))) }) }
export async function redo() { await attempt(async () => { const d = await rpc<Doc>('redo'); setDoc(d); if (d.label) toast(T('Redid: {0}', T(d.label))) }) }

export async function setScope(id: string | null) {
  await attempt(async () => { await rpc('scope', { id }); S.scope = id; S.sel = []; seek(0) })
}

// ---- projects ----
const MFX = [{ name: 'MonsterFX project', extensions: ['mfx'] }]
/** Ask about unsaved work. False means stay. */
export async function leaving(): Promise<boolean> {
  if (!S.doc?.dirty) return true
  const v = await ask({ title: T('Save changes to {0}?', S.project!.name), text: T('Your latest changes have not been saved.'), yes: T('Save'), other: T("Don't save"), no: T('Cancel') })
  if (v === 'yes') return !!(await save())
  return v === 'other'
}
export async function save(as = false): Promise<string | undefined> {
  if (!S.doc) return
  let path = S.doc.path ?? undefined
  if (as || !path) path = (await shell.save({ title: T('Save project'), name: S.project!.name + '.mfx', filters: MFX })) ?? undefined
  if (!path) return
  return attempt(async () => { const r = await rpc('project_save', { path }); await reload(); toast(T('Saved'), 'ok'); return r.path as string })
}
export async function openPath(path: string, asked = false) {
  if (!asked && !(await leaving())) return
  await attempt(async () => { setDoc(await rpc('project_open', { path })); entered() })
}
export async function open() {
  if (!(await leaving())) return
  const [p] = await shell.open({ title: T('Open project'), filters: MFX })
  if (p) await openPath(p, true)
}
function entered() {
  S.ws = 'edit'
  S.t = 0
  S.draft = null
  S.proxies = []
  rpc('proxies').then((p) => (S.proxies = p)).catch(() => {})
  if (S.doc?.missing.length) toast(T('{0} media files are missing.', S.doc.missing.length), 'warning', { label: T('Find them'), run: relinkFolder })
}
export async function create(name: string, settings: any, template?: string) {
  if (!(await leaving())) return
  await attempt(async () => { setDoc(await rpc('project_new', { name, settings, template })); S.modal = null; entered(); if (!template) S.left = 'media' })
}
export async function recover(id: string) { if (await leaving()) await attempt(async () => { setDoc(await rpc('recovery_open', { id })); S.recovery = S.recovery.filter((r) => r.id !== id); entered() }) }
export async function openBackup(file: string, path: string) { if (await leaving()) await attempt(async () => { setDoc(await rpc('backup_open', { file, path })); S.modal = null; entered() }) }
export async function closeProject() { if (await leaving()) { await rpc('project_close'); setDoc(null); S.ws = 'welcome'; S.recents = await rpc('recents') } }

// ---- media ----
export async function importMedia(paths?: string[], place?: { track: string | null; t: Ticks }) {
  if (!S.doc) return
  const files = paths ?? (await shell.open({ title: T('Import media'), multiple: true, filters: [{ name: T('Media'), extensions: S.boot.media_ext }] }))
  if (!files.length) return
  const fonts = files.filter((f) => /\.(ttf|otf|ttc)$/i.test(f)), packs = files.filter((f) => /\.mfxpreset$/i.test(f)), proj = files.find((f) => /\.mfx$/i.test(f))
  if (proj) return openPath(proj)
  if (fonts.length) await installFonts(fonts)
  for (const p of packs) await importPresets(p)
  const media = files.filter((f) => !fonts.includes(f) && !packs.includes(f))
  if (!media.length) return
  S.loading = true
  const r = await attempt(() => rpc('import', { paths: media }))
  S.loading = false
  if (!r) return
  await reload()
  for (const e of r.errors) toast(`${e.file}: ${e.error}`, 'error')
  if (r.ids.length) toast(T('Imported {0} items', r.ids.length), 'ok')
  if (place) await addMedia(r.ids, place.track, place.t)
  if (r.suggest) {
    const s = r.suggest, now = S.project!.settings
    const v = await confirm({ title: T('Match the project to this video?'), text: T('{0} is {1} at {2} fps. The project is {3} at {4} fps.', s.name, `${s.width}×${s.height}`, +fpsOf(s.fps).toFixed(2), `${now.width}×${now.height}`, +fpsOf(now.fps).toFixed(2)), yes: T('Match video'), no: T('Keep project settings') })
    if (v) await edit({ op: 'set_settings', patch: { width: s.width, height: s.height, fps: s.fps } }, 'Match project to video')
  }
}
export const mediaOf = (c: Clip | null): Media | undefined => (c?.content.type === 'media' ? S.project?.media.find((m) => m.id === c.content.media_id) : undefined)
export async function relink(id: string) {
  const [p] = await shell.open({ title: T('Find the missing file') })
  if (p) await attempt(async () => { const r = await rpc('relink', { id, path: p }); r.warnings.forEach((w: string) => toast(w, 'warning')); forget(id); await reload() })
}
export async function relinkFolder() {
  const [dir] = await shell.open({ title: T('Choose the folder to search'), folder: true })
  if (dir) await attempt(async () => { const r = await rpc('relink_folder', { dir }); toast(T('Found {0} files', r.linked), 'ok'); r.warnings.forEach((w: string) => toast(w, 'warning')); await reload() })
}

// ---- timeline building blocks ----
const blankAudio = () => ({ volume: 0, pan: 0, muted: false, fade_in: 0, fade_out: 0, duck: 0, keep_pitch: true, chain: [] as AudioFx[] })
export function makeClip(content: any, name: string, start: Ticks, duration: Ticks, more: Partial<Clip> = {}): any { return { id: uid(), name, start: Math.max(0, snapFrame(start)), duration: Math.max(frameTicks(1), snapFrame(duration)), content, audio: blankAudio(), ...more } }
export async function addMedia(ids: string[], track: string | null, t: Ticks, mode = 'free') {
  let at = snapFrame(t)
  const cmds: Cmd[] = [], made: string[] = []
  for (const id of ids) {
    const m = S.project?.media.find((x) => x.id === id)
    if (!m) continue
    // Audio is kept to the sample; pictures snap to frames.
    const d = m.duration || ticks(S.settings.timeline.image_seconds ?? 5)
    const c = makeClip({ type: 'media', media_id: id }, m.name, at, d)
    c.duration = m.kind === 'audio' ? d : Math.max(frameTicks(1), Math.min(d, frameTicks(Math.floor(d / frameLen() + 0.01))))
    const tr = S.tracks.find((x) => x.id === track)
    cmds.push({ op: 'add_clip', track_id: tr && !tr.locked && (tr.kind === 'audio') === (m.kind === 'audio') ? tr.id : undefined, clip: c, mode })
    made.push(c.id)
    at += c.duration
  }
  if (await edit(cmds, 'Add media')) S.sel = made
}
export async function addClip(clip: any, track: string | null = null, label = 'Add clip') {
  // Titles arrive with their animations as keyframes, ready to be moved.
  const cmds: Cmd[] = [{ op: 'add_clip', track_id: track ?? undefined, clip }, ...(clip.content.type === 'text' ? [{ op: 'animation_keys', clip_id: clip.id, on: true }] : [])]
  if (await edit(cmds, label)) S.sel = [clip.id]
}
export async function addText(text: any, t = S.t, track: string | null = null) {
  const r = await addClip(makeClip({ type: 'text', text }, String(text.text).split('\n')[0].slice(0, 30) || 'Text', t, ticks(4)), track, 'Add title')
  S.tab = 'text'
  // An intro animation starts from nothing, so show the title once it has arrived.
  const intro = text.anim_in?.kind && text.anim_in.kind !== 'none' ? text.anim_in.duration : 0
  if (!S.playing && intro && S.t >= t && S.t < t + intro) void seek(t + Math.min(intro, ticks(3)))
  return r
}
export function addOverlay(id: string, params: any = {}, more: any = {}, t = S.t, track: string | null = null) {
  const d = S.boot.overlays.find((o: FxDef) => o.id === id)
  // Overlays loop endlessly, so cover the picture when there is one.
  const len = S.duration > t ? Math.min(S.duration - t, ticks(10)) : ticks(5)
  return addClip(makeClip({ type: 'overlay', overlay_id: id, params }, d.name, t, len, { blend: d.blend ?? 'normal', ...more }), track, 'Add overlay')
}
export const addAdjustment = () => addClip(makeClip({ type: 'adjustment' }, T('Adjustment'), S.t, S.duration > S.t ? S.duration - S.t : ticks(5)), null, 'Add adjustment layer')
export const addSolid = (color = '#8b5cf6') => addClip(makeClip({ type: 'solid', color }, T('Colour'), S.t, ticks(5)), null, 'Add colour')
export const visual = (c: Clip | null) => !!c && !S.tracks.find((t) => t.clips.includes(c))?.kind.startsWith('audio')
export const hasSound = (c: Clip) => c.content.type === 'sequence' || !!mediaOf(c)?.has_audio

/** Effects go to the selected clips, or to the clip under the playhead. */
export function targets(): Clip[] {
  const s = S.selected.filter((c) => visual(c))
  if (s.length) return s
  for (const tr of S.tracks.filter((t) => t.kind !== 'audio' && !t.hidden && !t.locked)) { const c = tr.clips.find((c) => S.t >= c.start && S.t < end(c)); if (c && tr.kind !== 'overlay') return [c] }
  return []
}
export async function addEffect(effect: string, params: any = {}, clips = targets(), more: any = {}) {
  if (!clips.length) return toast(T('Select a clip first, or move the playhead over one.'), 'warning')
  if (await edit(clips.map((c) => ({ op: 'add_effect', clip_id: c.id, effect, params, ...more })))) { S.sel = clips.map((c) => c.id); S.tab = 'effects' }
}
export async function addStack(effects: any[], clips = targets()) {
  if (!clips.length) return toast(T('Select a clip first, or move the playhead over one.'), 'warning')
  if (await edit(clips.map((c) => ({ op: 'set_effects', clip_id: c.id, effects: [...c.effects, ...effects.map((e) => ({ ...e, id: uid() }))] })), 'Apply look')) { S.sel = clips.map((c) => c.id); S.tab = 'effects' }
}
export async function addTransition(kind: string, params: any = {}, clip?: Clip, edge: 'start' | 'end' = 'start', duration?: Ticks) {
  let c = clip ?? S.clip ?? null
  if (!c || !visual(c)) {
    // The cut nearest to the playhead.
    let best = Infinity
    for (const tr of S.tracks.filter((t) => t.kind !== 'audio')) for (const x of tr.clips) { const d = Math.abs(x.start - S.t); if (x.start > 0 && d < best && tr.clips.some((y) => end(y) === x.start)) { best = d; c = x } }
  }
  if (!c) return toast(T('Select the clip that the transition should lead into.'), 'warning')
  if (await edit([{ op: 'set_transition', clip_id: c.id, edge, transition: { kind, duration: duration ?? Math.min(ticks(0.6), c.duration), params } }, { op: 'animation_keys', clip_id: c.id, part: edge === 'start' ? 'in' : 'out', on: true }], 'Transition')) S.sel = [c.id]
}

export const patchClip = (c: Clip, patch: any, label: string, key?: string) => (key ? live(`${key}:${c.id}`, { op: 'patch_clip', id: c.id, patch }, label) : void edit({ op: 'patch_clip', id: c.id, patch }, label))

// ---- clip actions ----
/** Whole groups move, split and delete together. */
export function withGroups(ids: string[]): string[] {
  const g = new Set(ids.map((id) => S.clips.get(id)?.group).filter(Boolean))
  return [...new Set([...ids, ...[...S.clips.values()].filter((c) => c.group && g.has(c.group)).map((c) => c.id)])]
}
export function select(id: string, add = false) {
  S.keySel = []; S.layers = []
  const ids = withGroups([id])
  S.sel = add ? (S.sel.includes(id) ? S.sel.filter((x) => !ids.includes(x)) : [...S.sel, ...ids]) : [...ids.filter((x) => x !== id), id]
}
export async function split() {
  const under = (S.sel.length ? S.selected : S.tracks.filter((t) => !t.locked).flatMap((t) => t.clips)).filter((c) => S.t > c.start && S.t < end(c))
  if (!under.length) return toast(T('Move the playhead over a clip to split it.'), 'warning')
  await edit({ op: 'split_clips', ids: under.map((c) => c.id), t: snapFrame(S.t) })
}
export function keyAt(r: KeyRef): Key | undefined { const c = S.clips.get(r.clip); return (r.e ? c?.effects.find((e) => e.id === r.e)?.keyframes : c?.keyframes)?.[r.p]?.find((k) => k.t === r.t) }
/** Selected keyframes are deleted before clips. */
export const remove = (ripple = S.settings.timeline?.ripple) => S.keySel.length ? edit(S.keySel.map((k) => ({ op: 'remove_keyframe', clip_id: k.clip, effect_id: k.e, prop: k.p, t: k.t })), 'Remove keyframe') : S.sel.length && edit({ op: 'delete_clips', ids: S.sel, ripple })
export const duplicate = async () => { if (!S.sel.length) return; const m = await edit({ op: 'duplicate_clips', ids: S.sel }); if (m) S.sel = m }
export function copy() {
  if (S.keySel.length) { S.keyClip = S.keySel.flatMap((r) => { const k = keyAt(r); return k ? [{ ...r, v: k.v, ease: k.ease }] : [] }); toast(T('Copied {0} keyframes', new Set(S.keyClip.map((k) => k.clip + k.e + k.t)).size)); return }
  S.keyClip = []
  if (!S.sel.length) return
  S.clipboard = { props: S.clip, clips: S.tracks.flatMap((t) => t.clips.filter((c) => S.sel.includes(c.id)).map((c) => ({ clip: JSON.parse(JSON.stringify(c)), track: t.id, kind: t.kind }))) }
  toast(T('Copied {0} clips', S.sel.length))
}
export async function paste() {
  if (S.keyClip.length) {
    // Onto the selected clip, or back where they came from; the first one lands on the playhead.
    const t0 = Math.min(...S.keyClip.map((k) => k.t)), one = new Set(S.keyClip.map((k) => k.clip)).size === 1 && S.clip
    const cmds = S.keyClip.flatMap((k) => { const c = one || S.clips.get(k.clip), src = S.clips.get(k.clip); if (!c) return []; const kind = src?.effects.find((e) => e.id === k.e)?.effect, e = k.e ? (c.effects.find((e) => e.id === k.e) ?? c.effects.find((e) => e.effect === kind)) : undefined, t = Math.round(S.t) - c.start + k.t - t0; return (k.e && !e) || t < 0 || t > c.duration ? [] : [{ op: 'set_keyframe', clip_id: c.id, effect_id: e?.id, prop: k.p, t, v: k.v, ease: k.ease }] })
    if (!cmds.length) return toast(T('Move the playhead over a layer that has these properties.'), 'warning')
    if (await edit(cmds, 'Paste keyframes')) S.keySel = cmds.map((k) => ({ clip: k.clip_id, e: k.effect_id, p: k.prop, t: k.t }))
    return
  }
  const l = S.clipboard.clips
  if (!l.length) return
  const t0 = Math.min(...l.map((x) => x.clip.start)), groups = new Map<string, string>()
  const cmds = l.map(({ clip, track, kind }) => {
    const c = { ...clip, id: uid(), start: snapFrame(S.t) + clip.start - t0, effects: clip.effects.map((e) => ({ ...e, id: uid() })) }
    if (c.group) c.group = groups.get(c.group) ?? (groups.set(c.group, uid()), groups.get(c.group)!)
    return { op: 'add_clip', track_id: S.tracks.some((x) => x.id === track && x.kind === kind && !x.locked) ? track : undefined, clip: c }
  })
  if (await edit(cmds, 'Paste')) S.sel = cmds.map((c) => c.clip.id)
}
export async function pasteProps(what = ['transform', 'blend', 'effects', 'audio', 'speed']) {
  const from = S.clipboard.props
  if (!from) return toast(T('Copy a clip first.'), 'warning')
  await edit({ op: 'paste_properties', from, to: S.sel.filter((x) => x !== from.id), what })
}
export const group = () => S.sel.length > 1 && edit({ op: 'group', ids: S.sel })
export const ungroup = () => S.sel.length && edit({ op: 'ungroup', ids: S.sel })
const layerPick = () => S.tracks.filter((t) => (S.layers.length ? S.layers.includes(t.id) : t.clips.some((c) => S.sel.includes(c.id))))
/** Put layers into one folder. Sound stays below pictures, so a mixed choice makes two folders. */
export async function folder() {
  const l = layerPick()
  if (!l.length) return toast(T('Select the layers to group first.'), 'warning')
  const n = new Set(S.tracks.map((t) => t.folder?.id).filter(Boolean)).size, cmds: Cmd[] = []
  let i = n
  for (const part of [l.filter((t) => t.kind !== 'audio'), l.filter((t) => t.kind === 'audio')]) {
    if (!part.length) continue
    const f = { id: uid(), name: T('Group {0}', ++i) }, first = S.tracks.indexOf(part[0])
    // The ones above keep their place, so each layer goes right under the one before it.
    part.forEach((t) => cmds.push({ op: 'update_track', id: t.id, patch: { folder: f } }))
    part.forEach((t, k) => { if (k) cmds.push({ op: 'move_track', id: t.id, index: first + k }) })
  }
  await edit(cmds, 'Group layers')
}
export const unfolder = (id: string) => edit(S.tracks.filter((t) => t.folder?.id === id).map((t) => ({ op: 'update_track', id: t.id, patch: { folder: null } })), 'Ungroup layers')
export async function nest() { if (S.sel.length) { const m = await edit({ op: 'nest', ids: S.sel, name: T('Compound {0}', (S.project?.sequences.length ?? 0) + 1) }); if (m) S.sel = m } }
export const freeze = () => { const c = S.clip; if (!c || S.t < c.start || S.t >= end(c)) return toast(T('Move the playhead over the selected clip.'), 'warning'); void edit({ op: 'freeze_frame', id: c.id, t: snapFrame(S.t), duration: snapFrame(ticks(1.5)) }) }
export const reverse = () => { const c = S.clip; if (c) void edit({ op: 'set_reverse', id: c.id, reverse: !c.reverse }) }
export const trimTo = (edge: 'start' | 'end') => { const l = S.selected.filter((c) => S.t > c.start && S.t < end(c)); if (l.length) void edit(l.map((c) => ({ op: 'trim_clip', id: c.id, edge, t: snapFrame(S.t), ripple: !!S.settings.timeline.ripple })), edge === 'start' ? 'Trim start to playhead' : 'Trim end to playhead') }
export const addMarker = () => edit({ op: 'add_marker', t: snapFrame(S.t), label: '' })
export function nudge(frames: number) {
  if (!S.sel.length) return seek(S.t + frames * frameLen())
  const by = Math.max(-Math.min(...S.selected.map((c) => c.start)), frameTicks(frames))
  void edit({ op: 'move_clips', moves: S.selected.map((c) => ({ id: c.id, track_id: S.tracks.find((t) => t.clips.includes(c))!.id, start: c.start + by })) })
}

// ---- playback ----
let anchor = { t: 0, at: 0 }
let polling = 0
export function seek(t: Ticks) {
  S.t = clamp(snapFrame(t), 0, Math.max(S.duration, 0))
  anchor = { t: S.t, at: performance.now() }
  void rpc('seek', { t: Math.round(S.t) })
}
export async function play(rate = 1) {
  if (!S.doc || !S.duration) return
  const { a, b } = S.inOut, loop = !!S.settings.playback?.loop
  const range = loop && (a !== null || b !== null) ? [a ?? 0, b ?? S.duration] : undefined
  let from = Math.round(S.t)
  if (rate > 0 && from >= S.duration - frameLen()) from = 0
  await attempt(async () => {
    await rpc('play', { from, rate, range, loop })
    S.rate = rate
    S.playing = true
    S.t = from
    anchor = { t: from, at: performance.now() }
    if (!polling) tick()
  })
}
export async function pause() { S.playing = false; S.peaks = {}; S.master = 0; const t = await rpc<number>('pause'); S.t = clamp(frameTicks(frameAt(t)), 0, S.duration) }
export const toggle = () => (S.playing ? pause() : play())
function tick() {
  let last = 0, asking = false
  const run = (now: number) => {
    if (!S.playing) { polling = 0; return }
    S.t = clamp(anchor.t + ((now - anchor.at) / 1000) * TPS * S.rate, 0, S.duration)
    if (now - last > 90 && !asking) {
      last = now
      asking = true
      rpc('player').then((p) => {
        asking = false
        if (!S.playing) return
        anchor = { t: p.t, at: performance.now() }
        S.peaks = p.peaks; S.master = p.master; S.loading = p.loading; S.audioError = p.error
        if (!p.playing) { S.playing = false; S.t = p.t; S.peaks = {}; S.master = 0; S.loading = false }
      }).catch(() => (asking = false))
    }
    polling = requestAnimationFrame(run)
  }
  polling = requestAnimationFrame(run)
}

// ---- settings, favourites, presets ----
export function set(patch: any) {
  const merge = (a: any, b: any): any => (b && typeof b === 'object' && !Array.isArray(b) ? Object.fromEntries([...new Set([...Object.keys(a ?? {}), ...Object.keys(b)])].map((k) => [k, k in b ? merge(a?.[k], b[k]) : a[k]])) : b)
  applySettings(merge(S.settings, patch))
  return attempt(() => rpc('settings_set', { patch }))
}
export function applySettings(s: any) {
  S.settings = s
  const r = document.documentElement
  r.dataset.theme = s.theme
  r.dataset.accent = s.accent
  r.dataset.density = s.density
  r.dataset.motion = s.motion === false ? 'off' : 'on'
  r.dir = s.language === 'ar' ? 'rtl' : 'ltr'
  r.lang = s.language
  setLang(s.language)
}
export const isFav = (kind: string, id: string) => !!S.favs[kind]?.includes(id)
export const fav = (kind: string, id: string) => attempt(async () => { S.favs = await rpc('fav', { kind, id, on: !isFav(kind, id) }) })
export async function savePreset(kind: string, data: any, suggested = '') {
  const name = await ask({ title: T('Save preset'), input: suggested, hint: T('Name') })
  if (name) await attempt(async () => { S.presets = await rpc('preset_save', { kind, name, data }); toast(T('Preset saved'), 'ok') })
}
export const deletePreset = async (id: string) => { if (await confirm({ title: T('Delete this preset?'), yes: T('Delete'), no: T('Cancel'), danger: true })) S.presets = await rpc('preset_delete', { id }) }
const PACK = [{ name: 'MonsterFX presets', extensions: ['mfxpreset'] }]
export async function exportPresets(ids: string[] = []) { const path = await shell.save({ title: T('Export presets'), name: 'My presets.mfxpreset', filters: PACK }); if (path) await attempt(async () => toast(T('Exported {0} presets', await rpc('presets_export', { ids, path })), 'ok')) }
export async function importPresets(file?: string) {
  const path = file ?? (await shell.open({ title: T('Import presets'), filters: PACK }))[0]
  if (path) await attempt(async () => { const r = await rpc('presets_import', { path }); S.presets = r.presets; toast(T('Added {0} presets', r.added), 'ok'); r.skipped.forEach((x: string) => toast(x, 'warning')) })
}
export async function installFonts(files?: string[]) {
  const paths = files ?? (await shell.open({ title: T('Install fonts'), multiple: true, filters: [{ name: T('Fonts'), extensions: ['ttf', 'otf', 'ttc'] }] }))
  if (paths.length) await attempt(async () => { const r = await rpc<string[]>('font_install', { paths }); toast(T('Installed {0}', r.join(', ')), 'ok') })
}
export const defs = (k: Kind): FxDef[] => (S.boot ? (k === 'effect' ? S.boot.effects : k === 'transition' ? S.boot.transitions : S.boot.overlays) : [])
/** Drawn scenes and frames live in the Stock tab; the rest are overlays. */
export const isStock = (d: FxDef) => /^Stock /.test(d.category)
export const def = (k: Kind, id: string) => defs(k).find((d) => d.id === id)
export const defaults = (d: FxDef) => Object.fromEntries(d.params.map((p) => [p.id, p.default])) as Record<string, Param>

// ---- start ----
async function listen() {
  let next = (await rpc('events', { since: -1 })).next
  for (;;) {
    try {
      const r = await rpc('events', { since: next, ms: 20000 })
      next = r.next
      for (const e of r.events) heard(e.name, e.data)
    } catch { await new Promise((r) => setTimeout(r, 1000)) }
  }
}
function heard(name: string, d: any) {
  switch (name) {
    case 'doc': void reload(); break
    case 'settings': applySettings(d); break
    case 'toast': toast(d.text, d.level); break
    case 'job': {
      const old = S.jobs.find((j) => j.id === d.id)
      S.jobs = [...S.jobs.filter((j) => j.id !== d.id), d]
      if (d.state === 'failed' && old?.state !== 'failed') toast(`${d.title}: ${d.error}`, 'error')
      if (d.state === 'done' && d.kind === 'export') toast(T('Export finished'), 'ok', { label: T('Show file'), run: () => shell.reveal(d.detail.path) })
      if (d.state === 'done' && d.kind === 'collect') toast(T('Project collected'), 'ok', { label: T('Show file'), run: () => shell.reveal(d.detail.path) })
      if (d.state === 'done' && d.kind === 'beats' && d.detail.confidence < 0.4) toast(T('The tempo is uncertain. Check it in Audio Studio.'), 'warning')
      break
    }
    case 'draft': if (d) rpc('draft').then((x) => { S.draft = x; S.draftShown = true }); else S.draft = null; break
    case 'fonts': rpc('fonts').then((f) => (S.fonts = f)); break
    case 'encoders': rpc('encoders').then((e) => (S.encoders = e)); break
    case 'recent': rpc('recents').then((r) => (S.recents = r)); forget('poster'); break
    case 'proxies': rpc('proxies').then((p) => (S.proxies = p)); break
    case 'peaks': S.peaksRev++; break
    case 'autosaved': S.autosaved = d.at; break
    case 'ai': S.aiSignal = d; aiHeard.forEach((f) => f(d)); break
    case 'ai_test': S.testStep = d; break
    case 'files': void dropped(d.paths, d.x, d.y); break
    case 'hover': S.dropping = !!d.on; break
    case 'open': void openPath(d.path); break
    case 'close': void leaving().then((ok) => ok && shell.close()); break
  }
}
export const aiHeard = new Set<(d: any) => void>()
/** Files dropped on the window from Explorer. */
async function dropped(paths: string[], x: number, y: number) {
  S.dropping = false
  const proj = paths.find((p) => /\.mfx$/i.test(p))
  if (proj) return openPath(proj)
  if (!S.doc) { S.modal = 'new'; S.modalData = { import: paths }; return }
  const el = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-track]')
  await importMedia(paths, el ? { track: el.dataset.track!, t: timeAt(x) } : undefined)
}
/** Set by the timeline: window x to ticks. */
let timeAt: (x: number) => Ticks = () => S.t
export function onTimeAt(f: typeof timeAt) { timeAt = f }

export async function start() {
  const b = await rpc('boot')
  S.boot = b
  applySettings(b.settings)
  S.favs = b.favs; S.presets = b.presets; S.assets = b.assets; S.fonts = b.fonts; S.recents = b.recents; S.recovery = b.recovery
  S.jobs = await rpc('jobs')
  setDoc(await rpc('project'))
  if (S.doc) S.ws = 'edit'
  S.ready = true
  rpc('encoders').then((e) => (S.encoders = e))
  void listen()
  if (b.open) await openPath(b.open, true)
  else if (b.recovery.length && !S.doc) S.modal = 'recovery'
  else if (!b.settings.welcome?.tour && !S.doc) S.modal = 'tour'
}
