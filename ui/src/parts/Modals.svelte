<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S, secs } from '../lib/store.svelte'
  import { N, T, date } from '../lib/i18n.svelte'
  import { ACTIONS, conflicts, combo, keyOf, keyText } from '../lib/actions.svelte'
  import { rpc } from '../lib/rpc'
  import { track } from '../lib/drag.svelte'
  import Icon from './Icon.svelte'
  import TemplateGrid from './TemplateGrid.svelte'
  import Help from './Help.svelte'
  const SIZES = [['16:9 4K', 3840, 2160], ['16:9 1440p', 2560, 1440], ['16:9 1080p', 1920, 1080], ['16:9 720p', 1280, 720], ['480p', 854, 480], ['9:16 1080p', 1080, 1920], ['9:16 720p', 720, 1280], ['1:1', 1080, 1080], ['4:5', 1080, 1350], ['21:9', 2560, 1080]] as const
  const RATES = [[24, 1], [24000, 1001], [25, 1], [30, 1], [30000, 1001], [50, 1], [60, 1], [60000, 1001], [120, 1]]
  const isNew = S.modal === 'new', from = isNew ? S.settings.defaults : S.project?.settings
  let name = $state(isNew ? T('Untitled') : (S.project?.name ?? '')), w = $state(from?.width ?? 1920), h = $state(from?.height ?? 1080), fps = $state(`${from?.fps.num ?? 30}/${from?.fps.den ?? 1}`), rate = $state(from?.sample_rate ?? 48000), bg = $state(from?.background ?? '#000000')
  const settings = () => { const [num, den] = fps.split('/').map(Number); return { width: Math.round(w / 2) * 2, height: Math.round(h / 2) * 2, fps: { num, den }, sample_rate: rate, background: bg } }
  const bad = $derived(!(w >= 16 && w <= 8192 && h >= 16 && h <= 8192))
  async function make() { const imp = S.modalData?.import; S.modalData = null; await st.create(name.trim() || T('Untitled'), settings()); if (imp && S.doc) await st.importMedia(imp) }
  async function apply() { await st.edit([{ op: 'set_settings', patch: settings() }, ...(name.trim() && name !== S.project!.name ? [{ op: 'rename', name: name.trim() }] : [])], 'Project settings'); S.modal = null }
  // shortcuts
  let sq = $state(''), rec = $state<string | null>(null), backups = $state.raw<any[] | null>(null)
  function record(e: KeyboardEvent, id: string) { e.preventDefault(); e.stopPropagation(); if (e.key === 'Escape') { rec = null; return } const k = combo(e); if (!k) return; const c = conflicts(id, k); if (c.length) st.toast(T('{0} is already used for “{1}”.', k, T(c[0].label)), 'warning'); else { void st.set({ shortcuts: { [id]: k } }); rec = null } }
  $effect(() => { if (S.modal === 'backups' && S.doc?.path) rpc('backups', { path: S.doc.path }).then((b) => (backups = b)) })
  // speed ramp
  let pts = $state<{ at: number; speed: number }[]>(S.clip?.speed_ramp?.length ? S.clip.speed_ramp.map((p) => ({ ...p })) : [{ at: 0, speed: 1 }, { at: 1, speed: 1 }]), gw = $state(500), pick = $state(0)
  const GH = 190, L = (v: number) => (Math.log2(v) + 3.5) / 7, Y = (v: number) => GH - L(v) * GH
  function dragPt(e: PointerEvent, i: number) { pick = i; const o = { ...pts[i] }; track(e, (dx, dy) => { pts[i] = { at: i === 0 ? 0 : i === pts.length - 1 ? 1 : st.clamp(o.at + dx / gw, pts[i - 1].at + 0.01, pts[i + 1].at - 0.01), speed: +st.clamp(2 ** (Math.log2(o.speed) - (dy / GH) * 7), 0.1, 10).toFixed(2) } }) }
  function addPt() { let g = 0; for (let i = 1; i < pts.length - 1; i++) if (pts[i + 1].at - pts[i].at > pts[g + 1].at - pts[g].at) g = i; pts.splice(g + 1, 0, { at: (pts[g].at + pts[g + 1].at) / 2, speed: +((pts[g].speed + pts[g + 1].speed) / 2).toFixed(2) }); pick = g + 1 }
  const mean = $derived(pts.slice(1).reduce((a, p, i) => a + ((p.at - pts[i].at) * (p.speed + pts[i].speed)) / 2, 0))
  async function ramp(p: any[]) { if (S.clip) await st.edit({ op: 'set_speed_ramp', id: S.clip.id, points: p }, 'Speed ramp'); S.modal = null }
  // tour
  let step = $state(0)
  const TOUR = [['ai', 'Welcome to MonsterFX', 'Edit video with effects, moving titles in Arabic and English, sound tools and an AI assistant. Your files are never changed: every edit can be undone.'], ['import', 'Bring in your media', 'Create a project, then drop video, music and pictures anywhere in the window. Drag them from the Media panel to the timeline.'], ['wand', 'Make it yours', 'Hover any effect, overlay or title to see it move. Click to use it on the selected clip, then fine-tune it on the right.'], ['beat', 'Cut to the beat', 'AI Beat Edit finds the beats in your song and proposes cuts. You see the result first and decide whether to keep it.'], ['export', 'Export', 'Press Ctrl+E, choose where the video goes, and export. There is no watermark and no time limit.']]
  const done = () => { S.modal = null; void st.set({ welcome: { tour: true } }) }
