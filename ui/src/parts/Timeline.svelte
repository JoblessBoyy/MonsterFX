<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S, end, secs, ticks } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import { ask } from '../lib/ask.svelte'
  import { droppable, track as follow, type Payload } from '../lib/drag.svelte'
  import { action, hint } from '../lib/actions.svelte'
  import { TPS, type Clip, type Track } from '../lib/types'
  import { clipMenu } from '../lib/menus.svelte'
  import Icon from './Icon.svelte'
  import ClipArt from './ClipArt.svelte'
  const HEAD = 148
  let sc: HTMLElement, sx = $state(0), vw = $state(800), vh = $state(200), sy = $state(0)
  let ghost = $state<{ track: string | null; t: number; d: number; ok: boolean } | null>(null), snapAt = $state<number | null>(null), rub = $state<{ x: number; y: number; w: number; h: number } | null>(null)
  /** Clips while they are being dragged: id to new position. */
  let mv = $state.raw<Map<string, { start: number; duration: number; track: string }>>(new Map())
  const px = $derived(S.zoom), X = (t: number) => secs(t) * px
  const h = $derived(S.settings.timeline?.track_height ?? 56)
  const th = (t: Track) => (t.kind === 'video' ? h : t.kind === 'audio' ? Math.round(h * 0.86) : Math.max(28, Math.round(h * 0.6)))
  const total = $derived(Math.max(X(S.duration) + vw * 0.6, vw - HEAD))
  const vis = (c: Clip) => { const m = mv.get(c.id), s = m?.start ?? c.start, d = m?.duration ?? c.duration; return X(s + d) > sx - 80 && X(s) < sx + vw }
  const readonly = $derived(!!(S.draft && S.draftShown))
  $effect(() => { st.onTimeAt((x) => Math.max(0, ticks((x - sc.getBoundingClientRect().left - HEAD + sc.scrollLeft) / px))) })
  const timeAt = (x: number) => Math.max(0, ticks((x - sc.getBoundingClientRect().left - HEAD + sc.scrollLeft) / px))

  // ---- zoom and scrolling ----
  function zoomTo(z: number, atX?: number) {
    const a = atX === undefined ? Math.min(Math.max(X(S.t) - sx, 0), vw - HEAD) : atX - sc.getBoundingClientRect().left - HEAD
    const s = (sc.scrollLeft + a) / px
    S.zoom = st.clamp(z, 0.5, 2000)
    requestAnimationFrame(() => { sc.scrollLeft = s * S.zoom - a })
  }
  const fitAll = () => { if (S.duration) { S.zoom = st.clamp((vw - HEAD - 40) / secs(S.duration), 0.5, 2000); sc.scrollLeft = 0 } }
  $effect(() => { addEventListener('fit-timeline', fitAll); return () => removeEventListener('fit-timeline', fitAll) })
  let fitted = ''
  $effect(() => { const id = S.project?.id; if (id && id !== fitted && S.duration && vw > 300) { fitted = id; requestAnimationFrame(fitAll) } })
  function wheel(e: WheelEvent) { if (e.ctrlKey || e.metaKey) { e.preventDefault(); zoomTo(S.zoom * Math.exp(-e.deltaY * 0.0018), e.clientX) } else if (e.shiftKey && !e.deltaX) { e.preventDefault(); sc.scrollLeft += e.deltaY } }
  $effect(() => { sc.addEventListener('wheel', wheel, { passive: false }); return () => sc.removeEventListener('wheel', wheel) })
  $effect(() => { if (S.playing && S.settings.timeline?.follow) { const x = X(S.t); if (x > sc.scrollLeft + vw - HEAD - 30 || x < sc.scrollLeft) sc.scrollLeft = Math.max(0, x - 40) } })

  // ---- ruler ----
  const step = $derived([1 / 30, 0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800].find((s) => s * px >= 74) ?? 3600)
  const marks = $derived.by(() => { const a = Math.floor(sx / px / step), b = Math.ceil((sx + vw) / px / step), o: number[] = []; for (let i = Math.max(0, a); i <= b; i++) o.push(i * step); return o })
  const lab = (s: number) => (step < 1 ? st.timecode(ticks(s)).slice(3) : st.clock(s))
  function scrub(e: PointerEvent) {
    if (e.button) return
    if (S.playing) void st.pause()
    const go = (x: number) => st.seek(snap(timeAt(x), [], false) ?? timeAt(x))
    go(e.clientX)
    follow(e, (_a, _b, m) => go(m.clientX), () => (snapAt = null))
  }

  // ---- snapping ----
  function snap(t: number, skip: string[], head = true): number | null {
    if (!S.settings.timeline?.snap) return null
    let best: number | null = null, d = ticks(8 / px)
    const at = (x: number) => { const e = Math.abs(x - t); if (e < d) { d = e; best = x } }
    at(0)
    if (head) at(st.snapFrame(S.t))
    for (const m of S.project?.markers ?? []) at(m.t)
    for (const tr of S.tracks) for (const c of tr.clips) if (!skip.includes(c.id)) { at(c.start); at(end(c)) }
    if (S.settings.timeline?.beats) for (const b of beats) { if (b.t > t + d) break; at(b.t) }
    snapAt = best
    return best
  }
  /** Beats of analysed music, in timeline time (constant speed only; ramps use markers). */
  const beats = $derived(S.viewTracks.filter((t) => !t.muted).flatMap((t) => t.clips).flatMap((c) => { const a = c.content.type === 'media' ? S.project?.beats[c.content.media_id] : null; return !a || c.reverse || c.speed_ramp?.length ? [] : a.beats.filter((b) => b.t >= c.source_in && b.t < c.source_in + c.duration * c.speed).map((b) => ({ ...b, t: c.start + (b.t - c.source_in) / c.speed })) }).sort((a, b) => a.t - b.t))

  // ---- clip dragging ----
  const audio = (t: Track | undefined) => t?.kind === 'audio'
  const rowAt = (y: number) => { let a = sc.querySelector<HTMLElement>('.rows')!.getBoundingClientRect().top; for (const t of S.tracks) { a += th(t); if (y < a) return t } return S.tracks.at(-1) }
  function grab(e: PointerEvent, c: Clip) {
    if (e.button || readonly) return
    e.stopPropagation()
    const add = e.ctrlKey || e.metaKey || e.shiftKey, was = S.sel.includes(c.id)
    if (!was || add) st.select(c.id, add)
    if (S.tracks.find((t) => t.clips.includes(c))?.locked) return
    const ids = st.withGroups(S.sel), items = S.tracks.flatMap((t, i) => t.clips.filter((x) => ids.includes(x.id)).map((x) => ({ c: x, i, t }))), from = S.tracks.findIndex((t) => t.clips.includes(c)), min = Math.min(...items.map((x) => x.c.start))
    follow(e, (dx, _dy, m) => {
      let by = st.snapFrame(ticks(dx / px))
      // Either end of the grabbed clip may snap.
      const a = snap(c.start + by, ids), at = snapAt, b = snap(end(c) + by, ids)
      const da = a === null ? Infinity : Math.abs(a - c.start - by), db = b === null ? Infinity : Math.abs(b - end(c) - by)
      if (da <= db && a !== null) { by = a - c.start; snapAt = at } else if (b !== null) by = b - end(c)
      by = Math.max(-min, by)
      const to = rowAt(m.clientY), dr = to ? S.tracks.indexOf(to) - from : 0
      const ok = items.every((x) => { const t = S.tracks[x.i + dr]; return t && !t.locked && audio(t) === audio(x.t) })
      mv = new Map(items.map((x) => [x.c.id, { start: x.c.start + by, duration: x.c.duration, track: S.tracks[ok ? x.i + dr : x.i].id }]))
    }, async (moved, u) => {
      snapAt = null
      if (!moved) { if (was && !add) st.select(c.id); mv = new Map(); return }
      const moves = [...mv].map(([id, m]) => ({ id, track_id: m.track, start: Math.round(m.start) }))
      if (moves.some((m) => { const o = S.clips.get(m.id); return o && (o.start !== m.start || !S.tracks.find((t) => t.id === m.track_id)?.clips.includes(o)) })) await st.edit({ op: 'move_clips', moves, mode: u.altKey ? 'overwrite' : S.settings.timeline?.ripple || u.shiftKey ? 'insert' : 'free' })
      mv = new Map()
    })
  }
  function trim(e: PointerEvent, c: Clip, edge: 'start' | 'end') {
    if (e.button || readonly) return
    e.stopPropagation()
    st.select(c.id)
    const tr = S.tracks.find((t) => t.clips.includes(c))!
    if (tr.locked) return
    const one = st.frameTicks(1), m = st.mediaOf(c), bound = !!m && m.kind !== 'image' && !c.freeze && !c.speed_ramp?.length
    const back = bound && !c.reverse ? c.start - Math.floor(c.source_in / c.speed) : bound ? end(c) - Math.floor((m!.duration - c.source_in) / c.speed) : 0
    const fwd = bound && !c.reverse ? c.start + Math.floor((m!.duration - c.source_in) / c.speed) : bound ? end(c) + Math.floor(c.source_in / c.speed) : Infinity
    let t = edge === 'start' ? c.start : end(c)
    follow(e, (dx) => {
      const o = edge === 'start' ? c.start : end(c)
      t = st.snapFrame(o + ticks(dx / px))
      t = snap(t, [c.id]) ?? t
      t = edge === 'start' ? st.clamp(t, Math.max(0, back), end(c) - one) : st.clamp(t, c.start + one, fwd)
      mv = new Map([[c.id, edge === 'start' ? { start: t, duration: end(c) - t, track: tr.id } : { start: c.start, duration: t - c.start, track: tr.id }]])
    }, async (moved, u) => { snapAt = null; if (moved) await st.edit({ op: 'trim_clip', id: c.id, edge, t: Math.round(t), ripple: !!S.settings.timeline?.ripple !== u.altKey }); mv = new Map() })
  }
  function fade(e: PointerEvent, c: Clip, k: 'fade_in' | 'fade_out') {
    if (e.button || readonly) return
    e.stopPropagation()
    const v0 = c.audio[k]
    follow(e, (dx) => st.patchClip(c, { audio: { [k]: Math.round(st.clamp(v0 + ticks(dx / px) * (k === 'fade_in' ? 1 : -1), 0, c.duration)) } }, 'Fade', 'fade'), () => st.seal())
  }
  function dragKey(e: PointerEvent, c: Clip, t: number) {
    if (e.button || readonly) return
    e.stopPropagation()
    st.select(c.id)
    let to = t
    const el = e.currentTarget as HTMLElement
    follow(e, (dx) => { to = st.clamp(st.snapFrame(t + ticks(dx / px)), 0, c.duration); el.style.left = X(to) + 'px' }, (moved) => {
      if (!moved) return st.seek(c.start + t)
      const all = [{ e: undefined as string | undefined, k: c.keyframes ?? {} }, ...c.effects.map((x) => ({ e: x.id as string | undefined, k: x.keyframes ?? {} }))]
      void st.edit(all.flatMap((a) => Object.entries(a.k).flatMap(([prop, l]) => l.filter((x) => x.t === t).flatMap((x) => [{ op: 'remove_keyframe', clip_id: c.id, effect_id: a.e, prop, t }, { op: 'set_keyframe', clip_id: c.id, effect_id: a.e, prop, t: to, v: x.v, ease: x.ease }]))), 'Move keyframe')
    })
  }
  const keyTimes = (c: Clip) => [...new Set([...Object.values(c.keyframes ?? {}), ...c.effects.flatMap((e) => Object.values(e.keyframes ?? {}))].flatMap((l) => l.map((k) => k.t)))]

  // ---- empty space: seek or rubber band ----
  function empty(e: PointerEvent) {
    if (e.button) return
    const r = sc.getBoundingClientRect(), base = e.shiftKey ? S.sel : []
    follow(e, (_x, _y, m) => {
      const x0 = Math.min(e.clientX, m.clientX), x1 = Math.max(e.clientX, m.clientX), y0 = Math.min(e.clientY, m.clientY), y1 = Math.max(e.clientY, m.clientY)
      rub = { x: x0 - r.left, y: y0 - r.top, w: x1 - x0, h: y1 - y0 }
      const a = timeAt(x0), b = timeAt(x1)
      let y = sc.querySelector<HTMLElement>('.rows')!.getBoundingClientRect().top
      const hit: string[] = []
      for (const t of S.tracks) { const t0 = y; y += th(t); if (y > y0 && t0 < y1) hit.push(...t.clips.filter((c) => end(c) > a && c.start < b).map((c) => c.id)) }
      S.sel = [...new Set([...base, ...hit])]
    }, (moved) => { rub = null; if (!moved) { S.sel = base; st.seek(timeAt(e.clientX)) } })
  }

  // ---- drops from the library ----
  const isAudio = (p: Payload) => p.kind === 'media' && !!p.ids?.every((id) => S.project?.media.find((m) => m.id === id)?.kind === 'audio')
  const span = (p: Payload) => (p.kind === 'media' ? (p.ids ?? []).reduce((a, id) => a + (S.project?.media.find((m) => m.id === id)?.duration || ticks(5)), 0) : ticks(4))
  const clipUnder = (y: number, t: number) => rowAt(y)?.clips.find((c) => t >= c.start && t < end(c))
  function over(p: Payload, x: number, y: number) {
    const t = timeAt(x), tr = rowAt(y)
    if (['effect', 'transition', 'stack'].includes(p.kind)) { const c = clipUnder(y, t); ghost = c && tr && st.visual(c) ? { track: tr.id, t: c.start, d: c.duration, ok: true } : null; return }
    const s = snap(st.snapFrame(t), []) ?? st.snapFrame(t)
    ghost = { track: tr && !tr.locked && audio(tr) === isAudio(p) ? tr.id : null, t: s, d: span(p), ok: true }
  }
  function drop(p: Payload, x: number, y: number) {
    const t = timeAt(x), g = ghost
    ghost = null; snapAt = null
    const c = clipUnder(y, t)
    if (p.kind === 'effect') { if (c && st.visual(c)) void st.addEffect(p.id!, p.data, [c]); return }
    if (p.kind === 'stack') { if (c && st.visual(c)) void st.addStack(p.data, [c]); return }
    if (p.kind === 'transition') { if (c && st.visual(c)) void st.addTransition(p.id!, p.data, c, t - c.start < c.duration / 2 ? 'start' : 'end'); return }
    // Media dropped on a template slot fills it.
    if (p.kind === 'media' && c?.content.type === 'placeholder') { void st.edit({ op: 'replace_media', id: c.id, media_id: p.ids![0] }); return }
    const at = g?.t ?? t, tr = g?.track ?? null
    if (p.kind === 'media') void st.addMedia(p.ids!, tr, at)
    else if (p.kind === 'overlay') void st.addOverlay(p.id!, p.data, {}, at, tr)
    else if (p.kind === 'text') void st.addText(p.data, at, tr)
    else if (p.kind === 'adjustment') void st.addClip(st.makeClip({ type: 'adjustment' }, T('Adjustment'), at, ticks(5)), tr)
    else if (p.kind === 'solid') void st.addClip(st.makeClip({ type: 'solid', color: p.data }, T('Colour'), at, ticks(5)), tr)
  }

  // ---- tracks and markers ----
  const upd = (t: Track, patch: any) => st.edit({ op: 'update_track', id: t.id, patch })
  function trackMenu(e: MouseEvent, t: Track) {
    const i = S.tracks.indexOf(t)
    st.menu(e, [
      { label: T('Rename'), run: async () => { const v = await ask({ title: T('Rename track'), input: t.name }); if (v) void upd(t, { name: v }) } },
      { label: T('Move up'), off: i === 0, run: () => st.edit({ op: 'move_track', id: t.id, index: i - 1 }) },
      { label: T('Move down'), off: i === S.tracks.length - 1, run: () => st.edit({ op: 'move_track', id: t.id, index: i + 1 }) },
      { label: T('Select all clips'), off: !t.clips.length, run: () => (S.sel = t.clips.map((c) => c.id)) },
      null,
      { label: T('Delete track'), danger: true, off: S.tracks.length < 2, run: () => st.edit({ op: 'remove_track', id: t.id }) },
    ])
  }
  function addTrack(e: MouseEvent) { st.menu(e, ([['video', 'Video track'], ['overlay', 'Overlay track'], ['text', 'Text track'], ['adjustment', 'Adjustment track'], ['audio', 'Audio track']] as const).map(([k, l]) => ({ label: T(l), run: () => st.edit({ op: 'add_track', kind: k }) }))) }
  function markerDown(e: PointerEvent, m: any) {
    if (e.button) return
    e.stopPropagation()
    follow(e, (dx) => st.live('mk:' + m.id, { op: 'update_marker', id: m.id, t: Math.max(0, st.snapFrame(m.t + ticks(dx / px))) }, 'Move marker'), (moved) => { if (moved) void st.seal(); else st.seek(m.t) })
  }
  const markerMenu = (e: MouseEvent, m: any) => st.menu(e, [
    { label: T('Rename'), run: async () => { const v = await ask({ title: T('Marker name'), input: m.label }); if (v !== null) void st.edit({ op: 'update_marker', id: m.id, label: v }) } },
    ...['#8b5cf6', '#3b82f6', '#10b981', '#f59e0b', '#ef4444'].map((c, i) => ({ label: T(['Violet', 'Blue', 'Green', 'Amber', 'Red'][i]), on: m.color === c, run: () => st.edit({ op: 'update_marker', id: m.id, color: c }) })),
    null, { label: T('Delete marker'), danger: true, run: () => st.edit({ op: 'remove_marker', id: m.id }) }, { label: T('Delete all beat markers'), run: () => st.edit({ op: 'clear_markers', kinds: ['beat', 'downbeat', 'drop', 'section'] }) },
  ])
  const color = (m: any) => m.color || ({ beat: 'var(--fg3)', downbeat: 'var(--info)', drop: '#e145c8', section: 'var(--ok)' } as any)[m.kind] || 'var(--accent2)'
  const label = (c: Clip) => (c.content.type === 'placeholder' ? T('Drop media: {0}', c.content.label) : c.content.type === 'text' ? c.content.text.text.replace(/\s+/g, ' ').trim() || c.name : c.name)
  const toolbar = ['split', 'delete', 'duplicate', 'freeze', 'speed', 'nest', 'marker'] as const, icons: Record<string, string> = { split: 'split', delete: 'trash', duplicate: 'copy', freeze: 'image', speed: 'clock', nest: 'nest', marker: 'marker' }
