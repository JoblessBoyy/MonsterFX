<script lang="ts">
  // Drag bar between two panels. Double-click collapses, arrow keys move it.
  import { track } from '../lib/drag.svelte'
  import { S, clamp, set } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  let { k, vertical = false, sign = 1, min, max }: { k: 'left' | 'right' | 'bottom'; vertical?: boolean; sign?: number; min: number; max: number } = $props()
  const cur = $derived(S.settings.layout[k])
  const local = (v: number) => (S.settings = { ...S.settings, layout: { ...S.settings.layout, [k]: Math.round(clamp(v, min, max)) } })
  function down(e: PointerEvent) { e.preventDefault(); const v = cur, dir = !vertical && document.documentElement.dir === 'rtl' ? -1 : 1; track(e, (dx, dy) => local(v + (vertical ? dy : dx * dir) * sign), (m) => m && set({ layout: { [k]: S.settings.layout[k] } })) }
  function keys(e: KeyboardEvent) { const d = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key]; if (d) { e.preventDefault(); e.stopPropagation(); local(cur + d * 16 * sign); void set({ layout: { [k]: S.settings.layout[k] } }) } }
</script>
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="sp" class:vertical role="separator" tabindex="0" aria-orientation={vertical ? 'horizontal' : 'vertical'} aria-valuenow={cur} aria-valuemin={min} aria-valuemax={max} aria-label={T('Resize panel')} onpointerdown={down} ondblclick={() => set({ layout: { [k + '_open']: false } })} onkeydown={keys}></div>
<style>.sp { width: 5px; cursor: col-resize; background: var(--line); background-clip: content-box; padding: 0 2px; flex: none; z-index: 7 } .vertical { width: auto; height: 5px; padding: 2px 0; cursor: row-resize } .sp:hover, .sp:focus-visible { background-color: var(--accent2); outline: none }</style>
