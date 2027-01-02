<script lang="ts">
  // Drawn scenes and frames that come with MonsterFX, next to the user's own pictures and clips.
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import { confirm } from '../lib/ask.svelte'
  import { rpc, shell } from '../lib/rpc'
  import Icon from '../parts/Icon.svelte'
  import Thumb from '../parts/Thumb.svelte'
  import Studio from './Studio.svelte'
  let view = $state<'scenes' | 'mine'>('scenes')
  const mine = $derived(((S.assets ?? []) as any[]).filter((a) => a.category === 'stock'))
  async function add() {
    const paths = await shell.open({ title: T('Add to my stock'), multiple: true, filters: [{ name: T('Pictures and videos'), extensions: S.boot.media_ext }] })
    if (paths?.length) await st.attempt(async () => { S.assets = await rpc('asset_add', { paths, category: 'stock' }) })
  }
  const use = (a: any) => st.importMedia([a.path], { track: null, t: S.t })
  const drop = async (a: any) => { if (await confirm({ title: T('Remove this from your stock?'), yes: T('Remove'), no: T('Cancel'), danger: true })) await st.attempt(async () => { S.assets = await rpc('asset_remove', { id: a.id }) }) }
</script>
<div class="k">
  <div class="bar row"><div class="seg">{#each [['scenes', 'Scenes'], ['mine', 'My stock']] as const as [v, l]}<button class:on={view === v} aria-pressed={view === v} onclick={() => (view = v)}>{T(l)}</button>{/each}</div>
    <p class="mut sm grow">{view === 'scenes' ? T('Drawn scenes and frames that are free to use. They have no length limit and every one can be adjusted.') : T('Your own pictures and clips, ready in every project.')}</p>
    {#if view === 'mine'}<button class="btn pri" onclick={add}><Icon n="plus" s={14} />{T('Add files')}</button>{/if}</div>
  <div class="b">{#if view === 'scenes'}<Studio kind="overlay" stock />{:else if mine.length}<div class="own scroll">{#each mine as a (a.id)}<div><button class="pic" aria-label={a.name} title={T('Add at playhead')} onclick={() => use(a)}><Thumb cmd="asset_strip" args={{ id: a.id, h: 180 }} n={a.media?.kind === 'video' ? 12 : 1} /></button><div class="row"><span class="cut grow sm">{a.name}</span><button class="ib sm" aria-label={T('Remove')} title={T('Remove')} onclick={() => drop(a)}><Icon n="x" s={13} /></button></div></div>{/each}</div>
    {:else}<div class="empty"><Icon n="image" s={28} /><p>{T('Keep the pictures, clips and textures you use often here.')}</p><button class="btn pri" onclick={add}>{T('Add files')}</button></div>{/if}</div>
</div>
<style>.k { height: 100%; display: flex; flex-direction: column } .bar { padding: 8px 12px; gap: 14px; border-bottom: 1px solid var(--line); background: var(--s1) } .b { flex: 1; min-height: 0 } .own { height: 100%; display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 14px; padding: 14px; align-content: start } .own > div { min-width: 0 } .pic { display: block; width: 100%; border-radius: 8px; overflow: hidden; background: var(--s3) } .pic:hover { outline: 2px solid var(--accent2) }</style>
