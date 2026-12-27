<script lang="ts">
  // Labelled slider: drag, type an exact value, double-click the label to reset, diamond to keyframe.
  import { clamp } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import Icon from './Icon.svelte'
  let { label, value, min, max, step, unit = '', def, scale = 1, soft, oninput, onend, keyed, atkey, onkey, disabled = false }: { label: string; value: number; min: number; max: number; step?: number; unit?: string; def?: number; scale?: number; soft?: [number, number]; oninput: (v: number) => void; onend?: () => void; keyed?: boolean; atkey?: boolean; onkey?: () => void; disabled?: boolean } = $props()
  const lo = $derived((soft?.[0] ?? min) * scale), hi = $derived((soft?.[1] ?? max) * scale), v = $derived((value ?? 0) * scale)
  const st = $derived(step ? step * scale : hi - lo > 50 ? 1 : hi - lo > 5 ? 0.1 : 0.01)
  const show = $derived(+v.toFixed(st >= 1 ? 1 : 3))
  function type(e: Event) { const n = parseFloat((e.target as HTMLInputElement).value); if (Number.isFinite(n)) { oninput(clamp(n / scale, min, max)); onend?.() } else (e.target as HTMLInputElement).value = String(show) }
</script>
<div class="num-f" class:off={disabled}>
  <button class="lab cut" title={def === undefined ? label : T('{0}: double-click to reset', label)} ondblclick={() => { if (def !== undefined && !disabled) { oninput(def); onend?.() } }} tabindex="-1">{label}</button>
  <input type="range" aria-label={label} {disabled} min={lo} max={hi} step={st} value={v} style:--p="{clamp(((v - lo) / (hi - lo || 1)) * 100, 0, 100)}%" oninput={(e) => oninput(e.currentTarget.valueAsNumber / scale)} onchange={() => onend?.()} />
  <span class="box ltr"><input class="val num" aria-label="{label}, {T('exact value')}" {disabled} value={show} onchange={type} onkeydown={(e) => { if (e.key === 'Enter') e.currentTarget.blur(); if (e.key === 'ArrowUp' || e.key === 'ArrowDown') { e.preventDefault(); oninput(clamp((v + (e.key === 'ArrowUp' ? st : -st) * (e.shiftKey ? 10 : 1)) / scale, min, max)); onend?.() } }} />{#if unit}<i>{unit}</i>{/if}</span>
  {#if onkey}<button class="k" class:keyed class:atkey onclick={onkey} {disabled} title={atkey ? T('Remove keyframe') : T('Add keyframe at playhead')} aria-label="{label}: {atkey ? T('Remove keyframe') : T('Add keyframe at playhead')}"><Icon n="diamond" s={13} fill={atkey} /></button>{/if}
</div>
<style>
  .num-f { display: grid; grid-template-columns: minmax(64px, 96px) minmax(40px, 1fr) 66px auto; align-items: center; gap: 8px; min-height: var(--row) } .off { opacity: .45 }
  .lab { color: var(--fg2); font-size: 12px } .box { display: flex; align-items: center; background: var(--bg); border: 1px solid var(--line); border-radius: 6px; padding-inline: 5px; height: 22px } .box:focus-within { border-color: var(--accent) }
  .val { width: 100%; min-width: 0; background: none; border: 0; outline: 0; font-size: 12px; padding: 0 } i { font-style: normal; color: var(--fg3); font-size: 11px }
  .k { color: var(--fg3); display: grid; place-items: center; width: 20px; height: 22px; border-radius: 5px } .k:hover { color: var(--fg); background: var(--s3) } .keyed { color: var(--accent2) }
</style>
