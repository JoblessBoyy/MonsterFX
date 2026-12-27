<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S, secs } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import { rpc, shell, image } from '../lib/rpc'
  import { proxy } from '../lib/menus.svelte'
  import { ask } from '../lib/ask.svelte'
  import type { Media } from '../lib/types'
  import Icon from '../parts/Icon.svelte'
  import MediaPanel from '../parts/MediaPanel.svelte'
  import Thumb from '../parts/Thumb.svelte'
  let picked = $state.raw<Media | null>(null), tab = $state('project'), info = $state.raw<any>(null)
  const m = $derived(picked && S.project?.media.find((x) => x.id === picked!.id))
  $effect(() => { info = null; const x = m; if (x?.has_audio && x.kind === 'audio') rpc('analyze_audio', { media_id: x.id }).then((r) => (info = r)).catch(() => {}) })
  async function addAssets() {
    const paths = await shell.open({ title: T('Add your own assets'), multiple: true, filters: [{ name: T('Media'), extensions: S.boot.media_ext }] })
    if (!paths.length) return
    const category = await ask({ title: T('Category'), input: T('My overlays') })
    if (!category) return
    const licence = (await ask({ title: T('Licence or source'), hint: T('Example: own footage, CC0'), input: '' })) ?? ''
    await st.attempt(async () => { S.assets = await rpc('asset_add', { paths, category, licence }) })
  }
  async function useAsset(a: any) { const r = await st.attempt(() => rpc('import', { paths: [a.path] })); if (r?.ids[0]) { await st.reload(); await st.addMedia(r.ids, null, S.t) } }
</script>
<div class="g"><div class="l"><div class="seg" style="margin:12px 12px 0;align-self:start">{#each [['project', 'This project'], ['assets', 'My assets']] as [k, l]}<button class:on={tab === k} onclick={() => (tab = k)}>{T(l)}</button>{/each}</div>
  {#if tab === 'project'}<div style="flex:1;min-height:0"><MediaPanel big bind:picked /></div>
  {:else}<div class="scroll as"><div class="row"><p class="mut grow">{T('Files you add here are copied into MonsterFX and are available in every project.')}</p><button class="btn pri" onclick={addAssets}><Icon n="plus" />{T('Add files')}</button></div>
    <div class="grid">{#each S.assets as a (a.id)}<div><button class="pic" onclick={() => useAsset(a)} aria-label={a.name}>{#if a.media?.kind === 'audio'}<span class="ph"><Icon n="music" s={26} /></span>{:else}<Thumb cmd="asset_strip" args={{ id: a.id, h: 140 }} n={a.media?.kind === 'video' ? 12 : 1} />{/if}</button><div class="row sm"><span class="cut grow">{a.name}</span><button class="ib sm" aria-label={T('Remove')} onclick={async () => (S.assets = await rpc('asset_remove', { id: a.id }))}><Icon n="trash" s={13} /></button></div><div class="dim sm cut">{a.category}{a.licence ? ` · ${a.licence}` : ''}</div></div>{:else}<div class="empty" style="grid-column:1/-1"><p>{T('No assets yet. Add smoke, textures, logos or sound effects you have the right to use.')}</p></div>{/each}</div></div>{/if}</div>
  <aside class="scroll">{#if m && tab === 'project'}
    {#if m.kind !== 'audio' && !S.missing.has(m.id)}<div class="bigp">{#await image('strip', { id: m.id, n: 1, h: 300 }) then u}<img src={u} alt={m.name} />{/await}</div>{/if}
    <h2 style="overflow-wrap:anywhere">{m.name}</h2>
    <dl class="sm"><dt>{T('Type')}</dt><dd class="num">{m.codec}</dd>{#if m.width}<dt>{T('Size')}</dt><dd class="num">{m.width}×{m.height}</dd>{/if}{#if m.fps && m.kind === 'video'}<dt>{T('Frame rate')}</dt><dd class="num">{+st.fpsOf(m.fps).toFixed(3)} fps</dd>{/if}{#if m.duration}<dt>{T('Length')}</dt><dd class="num">{secs(m.duration).toFixed(2)} s</dd>{/if}{#if m.has_audio}<dt>{T('Sound')}</dt><dd class="num">{m.sample_rate} Hz, {m.channels} ch</dd>{/if}<dt>{T('File size')}</dt><dd class="num">{st.bytes(m.size)}</dd>{#if info}<dt>{T('Peak')}</dt><dd class="num">{info.peak_db?.toFixed(1)} dB</dd><dt>{T('Average')}</dt><dd class="num">{info.average_db?.toFixed(1)} dB</dd>{/if}<dt>{T('Location')}</dt><dd class="ltr" style="overflow-wrap:anywhere;user-select:text">{m.path}</dd></dl>
    <div class="col" style="gap:6px"><button class="btn pri" onclick={() => st.addMedia([m.id], null, S.t)}>{T('Add at playhead')}</button>{#if m.kind === 'video'}<button class="btn" disabled={S.proxies.includes(m.id)} onclick={() => proxy(m.id)}>{S.proxies.includes(m.id) ? T('Proxy ready') : T('Make proxy for smoother editing')}</button>{/if}{#if m.has_audio}<button class="btn" onclick={() => st.attempt(() => rpc('beat_analyze', { media_id: m.id }))}>{T('Find beats')}</button>{/if}<button class="btn" onclick={() => st.relink(m.id)}>{T('Relink to another file')}</button><button class="btn quiet" onclick={() => shell.reveal(m.path)}>{T('Show file')}</button></div>
  {:else}<div class="empty"><p>{T('Select a file to see its details.')}</p></div>{/if}</aside></div>
<style>.g { height: 100%; display: grid; grid-template-columns: 1fr 320px } .l { display: flex; flex-direction: column; min-width: 0; min-height: 0 } aside { background: var(--s1); border-inline-start: 1px solid var(--line); padding: 16px; display: flex; flex-direction: column; gap: 14px } .bigp img { width: 100%; border-radius: 8px; display: block; background: #000; max-height: 260px; object-fit: contain } dl { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 5px 14px } dt { color: var(--fg3) } .as { padding: 12px; display: grid; gap: 14px; align-content: start; flex: 1 } .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 14px } .pic { display: block; width: 100%; border-radius: 8px; overflow: hidden } .ph { display: grid; place-items: center; aspect-ratio: 16/9; background: var(--s3) }</style>