</script>
{#snippet head(t: string)}<header class="row"><h2 class="grow">{t}</h2><button class="ib" aria-label={T('Close')} onclick={() => { S.modalData = null; S.modal = null }}><Icon n="x" /></button></header>{/snippet}
{#if S.modal === 'new' || S.modal === 'project'}
  {@render head(isNew ? T('New project') : T('Project settings'))}
  <form class="body scroll" onsubmit={(e) => { e.preventDefault(); void (isNew ? make() : apply()) }}>
    <div class="fields"><label for="pn">{T('Name')}</label><input id="pn" class="in" bind:value={name} data-first />
      <span>{T('Frame')}</span><div class="sizes">{#each SIZES as [n, a, b]}<button type="button" class:on={w === a && h === b} onclick={() => { w = a; h = b }}><i style:aspect-ratio="{a}/{b}" style:height="{a >= b ? 18 * (b / a) * 1.6 : 28}px"></i><span class="num">{n}</span></button>{/each}</div>
      <span>{T('Custom size')}</span><div class="row"><input class="in num" type="number" min="16" max="8192" aria-label={T('Width')} bind:value={w} />×<input class="in num" type="number" min="16" max="8192" aria-label={T('Height')} bind:value={h} /></div>
      <label for="pf">{T('Frame rate')}</label><select id="pf" class="in" bind:value={fps}>{#each RATES as [n, d]}<option value="{n}/{d}">{+(n / d).toFixed(3)} fps</option>{/each}</select>
      {#if S.mode !== 'easy'}<label for="ps">{T('Sound rate')}</label><select id="ps" class="in" bind:value={rate}><option value={44100}>44.1 kHz</option><option value={48000}>48 kHz</option></select><label for="pb">{T('Background')}</label><input id="pb" type="color" bind:value={bg} />{/if}</div>
    {#if !isNew && S.duration}<p class="mut sm">{T('Clips keep their time positions when you change the frame rate.')}</p>{/if}
    {#if bad}<p style="color:var(--bad)">{T('Use a size between 16 and 8192 pixels.')}</p>{/if}
    <div class="row foot">{#if isNew}<button type="button" class="btn quiet" onclick={() => { S.modal = null; S.ws = 'templates' }}>{T('Start from a template')}</button>{:else if S.doc?.path}<button type="button" class="btn quiet" onclick={() => (S.modal = 'backups')}>{T('Earlier versions')}</button>{/if}<button class="btn pri big end" disabled={bad}>{isNew ? T('Create') : T('Apply')}</button></div>
  </form>
{:else if S.modal === 'backups'}{@render head(T('Earlier versions'))}
  <div class="body scroll"><p class="mut">{T('MonsterFX keeps a copy each time you save over a project. Opening one does not replace the saved file until you save.')}</p>{#each backups ?? [] as b}<div class="line row"><Icon n="clock" /><span class="grow">{date(b.at)}</span><span class="dim sm num">{st.bytes(b.bytes)}</span><button class="btn" onclick={() => st.openBackup(b.file, S.doc!.path!)}>{T('Open')}</button></div>{:else}<p class="dim">{backups ? T('No earlier versions yet.') : T('Loading…')}</p>{/each}</div>
{:else if S.modal === 'recovery'}{@render head(T('Unsaved work was recovered'))}
  <div class="body scroll"><p class="mut">{T('MonsterFX did not close normally last time. These projects have changes that were not saved.')}</p>{#each S.recovery as r}<div class="line row"><Icon n="film" /><div class="grow"><b>{r.name ?? r.meta?.name}</b><div class="dim sm">{date(r.at)}</div></div><button class="btn quiet" onclick={async () => { S.recovery = await rpc('recovery_discard', { id: r.id }); if (!S.recovery.length) S.modal = null }}>{T('Discard')}</button><button class="btn pri" onclick={() => { S.modal = null; void st.recover(r.id) }}>{T('Restore')}</button></div>{/each}</div>
{:else if S.modal === 'shortcuts'}{@render head(T('Keyboard shortcuts'))}
  <div class="body scroll keys"><input class="in" type="search" placeholder={T('Search')} aria-label={T('Search')} bind:value={sq} /><p class="mut sm">{T('Click a shortcut to change it. Press Escape to stop.')}</p>
    {#each [...new Set(ACTIONS.map((a) => a.group))] as g}{@const l = ACTIONS.filter((a) => a.group === g && (!sq || (T(a.label) + a.label + keyOf(a)).toLowerCase().includes(sq.toLowerCase())))}{#if l.length}<h3>{T(g)}</h3><div class="kg">{#each l as a}<div class="row"><span class="grow">{T(a.label)}</span>{#if S.settings.shortcuts?.[a.id] !== undefined}<button class="ib sm" title={T('Reset')} aria-label={T('Reset')} onclick={() => { const { [a.id]: _, ...rest } = S.settings.shortcuts; void rpc('settings_replace', { section: 'shortcuts', value: rest }) }}><Icon n="reset" s={13} /></button>{/if}<button class="kbd" class:rec={rec === a.id} aria-label={T('Change shortcut for {0}', T(a.label))} onclick={() => (rec = a.id)} onkeydown={(e) => rec === a.id && record(e, a.id)} onblur={() => rec === a.id && (rec = null)}>{rec === a.id ? T('Press keys…') : keyText(keyOf(a)) || T('None')}</button></div>{/each}</div>{/if}{/each}</div>
{:else if S.modal === 'speed'}{@render head(T('Speed ramp'))}
  <div class="body scroll">{#if S.clip}<p class="mut">{T('Drag the points: up is faster, down is slower. The clip keeps its place on the timeline.')}</p>
    <div bind:clientWidth={gw} dir="ltr"><svg width={gw} height={GH} class="ramp">{#each [0.125, 0.25, 0.5, 1, 2, 4, 8] as v}<line x1="0" x2={gw} y1={Y(v)} y2={Y(v)} stroke="var(--line2)" stroke-width={v === 1 ? 1.5 : 0.6} /><text x="4" y={Y(v) - 3} fill="var(--fg3)" font-size="10">{v}×</text>{/each}
      <polyline points={pts.map((p) => `${p.at * gw},${Y(p.speed)}`).join(' ')} fill="none" stroke="var(--accent2)" stroke-width="2.5" />
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      {#each pts as p, i}<circle cx={p.at * gw} cy={Y(p.speed)} r="8" fill={i === pick ? '#fff' : 'var(--accent)'} stroke="#fff" stroke-width="2" onpointerdown={(e) => dragPt(e, i)} />{/each}</svg></div>
    <div class="row wrap"><button class="btn" onclick={addPt} disabled={pts.length > 11}><Icon n="plus" />{T('Add point')}</button><button class="btn" disabled={pick === 0 || pick >= pts.length - 1} onclick={() => { pts.splice(pick, 1); pick = 0 }}>{T('Remove point')}</button><label class="row">{T('Speed here')}<input class="in num" style="width:84px" type="number" min="0.1" max="10" step="0.1" value={pts[pick]?.speed} onchange={(e) => (pts[pick].speed = st.clamp(e.currentTarget.valueAsNumber || 1, 0.1, 10))} /></label><span class="end mut sm">{T('Uses {0} s of footage', (secs(S.clip.duration) * mean * S.clip.speed).toFixed(1))}</span></div>
    <h3>{T('Presets')}</h3><div class="row wrap">{#each S.boot.speed_ramps as [n, p]}<button class="chip" onclick={() => { pts = p.map((x: any) => ({ ...x })); pick = 0 }}>{N(n)}</button>{/each}{#each S.presets.filter((p) => p.kind === 'speed') as p}<button class="chip" onclick={() => { pts = p.data.map((x: any) => ({ ...x })); pick = 0 }}>{p.name}</button>{/each}<button class="chip" onclick={() => st.savePreset('speed', $state.snapshot(pts))}>+ {T('Save as preset')}</button></div>
    <div class="row foot"><button class="btn quiet" onclick={() => ramp([])} disabled={!S.clip.speed_ramp?.length}>{T('Remove ramp')}</button><button class="btn pri big end" onclick={() => ramp($state.snapshot(pts))}>{T('Apply')}</button></div>{:else}<p>{T('Select a clip first, or move the playhead over one.')}</p>{/if}</div>
{:else if S.modal === 'help'}{@render head(T('Help and guides'))}<Help />
{:else if S.modal === 'tour'}{@const [ic, t, x] = TOUR[step]}
  <div class="tour"><div class="ti">{#if step === 0}<img src="./logo.svg" alt="" width="84" height="84" />{:else}<Icon n={ic} s={46} />{/if}</div><h1>{T(t)}</h1><p class="mut">{T(x)}</p>
    {#if step === 0}<div class="seg">{#each [['en', 'English'], ['ar', 'العربية']] as [l, n]}<button class:on={S.settings.language === l} onclick={() => st.set({ language: l })}>{n}</button>{/each}</div>
    {:else if step === 2}<div class="modes">{#each [['easy', 'Easy', 'The essentials, with fewer controls'], ['creator', 'Creator', 'Everything for social and music videos'], ['professional', 'Professional', 'All panels, metadata and exact values']] as [m, l, d]}<button class="card" class:on={S.mode === m} onclick={() => st.set({ mode: m })}><b>{T(l)}</b><span class="mut sm">{T(d)}</span></button>{/each}</div>{/if}
    <div class="row foot"><button class="btn quiet" onclick={done}>{T('Skip')}</button><span class="dots end">{#each TOUR as _, i}<i class:on={i === step}></i>{/each}</span><button class="btn pri big end" data-first onclick={() => (step < TOUR.length - 1 ? step++ : done())}>{step < TOUR.length - 1 ? T('Next') : T('Start editing')}</button></div></div>
{/if}
<style>
  header { padding: 12px 12px 10px 20px; border-bottom: 1px solid var(--line) } :global([dir='rtl']) header { padding: 12px 20px 10px 12px } .body { padding: 18px 20px; width: min(680px, 92vw); display: flex; flex-direction: column; gap: 14px } .foot { padding-top: 6px } .line { padding: 9px 0; border-bottom: 1px solid var(--line) }
  .sizes { display: grid; grid-template-columns: repeat(5, 1fr); gap: 6px } .sizes button { display: grid; justify-items: center; align-content: end; gap: 5px; height: 62px; padding: 6px 2px; border-radius: 8px; background: var(--s2); border: 1px solid var(--line); font-size: 11px } .sizes i { border: 1.5px solid var(--fg3); border-radius: 2px; max-width: 46px } .sizes .on { border-color: var(--accent2); background: color-mix(in srgb, var(--accent) 18%, var(--s2)) }
  .kg { display: grid; grid-template-columns: 1fr 1fr; gap: 4px 28px } .keys { width: min(820px, 92vw) } button.kbd:hover { color: var(--fg); border-color: var(--accent2) } .rec { background: var(--accent); color: #fff } .ramp { background: var(--bg); border-radius: 8px; display: block } circle { cursor: grab }
  .tour { width: min(560px, 92vw); padding: 34px 36px 24px; display: grid; justify-items: center; gap: 12px; text-align: center } .tour .ti { height: 90px; display: grid; place-items: center; color: var(--accent2) } .tour p { max-width: 44ch; min-height: 60px } .tour .foot { width: 100%; margin-top: 14px } .modes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; width: 100% } .modes button { padding: 10px; display: grid; gap: 3px; text-align: start } .modes .on { border-color: var(--accent2) } .dots { display: flex; gap: 6px } .dots i { width: 7px; height: 7px; border-radius: 50%; background: var(--s4) } .dots .on { background: var(--accent2) }
</style>
