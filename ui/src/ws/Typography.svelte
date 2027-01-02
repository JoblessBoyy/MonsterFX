<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import Icon from '../parts/Icon.svelte'
  import TextPanel from '../parts/TextPanel.svelte'
  import TextEdit from '../parts/TextEdit.svelte'
  import Preview from '../parts/Preview.svelte'
  import LyricPanel from '../parts/LyricPanel.svelte'
  let side = $state<'styles' | 'lyrics'>(S.project?.lyrics ? 'lyrics' : 'styles')
  const c = $derived(S.clip?.content.type === 'text' ? S.clip : null)
  const titles = $derived(S.tracks.flatMap((t) => t.clips.filter((c) => c.content.type === 'text')).toSorted((a, b) => a.start - b.start))
  // Open on something useful: the title under the playhead, or the first one.
  $effect(() => { if (!c && titles.length && !S.sel.length) { const x = titles.find((x) => S.t >= x.start && S.t < st.end(x)) ?? titles[0]; S.sel = [x.id]; if (S.t < x.start || S.t >= st.end(x)) st.seek(x.start + x.duration * 0.5) } })
  /** A new look keeps the words. */
  const restyle = (t: any) => { if (!c) return void st.addText(t); const { text: _, word_times: _w, ...look } = t; void st.edit({ op: 'patch_clip', id: c.id, patch: { content: { text: { ...S.boot.text_default, ...look, text: c.content.text.text, word_times: c.content.text.word_times } } } }, 'Title style') }
</script>
<div class="g"><aside class="l"><div class="hd"><div class="seg" style="width:100%">{#each [['styles', 'Titles'], ['lyrics', 'Lyric video']] as const as [v, l]}<button class="grow" class:on={side === v} aria-pressed={side === v} onclick={() => (side = v)}>{T(l)}</button>{/each}</div></div>{#if side === 'lyrics'}<LyricPanel />{:else}<div class="hd row"><h2 class="grow">{T('Styles')}</h2><button class="btn sm" onclick={() => st.addText({ ...S.boot.text_default, text: S.settings.language === 'ar' ? 'نص جديد' : 'New title' })}><Icon n="plus" s={14} />{T('Title')}</button></div><div style="flex:1;min-height:0"><TextPanel big onpick={restyle} /></div>{/if}</aside>
  <div class="m"><Preview /><div class="list scroll">{#each titles as x (x.id)}<button class:on={c?.id === x.id} onclick={() => { S.sel = [x.id]; st.seek(x.start + x.duration * 0.5) }}><span class="num dim sm">{st.timecode(x.start)}</span><bdi class="cut">{x.content.text.text.replace(/\n/g, ' / ')}</bdi></button>{:else}<p class="mut" style="padding:16px">{T('Pick a style to add your first title.')}</p>{/each}</div></div>
  <aside class="r scroll">{#if c}{#key c.id}<TextEdit text={c.content.text} duration={c.duration} start={c.start} onchange={(p) => st.patchClip(c, { content: { text: p } }, 'Change title', 'text:' + Object.keys(p))} onend={st.seal} />{/key}<div class="row wrap" style="padding:12px"><button class="btn" onclick={() => st.savePreset('text', c.content.text, c.name)}><Icon n="star" />{T('Save as preset')}</button><button class="btn quiet" onclick={() => st.addEffect('liquid', {}, [c])}>{T('Distort')}</button></div>{:else}<div class="empty"><Icon n="text" s={28} /><p>{T('Select a title to edit it.')}</p></div>{/if}</aside></div>
<style>.g { height: 100%; display: grid; grid-template-columns: 330px minmax(0, 1fr) 350px } aside { background: var(--s1); min-height: 0 } .l { display: flex; flex-direction: column; border-inline-end: 1px solid var(--line) } .hd { padding: 10px 12px 0 } .r { border-inline-start: 1px solid var(--line) } .m { display: grid; grid-template-rows: minmax(0, 1fr) 150px; min-height: 0 } .list { border-top: 1px solid var(--line); background: var(--s1); padding: 6px } .list button { display: flex; gap: 14px; align-items: center; width: 100%; padding: 7px 10px; border-radius: 7px } .list button:hover { background: var(--s2) } .list .on { background: var(--s3) }</style>
