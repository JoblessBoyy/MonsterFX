<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { T, date } from '../lib/i18n.svelte'
  import { image, rpc, shell } from '../lib/rpc'
  import { action } from '../lib/actions.svelte'
  import { ask, confirm } from '../lib/ask.svelte'
  import Icon from '../parts/Icon.svelte'
  import TemplateGrid from '../parts/TemplateGrid.svelte'
  let stats = $state.raw<any>(null), upd = $state.raw<any>(null)
  $effect(() => { const f = () => rpc('stats').then((s) => (stats = s)).catch(() => {}); f(); const i = setInterval(f, 5000); return () => clearInterval(i) })
  rpc('update_check').then((u) => (upd = u)).catch(() => {})
  const go = (w: st.Ws) => () => { if (S.doc) S.ws = w; else { S.modal = 'new'; S.modalData = null } }
  const installed = $derived(S.presets.filter((p) => ['stack', 'overlay', 'transition', 'text'].includes(p.kind)).slice(-6).reverse())
  const ctx = (e: MouseEvent, r: any) => st.menu(e, [
    { label: T('Open'), run: () => st.openPath(r.path), off: r.missing }, { label: T('Show file'), run: () => shell.reveal(r.path) },
    { label: T('Duplicate'), off: r.missing, run: async () => { const to = await shell.save({ title: T('Duplicate project'), name: r.path.split(/[\\/]/).pop().replace(/\.mfx$/i, ' 2.mfx'), filters: [{ name: 'MonsterFX', extensions: ['mfx'] }] }); if (to) await st.attempt(async () => { S.recents = await rpc('project_duplicate', { path: r.path, to }) }) } },
    null, { label: T('Remove from this list'), run: async () => { S.recents = await rpc('recent_remove', { path: r.path }) } }, { label: T('Clear the list'), danger: true, run: async () => { if (await confirm({ title: T('Clear recent projects?'), text: T('The project files stay where they are.'), yes: T('Clear') })) S.recents = await rpc('recent_remove') } }])
