<script lang="ts">
  import * as st from './lib/store.svelte'
  import { S } from './lib/store.svelte'
  import { T } from './lib/i18n.svelte'
  import { action, hint, onKey } from './lib/actions.svelte'
  import Icon from './parts/Icon.svelte'
  import Dialogs from './parts/Dialogs.svelte'
  import DraftBar from './parts/DraftBar.svelte'
  import Welcome from './ws/Welcome.svelte'
  import Editor from './ws/Editor.svelte'
  import MediaWs from './ws/MediaWs.svelte'
  import Studio from './ws/Studio.svelte'
  import Stock from './ws/Stock.svelte'
  import Typography from './ws/Typography.svelte'
  import AudioWs from './ws/AudioWs.svelte'
  import Templates from './ws/Templates.svelte'
  import Ai from './ws/Ai.svelte'
  import Export from './ws/Export.svelte'
  import Settings from './ws/Settings.svelte'
  let failed = $state('')
  st.start().catch((e) => (failed = e.message))
  const TABS: [st.Ws, string, boolean][] = [['edit', 'Edit', true], ['media', 'Media', false], ['effects', 'Effects', true], ['transitions', 'Transitions', false], ['overlays', 'Overlays', false], ['stock', 'Stock', true], ['typography', 'Typography', true], ['audio', 'Audio', true], ['templates', 'Templates', true], ['ai', 'Monster AI', true]]
  const running = $derived(S.jobs.filter((j) => j.state === 'running' || j.state === 'queued'))
  const needsDoc = $derived(!S.doc && !['welcome', 'templates', 'settings'].includes(S.ws))
  function file(e: MouseEvent) {
    const a = (id: string) => ({ label: T(action(id).label), key: action(id).key, run: () => void action(id).run(), off: !!action(id).when && !action(id).when!() })
    st.menu(e, [a('new'), a('open'), a('save'), a('save_as'), null, a('import'), a('project'), a('collect'), a('template'), null, a('palette'), a('shortcuts'), a('help'), a('ws_settings'), null, a('close')])
  }
</script>
<svelte:window onkeydown={onKey} />
{#if failed}<div class="empty" style="height:100%"><Icon n="warn" s={34} /><h2>MonsterFX could not start</h2><p>{failed}</p><button class="btn pri" onclick={() => location.reload()}>Try again</button></div>
{:else if S.ready}
  <div class="app" data-mode={S.mode}>
    <header class="top">
      <button class="logo" onclick={() => (S.ws = 'welcome')} title={T('Welcome')} aria-label={T('Welcome')}><img src="./logo.svg" alt="" width="26" height="26" /></button>
      <button class="ib" onclick={file} title={T('Menu')} aria-label={T('Menu')}><svg width="16" height="16" viewBox="0 0 20 20" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M3.500 5.500h13M3.500 10h13M3.500 14.500h13" /></svg></button>
      {#if S.doc}
        <button class="pname cut" onclick={() => (S.modal = 'project')} title={T('Project settings')}><bdi>{S.project!.name}</bdi>{#if S.doc.dirty}<i title={T('Unsaved changes')}></i>{/if}</button>
        {#each ['save', 'undo', 'redo'] as id}<button class="ib" onclick={action(id).run} disabled={(id === 'undo' && !S.doc.undo.length) || (id === 'redo' && !S.doc.redo.length)} title={hint(id) + (id === 'undo' && S.doc.undo.length ? `: ${T(S.doc.undo.at(-1)!)}` : '')} aria-label={hint(id)}><Icon n={id} /></button>{/each}
      {/if}
      <nav aria-label={T('Workspaces')}>{#each TABS as [id, l, easy]}{#if easy || S.mode !== 'easy'}<button class:on={S.ws === id} aria-current={S.ws === id ? 'page' : undefined} onclick={() => (S.ws = id)}>{T(l)}</button>{/if}{/each}</nav>
      <span class="end"></span>
      {#if running.length}<button class="job" onclick={() => { S.settingsPage = 'tasks'; S.ws = 'settings' }} title={running.map((j) => T(j.title)).join('\n')}><span class="cut">{T(running[0].title)}</span><span class="bar" class:wait={running[0].progress < 0}><i style:width="{Math.max(0, running[0].progress) * 100}%"></i></span></button>{/if}
      <button class="ib" onclick={action('palette').run} title={hint('palette')} aria-label={hint('palette')}><Icon n="search" /></button>
      <button class="ib" class:on={S.ws === 'settings'} onclick={() => (S.ws = 'settings')} title={hint('ws_settings')} aria-label={hint('ws_settings')}><Icon n="gear" /></button>
      <button class="btn pri" onclick={action('export').run} disabled={!S.doc} title={hint('export')}><Icon n="export" />{T('Export')}</button>
    </header>
    {#if S.draft}<DraftBar />{/if}
    <main>
      {#if needsDoc}<div class="empty" style="height:100%"><Icon n="film" s={34} /><p>{T('Open or create a project first.')}</p><div class="row"><button class="btn pri" onclick={() => (S.modal = 'new')}>{T('New project')}</button><button class="btn" onclick={st.open}>{T('Open project')}</button></div></div>
      {:else if S.ws === 'welcome'}<Welcome />{:else if S.ws === 'edit'}<Editor />{:else if S.ws === 'media'}<MediaWs />
      {:else if S.ws === 'effects'}<Studio kind="effect" />{:else if S.ws === 'transitions'}<Studio kind="transition" />{:else if S.ws === 'overlays'}<Studio kind="overlay" />{:else if S.ws === 'stock'}<Stock />
      {:else if S.ws === 'typography'}<Typography />{:else if S.ws === 'audio'}<AudioWs />{:else if S.ws === 'templates'}<Templates />{:else if S.ws === 'ai'}<Ai />{:else if S.ws === 'export'}<Export />{:else}<Settings />{/if}
    </main>
  </div>
  <Dialogs />
{:else}<div class="empty" style="height:100%"><img src="./logo.svg" alt="" width="72" height="72" /></div>{/if}
<style>
  .app { height: 100%; display: flex; flex-direction: column } main { flex: 1; min-height: 0 }
  .top { display: flex; align-items: center; gap: 4px; height: 46px; padding: 0 10px 0 8px; background: var(--s1); border-bottom: 1px solid var(--line); flex: none } .logo { padding: 4px; border-radius: 8px } .logo:hover { background: var(--s3) }
  .pname { max-width: 180px; padding: 4px 8px; border-radius: 6px; font-weight: 600; display: flex; align-items: center; gap: 6px } .pname:hover { background: var(--s3) } .pname bdi { overflow: hidden; text-overflow: ellipsis } .pname i { width: 7px; height: 7px; border-radius: 50%; background: var(--warn); flex: none }
  nav { display: flex; margin-inline-start: 10px; height: 100%; min-width: 0; overflow: hidden } nav button { padding: 0 11px; color: var(--fg2); border-bottom: 2px solid transparent; border-top: 2px solid transparent; white-space: nowrap } nav button:hover { color: var(--fg) } nav .on { color: var(--fg); border-bottom-color: var(--accent2) }
  .job { width: 150px; display: grid; gap: 3px; font-size: 11px; color: var(--fg2); padding: 4px 8px; border-radius: 6px } .job:hover { background: var(--s3) }
  @media (max-width: 1180px) { nav button { padding: 0 8px } .pname { max-width: 120px } .job { width: 90px } }
</style>
