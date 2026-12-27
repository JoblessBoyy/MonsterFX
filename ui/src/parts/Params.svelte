<script lang="ts">
  // Controls for any item of the effect registry.
  import { S, clamp } from '../lib/store.svelte'
  import { N, T } from '../lib/i18n.svelte'
  import type { FxDef, Key, Param, Params } from '../lib/types'
  import { interp } from '../lib/ease'
  import { shell } from '../lib/rpc'
  import Num from './Num.svelte'
  let { def, params, keyframes, at, onchange, onend, onkey }: { def: FxDef; params: Params; keyframes?: Record<string, Key[]>; at?: number; onchange: (id: string, v: Param) => void; onend?: () => void; onkey?: (id: string, v: number, on: boolean) => void } = $props()
  const near = (k: Key[] | undefined) => at !== undefined && !!k?.some((x) => Math.abs(x.t - at) < 1e6)
  /** What a keyframed value is right now, so the slider follows the playhead. */
  function now(id: string, d: any): any { const k = keyframes?.[id]; const base = params[id] ?? d; return k?.length && at !== undefined ? interp(k, at) : base }
</script>
<div class="ps">
  {#each def.params as p (p.id)}
    {@const v = now(p.id, p.default)}
    {#if p.kind === 'num'}
      <Num label={N(p.name)} value={+v} min={p.min} max={p.max} def={+p.default} oninput={(x) => onchange(p.id, x)} {onend} keyed={!!keyframes?.[p.id]?.length} atkey={near(keyframes?.[p.id])} onkey={onkey && (() => onkey(p.id, +v, !near(keyframes?.[p.id])))} />
    {:else if p.kind === 'color'}
      <label class="line"><span class="mut sm cut">{N(p.name)}</span><input type="color" value={String(v).slice(0, 7)} oninput={(e) => onchange(p.id, e.currentTarget.value)} onchange={onend} /><span class="num sm dim">{v}</span></label>
    {:else if p.kind === 'choice'}
      <label class="line"><span class="mut sm cut">{N(p.name)}</span><select class="in" value={String(clamp(Math.round(+v || 0), 0, 99))} onchange={(e) => { onchange(p.id, +e.currentTarget.value); onend?.() }}>{#each p.choices ?? [] as c, i}<option value={String(i)}>{N(c)}</option>{/each}</select></label>
    {:else}
      <label class="line"><span class="mut sm cut">{N(p.name)}</span><span class="row grow"><span class="cut grow sm ltr" title={String(v)}>{String(v).split(/[\\/]/).pop() || T('None')}</span><button class="btn" onclick={async (e) => { e.preventDefault(); const [f] = await shell.open({ title: N(p.name), filters: [/lut/i.test(p.name) ? { name: 'LUT', extensions: ['cube'] } : { name: T('Pictures'), extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp'] }] }); if (f) { onchange(p.id, f); onend?.() } }}>{T('Choose')}</button></span></label>
    {/if}
  {/each}
</div>
<style>.ps { display: flex; flex-direction: column; gap: 4px } .line { display: grid; grid-template-columns: minmax(64px, 96px) auto minmax(0, 1fr); gap: 8px; align-items: center; min-height: var(--row) } .line .in, .line .grow { grid-column: 2 / -1 }</style>
