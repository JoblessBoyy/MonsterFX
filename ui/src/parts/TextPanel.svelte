<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { N, T } from '../lib/i18n.svelte'
  import { startDrag } from '../lib/drag.svelte'
  import Thumb from './Thumb.svelte'
  import Icon from './Icon.svelte'
  let { big = false, onpick }: { big?: boolean; onpick?: (text: any, name: string) => void } = $props()
  const mine = $derived(S.presets.filter((p) => p.kind === 'text').map((p) => ({ id: p.id, name: p.name, text: p.data, mine: true })))
  const list = $derived([...(S.boot.text_presets as any[]).map((p) => ({ ...p, mine: false })), ...mine])
</script>
<div class="grid scroll" class:big>
  {#if !onpick}<button class="btn pri wide" onclick={() => st.addText({ ...S.boot.text_default, text: S.settings.language === 'ar' ? 'نص جديد' : 'New title' })}><Icon n="plus" />{T('Add plain title')}</button>{/if}
  {#each list as p (p.id)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="it" onpointerdown={(e) => startDrag(e, () => ({ kind: 'text', data: p.text, label: N(p.name) }))} oncontextmenu={(e) => p.mine && st.menu(e, [{ label: T('Export preset'), run: () => st.exportPresets([p.id]) }, { label: T('Delete preset'), danger: true, run: () => st.deletePreset(p.id) }])}>
      <button class="pic" onclick={() => (onpick ? onpick(p.text, p.name) : st.addText(p.text))} aria-label={N(p.name)}><Thumb cmd="sample_project" args={{ kind: 'text', data: p.text }} n={18} w={big ? 320 : 220} /></button>
      <div class="cut cap">{N(p.name)}</div>
    </div>
  {/each}
</div>
<style>.grid { height: 100%; display: grid; grid-template-columns: repeat(auto-fill, minmax(128px, 1fr)); gap: 10px; padding: 12px; align-content: start } .big { grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 14px } .wide { grid-column: 1 / -1 } .it { min-width: 0 } .pic { display: block; width: 100%; border-radius: 7px; overflow: hidden; outline: 1px solid var(--line); outline-offset: -1px } .pic:hover { outline: 2px solid var(--accent2) } .cap { font-size: 12px; padding: 4px 2px 0 }</style>
