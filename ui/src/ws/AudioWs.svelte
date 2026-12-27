<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S, end, secs, ticks } from '../lib/store.svelte'
  import { N, T } from '../lib/i18n.svelte'
  import { rpc } from '../lib/rpc'
  import { peaks } from '../lib/peaks'
  import { track } from '../lib/drag.svelte'
  import { TPS, type Beat, type Clip } from '../lib/types'
  import Icon from '../parts/Icon.svelte'
  import Num from '../parts/Num.svelte'
  import Chain from '../parts/Chain.svelte'
  import Section from '../parts/Section.svelte'
  import Thumb from '../parts/Thumb.svelte'
  import Preview from '../parts/Preview.svelte'
  const music = $derived(S.tracks.flatMap((t) => t.clips.filter((c) => st.mediaOf(c)?.has_audio).map((c) => ({ c, t }))))
  let id = $state<string | null>(S.clip?.id ?? null)
  const cur = $derived(music.find((x) => x.c.id === id)?.c ?? music.find((x) => x.t.kind === 'audio')?.c ?? music[0]?.c ?? null)
  const m = $derived(st.mediaOf(cur)), an = $derived(m ? S.project?.beats[m.id] : undefined)
  const finding = $derived(S.jobs.find((j) => j.kind === 'beats' && j.state === 'running' && j.detail?.media_id === m?.id))
  let bpm = $state(120)
  $effect(() => { if (an) bpm = +an.bpm.toFixed(2) })
  const regrid = (b: number, first = an!.beats[0]?.t ?? 0) => st.attempt(async () => { await rpc('beat_correct', { media_id: m!.id, bpm: b, first: Math.max(0, Math.round(first)) }); await st.reload() })
  const setBeats = (beats: Beat[]) => st.attempt(async () => { await rpc('beat_set', { media_id: m!.id, beats }); await st.reload() })
  let taps: number[] = []
  function tap() { const n = performance.now(); if (taps.length && n - taps[taps.length - 1] > 2500) taps = []; taps.push(n); if (taps.length >= 4) bpm = +((60000 * (taps.length - 1)) / (n - taps[0])).toFixed(1) }

  // ---- waveform with editable beats ----
  let cv = $state<HTMLCanvasElement>(), w = $state(900), z = $state(1), off = $state(0), pk = $state.raw<Int8Array | null>(null), moving = $state<{ i: number; t: number } | null>(null)
  const H = 150, len = $derived(m?.duration ?? 1), span = $derived(len / z), X = (t: number) => ((t - off) / span) * w, Tm = (x: number) => off + (x / w) * span
  $effect(() => { pk = null; off = 0; z = 1; const x = m; if (x) { let live = true; peaks(x.id).then((p) => live && (pk = p)).catch(() => {}); return () => (live = false) } })
  $effect(() => {
    if (!cv || !pk) return
    const d = devicePixelRatio || 1, css = getComputedStyle(document.documentElement), col = (n: string) => css.getPropertyValue(n)
    cv.width = w * d; cv.height = H * d
    const g = cv.getContext('2d')!
    g.scale(d, d)
    for (const s of an?.sections ?? []) { g.fillStyle = col('--accent'); g.globalAlpha = 0.06 + s.energy * 0.22; g.fillRect(X(s.start), 0, X(s.end) - X(s.start) - 1, H) }
    g.globalAlpha = 1; g.fillStyle = col('--fg2')
    for (let x = 0; x < w; x++) { const a = Math.max(0, Math.floor((Tm(x) / TPS) * 100)), b = Math.min(pk.length / 2 - 1, Math.max(a, Math.floor((Tm(x + 1) / TPS) * 100))); let lo = 0, hi = 0; for (let i = a; i <= b; i++) { lo = Math.min(lo, pk[i * 2]); hi = Math.max(hi, pk[i * 2 + 1]) } g.fillRect(x, H / 2 - (hi / 127) * (H / 2 - 16), 1, Math.max(1, ((hi - lo) / 127) * (H / 2 - 16))) }
    if (cur) { g.fillStyle = '#ff5c7a'; const o = S.t - cur.start; if (o >= 0 && o < cur.duration && !cur.speed_ramp?.length) g.fillRect(X(cur.source_in + o * cur.speed), 0, 1.5, H) }
  })
  const shown = $derived((an?.beats ?? []).map((b, i) => ({ b, i })).filter(({ b }) => { const x = X(b.t); return x >= -4 && x <= w + 4 }))
  function wheel(e: WheelEvent) { e.preventDefault(); const x = e.offsetX, t = Tm(x); if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) off = st.clamp(off + ((e.deltaX || e.deltaY) / w) * span, 0, len - span); else { z = st.clamp(z * Math.exp(-e.deltaY * 0.002), 1, Math.max(1, secs(len) / 2)); off = st.clamp(t - (x / w) * (len / z), 0, len - len / z) } }
  const nowheel = (el: HTMLElement) => { el.addEventListener('wheel', wheel, { passive: false }) }
  function dragBeat(e: PointerEvent, i: number) { if (e.button) return; e.stopPropagation(); const t0 = an!.beats[i].t; track(e, (dx) => (moving = { i, t: st.clamp(t0 + (dx / w) * span, 0, len) }), (mv) => { if (mv && moving) void setBeats(an!.beats.map((b, j) => (j === i ? { ...b, t: Math.round(moving!.t) } : b))); else if (cur) st.seek(cur.start + (t0 - cur.source_in) / cur.speed); moving = null }) }
  function addBeat(e: MouseEvent) { if (an) void setBeats([...an.beats, { t: Math.round(Tm(e.offsetX)), strength: 1, downbeat: false, strong: true }]) }
  function wave(e: PointerEvent) { if (cur && !e.button) st.seek(cur.start + (Tm(e.offsetX) - cur.source_in) / cur.speed) }
  const beatMenu = (e: MouseEvent, i: number) => st.menu(e, [{ label: T('This is the first beat of a bar'), run: () => setBeats(an!.beats.map((b, j) => ({ ...b, downbeat: (j - i) % 4 === 0 }))) }, { label: T('Start the beat grid here'), run: () => regrid(an!.bpm, an!.beats[i].t) }, { label: T('Strong beat'), on: an!.beats[i].strong, run: () => setBeats(an!.beats.map((b, j) => (j === i ? { ...b, strong: !b.strong } : b))) }, { label: T('Delete beat'), danger: true, run: () => setBeats(an!.beats.filter((_, j) => j !== i)) }])

  // ---- AI Beat Edit ----
  const PAT = [['every_beat', 'Every beat'], ['every_2', 'Every 2 beats'], ['every_4', 'Every 4 beats'], ['strong', 'Strong beats'], ['drops', 'Drops only'], ['music_video', 'Music video'], ['cinematic', 'Cinematic'], ['aggressive', 'Aggressive'], ['random', 'Varied'], ['custom', 'Custom']]
  const ACT = [['zoom_punch', 'Zoom punch'], ['camera_shake', 'Camera shake'], ['flash', 'Flash'], ['glitch', 'Glitch'], ['transitions', 'Transitions'], ['speed_ramp', 'Speed ramps'], ['color', 'Colour changes'], ['overlay', 'Overlays'], ['text', 'Beat words']]
  let o = $state({ pattern: 'music_video', interval: 3, actions: ['zoom_punch', 'transitions'], intensity: 0.6, seed: 1, markers: true, source: 'media' as 'media' | 'clips', media: [] as string[] })
  const footage = $derived((S.project?.media ?? []).filter((x) => x.kind !== 'audio'))
  let seeded = ''
  $effect(() => { const p = S.project?.id ?? ''; if (p !== seeded && footage.length) { seeded = p; o.media = footage.map((x) => x.id) } })
  const cuts = $derived(S.selected.filter((c) => st.visual(c)))
  let notes = $state.raw<string[] | null>(null), working = $state(false)
  const options = () => ({ music_clip: cur!.id, media_ids: o.source === 'media' ? o.media : [], clip_ids: o.source === 'clips' ? cuts.map((c) => c.id) : [], pattern: o.pattern, interval: o.interval, actions: o.actions, intensity: o.intensity, seed: o.seed, markers: o.markers, range: S.inOut.a !== null && S.inOut.b !== null ? [S.inOut.a, S.inOut.b] : null })
  async function plan() { working = true; notes = null; const r = await st.attempt(() => rpc('beat_plan', { options: options() })); working = false; if (r) notes = r.notes }
  const flip = (a: string) => (o.actions = o.actions.includes(a) ? o.actions.filter((x) => x !== a) : [...o.actions, a])
  let tab = $state<'beat' | 'mix' | 'clip'>('beat')
