<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S, set } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import Icon from '../parts/Icon.svelte'
  import Split from '../parts/Split.svelte'
  import Preview from '../parts/Preview.svelte'
  import Timeline from '../parts/Timeline.svelte'
  import Inspector from '../parts/Inspector.svelte'
  import MediaPanel from '../parts/MediaPanel.svelte'
  import Library from '../parts/Library.svelte'
  import TextPanel from '../parts/TextPanel.svelte'
  import TemplateGrid from '../parts/TemplateGrid.svelte'
  import FavPanel from '../parts/FavPanel.svelte'
  import SoundPanel from '../parts/SoundPanel.svelte'
  import Chat from '../parts/Chat.svelte'
  const L = $derived(S.settings.layout)
  const tabs: [typeof S.left, string, string][] = [['media', 'film', 'Media'], ['effects', 'wand', 'Effects'], ['transitions', 'swap', 'Transitions'], ['overlays', 'layers', 'Overlays'], ['stock', 'image', 'Stock'], ['text', 'text', 'Text'], ['audio', 'music', 'Audio'], ['templates', 'grid', 'Templates'], ['favorites', 'star', 'Favourites'], ['ai', 'ai', 'Monster AI']]
  const pick = (id: typeof S.left) => { if (S.left === id && L.left_open) void set({ layout: { left_open: false } }); else { S.left = id; if (!L.left_open) void set({ layout: { left_open: true } }) } }
</script>
<div class="ed">
  <div class="mid">
    <nav class="rail" aria-label={T('Panels')}>{#each tabs as [id, ic, l]}<button class:on={S.left === id && L.left_open} aria-pressed={S.left === id && L.left_open} onclick={() => pick(id)}><Icon n={ic} s={18} /><span>{T(l)}</span></button>{/each}</nav>
    {#if L.left_open}<aside style:width="{L.left}px" aria-label={T('Library')}>
      {#if S.left === 'media'}<MediaPanel />{:else if S.left === 'effects'}<Library kind="effect" />{:else if S.left === 'transitions'}<Library kind="transition" />{:else if S.left === 'overlays'}<Library kind="overlay" />{:else if S.left === 'stock'}<Library kind="overlay" stock />{:else if S.left === 'text'}<TextPanel />{:else if S.left === 'audio'}<SoundPanel />{:else if S.left === 'templates'}<div class="scroll pad"><p class="mut sm">{T('Opening a template starts a new project.')}</p><TemplateGrid small /></div>{:else if S.left === 'favorites'}<FavPanel />{:else}<Chat compact />{/if}
    </aside><Split k="left" min={230} max={620} />{/if}
    <div class="pre"><Preview /></div>
    {#if L.right_open}<Split k="right" sign={-1} min={250} max={560} /><aside style:width="{L.right}px" aria-label={T('Inspector')}><Inspector /></aside>{/if}
    <button class="fold ib sm" title={L.right_open ? T('Hide inspector') : T('Show inspector')} aria-label={L.right_open ? T('Hide inspector') : T('Show inspector')} onclick={() => set({ layout: { right_open: !L.right_open } })}><Icon n={L.right_open ? 'right' : 'left'} s={14} flip /></button>
  </div>
  {#if L.bottom_open}<Split k="bottom" vertical sign={-1} min={150} max={720} /><div class="bot" style:height="{L.bottom}px"><Timeline /></div>
  {:else}<button class="btn quiet" onclick={() => set({ layout: { bottom_open: true } })}><Icon n="up" s={14} />{T('Show timeline')}</button>{/if}
  <footer class="st"><span>{S.doc?.path ? (S.doc.dirty ? T('Unsaved changes') : T('Saved')) : T('Not saved yet')}</span>{#if S.autosaved}<span class="dim">{T('Recovery copy {0}', new Date(S.autosaved).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }))}</span>{/if}
    <span class="end num" title={T('Time to draw the last frame')}>{S.frameMs.toFixed(0)} ms</span>{#if S.reduced}<span title={T('The picture is smaller while playing so that motion stays smooth')}>{T('Reduced while playing')}</span>{/if}{#if S.audioError && S.playing}<span style="color:var(--warn)" title={S.audioError}>{T('No sound device')}</span>{/if}<span class="num">{S.project?.settings.width}×{S.project?.settings.height} · {+st.fpsOf(S.fps).toFixed(2)} fps</span></footer>
</div>
<style>
  .ed { height: 100%; display: flex; flex-direction: column } .mid { flex: 1; min-height: 0; display: flex; position: relative } aside { background: var(--s1); min-width: 0; flex: none; overflow: hidden; height: 100% } .pre { flex: 1; min-width: 200px } .bot { flex: none; max-height: 72vh }
  .rail { width: 70px; flex: none; background: var(--s1); border-inline-end: 1px solid var(--line); display: flex; flex-direction: column; padding: 6px 4px; gap: 1px; overflow-y: auto; scrollbar-width: none } .rail button { display: grid; justify-items: center; gap: 2px; padding: 6px 2px; border-radius: 8px; color: var(--fg2); font-size: 11px; line-height: 1.2; text-align: center } .rail button:hover { color: var(--fg); background: var(--s2) } .rail .on { color: var(--fg); background: var(--s3) } .rail .on :global(svg) { color: var(--accent2) }
  .fold { position: absolute; inset-inline-end: 4px; top: 8px; z-index: 8; background: var(--s2) } .pad { padding: 12px; height: 100%; display: grid; gap: 10px; align-content: start } .st { height: 24px; flex: none; display: flex; align-items: center; gap: 14px; padding: 0 12px; background: var(--s1); border-top: 1px solid var(--line); font-size: 11px; color: var(--fg2) } :global(.insp .hd) { padding-inline-end: 34px !important }
</style>