</script>
<div class="w scroll">
  <section class="hero"><img src="./logo.svg" alt="" width="64" height="64" /><div class="grow"><h1>MonsterFX</h1><p class="mut">{T('What are you making today?')}</p></div>
    <button class="btn pri big" onclick={() => (S.modal = 'new')}><Icon n="plus" />{T('New project')}</button><button class="btn big" onclick={st.open}><Icon n="folder" />{T('Open project')}</button><button class="btn big" onclick={() => (S.doc ? st.importMedia() : shell.open({ title: T('Import media'), multiple: true, filters: [{ name: T('Media'), extensions: S.boot.media_ext }] }).then((p) => { if (p.length) { S.modalData = { import: p }; S.modal = 'new' } }))}><Icon n="import" />{T('Import media')}</button></section>
  {#if S.recovery.length}<button class="note" onclick={() => (S.modal = 'recovery')}><Icon n="warn" /><span class="grow">{T('Unsaved work from {0} projects can be restored.', S.recovery.length)}</span><b>{T('Review')}</b></button>{/if}
  <div class="cols"><div class="col main">
    {#if S.doc}<button class="cur" onclick={() => (S.ws = 'edit')}><Icon n="film" s={20} /><span class="grow">{T('Continue editing')} <b><bdi>{S.project!.name}</bdi></b></span><Icon n="right" flip /></button>{/if}
    <h2>{T('Recent projects')}</h2>
    <div class="rec">{#each S.recents.slice(0, 12) as r (r.path)}
      <button class="pj" class:gone={r.missing} onclick={() => (r.missing ? st.toast(T('This file is no longer at {0}', r.path), 'warning') : st.openPath(r.path))} oncontextmenu={(e) => ctx(e, r)} title={r.path}>
        <span class="im">{#await image('poster', { id: r.id })}{:then u}<img src={u} alt="" />{:catch}<Icon n="film" s={26} />{/await}<span class="du num">{st.clock(r.seconds ?? 0)}</span></span><b class="cut"><bdi>{r.name}</bdi></b><span class="dim sm num">{r.width}×{r.height} · {+(r.fps ?? 0).toFixed(2)} fps</span><span class="dim sm">{r.missing ? T('File not found') : date(r.modified ?? r.at)}</span></button>
    {:else}<p class="mut">{T('Projects you save appear here.')}</p>{#if S.boot.sample}<button class="btn" style="justify-self:start" onclick={() => st.attempt(async () => st.openPath(await rpc('sample_copy')))}><Icon n="film" />{T('Open the sample project')}</button>{/if}{/each}</div>
    <h2>{T('Start from a template')}</h2><TemplateGrid limit={6} small /><button class="btn quiet" style="align-self:start" onclick={() => (S.ws = 'templates')}>{T('All templates')}</button>
  </div>
  <div class="col side">
    <h2>{T('Quick start')}</h2>
    {#each [['beat', 'AI Beat Edit', 'Cut your clips to the music', go('audio')], ['text', 'Arabic typography', 'Moving titles in Arabic and English', go('typography')], ['ai', 'Monster AI', 'Describe an edit and preview it', go('ai')], ['help', 'Getting started', 'A one minute introduction', action('tour').run]] as [ic, t, d, f]}<button class="card q" onclick={f as any}><Icon n={ic as string} s={20} /><span><b>{T(t as string)}</b><span class="mut sm">{T(d as string)}</span></span></button>{/each}
    {#if installed.length}<h2>{T('Recently added presets')}</h2><div class="row wrap">{#each installed as p}<span class="chip">{p.name}</span>{/each}</div>{/if}
    <h2>{T('This computer')}</h2>
    {#if stats}<dl class="sm"><dt>{T('Graphics')}</dt><dd class="cut" title={stats.gpu?.name}>{stats.gpu ? stats.gpu.name : T('Not available')}</dd>{#if stats.gpu?.kind === 'Cpu'}<dt></dt><dd style="color:var(--warn)">{T('No graphics card found, so preview is slow')}</dd>{/if}<dt>{T('Memory')}</dt><dd class="num">{(stats.memory_used_mb / 1024).toFixed(1)} / {(stats.memory_mb / 1024).toFixed(1)} GB</dd><dt>{T('Processor')}</dt><dd class="num">{stats.cpu}% · {stats.cores}</dd><dt>{T('Hardware export')}</dt><dd>{S.encoders ? [...new Set(S.encoders.filter((e) => e.encoder !== 'software').map((e) => e.encoder.toUpperCase()))].join(', ') || T('Not available') : T('Checking…')}</dd></dl>{/if}
    <p class="dim sm num">MonsterFX {S.boot.version}{#if upd?.state === 'available'} · <button class="lk" onclick={() => shell.link(upd.url)}>{T('Version {0} is available', upd.version)}</button>{/if}</p>
  </div></div>
</div>
<style>
  .w { height: 100%; padding: 26px clamp(20px, 4vw, 60px) 40px; display: flex; flex-direction: column; gap: 22px } .hero { display: flex; align-items: center; gap: 12px; flex-wrap: wrap } .hero h1 { font-size: 26px } .cols { display: grid; grid-template-columns: minmax(0, 1fr) 290px; gap: 40px } .main { gap: 14px } .side { gap: 9px } h2 { margin-top: 8px }
  .rec { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 16px } .pj { display: flex; flex-direction: column; min-width: 0 } .im { position: relative; aspect-ratio: 16/9; background: var(--s2); border-radius: 9px; overflow: hidden; display: grid; place-items: center; color: var(--fg3); margin-bottom: 6px; outline: 1px solid var(--line); outline-offset: -1px } .im img { width: 100%; height: 100%; object-fit: contain; background: #000 } .pj:hover .im { outline: 2px solid var(--accent2) } .gone { opacity: .55 } .du { position: absolute; inset-inline-end: 6px; bottom: 6px; background: #000b; color: #fff; font-size: 11px; padding: 0 5px; border-radius: 4px }
  .q { display: flex; align-items: center; gap: 12px; padding: 10px 12px } .q span span { display: block } .q:hover { border-color: var(--line2); background: var(--s2) } .q > :global(svg) { color: var(--accent2) } .cur { display: flex; align-items: center; gap: 12px; padding: 12px 16px; border-radius: 10px; background: color-mix(in srgb, var(--accent) 18%, var(--s1)) } .cur:hover { background: color-mix(in srgb, var(--accent) 28%, var(--s1)) } .note { display: flex; align-items: center; gap: 10px; padding: 10px 14px; border-radius: 10px; border: 1px solid var(--warn); color: var(--fg) } .note > :global(svg) { color: var(--warn) }
  dl { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 4px 12px } dt { color: var(--fg3) } .lk { color: var(--accent2); text-decoration: underline } @media (max-width: 980px) { .cols { grid-template-columns: 1fr } }
</style>
