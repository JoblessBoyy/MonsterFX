<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S, secs } from '../lib/store.svelte'
  import { N, T } from '../lib/i18n.svelte'
  import { rpc } from '../lib/rpc'
  import { startDrag } from '../lib/drag.svelte'
  import Icon from './Icon.svelte'
  const list = $derived((S.project?.media ?? []).filter((m) => m.has_audio))
  const target = $derived(S.clip && st.hasSound(S.clip) ? S.clip : null)
</script>
<div class="scroll sp"><button class="btn pri" onclick={() => st.importMedia()}><Icon n="import" />{T('Import sound')}</button><button class="btn" onclick={() => (S.ws = 'audio')}><Icon n="beat" />{T('Audio Studio and AI Beat Edit')}</button>
  <h3>{T('Sound in this project')}</h3>
  {#each list as m (m.id)}{@const b = S.project!.beats[m.id]}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="ln row" onpointerdown={(e) => startDrag(e, () => ({ kind: 'media', ids: [m.id], label: m.name }))}><Icon n={m.kind === 'audio' ? 'music' : 'film'} /><span class="grow cut" title={m.name}>{m.name}</span>{#if b}<span class="chip num">{b.bpm.toFixed(0)} BPM</span>{:else}<button class="btn quiet sm" onclick={() => st.attempt(() => rpc('beat_analyze', { media_id: m.id }))}>{T('Find beats')}</button>{/if}<span class="dim sm num">{st.clock(secs(m.duration))}</span></div>{:else}<p class="mut sm">{T('No sound yet.')}</p>{/each}
  <h3>{T('Sound presets')}</h3><p class="mut sm">{target ? T('Applies to {0}', target.name) : T('Select a clip with sound to use these.')}</p>
  <div class="row wrap">{#each S.boot.chains as c}<button class="chip" disabled={!target} onclick={() => target && st.edit({ op: 'patch_clip', id: target.id, patch: { audio: { chain: c.chain.map((f: any) => ({ ...f, id: st.uid() })) } } }, 'Sound preset')}>{N(c.name)}</button>{/each}</div></div>
<style>.sp { height: 100%; padding: 12px; display: flex; flex-direction: column; gap: 9px } h3 { margin-top: 8px } .ln { padding: 6px 8px; border-radius: 8px; background: var(--s2); min-height: 38px }</style>
