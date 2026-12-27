import * as st from './store.svelte'
import { S } from './store.svelte'
import { T } from './i18n.svelte'
import { action, keyOf } from './actions.svelte'
import { shell, rpc } from './rpc'
import type { Clip } from './types'
const a = (id: string, more: any = {}): st.MenuItem => { const x = action(id); return { label: T(x.label), key: keyOf(x), run: () => void x.run(), off: !!x.when && !x.when(), ...more } }
export async function proxy(id: string) { await st.attempt(async () => { await rpc('proxy', { id }); st.toast(T('Making a proxy in the background')) }) }
export function clipMenu(e: MouseEvent, c: Clip) {
  const m = st.mediaOf(c), v = st.visual(c), seq = c.content.type === 'sequence'
  st.menu(e, [
    a('split'), a('duplicate'), a('copy'), a('paste'), a('paste_props'),
    null,
    ...(m && m.kind !== 'image' ? [a('speed'), a('reverse', { on: c.reverse })] : []),
    ...(v && !c.freeze && m?.kind === 'video' ? [a('freeze')] : []),
    ...(m?.kind === 'video' && m.has_audio && v ? [{ label: T('Separate sound'), run: () => st.edit({ op: 'extract_audio', id: c.id }) }] : []),
    ...(m ? [{ label: T('Replace media'), sub: S.project!.media.filter((x) => x.id !== m.id && (x.kind === 'audio') === (m.kind === 'audio')).slice(0, 14).map((x) => ({ label: x.name, run: () => st.edit({ op: 'replace_media', id: c.id, media_id: x.id }) })) }, { label: T('Show file'), run: () => shell.reveal(m.path) }] : []),
    ...(m && S.missing.has(m.id) ? [{ label: T('Find the missing file'), run: () => st.relink(m.id) }] : []),
    ...(c.content.type === 'placeholder' ? [{ label: T('Fill with media'), sub: S.project!.media.filter((x) => x.kind !== 'audio').slice(0, 14).map((x) => ({ label: x.name, run: () => st.edit({ op: 'replace_media', id: c.id, media_id: x.id }) })) }] : []),
    ...(m?.has_audio ? [{ label: c.audio.muted ? T('Unmute') : T('Mute'), run: () => st.patchClip(c, { audio: { muted: !c.audio.muted } }, 'Mute') }] : []),
    null,
    a('group', { off: S.sel.length < 2 }), ...(c.group ? [a('ungroup')] : []), a('nest'),
    ...(seq ? [{ label: T('Open compound clip'), run: () => st.setScope(c.content.sequence_id) }, { label: T('Break apart'), run: () => st.edit({ op: 'unnest', id: c.id }) }] : []),
    ...(c.effects.length ? [{ label: T('Save effects as preset'), run: () => st.savePreset('stack', c.effects, c.name) }, { label: T('Remove all effects'), run: () => st.edit({ op: 'set_effects', clip_id: c.id, effects: [] }, 'Remove effects') }] : []),
    null,
    a('delete', { danger: true }), a('ripple_delete', { danger: true }),
  ])
}
