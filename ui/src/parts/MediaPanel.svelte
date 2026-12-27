<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S, secs } from '../lib/store.svelte'
  import { T, match } from '../lib/i18n.svelte'
  import { startDrag } from '../lib/drag.svelte'
  import { proxy } from '../lib/menus.svelte'
  import { shell, rpc } from '../lib/rpc'
  import type { Media } from '../lib/types'
  import Icon from './Icon.svelte'
  import Thumb from './Thumb.svelte'
  let { big = false, picked = $bindable(null) }: { big?: boolean; picked?: Media | null } = $props()
  let q = $state(''), kind = $state('all'), sort = $state('added'), sel = $state.raw<string[]>([])
  const used = $derived(new Set([...(S.project?.tracks ?? []), ...(S.project?.sequences ?? []).flatMap((s) => s.tracks)].flatMap((t) => t.clips.map((c) => c.content.media_id))))
  const list = $derived((S.project?.media ?? []).filter((m) => (kind === 'all' || (kind === 'missing' ? S.missing.has(m.id) : kind === 'unused' ? !used.has(m.id) : m.kind === kind)) && (!q || match(q, m.name))).toSorted((a, b) => (sort === 'name' ? a.name.localeCompare(b.name) : sort === 'length' ? b.duration - a.duration : 0)))
  function pick(e: MouseEvent, m: Media) { sel = e.ctrlKey || e.metaKey ? (sel.includes(m.id) ? sel.filter((x) => x !== m.id) : [...sel, m.id]) : [m.id]; picked = m }
  const ctx = (e: MouseEvent, m: Media) => { if (!sel.includes(m.id)) sel = [m.id]; st.menu(e, [
    { label: T('Add at playhead'), run: () => st.addMedia(sel, null, S.t) },
    ...(S.clip && st.mediaOf(S.clip) ? [{ label: T('Replace selected clip'), run: () => st.edit({ op: 'replace_media', id: S.clip!.id, media_id: m.id }) }] : []),
    ...(m.has_audio ? [{ label: T('Find beats'), run: () => st.attempt(() => rpc('beat_analyze', { media_id: m.id })) }] : []),
    ...(m.kind === 'video' ? [S.proxies.includes(m.id) ? { label: T('Remove proxy'), run: () => void rpc('proxy_remove', { id: m.id }) } : { label: T('Make proxy for smoother editing'), run: () => proxy(m.id) }] : []),
    null, { label: T('Show file'), run: () => shell.reveal(m.path) }, { label: T('Relink to another file'), run: () => st.relink(m.id) },
    { label: T('Remove from project'), danger: true, off: used.has(m.id), run: () => st.edit(sel.filter((x) => !used.has(x)).map((id) => ({ op: 'remove_media', id })), 'Remove media') },
  ]) }
</script>
<div class="mp">
  <div class="top">
    <div class="row"><button class="btn pri grow" onclick={() => st.importMedia()}><Icon n="import" />{T('Import media')}</button>
      <select class="in" style="width:auto" bind:value={sort} aria-label={T('Sort')}><option value="added">{T('Newest last')}</option><option value="name">{T('Name')}</option><option value="length">{T('Length')}</option></select></div>
    {#if (S.project?.media.length ?? 0) > 3}<input class="in" type="search" placeholder={T('Search')} aria-label={T('Search')} bind:value={q} />
      <div class="row wrap" style="gap:4px">{#each [['all', 'All'], ['video', 'Video'], ['audio', 'Audio'], ['image', 'Pictures'], ['unused', 'Unused'], ...(S.missing.size ? [['missing', 'Missing']] : [])] as [k, l]}<button class="chip" class:on={kind === k} onclick={() => (kind = k)}>{T(l)}</button>{/each}</div>{/if}
    {#if S.missing.size}<button class="btn danger" onclick={st.relinkFolder}><Icon n="warn" />{T('{0} files missing. Find them', S.missing.size)}</button>{/if}
  </div>
  <div class="grid scroll" class:big>
    {#each list as m (m.id)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="it" class:sel={sel.includes(m.id)} onpointerdown={(e) => startDrag(e, () => ({ kind: 'media', ids: sel.includes(m.id) ? sel : [m.id], label: sel.includes(m.id) && sel.length > 1 ? T('{0} items', sel.length) : m.name }))} oncontextmenu={(e) => ctx(e, m)}>
        <button class="pic" onclick={(e) => pick(e, m)} ondblclick={() => st.addMedia([m.id], null, S.t)} aria-label={m.name} title={m.name}>
          {#if S.missing.has(m.id)}<span class="ph bad"><Icon n="warn" s={22} /></span>{:else if m.kind === 'audio'}<span class="ph au"><Icon n="music" s={24} /></span>{:else}<Thumb cmd="strip" args={{ id: m.id, h: big ? 160 : 108 }} n={m.kind === 'video' ? 12 : 1} />{/if}
          {#if m.duration}<span class="du num">{st.clock(secs(m.duration))}</span>{/if}
          {#if used.has(m.id)}<span class="us" title={T('Used in the timeline')}><Icon n="check" s={11} /></span>{/if}
          {#if S.proxies.includes(m.id)}<span class="px">{T('Proxy')}</span>{/if}
        </button>
        <div class="cut cap" title={m.name}>{m.name}</div>
        {#if big}<div class="dim sm cut num">{m.kind === 'audio' ? `${(m.sample_rate / 1000).toFixed(1)} kHz` : `${m.width}×${m.height}${m.fps && m.kind === 'video' ? ` · ${+st.fpsOf(m.fps).toFixed(2)} fps` : ''}`} · {st.bytes(m.size)}</div>{/if}
      </div>
    {:else}<div class="empty wide"><Icon n="film" s={28} /><p>{S.project?.media.length ? T('Nothing matches.') : T('Import video, sound or pictures, or drop files anywhere in the window.')}</p></div>{/each}
  </div>
</div>
<style>
  .mp { display: flex; flex-direction: column; height: 100%; min-height: 0 } .top { padding: 10px 12px 8px; display: grid; gap: 8px }
  .grid { flex: 1; display: grid; grid-template-columns: repeat(auto-fill, minmax(118px, 1fr)); gap: 10px; padding: 4px 12px 16px; align-content: start } .big { grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 16px } .wide { grid-column: 1 / -1 }
  .it { min-width: 0 } .pic { position: relative; display: block; width: 100%; border-radius: 7px; overflow: hidden; outline: 1px solid var(--line); outline-offset: -1px } .pic:hover { outline: 2px solid var(--fg3) } .sel .pic { outline: 2px solid var(--accent2) }
  .ph { display: grid; place-items: center; aspect-ratio: 16/9; background: var(--s3); color: var(--fg2) } .au { background: color-mix(in srgb, var(--t-audio) 45%, var(--s1)); color: #a7f3d0 } .bad { color: var(--bad) }
  .du, .px, .us { position: absolute; bottom: 4px; background: #000b; color: #fff; border-radius: 4px; padding: 0 5px; font-size: 11px } .du { inset-inline-end: 4px } .px { inset-inline-start: 4px } .us { top: 4px; bottom: auto; inset-inline-start: 4px; padding: 3px; background: var(--accent) } .cap { font-size: 12px; padding: 4px 2px 0 }
</style>
