// Everything that has a name: shortcuts, menus and the command palette all read this list.
import { shell } from './rpc'
import { rpc } from './rpc'
import { T } from './i18n.svelte'
import * as st from './store.svelte'
import { S } from './store.svelte'
import { reveal } from './layers.svelte'

export type Action = { id: string; label: string; group: string; key: string; run: () => any; when?: () => boolean }
const doc = () => !!S.doc
const sel = () => S.sel.length > 0, any = () => S.sel.length > 0 || S.keySel.length > 0, pick = () => S.sel.length > 0 || S.layers.length > 0
const go = (w: st.Ws) => () => { S.ws = w }
const toggleSet = (a: string, b: string) => () => st.set({ [a]: { [b]: !S.settings[a][b] } })
let shuttle = 0
function jkl(d: number) { shuttle = d === 0 ? 0 : Math.sign(shuttle) === d ? st.clamp(shuttle * 2, -8, 8) : d; return shuttle ? st.play(shuttle) : st.pause() }
const cuts = () => [...new Set([0, S.duration, ...S.tracks.flatMap((t) => t.clips.flatMap((c) => [c.start, st.end(c)]))])].sort((a, b) => a - b)
async function still() {
  const path = await shell.save({ title: T('Save frame as picture'), name: `${S.project!.name} ${st.timecode(S.t).replaceAll(':', '-')}.png`, filters: [{ name: 'PNG', extensions: ['png'] }, { name: 'JPEG', extensions: ['jpg'] }] })
  if (path) await st.attempt(async () => { await rpc('still', { t: Math.round(S.t), path }); st.toast(T('Frame saved'), 'ok') })
}
async function collect() {
  const [dir] = await shell.open({ title: T('Choose where to put the collected project'), folder: true })
  if (dir) await st.attempt(() => rpc('project_collect', { dir }))
}
export const ACTIONS: Action[] = [
  { id: 'new', label: 'New project', group: 'Project', key: 'Ctrl+N', run: () => (S.modal = 'new') },
  { id: 'open', label: 'Open project', group: 'Project', key: 'Ctrl+O', run: st.open },
  { id: 'save', label: 'Save', group: 'Project', key: 'Ctrl+S', run: () => st.save(), when: doc },
  { id: 'save_as', label: 'Save as', group: 'Project', key: 'Ctrl+Shift+S', run: () => st.save(true), when: doc },
  { id: 'import', label: 'Import media', group: 'Project', key: 'Ctrl+I', run: () => st.importMedia(), when: doc },
  { id: 'export', label: 'Export', group: 'Project', key: 'Ctrl+E', run: go('export'), when: doc },
  { id: 'project', label: 'Project settings', group: 'Project', key: 'Ctrl+Alt+P', run: () => (S.modal = 'project'), when: doc },
  { id: 'collect', label: 'Collect project and media', group: 'Project', key: '', run: collect, when: doc },
  { id: 'template', label: 'Save project as template', group: 'Project', key: '', run: () => st.savePreset('template', null, S.project!.name), when: doc },
  { id: 'close', label: 'Close project', group: 'Project', key: 'Ctrl+W', run: st.closeProject, when: doc },
  { id: 'undo', label: 'Undo', group: 'Edit', key: 'Ctrl+Z', run: st.undo, when: doc },
  { id: 'redo', label: 'Redo', group: 'Edit', key: 'Ctrl+Y', run: st.redo, when: doc },
  { id: 'split', label: 'Split at playhead', group: 'Edit', key: 'S', run: st.split, when: doc },
  { id: 'delete', label: 'Delete', group: 'Edit', key: 'Delete', run: () => st.remove(), when: any },
  { id: 'ripple_delete', label: 'Delete and close gap', group: 'Edit', key: 'Shift+Delete', run: () => st.remove(true), when: sel },
  { id: 'duplicate', label: 'Duplicate', group: 'Edit', key: 'Ctrl+D', run: st.duplicate, when: sel },
  { id: 'copy', label: 'Copy', group: 'Edit', key: 'Ctrl+C', run: st.copy, when: any },
  { id: 'cut', label: 'Cut', group: 'Edit', key: 'Ctrl+X', run: () => { st.copy(); void st.remove(false) }, when: sel },
  { id: 'paste', label: 'Paste', group: 'Edit', key: 'Ctrl+V', run: st.paste, when: doc },
  { id: 'paste_props', label: 'Paste properties', group: 'Edit', key: 'Ctrl+Shift+V', run: () => st.pasteProps(), when: sel },
  { id: 'select_all', label: 'Select all', group: 'Edit', key: 'Ctrl+A', run: () => (S.sel = [...S.clips.keys()]), when: doc },
  { id: 'deselect', label: 'Clear selection', group: 'Edit', key: 'Escape', run: () => { S.sel = []; S.keySel = []; S.layers = []; S.full = false; S.menu = null } },
  { id: 'group', label: 'Group', group: 'Edit', key: 'Ctrl+G', run: st.group, when: sel },
  { id: 'ungroup', label: 'Ungroup', group: 'Edit', key: 'Ctrl+Shift+G', run: st.ungroup, when: sel },
  { id: 'folder', label: 'Group layers', group: 'Layers', key: 'Ctrl+Alt+G', run: st.folder, when: pick },
  { id: 'reveal_keys', label: 'Show animated properties', group: 'Layers', key: 'U', run: () => reveal('keys'), when: pick },
  { id: 'reveal_effects', label: 'Show effects of the layer', group: 'Layers', key: 'E', run: () => reveal('effects'), when: pick },
  { id: 'reveal_position', label: 'Show position', group: 'Layers', key: 'P', run: () => reveal('position'), when: pick },
  { id: 'reveal_scale', label: 'Show scale', group: 'Layers', key: 'Alt+S', run: () => reveal('scale'), when: pick },
  { id: 'reveal_rotation', label: 'Show rotation', group: 'Layers', key: 'Alt+R', run: () => reveal('rotation'), when: pick },
  { id: 'reveal_opacity', label: 'Show opacity', group: 'Layers', key: 'Alt+T', run: () => reveal('opacity'), when: pick },
  { id: 'nest', label: 'Make compound clip', group: 'Edit', key: 'Alt+G', run: st.nest, when: sel },
  { id: 'trim_start', label: 'Trim start to playhead', group: 'Edit', key: 'Q', run: () => st.trimTo('start'), when: sel },
  { id: 'trim_end', label: 'Trim end to playhead', group: 'Edit', key: 'W', run: () => st.trimTo('end'), when: sel },
  { id: 'freeze', label: 'Freeze frame', group: 'Edit', key: 'Shift+F', run: st.freeze, when: sel },
  { id: 'reverse', label: 'Reverse', group: 'Edit', key: 'Ctrl+R', run: st.reverse, when: sel },
  { id: 'speed', label: 'Speed', group: 'Edit', key: 'R', run: () => (S.modal = 'speed'), when: sel },
  { id: 'text', label: 'Add title', group: 'Edit', key: 'T', run: () => st.addText({ ...S.boot.text_default, text: S.settings.language === 'ar' ? 'نص جديد' : 'New title' }), when: doc },
  { id: 'adjustment', label: 'Add adjustment layer', group: 'Edit', key: '', run: st.addAdjustment, when: doc },
  { id: 'solid', label: 'Add colour', group: 'Edit', key: '', run: () => st.addSolid(), when: doc },
  { id: 'marker', label: 'Add marker', group: 'Edit', key: 'M', run: st.addMarker, when: doc },
  { id: 'nudge_left', label: 'Move left one frame', group: 'Edit', key: 'Alt+ArrowLeft', run: () => st.nudge(-1), when: sel },
  { id: 'nudge_right', label: 'Move right one frame', group: 'Edit', key: 'Alt+ArrowRight', run: () => st.nudge(1), when: sel },
  { id: 'play', label: 'Play or pause', group: 'Playback', key: 'Space', run: () => { shuttle = 0; return st.toggle() }, when: doc },
  { id: 'shuttle_back', label: 'Play backwards (press again for faster)', group: 'Playback', key: 'J', run: () => jkl(-1), when: doc },
  { id: 'shuttle_stop', label: 'Stop', group: 'Playback', key: 'K', run: () => jkl(0), when: doc },
  { id: 'shuttle_fwd', label: 'Play forwards (press again for faster)', group: 'Playback', key: 'L', run: () => jkl(1), when: doc },
  { id: 'prev_frame', label: 'Previous frame', group: 'Playback', key: 'ArrowLeft', run: () => st.seek(S.t - st.frameLen()), when: doc },
  { id: 'next_frame', label: 'Next frame', group: 'Playback', key: 'ArrowRight', run: () => st.seek(S.t + st.frameLen()), when: doc },
  { id: 'back_second', label: 'Back one second', group: 'Playback', key: 'Shift+ArrowLeft', run: () => st.seek(S.t - st.ticks(1)), when: doc },
  { id: 'fwd_second', label: 'Forward one second', group: 'Playback', key: 'Shift+ArrowRight', run: () => st.seek(S.t + st.ticks(1)), when: doc },
  { id: 'prev_cut', label: 'Previous cut', group: 'Playback', key: 'ArrowUp', run: () => st.seek(cuts().filter((c) => c < S.t - 2).at(-1) ?? 0), when: doc },
  { id: 'next_cut', label: 'Next cut', group: 'Playback', key: 'ArrowDown', run: () => st.seek(cuts().find((c) => c > S.t + 2) ?? S.duration), when: doc },
  { id: 'home', label: 'Go to start', group: 'Playback', key: 'Home', run: () => st.seek(0), when: doc },
  { id: 'end', label: 'Go to end', group: 'Playback', key: 'End', run: () => st.seek(S.duration), when: doc },
  { id: 'mark_in', label: 'Set range start', group: 'Playback', key: 'I', run: () => (S.inOut = { ...S.inOut, a: Math.round(S.t) }), when: doc },
  { id: 'mark_out', label: 'Set range end', group: 'Playback', key: 'O', run: () => (S.inOut = { ...S.inOut, b: Math.round(S.t) }), when: doc },
  { id: 'mark_clear', label: 'Clear range', group: 'Playback', key: 'Alt+X', run: () => (S.inOut = { a: null, b: null }), when: doc },
  { id: 'loop', label: 'Loop playback', group: 'Playback', key: 'Ctrl+L', run: toggleSet('playback', 'loop') },
  { id: 'before_after', label: 'Compare before and after', group: 'View', key: 'B', run: () => (S.bypass = S.bypass ? null : '*'), when: doc },
  { id: 'full', label: 'Full screen preview', group: 'View', key: 'F', run: () => (S.full = !S.full), when: doc },
  { id: 'safe', label: 'Safe area guides', group: 'View', key: "'", run: toggleSet('playback', 'safe_areas') },
  { id: 'snap', label: 'Snapping', group: 'View', key: 'N', run: toggleSet('timeline', 'snap') },
  { id: 'ripple', label: 'Ripple editing', group: 'View', key: 'Shift+R', run: toggleSet('timeline', 'ripple') },
  { id: 'zoom_in', label: 'Zoom in', group: 'View', key: 'Ctrl+=', run: () => (S.zoom = st.clamp(S.zoom * 1.4, 0.5, 2000)) },
  { id: 'zoom_out', label: 'Zoom out', group: 'View', key: 'Ctrl+-', run: () => (S.zoom = st.clamp(S.zoom / 1.4, 0.5, 2000)) },
  { id: 'zoom_fit', label: 'Fit timeline', group: 'View', key: 'Shift+Z', run: () => dispatchEvent(new Event('fit-timeline')) },
  { id: 'still', label: 'Save frame as picture', group: 'View', key: 'Ctrl+Shift+E', run: still, when: doc },
  { id: 'palette', label: 'Search commands', group: 'Help', key: 'Ctrl+K', run: () => (S.palette = !S.palette) },
  { id: 'shortcuts', label: 'Keyboard shortcuts', group: 'Help', key: 'Ctrl+/', run: () => (S.modal = 'shortcuts') },
  { id: 'help', label: 'Help and guides', group: 'Help', key: 'F1', run: () => (S.modal = 'help') },
  { id: 'tour', label: 'Getting started', group: 'Help', key: '', run: () => (S.modal = 'tour') },
  { id: 'ws_welcome', label: 'Welcome', group: 'Workspaces', key: '', run: go('welcome') },
  { id: 'ws_edit', label: 'Editor', group: 'Workspaces', key: 'F2', run: go('edit'), when: doc },
  { id: 'ws_effects', label: 'Effects Studio', group: 'Workspaces', key: 'F3', run: go('effects'), when: doc },
  { id: 'ws_transitions', label: 'Transitions Studio', group: 'Workspaces', key: 'F4', run: go('transitions'), when: doc },
  { id: 'ws_overlays', label: 'Overlay Library', group: 'Workspaces', key: 'F5', run: go('overlays'), when: doc },
  { id: 'ws_stock', label: 'Stock', group: 'Workspaces', key: 'F10', run: go('stock'), when: doc },
  { id: 'ws_typography', label: 'Typography Studio', group: 'Workspaces', key: 'F6', run: go('typography'), when: doc },
  { id: 'ws_audio', label: 'Audio Studio', group: 'Workspaces', key: 'F7', run: go('audio'), when: doc },
  { id: 'ws_ai', label: 'Monster AI', group: 'Workspaces', key: 'F8', run: go('ai'), when: doc },
  { id: 'ws_media', label: 'Media Library', group: 'Workspaces', key: 'F9', run: go('media'), when: doc },
  { id: 'ws_templates', label: 'Templates', group: 'Workspaces', key: '', run: go('templates') },
  { id: 'ws_settings', label: 'Settings', group: 'Workspaces', key: 'Ctrl+,', run: go('settings') },
]
export const action = (id: string) => ACTIONS.find((a) => a.id === id)!
export const keyOf = (a: Action): string => S.settings.shortcuts?.[a.id] ?? a.key
/** A shortcut as people read it: arrows instead of "ArrowLeft". */
export const keyText = (k: string) => k.replace('ArrowLeft', '←').replace('ArrowRight', '→').replace('ArrowUp', '↑').replace('ArrowDown', '↓')
export const hint = (id: string) => { const k = keyText(keyOf(action(id))); return T(action(id).label) + (k ? ` (${k})` : '') }

