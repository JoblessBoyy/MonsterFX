<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { T, date } from '../lib/i18n.svelte'
  import { rpc } from '../lib/rpc'
  import { proxy } from '../lib/menus.svelte'
  import { ACTIONS } from '../lib/actions.svelte'
  import Icon from '../parts/Icon.svelte'
  import Chat from '../parts/Chat.svelte'
  import Preview from '../parts/Preview.svelte'
  let checks = $state.raw<any[] | null>(null), busy = $state(false)
  async function check() { busy = true; checks = (await st.attempt(() => rpc('check_project'))) ?? null; busy = false }
  async function fix(a: any) { if (a.kind === 'relink') await st.relink(a.media_id); else if (a.kind === 'proxy') await proxy(a.media_id); else if (a.kind === 'volume') { const c = S.clips.get(a.clip_id); if (c) await st.edit({ op: 'patch_clip', id: c.id, patch: { audio: { volume: a.value } } }, 'Volume') } await check() }
</script>
<div class="g"><Chat /><aside class="scroll"><div class="pv"><Preview handles={false} /></div>
  <div class="pad"><div class="row"><h2 class="grow">{T('Project check')}</h2><button class="btn" onclick={check} disabled={busy}>{busy ? T('Checking…') : T('Check now')}</button></div><p class="mut sm">{T('Runs on your computer without AI. Finds missing files, gaps, clipping sound and heavy effects.')}</p>
    {#each checks ?? [] as c}<div class="ck {c.level}"><Icon n={c.level === 'error' || c.level === 'warning' ? 'warn' : 'info'} /><div class="grow"><p>{T(c.text)}</p><p class="mut sm">{T(c.fix)}</p><div class="row">{#if c.clip_id && S.clips.has(c.clip_id)}<button class="btn quiet sm" onclick={() => { S.sel = [c.clip_id]; st.seek(S.clips.get(c.clip_id)!.start); S.ws = 'edit' }}>{T('Show')}</button>{/if}{#if c.action}<button class="btn sm" onclick={() => fix(c.action)}>{T('Fix')}</button>{/if}</div></div></div>{:else}{#if checks}<p class="row" style="color:var(--ok)"><Icon n="check" />{T('No problems found.')}</p>{/if}{/each}
    {#if S.project?.ai_operations.length}<h2>{T('AI edits in this project')}</h2>{#each S.project.ai_operations.toReversed().slice(0, 12) as o}<div class="op"><p dir="auto">{o.request}</p><p class="dim sm"><span class="ltr">{o.model}</span> · {date(o.at)} · {T('{0} changes', o.changes.length)}</p></div>{/each}{/if}</div></aside></div>
<style>.g { height: 100%; display: grid; grid-template-columns: minmax(0, 1fr) 400px } aside { background: var(--s1); border-inline-start: 1px solid var(--line) } .pv { height: 270px; border-bottom: 1px solid var(--line) } .pad { padding: 14px; display: grid; gap: 10px } .ck { display: flex; gap: 10px; padding: 9px 11px; background: var(--s2); border-radius: 9px; border: 1px solid var(--line); overflow-wrap: anywhere } .ck > :global(svg) { color: var(--info); margin-top: 2px } .error > :global(svg) { color: var(--bad) } .warning > :global(svg) { color: var(--warn) } .op { padding: 7px 0; border-bottom: 1px solid var(--line) }</style>
