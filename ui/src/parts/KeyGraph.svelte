<script lang="ts">
  // Values of one keyframed property over the clip. Drag points; pick how each one moves to the next.
  import { S, clamp, edit, live, seal, snapFrame, secs, seek } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import { curve } from '../lib/ease'
  import { track } from '../lib/drag.svelte'
  import type { Clip, Key } from '../lib/types'
  let { clip, effect, prop, keys, min, max, label }: { clip: Clip; effect?: string; prop: string; keys: Key[]; min: number; max: number; label: string } = $props()
  let w = $state(260), pick = $state(0)
  const H = 92
  const lo = $derived(Math.min(...keys.map((k) => k.v))), hi = $derived(Math.max(...keys.map((k) => k.v))), pad = $derived((hi - lo || Math.min(1, max - min)) * 0.18)
  const X = (t: number) => (t / clip.duration) * w, Y = (v: number) => H - 8 - ((v - lo + pad) / (hi - lo + 2 * pad || 1)) * (H - 16)
  const path = $derived.by(() => { let d = `M0 ${Y(keys[0].v)}L${X(keys[0].t)} ${Y(keys[0].v)}`; keys.slice(1).forEach((b, i) => { const a = keys[i]; for (let j = 1; j <= 24; j++) d += `L${X(a.t + ((b.t - a.t) * j) / 24)} ${Y(a.v + (b.v - a.v) * (a.ease === 'hold' && j === 24 ? 1 : curve(a.ease, j / 24)))}` }); return d + `L${w} ${Y(keys.at(-1)!.v)}` })
  const k = $derived(keys[Math.min(pick, keys.length - 1)])
  const id = $derived({ clip_id: clip.id, effect_id: effect, prop })
  function grab(e: PointerEvent, i: number) {
    e.preventDefault(); pick = i
    const o = keys[i], span = hi - lo + 2 * pad, a = keys[i - 1]?.t ?? -1, b = keys[i + 1]?.t ?? clip.duration + 1
    let at = o.t
    track(e, (dx, dy) => { const t = clamp(snapFrame(o.t + (dx / w) * clip.duration), a + 1, b - 1), v = clamp(o.v - (dy / (H - 16)) * span, min, max); live('key', [{ op: 'remove_keyframe', ...id, t: at }, { op: 'set_keyframe', ...id, t, v, ease: o.ease }], 'Move keyframe'); at = t }, (m) => (m ? seal() : seek(clip.start + o.t)))
  }
  const EASES = [['linear', 'Steady'], ['ease_in_out', 'Smooth'], ['ease_in', 'Start slowly'], ['ease_out', 'End slowly'], ['hold', 'Hold'], ['back', 'Overshoot'], ['bounce', 'Bounce'], ['elastic', 'Elastic'], ['bezier', 'Custom curve']]
  const setEase = (v: any) => edit({ op: 'set_keyframe', ...id, t: k.t, v: k.v, ease: v }, 'Change easing')
</script>
<div class="kg" dir="ltr"><div class="row sm"><span class="mut cut grow" dir="auto">{label}</span><button class="btn quiet sm" onclick={() => edit({ op: 'clear_keyframes', ...id })}>{T('Clear')}</button></div>
  <div bind:clientWidth={w}><svg width={w} height={H} role="img" aria-label={T('Keyframes of {0}', label)}><path d={path} fill="none" stroke="var(--accent2)" stroke-width="2" /><line x1={X(S.t - clip.start)} x2={X(S.t - clip.start)} y1="0" y2={H} stroke="#ff5c7a" />
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    {#each keys as x, i}<circle cx={X(x.t)} cy={Y(x.v)} r="6" fill={i === pick ? '#fff' : 'var(--accent)'} stroke="#fff" stroke-width="1.5" onpointerdown={(e) => grab(e, i)}><title>{secs(x.t).toFixed(2)}s: {+x.v.toFixed(3)}</title></circle>{/each}</svg></div>
  <div class="row sm"><select class="in" aria-label={T('Easing')} value={typeof k.ease === 'object' ? 'bezier' : k.ease} onchange={(e) => setEase(e.currentTarget.value === 'bezier' ? { bezier: [0.4, 0, 0.2, 1] } : e.currentTarget.value)}>{#each EASES as [v, l]}<option value={v}>{T(l)}</option>{/each}</select></div>
  {#if typeof k.ease === 'object'}<div class="row">{#each k.ease.bezier as b, i}<input class="in num" type="number" step="0.05" aria-label="{T('Curve')} {i + 1}" value={b} onchange={(e) => setEase({ bezier: k.ease.bezier.map((x: number, j: number) => (j === i ? e.currentTarget.valueAsNumber || 0 : x)) })} />{/each}</div>{/if}
</div>
<style>.kg { background: var(--bg); border: 1px solid var(--line); border-radius: 8px; padding: 6px 8px; display: grid; gap: 5px } svg { display: block; overflow: visible } circle { cursor: grab }</style>
