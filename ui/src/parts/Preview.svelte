<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import { rpc, shell } from '../lib/rpc'
  import { interp, mul, parentOf, placed } from '../lib/ease'
  import { droppable, track } from '../lib/drag.svelte'
  import { action, hint } from '../lib/actions.svelte'
  import type { Clip } from '../lib/types'
  import Icon from './Icon.svelte'
  let { controls = true, handles = true }: { controls?: boolean; handles?: boolean } = $props()
  let box: HTMLElement, cv: HTMLCanvasElement
  let bw = $state(0), bh = $state(0), zoom = $state<number | 'fit'>('fit'), text = $state.raw<number[] | null>(null)
  const pw = $derived(S.project?.settings.width ?? 1920), ph = $derived(S.project?.settings.height ?? 1080)
  const fit = $derived(Math.min((bw - 24) / pw, (bh - 24) / ph))
  const k = $derived(zoom === 'fit' ? Math.max(0.02, fit) : zoom / (devicePixelRatio || 1))
  const W = $derived(pw * k), H = $derived(ph * k)

  // ---- picture loop: one request at a time, always for the newest state ----
  let busy = false, want = false
  async function draw() {
    if (busy) { want = true; return }
    if (!S.doc || !cv) return
    busy = true
    want = false
    const dpr = devicePixelRatio || 1
    try {
      const b = await rpc<ArrayBuffer>('frame', { t: S.playing ? undefined : Math.round(S.t), w: Math.max(16, Math.round(Math.min(pw, W * dpr))), h: Math.max(16, Math.round(Math.min(ph, H * dpr))), bypass: S.bypass ?? undefined })
      const d = new DataView(b), w = d.getUint32(0, true), h = d.getUint32(4, true), fl = d.getUint32(20, true)
      S.frameMs = d.getFloat32(16, true); S.reduced = !!(fl & 2); S.issues = !!(fl & 4)
      if (cv) { if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h } cv.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(b, 32, w * h * 4), w, h), 0, 0) }
    } catch { /* the reason is in the log; the last good frame stays up */ await new Promise((r) => setTimeout(r, 200)) }
    busy = false
    if (S.playing) requestAnimationFrame(draw)
    else if (want) void draw()
  }
  $effect(() => { void [S.playing || S.t, S.doc?.rev, S.playing, S.bypass, S.draft, S.draftShown, S.scope, S.settings.preview, S.settings.gpu, S.proxies, S.missing, Math.round(W), Math.round(H)]; void draw() })

  // ---- handles ----
  const c = $derived(handles && !S.playing && S.clip && st.visual(S.clip) && S.t >= S.clip.start && S.t < st.end(S.clip) ? S.clip : null)
  const p = (c: Clip, k: string) => { const l = c.keyframes?.[k]; return l?.length ? interp(l, S.t - c.start) : c.transform[k] }
  $effect(() => { const x = c?.content.type === 'text' ? c.content.text : null; if (!x) { text = null; return } let live = true; rpc('text_box', { text: x }).then((b) => live && (text = b)).catch(() => {}); return () => (live = false) })
  const sizeOf = (c: Clip): [number, number, number, number] => {
    const m = st.mediaOf(c)
    if (c.content.type === 'text' && text) return [text[0], text[1], text[2], text[3]]
    if (!m?.width || c.transform.fit === 'stretch') return [-0.5, -0.5, 0.5, 0.5]
    const a = Math[c.transform.fit === 'fill' ? 'max' : 'min'](pw / m.width, ph / m.height), w = (m.width * a) / pw, h = (m.height * a) / ph
    return [-w / 2 + w * p(c, 'crop_l'), -h / 2 + h * p(c, 'crop_t'), w / 2 - w * p(c, 'crop_r'), h / 2 - h * p(c, 'crop_b')]
  }
  /** What the parents do to this clip, and the box as it is seen on screen. */
  const up = $derived(c ? parentOf(c, S.t, pw / ph, (id) => S.clips.get(id)) : null)
  const hb = $derived.by(() => {
    if (!c || c.content.type === 'adjustment') return null
    const [x0, y0, x1, y1] = sizeOf(c), own = placed(c, S.t, pw / ph), f = up ? mul(up, own) : own
    const sx = Math.hypot(f[0], f[1]), sy = (f[0] * f[3] - f[1] * f[2]) / sx
    return { cx: W / 2 + f[4] * H, cy: H / 2 + f[5] * H, l: x0 * sx * W, t: y0 * sy * H, w: (x1 - x0) * sx * W, h: (y1 - y0) * sy * H, r: (Math.atan2(f[1], f[0]) * 180) / Math.PI }
  })
  let guide = $state<{ x: boolean; y: boolean }>({ x: false, y: false })
  function put(c: Clip, v: Record<string, number>, label: string) {
    const cmds: any[] = [], patch: any = {}
    for (const [k, x] of Object.entries(v)) c.keyframes?.[k]?.length ? cmds.push({ op: 'set_keyframe', clip_id: c.id, prop: k, t: Math.round(S.t) - c.start, v: x, ease: 'ease_in_out' }) : (patch[k] = x)
    if (Object.keys(patch).length) cmds.push({ op: 'patch_clip', id: c.id, patch: { transform: patch } })
    st.live('xf:' + c.id, cmds, label)
  }
  function move(e: PointerEvent) {
    if (!c || e.button) return
    e.preventDefault()
    const o = c, x = p(o, 'x'), y = p(o, 'y'), g = hb!, m = up, d = m ? m[0] * m[3] - m[1] * m[2] : 1
    track(e, (dx, dy, ev) => {
      if (ev.shiftKey) Math.abs(dx) > Math.abs(dy) ? (dy = 0) : (dx = 0)
      const sx = Math.abs(g.cx + dx - W / 2) < 6, sy = Math.abs(g.cy + dy - H / 2) < 6
      if (sx) dx = W / 2 - g.cx
      if (sy) dy = H / 2 - g.cy
      guide = { x: sx, y: sy }
      // A parented clip moves in its parent's directions.
      const [lx, ly] = m && Math.abs(d) > 1e-9 ? [(m[3] * dx - m[2] * dy) / d, (m[0] * dy - m[1] * dx) / d] : [dx, dy]
      put(o, { x: st.clamp(x + lx / W, -5, 5), y: st.clamp(y + ly / H, -5, 5) }, 'Move')
    }, (m) => { guide = { x: false, y: false }; if (m) void st.seal() })
  }
  function resize(e: PointerEvent, ex: number, ey: number) {
    if (!c || !hb) return
    e.preventDefault(); e.stopPropagation()
    const o = c, r = cv.getBoundingClientRect(), a = (hb.r * Math.PI) / 180, sx = p(o, 'scale_x'), sy = p(o, 'scale_y'), ox = r.left + hb.cx, oy = r.top + hb.cy
    const loc = (X: number, Y: number) => { const dx = X - ox, dy = Y - oy; return [dx * Math.cos(a) + dy * Math.sin(a), -dx * Math.sin(a) + dy * Math.cos(a)] }
    const [x0, y0] = loc(e.clientX, e.clientY)
    track(e, (_x, _y, ev) => {
      const [x, y] = loc(ev.clientX, ev.clientY)
      if (ex && ey && !ev.altKey) { const f = st.clamp(Math.hypot(x, y) / Math.max(4, Math.hypot(x0, y0)), 0.01, 50); put(o, { scale_x: +(sx * f).toFixed(4), scale_y: +(sy * f).toFixed(4) }, 'Resize') }
      else put(o, { ...(ex ? { scale_x: +(sx * Math.max(0.01, x / (x0 || 1))).toFixed(4) } : {}), ...(ey ? { scale_y: +(sy * Math.max(0.01, y / (y0 || 1))).toFixed(4) } : {}) }, 'Resize')
    }, () => st.seal())
  }
  function rotate(e: PointerEvent) {
    if (!c || !hb) return
    e.preventDefault(); e.stopPropagation()
    const o = c, r = cv.getBoundingClientRect(), ox = r.left + hb.cx, oy = r.top + hb.cy, r0 = p(o, 'rotation'), a0 = Math.atan2(e.clientY - oy, e.clientX - ox)
    track(e, (_x, _y, ev) => { let v = r0 + ((Math.atan2(ev.clientY - oy, ev.clientX - ox) - a0) * 180) / Math.PI; if (ev.shiftKey) v = Math.round(v / 15) * 15; else if (Math.abs(v - Math.round(v / 90) * 90) < 2) v = Math.round(v / 90) * 90; put(o, { rotation: +v.toFixed(2) }, 'Rotate') }, () => st.seal())
  }
  function drop(d: any) {
    if (d.kind === 'media') void st.addMedia(d.ids, null, S.t)
    else if (d.kind === 'effect') void st.addEffect(d.id, d.data)
    else if (d.kind === 'stack') void st.addStack(d.data)
    else if (d.kind === 'transition') void st.addTransition(d.id, d.data)
    else if (d.kind === 'overlay') void st.addOverlay(d.id, d.data)
    else if (d.kind === 'text') void st.addText(d.data)
  }
  $effect(() => { if (S.full) { void shell.fullscreen(true); return () => void shell.fullscreen(false) } })
  const btns = [['home', 'start'], ['prev_frame', 'prev'], ['play', ''], ['next_frame', 'next'], ['end', 'end']] as const