/** "Ctrl+Shift+K" for a key press, using the physical letter so Arabic layouts work too. */
export function combo(e: KeyboardEvent): string {
  let k = e.key
  if (/^Key[A-Z]$/.test(e.code)) k = e.code[3]
  else if (/^Digit\d$/.test(e.code)) k = e.code[5]
  else if (e.code === 'Space') k = 'Space'
  else if (e.code === 'Comma') k = ','
  else if (e.code === 'Slash') k = '/'
  else if (e.code === 'Equal' || e.code === 'NumpadAdd') k = '='
  else if (e.code === 'Minus' || e.code === 'NumpadSubtract') k = '-'
  else if (e.code === 'Quote') k = "'"
  if (k === 'Backspace') k = 'Delete'
  if (['Control', 'Shift', 'Alt', 'Meta'].includes(k)) return ''
  return [(e.ctrlKey || e.metaKey) && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', k].filter(Boolean).join('+')
}
const norm = (k: string) => { const p = k.split(/\+(?=.)/); const last = p.pop()!; return [p.includes('Ctrl') && 'Ctrl', p.includes('Alt') && 'Alt', p.includes('Shift') && 'Shift', last].filter(Boolean).join('+') }
export function onKey(e: KeyboardEvent) {
  const el = e.target as HTMLElement
  const typing = el.matches?.('input:not([type=range]):not([type=checkbox]):not([type=color]),textarea,select,[contenteditable]')
  const k = combo(e)
  if (!k) return
  if (S.modal || S.palette || document.querySelector('.ask')) { if (k === 'Ctrl+K') { e.preventDefault(); S.palette = false } return }
  if (typing && !/^(Ctrl\+(S|Shift\+S|K|E)|F\d+)$/.test(k)) return
  const a = ACTIONS.find((a) => { const x = keyOf(a); return x && norm(x) === k && (!a.when || a.when()) })
  if (!a) return
  // Space on a focused button should not press it as well.
  e.preventDefault()
  if (el instanceof HTMLButtonElement || (el as any).type === 'range') el.blur()
  void a.run()
}
export function conflicts(id: string, key: string) { return ACTIONS.filter((a) => a.id !== id && keyOf(a) && norm(keyOf(a)) === norm(key)) }
