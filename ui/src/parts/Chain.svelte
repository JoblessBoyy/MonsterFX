<script lang="ts">
  // Editable list of sound processors, for a clip or the master.
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { N, T } from '../lib/i18n.svelte'
  import type { AudioFx } from '../lib/types'
  import Icon from './Icon.svelte'
  import Num from './Num.svelte'
  let { chain, onchange, onend }: { chain: AudioFx[]; onchange: (c: AudioFx[]) => void; onend: () => void } = $props()
  let open = $state<string | null>(null)
  const def = (k: string) => (S.boot.audio as any[]).find((d) => d.id === k)
  const once = (c: AudioFx[]) => { onchange(c); onend() }
  const patch = (id: string, p: any) => chain.map((f) => (f.id === id ? { ...f, ...p } : f))
  const move = (i: number, d: number) => { const c = [...chain]; const [x] = c.splice(i, 1); c.splice(i + d, 0, x); once(c) }
  function add(e: MouseEvent) { st.menu(e, (S.boot.audio as any[]).map((d) => ({ label: N(d.name), run: () => { const f = { id: st.uid(), kind: d.id, enabled: true, params: {} }; once([...chain, f]); open = f.id } }))) }
  function presets(e: MouseEvent) {
    const fresh = (c: AudioFx[]) => c.map((f) => ({ ...f, id: st.uid() }))
    st.menu(e, [...(S.boot.chains as any[]).map((p) => ({ label: N(p.name), run: () => once(fresh(p.chain)) })), ...S.presets.filter((p) => p.kind === 'chain').map((p) => ({ label: p.name, run: () => once(fresh(p.data)) })), null, { label: T('Save as preset'), off: !chain.length, run: () => st.savePreset('chain', chain) }])
  }
</script>
<div class="row"><button class="btn sm" onclick={add}><Icon n="plus" s={14} />{T('Add processor')}</button><button class="btn quiet sm" onclick={presets}>{T('Presets')}<Icon n="down" s={12} /></button></div>
{#each chain as f, i (f.id)}
  {@const d = def(f.kind)}
  <div class="fx" class:off={!f.enabled}>
    <div class="row"><input type="checkbox" checked={f.enabled} aria-label={T('Turn {0} on or off', N(d.name))} onchange={() => once(patch(f.id, { enabled: !f.enabled }))} />
      <button class="grow cut nm" aria-expanded={open === f.id} onclick={() => (open = open === f.id ? null : f.id)}>{N(d.name)}</button>
      <button class="ib sm" disabled={i === 0} onclick={() => move(i, -1)} aria-label={T('Move up')}><Icon n="up" s={13} /></button><button class="ib sm" disabled={i === chain.length - 1} onclick={() => move(i, 1)} aria-label={T('Move down')}><Icon n="down" s={13} /></button><button class="ib sm" onclick={() => once(chain.filter((x) => x.id !== f.id))} aria-label={T('Remove')}><Icon n="x" s={13} /></button></div>
    {#if open === f.id}
      {#if d.presets.length}<div class="row wrap" style="gap:4px">{#each d.presets as [n, p]}<button class="chip" onclick={() => once(patch(f.id, { params: Object.fromEntries(p) }))}>{N(n)}</button>{/each}<button class="chip" onclick={() => once(patch(f.id, { params: {} }))}>{T('Reset')}</button></div>{/if}
      {#each d.knobs as k}<Num label={N(k.name)} value={f.params[k.id] ?? k.default} min={k.min} max={k.max} unit={k.unit} def={k.default} oninput={(v) => onchange(patch(f.id, { params: { ...f.params, [k.id]: v } }))} {onend} />{/each}
    {/if}
  </div>
{/each}
<style>.fx { background: var(--s2); border: 1px solid var(--line); border-radius: 8px; padding: 5px 8px; display: grid; gap: 4px } .off { opacity: .6 } .nm { min-height: 26px } .row > .btn { font-size: 12px }</style>
