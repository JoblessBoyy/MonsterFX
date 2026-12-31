<script lang="ts">
  // The value graph of a property, lined up with the timeline.
  import * as st from '../lib/store.svelte'
  import { S, clamp, secs, ticks } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import { curve } from '../lib/ease'
  import { track } from '../lib/drag.svelte'
  import { keysOf, refs, type Part, type Prop } from '../lib/layers.svelte'
  import type { Clip } from '../lib/types'
  let { c, q, px, H, left, onmenu }: { c: Clip; q: Prop; px: number; H: number; left: number; onmenu: (e: MouseEvent, t: number) => void } = $props()
  const COLORS = ['#ff6b6b', '#4ade80']
  const lines = $derived(q.parts.map((x) => ({ x, keys: keysOf(c, q.e, x.p) })).filter((l) => l.keys.length))
  const vs = $derived(lines.flatMap((l) => l.keys.map((k) => k.v * l.x.k + l.x.off))), lo = $derived(Math.min(...vs)), hi = $derived(Math.max(...vs)), pad = $derived((hi - lo || 1) * 0.16)
  const X = (t: number) => secs(t) * px, Y = (v: number) => H - 10 - ((v - lo + pad) / (hi - lo + 2 * pad)) * (H - 20)
  const w = $derived(X(c.duration))
  const path = (x: Part, k: ReturnType<typeof keysOf>) => {
    const y = (v: number) => Y(v * x.k + x.off).toFixed(1)
    let d = `M0 ${y(k[0].v)}L${X(k[0].t)} ${y(k[0].v)}`
    k.slice(1).forEach((b, i) => { const a = k[i], n = a.ease === 'linear' ? 1 : 32; for (let j = 1; j <= n; j++) { if (a.ease === 'hold' && j === n) d += `L${X(b.t)} ${y(a.v)}`; d += `L${X(a.t + ((b.t - a.t) * j) / n).toFixed(1)} ${y(a.v + (b.v - a.v) * curve(a.ease, j / n))}` } })
    return d + `L${w} ${y(k.at(-1)!.v)}`
  }
  function grab(e: PointerEvent, x: Part, i: number) {
    if (e.button) return
    e.preventDefault(); e.stopPropagation()
    const l = keysOf(c, q.e, x.p), o = l[i], a = l[i - 1]?.t ?? -1, b = l[i + 1]?.t ?? c.duration + 1, per = (hi - lo + 2 * pad) / (H - 20) / x.k
    // The other values of the same moment travel along in time.
    const group = refs(c, q, o.t).map((r) => ({ r, k: st.keyAt(r)! }))
    let at = o.t
    track(e, (dx, dy, m) => {
      const t = m.shiftKey && Math.abs(dy) > Math.abs(dx) ? o.t : clamp(st.snapFrame(o.t + ticks(dx / px)), a + 1, b - 1), v = m.shiftKey && Math.abs(dx) >= Math.abs(dy) ? o.v : clamp(o.v - dy * per, x.min, x.max), id = (g: (typeof group)[0]) => ({ clip_id: c.id, effect_id: q.e?.id, prop: g.r.p })
      st.live('key', [...group.map((g) => ({ op: 'remove_keyframe', ...id(g), t: at })), ...group.map((g) => ({ op: 'set_keyframe', ...id(g), t, v: g.r.p === x.p ? v : g.k.v, ease: g.k.ease }))], 'Move keyframe')
      at = t
    }, (moved) => (moved ? st.seal() : st.seek(c.start + o.t)))
  }
</script>
<svg style:left="{left}px" width={w} height={H} role="img" aria-label={T('Keyframes of {0}', q.name)}>
  {#each [0.25, 0.5, 0.75] as g}<line x1="0" x2={w} y1={H * g} y2={H * g} class="g" />{/each}
  {#each lines as l, n}<path d={path(l.x, l.keys)} stroke={lines.length > 1 ? COLORS[n] : 'var(--val)'} />{/each}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  {#each lines as l, n}{#each l.keys as k, i}<circle cx={X(k.t)} cy={Y(k.v * l.x.k + l.x.off)} r="5" fill={lines.length > 1 ? COLORS[n] : 'var(--val)'} class:sel={S.keySel.some((r) => r.clip === c.id && r.p === l.x.p && r.e === q.e?.id && r.t === k.t)} onpointerdown={(e) => grab(e, l.x, i)} oncontextmenu={(e) => onmenu(e, k.t)}><title>{+(k.v * l.x.k + l.x.off).toFixed(2)}{q.unit}</title></circle>{/each}{/each}
</svg>
<style>svg { position: absolute; top: 0; overflow: visible; background: color-mix(in srgb, var(--accent) 7%, transparent) } path { fill: none; stroke-width: 2 } .g { stroke: var(--line); stroke-dasharray: 3 4 } circle { stroke: #fff; stroke-width: 1.4; cursor: move } .sel { stroke-width: 3 }</style>
