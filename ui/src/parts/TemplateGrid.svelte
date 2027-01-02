<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { N, T } from '../lib/i18n.svelte'
  import Thumb from './Thumb.svelte'
  import Icon from './Icon.svelte'
  let { limit = 99, small = false }: { limit?: number; small?: boolean } = $props()
  const mine = $derived(S.presets.filter((p) => p.kind === 'template'))
  // Lyric templates open where their words, timing and style are changed.
  const use = async (id: string, name: string) => { await st.create(name, {}, id); if (S.project?.lyrics && S.project.name === name) S.ws = 'typography' }
</script>
<div class="grid" class:small>
  {#each (S.boot.templates as any[]).slice(0, limit) as t (t.id)}
    <button class="it" onclick={() => use(t.id, N(t.name))} title={N(t.description)}>
      <span class="pic"><Thumb cmd="sample_project" args={{ kind: 'template', id: t.id }} n={16} w={360} /><span class="meta num">{t.width > t.height ? '16:9' : t.width === t.height ? '1:1' : '9:16'} · {Math.round(t.seconds)}s</span></span>
      <b>{N(t.name)}</b>{#if !small}<span class="mut sm">{N(t.description)}</span><span class="row sm dim"><span>{N(t.category)}</span><span class="end">{t.slots ? T('{0} media slots', t.slots) : T('Titles only')}</span></span>{/if}
    </button>
  {/each}
  {#if limit > 50}{#each mine as p (p.id)}
    <button class="it" onclick={() => use(p.id, p.name)} oncontextmenu={(e) => st.menu(e, [{ label: T('Export preset'), run: () => st.exportPresets([p.id]) }, { label: T('Delete preset'), danger: true, run: () => st.deletePreset(p.id) }])}><span class="pic own"><Icon n="grid" s={30} /></span><b>{p.name}</b><span class="mut sm">{T('Your template')}</span></button>
  {/each}{/if}
</div>
<style>.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 20px } .small { grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 12px } .it { display: flex; flex-direction: column; gap: 4px; border-radius: 10px } .pic { position: relative; display: block; width: 100%; border-radius: 9px; overflow: hidden; outline: 1px solid var(--line); outline-offset: -1px; margin-bottom: 4px } .it:hover .pic { outline: 2px solid var(--accent2) } .meta { position: absolute; inset-inline-end: 6px; bottom: 6px; background: #000b; color: #fff; font-size: 11px; padding: 1px 6px; border-radius: 4px } b { font-weight: 600 } .own { aspect-ratio: 16/9; display: grid; place-items: center; background: var(--s3); color: var(--fg2) }</style>