</script>
<div class="g">
  <div class="main scroll">
    <div class="row wrap"><h1>{T('Audio Studio')}</h1><span class="grow"></span>
      {#if music.length}<select class="in" style="width:auto;max-width:280px" aria-label={T('Music clip')} value={cur?.id} onchange={(e) => { id = e.currentTarget.value; S.sel = [id] }}>{#each music as x}<option value={x.c.id}>{x.c.name}</option>{/each}</select>{/if}</div>
    {#if !cur || !m}<div class="empty"><Icon n="music" s={30} /><p>{T('Put a song or a clip with sound on the timeline to work with it here.')}</p><button class="btn pri" onclick={() => st.importMedia(undefined, { track: null, t: 0 })}>{T('Import sound')}</button></div>
    {:else}
      <div class="wv card" bind:clientWidth={w} dir="ltr" use:nowheel role="group" aria-label={T('Waveform')}>
        <canvas bind:this={cv} style:width="{w}px" style:height="{H}px" onpointerdown={wave} ondblclick={addBeat}></canvas>
        {#if !pk}<div class="over">{T('Reading the sound…')}</div>{/if}
        {#if z * 700 > shown.length || shown.length < 260}{#each shown as { b, i } (i)}<button class="b" class:down={b.downbeat} class:strong={b.strong} style:left="{X(moving?.i === i ? moving.t : b.t)}px" aria-label="{T('Beat')} {i + 1}" onpointerdown={(e) => dragBeat(e, i)} oncontextmenu={(e) => beatMenu(e, i)}></button>{/each}{/if}
        {#each an?.drops ?? [] as d}<span class="drop" style:left="{X(d)}px">{T('Drop')}</span>{/each}
      </div>
      <div class="row wrap">
        {#if finding}<span class="row"><span class="bar wait" style="width:120px"><i></i></span>{T('Listening for beats…')}</span>
        {:else if !an}<button class="btn pri" onclick={() => st.attempt(() => rpc('beat_analyze', { media_id: m.id }))}><Icon n="beat" />{T('Find beats')}</button><span class="mut">{T('Finds tempo, beats, sections and drops in this song.')}</span>
        {:else}
          <span class="bpm num">{an.bpm.toFixed(1)}</span><span class="mut">BPM</span>
          <span class="chip {an.manual || an.confidence >= 0.7 ? 'ok' : 'warn'}">{an.manual ? T('Corrected by you') : an.confidence >= 0.7 ? T('Confident') : an.confidence >= 0.4 ? T('Fairly sure') : T('Unsure, please check')}</span>
          <label class="row sm">{T('Correct BPM')}<input class="in num" style="width:84px" type="number" min="30" max="300" step="0.1" bind:value={bpm} onkeydown={(e) => e.key === 'Enter' && regrid(bpm)} /></label><button class="btn" disabled={Math.abs(bpm - an.bpm) < 0.01} onclick={() => regrid(bpm)}>{T('Apply')}</button>
          <button class="btn" onclick={tap}>{T('Tap')}</button><button class="btn" onclick={() => regrid(an.bpm / 2)}>½</button><button class="btn" onclick={() => regrid(an.bpm * 2)}>2×</button>
          {#each an.alternatives.filter((x) => Math.abs(x - an.bpm) > 1).slice(0, 2) as x}<button class="chip num" onclick={() => regrid(x)}>{x.toFixed(1)}?</button>{/each}
          <button class="btn quiet" onclick={() => st.attempt(async () => { await rpc('beat_markers', { clip_id: cur.id }); await st.reload(); st.toast(T('Beat markers added to the timeline'), 'ok') })}>{T('Add as timeline markers')}</button><button class="btn quiet" onclick={() => st.attempt(() => rpc('beat_analyze', { media_id: m.id }))}>{T('Detect again')}</button>{/if}
      </div>
      {#if an && !an.manual && an.confidence < 0.4}<p class="warnp"><Icon n="warn" />{T('This song has no clear steady beat, so cuts may land off the music. Tap the tempo or type the BPM if you know it.')}</p>{/if}
      {#if an}<p class="dim sm">{T('Scroll to zoom. Drag a beat to move it, double-click to add one, right-click for more.')}</p>{/if}
      <div class="pv"><Preview handles={false} /></div>
    {/if}
  </div>
  <aside class="scroll"><div class="seg" style="margin:12px;display:flex">{#each [['beat', 'AI Beat Edit'], ['clip', 'Clip sound'], ['mix', 'Mixer']] as const as [k, l]}<button class="grow" class:on={tab === k} onclick={() => (tab = k)}>{T(l)}</button>{/each}</div>
    {#if tab === 'beat'}
      <div class="pad col">
        <div><h3>{T('Cut between')}</h3><div class="seg" style="margin-top:6px"><button class:on={o.source === 'media'} onclick={() => (o.source = 'media')}>{T('Media in the project')}</button><button class:on={o.source === 'clips'} onclick={() => (o.source = 'clips')}>{T('Selected clips')}</button></div></div>
        {#if o.source === 'media'}<div class="ms">{#each footage as f (f.id)}<button class:on={o.media.includes(f.id)} aria-pressed={o.media.includes(f.id)} title={f.name} onclick={() => (o.media = o.media.includes(f.id) ? o.media.filter((x) => x !== f.id) : [...o.media, f.id])}><Thumb cmd="strip" args={{ id: f.id, h: 72 }} n={1} alt={f.name} /></button>{:else}<p class="mut sm" style="grid-column:1/-1">{T('Import some video or pictures first.')}</p>{/each}</div>
        {:else}<p class="mut sm">{cuts.length ? T('{0} selected clips will be cut in place.', cuts.length) : T('Select clips on the timeline in the Edit workspace.')}</p>{/if}
        <div><h3>{T('Pattern')}</h3><div class="row wrap" style="gap:5px;margin-top:6px">{#each PAT as [k, l]}<button class="chip" class:on={o.pattern === k} aria-pressed={o.pattern === k} onclick={() => (o.pattern = k)}>{T(l)}</button>{/each}</div>{#if o.pattern === 'custom'}<Num label={T('Beats per cut')} value={o.interval} min={1} max={64} soft={[1, 16]} step={1} oninput={(v) => (o.interval = Math.round(v))} />{/if}</div>
        <div><h3>{T('On each cut')}</h3><div class="row wrap" style="gap:5px;margin-top:6px">{#each ACT as [k, l]}<button class="chip" class:on={o.actions.includes(k)} aria-pressed={o.actions.includes(k)} onclick={() => flip(k)}>{T(l)}</button>{/each}</div></div>
        <Num label={T('Strength')} value={o.intensity} min={0} max={1} scale={100} unit="%" def={0.6} oninput={(v) => (o.intensity = v)} />
        <label class="check sm"><input type="checkbox" bind:checked={o.markers} />{T('Add beat markers too')}</label>
        <button class="btn pri big" disabled={!an || working || (o.source === 'media' ? !o.media.length : !cuts.length)} onclick={plan}><Icon n="ai" />{working ? T('Working…') : T('Preview edit')}</button>
        {#if !an && cur}<p class="mut sm">{T('Find the beats of this song first.')}</p>{/if}
        {#if notes}<div class="card" style="padding:10px 12px"><ul class="sm">{#each notes as n}<li>{T(n)}</li>{/each}</ul><button class="btn sm" style="margin-top:8px" onclick={() => { o.seed++; void plan() }}>{T('Try another version')}</button></div>{/if}
        <div class="row wrap">{#each S.presets.filter((p) => p.kind === 'beat') as p}<button class="chip" onclick={() => (o = { ...o, ...Object.fromEntries(['pattern', 'interval', 'actions', 'intensity', 'markers'].map((k) => [k, p.data[k]])) } as any)}>{p.name}</button>{/each}<button class="btn quiet sm" onclick={() => st.savePreset('beat', { pattern: o.pattern, interval: o.interval, actions: $state.snapshot(o.actions), intensity: o.intensity, markers: o.markers })}>{T('Save as preset')}</button></div>
        <p class="dim sm">{T('Runs on your computer. Nothing is uploaded. The result is made of ordinary clips, effects and transitions.')}</p></div>
    {:else if tab === 'clip'}{#if cur}<div class="pad col">
        <Num label={T('Volume')} value={cur.audio.volume} min={-60} max={24} soft={[-40, 12]} unit="dB" def={0} oninput={(v) => st.patchClip(cur, { audio: { volume: v } }, 'Volume', 'vol')} onend={st.seal} />
        <Num label={T('Lower by')} value={cur.audio.duck} min={0} max={36} unit="dB" def={0} oninput={(v) => st.patchClip(cur, { audio: { duck: v } }, 'Ducking', 'dk')} onend={st.seal} /><p class="dim sm">{T('This clip gets quieter while other clips are speaking or playing.')}</p>
        <h3>{T('Processors')}</h3><Chain chain={cur.audio.chain} onchange={(ch) => st.patchClip(cur, { audio: { chain: ch } }, 'Sound processing', 'chain')} onend={st.seal} /></div>{/if}
    {:else}<div class="mix"><div class="st"><b>{T('Master')}</b><Num label={T('Volume')} value={S.project!.master_volume} min={-60} max={24} soft={[-40, 12]} unit="dB" def={0} oninput={(v) => st.live('mv', { op: 'set_master', volume: v }, 'Master volume')} onend={st.seal} /><div class="bar"><i style:width="{Math.min(1, S.master) * 100}%" style:background={S.master > 0.98 ? 'var(--bad)' : 'var(--ok)'}></i></div></div>
        {#each S.tracks.filter((t) => t.kind === 'audio' || t.kind === 'video') as t (t.id)}<div class="st"><div class="row"><b class="cut grow">{t.name}</b><button class="ib sm" class:on={t.solo} aria-pressed={t.solo} title={T('Solo')} aria-label={T('Solo')} onclick={() => st.edit({ op: 'update_track', id: t.id, patch: { solo: !t.solo } })}><Icon n="head" s={14} /></button><button class="ib sm" aria-pressed={t.muted} title={t.muted ? T('Unmute') : T('Mute')} aria-label={t.muted ? T('Unmute') : T('Mute')} onclick={() => st.edit({ op: 'update_track', id: t.id, patch: { muted: !t.muted } })}><Icon n={t.muted ? 'mute' : 'sound'} s={14} /></button></div>
          <Num label={T('Volume')} value={t.volume} min={-60} max={24} soft={[-40, 12]} unit="dB" def={0} oninput={(v) => st.live('tv' + t.id, { op: 'update_track', id: t.id, patch: { volume: v } }, 'Track volume')} onend={st.seal} /><div class="bar"><i style:width="{Math.min(1, S.peaks[t.id] ?? 0) * 100}%" style:background="var(--ok)"></i></div></div>{/each}</div>
      <Section title={T('Master processors')}><Chain chain={S.project!.master_chain} onchange={(c) => st.live('mc', { op: 'set_master', chain: c }, 'Master processing')} onend={st.seal} /></Section>{/if}</aside>
</div>
<style>.g { height: 100%; display: grid; grid-template-columns: minmax(0, 1fr) 360px } .main { padding: 18px 22px; display: flex; flex-direction: column; gap: 12px } aside { background: var(--s1); border-inline-start: 1px solid var(--line) } .pad { padding: 4px 14px 20px } .col { gap: 14px }
  .wv { position: relative; overflow: hidden; flex: none; border-radius: 10px } canvas { display: block } .over { position: absolute; inset: 0; display: grid; place-items: center; color: var(--fg2) } .b { position: absolute; bottom: 0; width: 9px; height: 22px; translate: -50% 0; cursor: ew-resize } .b::after { content: ''; position: absolute; left: 4px; bottom: 0; width: 1px; height: 100%; background: var(--fg3) } .b.strong::after { background: var(--accent2); width: 2px } .b.down { height: 40px } .b.down::after { background: var(--info); width: 2px } .drop { position: absolute; top: 3px; translate: -50% 0; background: #c026a3; color: #fff; font-size: 11px; border-radius: 4px; padding: 0 6px; pointer-events: none }
  .bpm { font-size: 26px; font-weight: 600 } .warnp { display: flex; gap: 8px; color: var(--warn) } .pv { flex: 1; min-height: 220px; border: 1px solid var(--line); border-radius: 10px; overflow: hidden } .ms { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; max-height: 170px; overflow: auto } .ms button { border-radius: 6px; overflow: hidden; opacity: .45; outline: 1px solid var(--line); outline-offset: -1px } .ms .on { opacity: 1; outline: 2px solid var(--accent2); outline-offset: -2px }
  .mix { padding: 0 14px 10px; display: grid; gap: 8px } .st { background: var(--s2); border: 1px solid var(--line); border-radius: 9px; padding: 8px 10px; display: grid; gap: 4px } .st .bar i { transition: width .09s linear } ul { padding-inline-start: 18px }</style>
