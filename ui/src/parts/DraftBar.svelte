<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import { rpc } from '../lib/rpc'
  import Icon from './Icon.svelte'
  let list = $state(false), busy = $state(false)
  async function show(on: boolean) { await rpc('draft_show', { on }); S.draftShown = on }
  async function keep() { busy = true; await st.attempt(async () => { await rpc('draft_apply'); S.draft = null; await st.reload(); st.toast(T('Applied. Undo reverts all of it at once.'), 'ok', { label: T('Undo'), run: st.undo }) }); busy = false }
  async function drop() { await rpc('draft_discard'); S.draft = null }
</script>
<div class="db" role="region" aria-label={T('Proposed edit')}><Icon n="ai" /><b>{S.draft.source === 'ai' ? 'Monster AI' : 'AI Beat Edit'}</b>
  <button class="btn quiet" aria-expanded={list} onclick={() => (list = !list)}>{T('{0} proposed changes', S.draft.changes.length)}<Icon n="down" s={12} /></button>
  <div class="seg end">{#each [[false, 'Before'], [true, 'After']] as const as [v, l]}<button class:on={S.draftShown === v} aria-pressed={S.draftShown === v} onclick={() => show(v)}>{T(l)}</button>{/each}</div>
  <button class="btn" onclick={() => (S.playing ? st.pause() : st.play())}><Icon n={S.playing ? 'pause' : 'play'} />{T(S.playing ? 'Pause' : 'Play')}</button>
  <button class="btn" onclick={drop} disabled={busy}>{T('Discard')}</button><button class="btn pri" onclick={keep} disabled={busy}><Icon n="check" />{T('Apply')}</button>
  {#if list}<ul class="scroll">{#each S.draft.changes as c}<li><bdi>{T(c)}</bdi></li>{/each}</ul>{/if}</div>
<style>.db { position: relative; display: flex; align-items: center; gap: 8px; padding: 6px 12px; background: color-mix(in srgb, var(--accent) 22%, var(--s1)); border-bottom: 1px solid var(--accent); z-index: 20 } ul { position: absolute; top: 100%; inset-inline-start: 12px; background: var(--s2); border: 1px solid var(--line2); border-radius: 0 0 10px 10px; padding: 10px 14px 10px 30px; max-height: 300px; width: min(520px, 80vw); display: grid; gap: 4px; box-shadow: 0 14px 40px #0008 }</style>
