<script lang="ts">
  // A number that is dragged sideways or clicked to type, as used in the layer list.
  import { clamp } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import { track } from '../lib/drag.svelte'
  let { value, min, max, step = 1, dec = 1, unit = '', label, oninput, onend }: { value: number; min: number; max: number; step?: number; dec?: number; unit?: string; label: string; oninput: (v: number) => void; onend: () => void } = $props()
  let typing = $state(false), text = $state('')
  const show = $derived(value.toFixed(dec).replace(/^-0(\.0+)?$/, '0$1'))
  const go = (v: number) => oninput(clamp(+v.toFixed(4), min, max))
  function down(e: PointerEvent) {
    if (e.button) return
    e.preventDefault(); e.stopPropagation()
    const v0 = value
    document.body.style.cursor = 'ew-resize'
    track(e, (dx, _y, m) => go(v0 + dx * step * (m.shiftKey ? 10 : m.ctrlKey ? 0.1 : 1)), (moved) => { document.body.style.cursor = ''; if (moved) onend(); else edit() })
  }
  const edit = () => { text = show; typing = true }
  function done(ok: boolean) { if (!typing) return; typing = false; const v = parseFloat(text.replace(',', '.')); if (ok && Number.isFinite(v) && text !== show) { go(v); onend() } }
  function keys(e: KeyboardEvent) {
    const d = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 }[e.key]
    if (d) { go(value + d * step * (e.shiftKey ? 10 : 1)); onend() } else if (e.key === 'Enter') edit(); else return
    e.preventDefault(); e.stopPropagation()
  }
  const focus = (el: HTMLInputElement) => { el.focus(); el.select(); setTimeout(() => { el.focus(); el.select() }) }
</script>
{#if typing}<input class="num" use:focus bind:value={text} aria-label={label} onpointerdown={(e) => e.stopPropagation()} onblur={() => done(true)} onkeydown={(e) => { e.stopPropagation(); if (e.key === 'Enter') done(true); else if (e.key === 'Escape') done(false) }} />
{:else}<span class="num" role="spinbutton" tabindex="0" aria-label={label} aria-valuenow={value} aria-valuemin={min} aria-valuemax={max} title={T('Drag to change, click to type')} onpointerdown={down} onkeydown={keys}>{show}{unit}</span>{/if}
<style>span { color: var(--val); border-bottom: 1px dotted color-mix(in srgb, var(--val) 60%, transparent); cursor: ew-resize; white-space: nowrap; line-height: 16px; touch-action: none } span:hover { filter: brightness(1.2) } input { width: 64px; height: 19px; background: var(--bg); border: 1px solid var(--accent); border-radius: 3px; padding: 0 4px; font-size: 12px }</style>
