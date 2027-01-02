<script lang="ts">
  // Effects Studio, Transitions Studio and Overlay Library: browse large, tune, then use.
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { N, T } from '../lib/i18n.svelte'
  import type { FxDef, Kind, Params as P } from '../lib/types'
  import Icon from '../parts/Icon.svelte'
  import Library from '../parts/Library.svelte'
  import Params from '../parts/Params.svelte'
  import Num from '../parts/Num.svelte'
  import Thumb from '../parts/Thumb.svelte'
  import EffectStack from '../parts/EffectStack.svelte'
  import Preview from '../parts/Preview.svelte'
  let { kind, stock = false }: { kind: Kind; stock?: boolean } = $props()
  const all = $derived(st.defs(kind).filter((d) => st.isStock(d) === stock))
  let d = $state.raw<FxDef | null>(null), params = $state.raw<P>({}), shown = $state.raw<P>({}), intensity = $state(1), dur = $state(0.6), blend = $state('screen'), view = $state<'sample' | 'project'>('sample'), timer: any
  $effect(() => { if (!d || !all.includes(d)) d = all[0] })
  $effect(() => { const x = d; if (x) { const q = st.defaults(x); params = q; shown = q; intensity = 1; blend = x.blend ?? 'normal' } })
  $effect(() => { const p = params; clearTimeout(timer); timer = setTimeout(() => (shown = p), 220); return () => clearTimeout(timer) })
  const mine = $derived(S.presets.filter((p) => (kind === 'effect' ? p.kind === 'stack' && p.data.length === 1 && p.data[0].effect === d?.id : kind === 'transition' ? p.kind === 'transition' && p.data.kind === d?.id : p.kind === 'overlay' && p.data.content.overlay_id === d?.id)))
  const diff = $derived(d ? Object.fromEntries(Object.entries(params).filter(([k, v]) => v !== d!.params.find((p) => p.id === k)?.default)) : {})
  const use = () => { if (!d) return; return kind === 'effect' ? st.addEffect(d.id, params, undefined, { intensity }) : kind === 'transition' ? st.addTransition(d.id, params, undefined, 'start', st.ticks(dur)) : st.addOverlay(d.id, params, { blend }) }
  const keep = () => d && (kind === 'effect' ? st.savePreset('stack', [{ id: st.uid(), effect: d.id, enabled: true, intensity, params }], N(d.name)) : kind === 'transition' ? st.savePreset('transition', { kind: d.id, duration: st.ticks(dur), params }, N(d.name)) : st.savePreset('overlay', { content: { type: 'overlay', overlay_id: d.id, params }, blend }, N(d.name)))
  function load(p: any) { if (!d) return; const x = kind === 'effect' ? p.data[0] : p.data; params = { ...st.defaults(d), ...(kind === 'overlay' ? x.content.params : x.params) }; if (kind === 'effect') intensity = x.intensity ?? 1; if (kind === 'transition') dur = st.secs(x.duration); if (kind === 'overlay' && x.blend) blend = x.blend }
</script>
<div class="g">
  <div class="l"><Library {kind} {stock} big bind:picked={d} /></div>
  <aside class="scroll">{#if d}
    <div class="seg" style="flex:none">{#each [['sample', 'Sample'], ['project', 'Your project']] as const as [v, l]}<button class="grow" class:on={view === v} onclick={() => (view = v)}>{T(l)}</button>{/each}</div>
    {#if view === 'sample'}<div class="big"><Thumb cmd="sample" args={{ kind, id: d.id, params: shown }} n={16} w={420} playing /></div>{:else}<div class="pv"><Preview handles={false} /></div>{/if}
    <div class="row"><h2 class="grow">{N(d.name)}</h2><button class="ib" class:on={st.isFav(kind, d.id)} aria-pressed={st.isFav(kind, d.id)} aria-label={T('Favourite')} onclick={() => st.fav(kind, d!.id)}><Icon n="star" fill={st.isFav(kind, d.id)} /></button></div>
    <div class="row wrap" style="gap:4px"><span class="chip">{N(d.category)}</span><span class="chip {d.cost === 'heavy' ? 'warn' : ''}">{T(d.cost === 'light' ? 'Light on the graphics card' : d.cost === 'medium' ? 'Medium load' : 'Heavy load')}</span>{#each d.tags as t}<span class="chip">{N(t)}</span>{/each}</div>
    <p class="mut sm">{T('Works on: {0}', d.media.map((m) => N(m)).join(document.documentElement.lang === 'ar' ? '، ' : ', '))}</p>
    {#if d.presets.length || mine.length}<div class="row wrap" style="gap:4px">{#each d.presets as p}<button class="chip" onclick={() => (params = { ...st.defaults(d!), ...p.params })}>{N(p.name)}</button>{/each}{#each mine as p}<button class="chip" onclick={() => load(p)} oncontextmenu={(e) => st.menu(e, [{ label: T('Export preset'), run: () => st.exportPresets([p.id]) }, { label: T('Delete preset'), danger: true, run: () => st.deletePreset(p.id) }])}>{p.name}</button>{/each}</div>{/if}
    {#if kind === 'effect'}<Num label={T('Intensity')} value={intensity} min={0} max={1} scale={100} unit="%" def={1} oninput={(v) => (intensity = v)} />{:else if kind === 'transition'}<Num label={T('Length')} value={dur} min={0.04} max={10} soft={[0.1, 3]} unit="s" def={0.6} oninput={(v) => (dur = v)} />{:else}<label class="bl"><span class="mut sm">{T('Blend mode')}</span><select class="in" bind:value={blend}>{#each S.boot.blend_modes as b}<option value={b}>{N(b)}</option>{/each}</select></label>{/if}
    <Params def={d} {params} onchange={(id, v) => (params = { ...params, [id]: v })} />
    <div class="row wrap"><button class="btn pri grow" onclick={use}>{kind === 'overlay' ? T('Add at playhead') : kind === 'effect' ? T('Apply to clip') : T('Apply to cut')}</button><button class="btn" disabled={!Object.keys(diff).length && intensity === 1} onclick={() => { params = st.defaults(d!); intensity = 1 }}>{T('Reset')}</button><button class="btn" onclick={keep}>{T('Save as preset')}</button></div>
    {#if kind === 'effect' && S.clip && st.visual(S.clip)}<h3>{T('On {0}', S.clip.name)}</h3><EffectStack clip={S.clip} />{/if}
    <div class="row wrap"><button class="btn quiet sm" onclick={() => st.importPresets()}>{T('Import presets')}</button><button class="btn quiet sm" onclick={() => st.exportPresets(S.presets.map((p) => p.id))} disabled={!S.presets.length}>{T('Export all my presets')}</button></div>
  {/if}</aside>
</div>
<style>.g { height: 100%; display: grid; grid-template-columns: minmax(0, 1fr) 400px } .l { min-height: 0 } aside { background: var(--s1); border-inline-start: 1px solid var(--line); padding: 14px; display: flex; flex-direction: column; gap: 10px } .big { border-radius: 10px; overflow: hidden; flex: none } .pv { height: 270px; flex: none } .bl { display: grid; grid-template-columns: 96px 1fr; align-items: center; gap: 8px }</style>