</script>
<section class="pv" class:full={S.full} aria-label={T('Preview')}>
  <div class="stage" bind:clientWidth={bw} bind:clientHeight={bh} bind:this={box} class:over={zoom !== 'fit'} use:droppable={{ drop }}>
    <div class="frame" style:width="{W}px" style:height="{H}px" dir="ltr">
      <canvas bind:this={cv} aria-label={T('Current frame')}></canvas>
      {#if S.settings.playback?.safe_areas}<div class="safe a"></div><div class="safe b"></div><div class="cross"></div>{/if}
      {#if guide.x}<div class="gx"></div>{/if}{#if guide.y}<div class="gy"></div>{/if}
      {#if hb && c}
        <div class="hb" style:left="{hb.cx}px" style:top="{hb.cy}px" style:rotate="{hb.r}deg">
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="bx" style:left="{hb.l}px" style:top="{hb.t}px" style:width="{hb.w}px" style:height="{hb.h}px" onpointerdown={move}>
            {#each [[-1, -1], [1, -1], [-1, 1], [1, 1], [-1, 0], [1, 0], [0, -1], [0, 1]] as [x, y]}<i class:side={!x || !y} style:left="{(x + 1) * 50}%" style:top="{(y + 1) * 50}%" style:cursor={x && y ? (x === y ? 'nwse-resize' : 'nesw-resize') : x ? 'ew-resize' : 'ns-resize'} onpointerdown={(e) => resize(e, x, y)}></i>{/each}
            <b onpointerdown={rotate} title={T('Rotate')}></b>
          </div>
        </div>
      {/if}
    </div>
    <div class="tags">
      {#if S.bypass}<span class="chip warn">{T('Without effects')}</span>{/if}
      {#if S.draft && S.draftShown}<span class="chip on">{T('Previewing proposal')}</span>{/if}
      {#if S.loading}<span class="chip">{T('Preparing media…')}</span>{/if}
      {#if S.issues}<button class="chip warn" onclick={() => { S.settingsPage = 'performance'; S.ws = 'settings' }}>{T('Some media could not be shown')}</button>{/if}
    </div>
  </div>
  {#if controls}
    <div class="ctl" dir="ltr">
      <div class="tc num" title={T('Current time')}>{st.timecode(S.t)} <span class="dim">/ {st.timecode(S.duration)}</span></div>
      <div class="row mid">
        {#each btns as [id, ic]}
          {#if id === 'play'}<button class="playb" onclick={action('play').run} title={hint('play')} aria-label={hint('play')} disabled={!S.duration}><Icon n={S.playing ? 'pause' : 'play'} s={20} fill={!S.playing} /></button>
          {:else}<button class="ib" onclick={action(id).run} title={hint(id)} aria-label={hint(id)}><Icon n={ic} /></button>{/if}
        {/each}
        <button class="ib" class:on={S.settings.playback?.loop} onclick={action('loop').run} title={hint('loop')} aria-label={hint('loop')} aria-pressed={!!S.settings.playback?.loop}><Icon n="loop" /></button>
      </div>
      <div class="row rt">
        {#if S.playing && S.rate !== 1}<span class="chip num">{S.rate}×</span>{/if}
        <select class="mini" title={T('Zoom')} aria-label={T('Zoom')} value={String(zoom)} onchange={(e) => (zoom = e.currentTarget.value === 'fit' ? 'fit' : +e.currentTarget.value)}><option value="fit">{T('Fit')}</option><option value="0.5">50%</option><option value="1">100%</option><option value="2">200%</option></select>
        <select class="mini" title={T('Preview quality')} aria-label={T('Preview quality')} value={S.settings.preview?.quality} onchange={(e) => st.set({ preview: { quality: e.currentTarget.value } })}>{#each [['performance', 'Performance'], ['balanced', 'Balanced'], ['high', 'High'], ['full', 'Full']] as [v, l]}<option value={v}>{T(l)}</option>{/each}</select>
        <button class="ib" class:on={!!S.bypass} onclick={action('before_after').run} title={hint('before_after')} aria-label={hint('before_after')} aria-pressed={!!S.bypass}><Icon n="flip" /></button>
        <button class="ib" class:on={S.settings.playback?.safe_areas} onclick={action('safe').run} title={hint('safe')} aria-label={hint('safe')} aria-pressed={!!S.settings.playback?.safe_areas}><Icon n="safe" /></button>
        <button class="ib" class:on={S.full} onclick={action('full').run} title={hint('full')} aria-label={hint('full')}><Icon n={S.full ? 'x' : 'full'} /></button>
      </div>
    </div>
  {/if}
</section>
<style>
  .pv { container-type: inline-size; display: flex; flex-direction: column; height: 100%; min-height: 0; background: var(--bg) } .full { position: fixed; inset: 0; z-index: 60; background: #000 }
  .stage { flex: 1; min-height: 0; position: relative; display: grid; place-items: center; overflow: hidden } .over { overflow: auto; place-items: safe center }
  .frame { position: relative; flex: none; background: #000; box-shadow: 0 0 0 1px var(--line) } canvas { width: 100%; height: 100%; display: block }
  .safe { position: absolute; border: 1px solid #ffffff8c; pointer-events: none } .a { inset: 5% } .b { inset: 10%; border-style: dashed }
  .cross { position: absolute; inset: calc(50% - 9px); pointer-events: none; background: linear-gradient(#ffffff8c, #ffffff8c) center/1px 100% no-repeat, linear-gradient(#ffffff8c, #ffffff8c) center/100% 1px no-repeat }
  .gx, .gy { position: absolute; background: #f0abfc; pointer-events: none } .gx { left: 50%; width: 1px; inset-block: 0 } .gy { top: 50%; height: 1px; inset-inline: 0 }
  .hb { position: absolute; width: 0; height: 0 } .bx { position: absolute; outline: 1.5px solid var(--accent2); cursor: move }
  .bx i { position: absolute; width: 11px; height: 11px; translate: -50% -50%; background: #fff; border: 1.5px solid var(--accent); border-radius: 3px } .bx i.side { border-radius: 50%; width: 9px; height: 9px }
  .bx b { position: absolute; left: 50%; top: -26px; width: 12px; height: 12px; translate: -50% 0; border-radius: 50%; background: var(--accent); border: 2px solid #fff; cursor: grab }
  .tags { position: absolute; inset-inline-start: 12px; top: 10px; display: flex; gap: 6px }
  .ctl { display: grid; grid-template-columns: minmax(0, 1fr) auto minmax(max-content, 1fr); align-items: center; gap: 14px; padding: 6px 12px; background: var(--s1); border-top: 1px solid var(--line); direction: ltr }
  @container (max-width: 660px) { .rt .mini:first-of-type { display: none } .ctl { gap: 6px } }
  @container (max-width: 580px) { .rt .mini, .tc .dim, .mid .ib:nth-child(-n+2), .rt .ib:not(:last-child) { display: none } }
  .tc { font-size: 13px; white-space: nowrap; overflow: hidden } .mid { gap: 2px } .rt { justify-content: end; gap: 2px; min-width: 0 }
  .playb { width: 38px; height: 38px; border-radius: 50%; display: grid; place-items: center; background: var(--fg); color: var(--bg); margin: 0 6px } .playb:hover:not(:disabled) { background: var(--accent2) }
  .mini { background: none; border: 0; color: var(--fg2); font-size: 12px; min-height: 26px; border-radius: 6px; max-width: 98px } .mini:hover { background: var(--s3); color: var(--fg) }
  @container (max-width: 380px) { .mid .ib:last-child { display: none } .ctl { grid-template-columns: auto auto 1fr; gap: 4px } .playb { margin: 0 2px } .tc { font-size: 12px } }
</style>