</script>
<section class="tl" dir="ltr" aria-label={T('Timeline')}>
  <div class="bar2">
    {#each toolbar as a}<button class="ib" onclick={action(a).run} disabled={action(a).when && !action(a).when!()} title={hint(a)} aria-label={hint(a)}><Icon n={icons[a]} /></button>{/each}
    <span class="sep"></span>
    <button class="ib" class:on={S.settings.timeline?.snap} onclick={action('snap').run} title={hint('snap')} aria-label={hint('snap')} aria-pressed={!!S.settings.timeline?.snap}><Icon n="magnet" /></button>
    <button class="ib" class:on={S.settings.timeline?.ripple} onclick={action('ripple').run} title={hint('ripple')} aria-label={hint('ripple')} aria-pressed={!!S.settings.timeline?.ripple}><Icon n="ripple" /></button>
    {#if S.mode !== 'easy'}<button class="btn quiet sm" onclick={addTrack}><Icon n="plus" s={14} />{T('Track')}</button>{/if}
    {#if S.scope}<button class="btn on sm" onclick={() => st.setScope(null)}><Icon n="left" s={14} />{T('Back to main timeline')}</button><span class="mut sm cut">{S.project?.sequences.find((x) => x.id === S.scope)?.name}</span>{/if}
    <span class="end"></span>
    {#if S.sel.length > 1}<span class="mut sm">{T('{0} selected', S.sel.length)}</span>{/if}
    <button class="ib" onclick={() => zoomTo(S.zoom / 1.4)} title={hint('zoom_out')} aria-label={hint('zoom_out')}>−</button>
    <input class="zm" type="range" aria-label={T('Timeline zoom')} min="0" max="100" value={(Math.log(S.zoom / 0.5) / Math.log(4000)) * 100} style:--p="{(Math.log(S.zoom / 0.5) / Math.log(4000)) * 100}%" oninput={(e) => zoomTo(0.5 * 4000 ** (e.currentTarget.valueAsNumber / 100))} />
    <button class="ib" onclick={() => zoomTo(S.zoom * 1.4)} title={hint('zoom_in')} aria-label={hint('zoom_in')}>+</button>
    <button class="btn quiet sm" onclick={fitAll} title={hint('zoom_fit')}>{T('Fit')}</button>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="sc" bind:this={sc} bind:clientWidth={vw} bind:clientHeight={vh} onscroll={() => { sx = sc.scrollLeft; sy = sc.scrollTop }} use:droppable={{ over, drop, out: () => { ghost = null; snapAt = null } }}>
    <div class="in2" style:width="{total + HEAD}px">
      <div class="ruler" onpointerdown={scrub}>
        <div class="corner"></div>
        {#each marks as s (s)}<span class="mk" style:left="{HEAD + s * px}px">{lab(s)}</span>{/each}
        {#if S.settings.timeline?.beats}{#each beats.filter((b) => { const x = X(b.t); return x > sx - 5 && x < sx + vw && (px > 24 || b.downbeat) }) as b}<i class="bt" class:down={b.downbeat} style:left="{HEAD + X(b.t)}px"></i>{/each}{/if}
        {#if S.inOut.a !== null || S.inOut.b !== null}<div class="range" style:left="{HEAD + X(S.inOut.a ?? 0)}px" style:width="{Math.max(1, X((S.inOut.b ?? S.duration) - (S.inOut.a ?? 0)))}px"></div>{/if}
        {#each S.project?.markers ?? [] as m (m.id)}{#if X(m.t) > sx - 20 && X(m.t) < sx + vw}<button class="mark" style:left="{HEAD + X(m.t)}px" style:color={color(m)} title={m.label || T('Marker')} aria-label={m.label || T('Marker')} onpointerdown={(e) => markerDown(e, m)} oncontextmenu={(e) => markerMenu(e, m)}><Icon n="marker" s={13} fill />{#if m.label && px > 10}<em>{m.label}</em>{/if}</button>{/if}{/each}
      </div>
      <div class="rows" onpointerdown={empty}>
        {#each S.viewTracks as t (t.id)}
          <div class="tr" class:off={t.hidden || t.muted} class:lock={t.locked} style:height="{th(t)}px" data-track={t.id}>
            <div class="hd" style:--c="var(--t-{t.kind})" class:sel={S.trackSel === t.id} onpointerdown={(e) => { e.stopPropagation(); S.trackSel = t.id }} oncontextmenu={(e) => trackMenu(e, t)}>
              <span class="cut nm" title={t.name}>{t.name}</span>
              <span class="tb">
                {#if t.kind !== 'audio'}<button class="ib sm" class:bad={t.hidden} onclick={() => upd(t, { hidden: !t.hidden })} title={t.hidden ? T('Show track') : T('Hide track')} aria-label={t.hidden ? T('Show track') : T('Hide track')}><Icon n={t.hidden ? 'noeye' : 'eye'} s={14} /></button>{/if}
                {#if t.kind === 'video' || t.kind === 'audio'}<button class="ib sm" class:bad={t.muted} onclick={() => upd(t, { muted: !t.muted })} title={t.muted ? T('Unmute') : T('Mute')} aria-label={t.muted ? T('Unmute') : T('Mute')}><Icon n={t.muted ? 'mute' : 'sound'} s={14} /></button>{/if}
                {#if S.mode !== 'easy' && (t.kind === 'audio' || t.kind === 'video')}<button class="ib sm" class:on={t.solo} onclick={() => upd(t, { solo: !t.solo })} title={T('Solo')} aria-label={T('Solo')}><Icon n="head" s={14} /></button>{/if}
                <button class="ib sm" class:on={t.locked} onclick={() => upd(t, { locked: !t.locked })} title={t.locked ? T('Unlock track') : T('Lock track')} aria-label={t.locked ? T('Unlock track') : T('Lock track')}><Icon n={t.locked ? 'lock' : 'unlock'} s={14} /></button>
              </span>
              {#if t.kind === 'audio' || t.kind === 'video'}<i class="vu" style:width="{Math.min(1, S.peaks[t.id] ?? 0) * 100}%"></i>{/if}
            </div>
            {#each S.viewTracks.length ? [...t.clips.filter((c) => !mv.has(c.id) || mv.get(c.id)!.track === t.id), ...S.tracks.flatMap((o) => (o.id === t.id ? [] : o.clips.filter((c) => mv.get(c.id)?.track === t.id)))] : [] as c (c.id)}
              {#if vis(c)}
                {@const m = mv.get(c.id)}{@const w = Math.max(3, X(m?.duration ?? c.duration))}{@const left = X(m?.start ?? c.start)}
                <div class="cl" class:sel={S.sel.includes(c.id)} class:moving={!!m} class:slot={c.content.type === 'placeholder'} class:miss={c.content.type === 'media' && S.missing.has(c.content.media_id)} style:--c="var(--t-{t.kind})" style:left="{HEAD + left}px" style:width="{w}px" role="button" tabindex="-1" aria-label={label(c)} title="{label(c)}  {st.timecode(c.duration)}" data-clip={c.id}
                  onpointerdown={(e) => grab(e, c)} ondblclick={() => { if (c.content.type === 'sequence') void st.setScope(c.content.sequence_id); else if (c.content.type === 'text') S.tab = 'text' }} oncontextmenu={(e) => { if (!S.sel.includes(c.id)) st.select(c.id); clipMenu(e, c) }}>
                  {#if w > 10}<ClipArt clip={c} width={w} height={th(t) - 4} from={Math.max(0, sx - left)} view={vw} {px} sound={t.kind === 'audio'} />{/if}
                  {#if w > 26}<span class="ti"><b class="cut">{label(c)}</b>{#if c.speed !== 1 || c.speed_ramp?.length}<u class="num">{c.speed_ramp?.length ? T('Ramp') : c.speed.toFixed(2).replace(/\.?0+$/, '') + '×'}</u>{/if}{#if c.reverse}<u>{T('Reversed')}</u>{/if}{#if c.effects.length && w > 90}<u>{T('{0} fx', c.effects.length)}</u>{/if}</span>{/if}
                  {#if c.transition_in}<button class="tx" style:width="{Math.min(w, X(c.transition_in.duration))}px" title={st.def('transition', c.transition_in.kind)?.name} aria-label={T('Transition')} onclick={(e) => { e.stopPropagation(); st.select(c.id); S.tab = 'clip' }} oncontextmenu={(e) => st.menu(e, [{ label: T('Remove transition'), danger: true, run: () => st.edit({ op: 'set_transition', clip_id: c.id, edge: 'start', transition: null }) }])}></button>{/if}
                  {#if c.transition_out}<button class="tx r" style:width="{Math.min(w, X(c.transition_out.duration))}px" title={st.def('transition', c.transition_out.kind)?.name} aria-label={T('Transition')} onclick={(e) => { e.stopPropagation(); st.select(c.id); S.tab = 'clip' }}></button>{/if}
                  {#if w > 14}<i class="ed" onpointerdown={(e) => trim(e, c, 'start')}></i><i class="ed r" onpointerdown={(e) => trim(e, c, 'end')}></i>{/if}
                  {#if S.sel.includes(c.id) && st.hasSound(c) && w > 60}<i class="fd" style:left="{X(c.audio.fade_in)}px" title={T('Fade in')} onpointerdown={(e) => fade(e, c, 'fade_in')}></i><i class="fd" style:left="{w - X(c.audio.fade_out)}px" title={T('Fade out')} onpointerdown={(e) => fade(e, c, 'fade_out')}></i>{/if}
                  {#if S.sel.includes(c.id)}{#each keyTimes(c) as k (k)}<i class="ky" style:left="{X(k)}px" title={T('Keyframe')} onpointerdown={(e) => dragKey(e, c, k)}></i>{/each}{/if}
                </div>
              {/if}
            {/each}
            {#if ghost?.track === t.id}<div class="gh" style:left="{HEAD + X(ghost.t)}px" style:width="{X(ghost.d)}px"></div>{/if}
          </div>
        {/each}
        {#if ghost && !ghost.track}<div class="tr new" style:height="34px"><div class="hd"><span class="nm mut">{T('New track')}</span></div><div class="gh" style:left="{HEAD + X(ghost.t)}px" style:width="{X(ghost.d)}px"></div></div>{/if}
      </div>
      {#if !S.duration}<div class="hint" style:width="{vw - HEAD}px" style:left="{HEAD}px"><p class="mut">{T('Drag media, titles or overlays here to start.')}</p><button class="btn pri" onclick={() => st.importMedia()}><Icon n="import" />{T('Import media')}</button></div>{/if}
      {#if snapAt !== null}<div class="sn" style:left="{HEAD + X(snapAt)}px"></div>{/if}
      <div class="ph" style:left="{HEAD + X(S.t)}px"><i></i></div>
    </div>
  </div>
  {#if rub}<div class="rb" style:left="{rub.x}px" style:top="{rub.y + 39}px" style:width="{rub.w}px" style:height="{rub.h}px"></div>{/if}
</section>
<style>
  .tl { display: flex; flex-direction: column; height: 100%; min-height: 0; background: var(--s1); position: relative; overflow: hidden }
  .bar2 { display: flex; align-items: center; gap: 2px; padding: 4px 8px; height: 39px; border-bottom: 1px solid var(--line); flex: none } .sep { width: 1px; height: 18px; background: var(--line2); margin: 0 6px } .zm { width: 110px }
  .sc { flex: 1; overflow: auto; min-height: 0; position: relative } .in2 { position: relative; min-height: 100% }
  .ruler { position: sticky; top: 0; height: 30px; background: var(--s2); border-bottom: 1px solid var(--line); z-index: 5; font-size: 11px; color: var(--fg3); font-variant-numeric: tabular-nums }
  .corner { position: sticky; left: 0; width: 148px; height: 29px; background: var(--s2); z-index: 3; border-right: 1px solid var(--line) }
  .mk { position: absolute; top: 0; height: 29px; padding: 1px 0 0 5px; border-left: 1px solid var(--line2); pointer-events: none; white-space: nowrap }
  .bt { position: absolute; bottom: 0; width: 1px; height: 5px; background: var(--fg3); pointer-events: none } .bt.down { height: 9px; width: 2px; background: var(--info) }
  .range { position: absolute; top: 0; height: 4px; background: var(--accent2); pointer-events: none }
  .mark { position: absolute; bottom: 0; translate: -50% 0; height: 14px; display: flex; align-items: center; z-index: 2 } .mark em { position: absolute; left: 14px; font-style: normal; font-size: 11px; background: var(--s2); padding: 0 4px; border-radius: 4px; white-space: nowrap; color: var(--fg2) }
  .tr { position: relative; border-bottom: 1px solid var(--line) } .off .cl { opacity: .4 } .lock .cl { filter: saturate(.35) }
  .hd { position: sticky; left: 0; width: 148px; height: 100%; background: var(--s2); z-index: 4; border-right: 1px solid var(--line); border-left: 3px solid var(--c, transparent); display: flex; flex-direction: column; justify-content: center; padding: 0 4px 0 8px; overflow: hidden } .hd.sel { background: var(--s3) }
  .nm { font-size: 12px } .tb { display: flex } .hd .ib.sm { width: 22px; height: 20px } .hd .bad { color: var(--warn) } .vu { position: absolute; left: 0; bottom: 0; height: 2px; background: var(--ok) }
  .tr[style*='height: 2'] .hd, .tr[style*='height: 3'] .hd { flex-direction: row; align-items: center; justify-content: space-between }
  .cl { position: absolute; top: 2px; bottom: 2px; background: color-mix(in srgb, var(--c) 72%, #000); border-radius: 5px; overflow: hidden; color: #fff; box-shadow: inset 0 0 0 1px #ffffff1f; outline-offset: -2px } .cl:hover { box-shadow: inset 0 0 0 1px #ffffff66 }
  .cl.sel { box-shadow: inset 0 0 0 2px #fff } .cl.moving { opacity: .85; z-index: 3; box-shadow: 0 6px 18px #000a, inset 0 0 0 2px #fff } .slot { background: repeating-linear-gradient(135deg, #ffffff14 0 8px, #ffffff08 8px 16px), var(--s3); border: 1px dashed var(--fg3); color: var(--fg) } .miss { background: repeating-linear-gradient(135deg, #7f1d3a 0 8px, #5b1529 8px 16px) }
  .ti { position: absolute; left: 0; right: 0; top: 0; padding: 1px 7px; display: flex; gap: 6px; align-items: center; font-size: 11px; background: linear-gradient(#000a, #0000); pointer-events: none; height: 20px } .ti b { font-weight: 400 } .ti u { text-decoration: none; background: #0009; padding: 0 5px; border-radius: 4px; white-space: nowrap }
  .slot .ti { background: none } .ed { position: absolute; left: 0; top: 0; bottom: 0; width: 7px; cursor: ew-resize } .ed.r { left: auto; right: 0 } .cl:hover .ed, .cl.sel .ed { background: #ffffffb3; width: 5px }
  .tx { position: absolute; left: 0; top: 0; bottom: 0; background: linear-gradient(to bottom right, #0000 49%, #fff 50%, #ffffff55 51%); border-right: 1px solid #fff9; min-width: 6px } .tx.r { left: auto; right: 0; background: linear-gradient(to top right, #0000 49%, #fff 50%, #ffffff55 51%); border: 0; border-left: 1px solid #fff9 }
  .fd { position: absolute; top: 2px; width: 10px; height: 10px; translate: -50% 0; border-radius: 50%; background: #fff; border: 2px solid #111; cursor: ew-resize } .ky { position: absolute; bottom: 4px; width: 8px; height: 8px; translate: -50% 0; rotate: 45deg; background: #fde68a; border: 1px solid #0009; cursor: ew-resize }
  .gh { position: absolute; top: 2px; bottom: 2px; border: 2px dashed var(--accent2); background: color-mix(in srgb, var(--accent) 25%, transparent); border-radius: 5px; pointer-events: none }
  .ph { position: absolute; top: 0; bottom: 0; width: 1px; background: #ff5c7a; z-index: 5; pointer-events: none; min-height: 100% } .ph i { position: sticky; display: block; top: 15px; width: 13px; height: 13px; translate: -6px 0; background: #ff5c7a; clip-path: polygon(0 0, 100% 0, 100% 55%, 50% 100%, 0 55%) }
  .hd, .corner { z-index: 6 } .sn { position: absolute; top: 30px; bottom: 0; width: 1px; background: #fde68a; z-index: 4; pointer-events: none }
  .rb { position: absolute; border: 1px solid var(--accent2); background: color-mix(in srgb, var(--accent) 18%, transparent); pointer-events: none; z-index: 8 } .hint { position: sticky; display: grid; justify-items: center; gap: 10px; padding: 18px; left: 0 }
</style>
