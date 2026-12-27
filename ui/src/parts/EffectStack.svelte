<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { N, T } from '../lib/i18n.svelte'
  import type { Clip, Effect, FxDef } from '../lib/types'
  import Icon from './Icon.svelte'
  import Num from './Num.svelte'
  import Params from './Params.svelte'
  import KeyGraph from './KeyGraph.svelte'
  let { clip, only }: { clip: Clip; only?: (d: FxDef) => boolean } = $props()
  let open = $state<string | null>(null)
  const list = $derived(clip.effects.map((e, i) => ({ e, i, d: st.def('effect', e.effect)! })).filter((x) => x.d && (!only || only(x.d))))
  $effect(() => { if (!list.some((x) => x.e.id === open)) open = list.at(-1)?.e.id ?? null })
  const at = $derived(Math.round(S.t) - clip.start)
  const upd = (e: Effect, p: any, label = 'Change effect') => st.live(`fx:${clip.id}:${e.id}:${Object.keys(p.params ?? p)}`, { op: 'update_effect', clip_id: clip.id, effect_id: e.id, ...p }, label)
  function change(e: Effect, prop: string, v: any) {
    if (e.keyframes?.[prop]?.length) { const near = e.keyframes[prop].find((k) => Math.abs(k.t - at) < 1e6); st.live(`fk:${e.id}:${prop}`, { op: 'set_keyframe', clip_id: clip.id, effect_id: e.id, prop, t: near?.t ?? at, v, ease: near?.ease ?? 'ease_in_out' }, 'Keyframe') }
    else upd(e, prop === 'intensity' ? { intensity: v } : { params: { [prop]: v } })
  }
  function key(e: Effect, prop: string, v: number, on: boolean) {
    const near = e.keyframes?.[prop]?.find((k) => Math.abs(k.t - at) < 1e6)
    void st.edit(on ? { op: 'set_keyframe', clip_id: clip.id, effect_id: e.id, prop, t: st.clamp(at, 0, clip.duration), v, ease: 'ease_in_out' } : { op: 'remove_keyframe', clip_id: clip.id, effect_id: e.id, prop, t: near!.t })
  }
  const menu = (ev: MouseEvent, e: Effect, d: FxDef, i: number) => st.menu(ev, [
    ...d.presets.map((p) => ({ label: N(p.name), run: () => st.edit({ op: 'update_effect', clip_id: clip.id, effect_id: e.id, params: { ...st.defaults(d), ...p.params } }, 'Effect preset') })), ...S.presets.filter((p) => p.kind === 'stack' && p.data.length === 1 && p.data[0].effect === d.id).map((p) => ({ label: p.name, run: () => st.edit({ op: 'update_effect', clip_id: clip.id, effect_id: e.id, params: p.data[0].params, intensity: p.data[0].intensity }, 'Effect preset') })), ...(d.presets.length ? [null] : []),
    { label: T('Reset'), run: () => st.edit({ op: 'update_effect', clip_id: clip.id, effect_id: e.id, intensity: 1, params: st.defaults(d) }, 'Reset effect') },
    { label: T('Save as preset'), run: () => st.savePreset('stack', [{ ...e, keyframes: {} }], N(d.name)) },
    { label: T('Duplicate'), run: () => st.edit({ op: 'add_effect', clip_id: clip.id, effect: e.effect, params: e.params, intensity: e.intensity, keyframes: e.keyframes ?? {} }) },
    { label: T('Move up'), off: i === 0, run: () => st.edit({ op: 'move_effect', clip_id: clip.id, effect_id: e.id, index: i - 1 }) }, { label: T('Move down'), off: i === clip.effects.length - 1, run: () => st.edit({ op: 'move_effect', clip_id: clip.id, effect_id: e.id, index: i + 1 }) },
  ])
</script>
{#each list as { e, i, d } (e.id)}
  <div class="fx" class:off={!e.enabled}>
    <div class="row"><input type="checkbox" checked={e.enabled} aria-label={T('Turn {0} on or off', N(d.name))} onchange={() => st.edit({ op: 'update_effect', clip_id: clip.id, effect_id: e.id, enabled: !e.enabled })} />
      <button class="grow cut nm" aria-expanded={open === e.id} onclick={() => (open = open === e.id ? null : e.id)}>{N(d.name)}</button>
      <button class="ib sm" title={T('Hold to see the clip without this effect')} aria-label={T('Hold to see the clip without this effect')} onpointerdown={() => (S.bypass = e.id)} onpointerup={() => (S.bypass = null)} onpointerleave={() => S.bypass === e.id && (S.bypass = null)}><Icon n="flip" s={13} /></button>
      <button class="ib sm" onclick={(ev) => menu(ev, e, d, i)} aria-label={T('More')}><Icon n="dots" s={15} /></button><button class="ib sm" onclick={() => st.edit({ op: 'remove_effect', clip_id: clip.id, effect_id: e.id })} aria-label={T('Remove')}><Icon n="x" s={13} /></button></div>
    {#if open === e.id}
      <Num label={T('Intensity')} value={e.intensity} min={0} max={1} scale={100} unit="%" def={1} oninput={(v) => change(e, 'intensity', v)} onend={st.seal} keyed={!!e.keyframes?.intensity?.length} atkey={!!e.keyframes?.intensity?.some((k) => Math.abs(k.t - at) < 1e6)} onkey={S.mode === 'easy' ? undefined : () => key(e, 'intensity', e.intensity, !e.keyframes?.intensity?.some((k) => Math.abs(k.t - at) < 1e6))} />
      <Params def={d} params={e.params} keyframes={e.keyframes} {at} onchange={(p, v) => change(e, p, v)} onend={st.seal} onkey={S.mode === 'easy' ? undefined : (p, v, on) => key(e, p, v, on)} />
      {#each Object.entries(e.keyframes ?? {}) as [p, k] (p)}{@const pd = d.params.find((x) => x.id === p)}{#if k.length}<KeyGraph {clip} effect={e.id} prop={p} keys={k} min={pd?.min ?? 0} max={pd?.max ?? 1} label={pd ? N(pd.name) : T('Intensity')} />{/if}{/each}
    {/if}
  </div>
{/each}
<style>.fx { background: var(--s2); border: 1px solid var(--line); border-radius: 8px; padding: 5px 8px; display: grid; gap: 4px } .off { opacity: .6 } .nm { min-height: 26px; font-weight: 600 }</style>
