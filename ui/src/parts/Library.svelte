<script lang="ts">
  // Searchable grid for effects, transitions and overlays. Used in the side panel and the studios.
  import * as st from '../lib/store.svelte'
  import { S, defs } from '../lib/store.svelte'
  import { N, T, match } from '../lib/i18n.svelte'
  import { startDrag } from '../lib/drag.svelte'
  import type { FxDef, Kind } from '../lib/types'
  import Icon from './Icon.svelte'
  import Thumb from './Thumb.svelte'
  let { kind, big = false, picked = $bindable(null), only, stock = false }: { kind: Kind; stock?: boolean; big?: boolean; picked?: FxDef | null; only?: string[] } = $props()
  let q = $state(''), cat = $state('all')
  const all = $derived(defs(kind).filter((d) => only || st.isStock(d) === stock))
  const cats = $derived([...new Set(all.map((d) => d.category))])
  $effect(() => { void kind; cat = 'all' })
  const list = $derived(all.filter((d) => (!only || only.includes(d.id)) && (cat === 'all' || (cat === 'fav' ? st.isFav(kind, d.id) : d.category === cat)) && (!q || match(q, d.name, N(d.name), d.category, N(d.category), ...d.tags, ...d.tags.map((t) => N(t))))))
  const stacks = $derived(kind === 'effect' && !only && cat === 'all' && !q ? S.presets.filter((p) => p.kind === 'stack') : [])
  const add = (d: FxDef) => (kind === 'effect' ? st.addEffect(d.id) : kind === 'transition' ? st.addTransition(d.id) : st.addOverlay(d.id))
  const ctx = (e: MouseEvent, d: FxDef) => st.menu(e, [
    { label: kind === 'overlay' ? T('Add at playhead') : T('Apply to selection'), run: () => add(d) },
    { label: st.isFav(kind, d.id) ? T('Remove from favourites') : T('Add to favourites'), run: () => st.fav(kind, d.id) },
    ...(d.presets.length ? [{ label: T('Presets'), sub: d.presets.map((p) => ({ label: N(p.name), run: () => (kind === 'effect' ? st.addEffect(d.id, p.params) : kind === 'transition' ? st.addTransition(d.id, p.params) : st.addOverlay(d.id, p.params)) })) }] : []),
  ])
</script>
<div class="lib">
  <div class="top">
    <label class="find"><Icon n="search" s={14} /><input class="in" type="search" placeholder={T('Search')} aria-label={T('Search')} bind:value={q} /></label>
    {#if !only}<div class="cats">{#each [['all', T('All')], ['fav', T('Favourites')], ...cats.map((c) => [c, N(c)])] as [id, l]}<button class="chip" class:on={cat === id} onclick={() => (cat = id)}>{l}</button>{/each}</div>{/if}
  </div>
  <div class="grid scroll" class:big>
    {#each list as d (d.id)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="it" class:sel={picked?.id === d.id} onpointerdown={(e) => startDrag(e, () => ({ kind, id: d.id, data: {}, label: N(d.name) }))} oncontextmenu={(e) => ctx(e, d)}>
        <button class="pic" onclick={() => (big ? (picked = d) : void add(d))} ondblclick={() => big && void add(d)} aria-label={N(d.name)}><Thumb cmd="sample" args={{ kind, id: d.id }} w={big ? 280 : 200} /></button>
        <div class="row cap"><button class="cut grow nm" tabindex="-1" title={N(d.name)} onclick={() => (big ? (picked = d) : void add(d))}>{N(d.name)}</button>
          {#if d.cost === 'heavy'}<span class="cost" title={T('Needs a fast graphics card')}><Icon n="cpu" s={13} /></span>{/if}
          <button class="fv" class:on={st.isFav(kind, d.id)} onclick={() => st.fav(kind, d.id)} aria-label={T('Favourite')} aria-pressed={st.isFav(kind, d.id)}><Icon n="star" s={13} fill={st.isFav(kind, d.id)} /></button></div>
      </div>
    {:else}<div class="empty wide"><p>{q ? T('Nothing matches “{0}”.', q) : T('No favourites yet. Press the star on any item to keep it here.')}</p></div>{/each}
    {#each stacks as p (p.id)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="it" onpointerdown={(e) => startDrag(e, () => ({ kind: 'stack', data: p.data, label: p.name }))} oncontextmenu={(e) => st.menu(e, [{ label: T('Export preset'), run: () => st.exportPresets([p.id]) }, { label: T('Delete preset'), danger: true, run: () => st.deletePreset(p.id) }])}>
        <button class="pic" onclick={() => st.addStack(p.data)} aria-label={p.name}><Thumb cmd="sample_project" args={{ kind: 'look', data: p.data }} w={200} /></button><div class="row cap"><button class="cut grow nm" tabindex="-1" onclick={() => st.addStack(p.data)}>{p.name}</button><span class="chip">{T('Mine')}</span></div>
      </div>
    {/each}
  </div>
</div>
<style>
  .nm { text-align: start }
  .lib { display: flex; flex-direction: column; height: 100%; min-height: 0 } .top { padding: 10px 12px 8px; display: grid; gap: 8px } .find { position: relative; display: block; color: var(--fg3) } .find :global(svg) { position: absolute; inset-inline-start: 9px; top: 50%; translate: 0 -50% } .find .in { padding-inline-start: 30px; color: var(--fg) }
  .cats { display: flex; flex-wrap: wrap; gap: 4px; max-height: 84px; overflow: auto }
  .grid { flex: 1; display: grid; grid-template-columns: repeat(auto-fill, minmax(118px, 1fr)); gap: 10px; padding: 4px 12px 16px; align-content: start } .big { grid-template-columns: repeat(auto-fill, minmax(178px, 1fr)); gap: 14px } .wide { grid-column: 1 / -1 }
  .it { min-width: 0; border-radius: 8px } .pic { display: block; width: 100%; border-radius: 7px; overflow: hidden; outline: 1px solid var(--line); outline-offset: -1px } .pic:hover { outline: 2px solid var(--accent2) } .sel .pic { outline: 2px solid var(--accent) } .pic:focus-visible { outline: 2px solid var(--fg) }
  .cap { gap: 4px; font-size: 12px; padding: 4px 2px 0 } .cost { color: var(--fg3) } .fv { color: var(--fg3); padding: 3px } .fv:hover, .fv.on { color: var(--warn) }
</style>
