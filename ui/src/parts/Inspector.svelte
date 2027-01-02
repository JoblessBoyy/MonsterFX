<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S, secs, ticks } from '../lib/store.svelte'
  import { N, T } from '../lib/i18n.svelte'
  import { interp } from '../lib/ease'
  import { rpc, shell } from '../lib/rpc'
  import type { Clip } from '../lib/types'
  import Icon from './Icon.svelte'
  import * as ly from '../lib/layers.svelte'
  import Num from './Num.svelte'
  import KNum from './KNum.svelte'
  import Section from './Section.svelte'
  import Params from './Params.svelte'
  import EffectStack from './EffectStack.svelte'
  import TextEdit from './TextEdit.svelte'
  import Chain from './Chain.svelte'
  import KeyGraph from './KeyGraph.svelte'
  const c = $derived(S.clip), vis = $derived(st.visual(c)), snd = $derived(!!c && st.hasSound(c)), m = $derived(st.mediaOf(c))
  const tabs = $derived(c ? ([...(c.content.type === 'text' ? [['text', 'Text']] : []), ['clip', vis ? 'Clip' : 'Timing'], ...(vis ? [['effects', 'Effects'], ['color', 'Colour']] : []), ...(snd ? [['audio', 'Audio']] : [])] as [typeof S.tab, string][]) : [])
  $effect(() => { if (tabs.length && !tabs.some((t) => t[0] === S.tab)) S.tab = tabs[0][0] })
  const at = $derived(c ? st.clamp(Math.round(S.t) - c.start, 0, c.duration) : 0)
  const base = (c: Clip, p: string) => (p === 'volume' || p === 'pan' ? (c.audio as any)[p] : c.transform[p])
  const val = (c: Clip, p: string): number => { const k = c.keyframes?.[p]; return k?.length ? interp(k, at) : base(c, p) }
  const near = (c: Clip, p: string) => c.keyframes?.[p]?.find((k) => Math.abs(k.t - at) < 1e6)
  /** Changes go to every selected clip that has the property. */
  const many = $derived(S.selected.length > 1 ? S.selected : c ? [c] : [])
  function put(props: Record<string, number>, label = 'Transform') {
    const cmds: any[] = []
    for (const x of many) { const patch: any = {}; for (const [p, v] of Object.entries(props)) { if (x.keyframes?.[p]?.length) cmds.push({ op: 'set_keyframe', clip_id: x.id, prop: p, t: near(x, p)?.t ?? at, v, ease: near(x, p)?.ease ?? 'ease_in_out' }); else if (p === 'volume' || p === 'pan') patch.audio = { ...patch.audio, [p]: v }; else patch.transform = { ...patch.transform, [p]: v } } if (Object.keys(patch).length) cmds.push({ op: 'patch_clip', id: x.id, patch }) }
    st.live('p:' + Object.keys(props) + many.map((x) => x.id), cmds, label)
  }
  function key(...ps: string[]) { if (!c) return; const on = !near(c, ps[0]); void st.edit(ps.map((p) => (on ? { op: 'set_keyframe', clip_id: c!.id, prop: p, t: at, v: val(c!, p), ease: 'ease_in_out' } : { op: 'remove_keyframe', clip_id: c!.id, prop: p, t: near(c!, p)?.t ?? 0 }))) }
  /** Keyframes of an overlay or transition under the plain names of its parameters. */
  const keysIn = (c: Clip, w: string) => Object.fromEntries(Object.entries(c.keyframes ?? {}).filter(([p]) => p.startsWith(w + '.')).map(([p, k]) => [p.slice(w.length + 1), k]))
  const putIn = (c: Clip, p: string, v: any) => ly.put(c, { id: p, name: '', unit: '', parts: typeof v === 'number' ? [{ p } as ly.Part] : [] }, { [p]: v })
  const patchAll = (patch: any, label: string, k?: string) => (k ? st.live(k + many.map((x) => x.id), many.map((x) => ({ op: 'patch_clip', id: x.id, patch })), label) : void st.edit(many.map((x) => ({ op: 'patch_clip', id: x.id, patch })), label))
  let lockScale = $state(true)
  const pro = $derived(S.mode === 'professional'), easy = $derived(S.mode === 'easy')
  const XF = $derived([['x', T('Position X'), -5, 5, 100, '%', [-1, 1]], ['y', T('Position Y'), -5, 5, 100, '%', [-1, 1]]] as const)
  const quick = [['exposure', 'stops', 0], ['contrast', 'amount', 0], ['highlights', 'amount', 0], ['shadows', 'amount', 0], ['temperature', 'amount', 0], ['tint', 'amount', 0], ['saturation', 'amount', 1], ['vibrance', 'amount', 0]] as [string, string, number][]
  const colorIds = $derived(new Set(st.defs('effect').filter((d) => d.category === 'Color').map((d) => d.id)))
  function quickSet(id: string, p: string, v: number) { const e = c!.effects.find((x) => x.effect === id); e ? st.live('q:' + id + c!.id, { op: 'update_effect', clip_id: c!.id, effect_id: e.id, params: { [p]: v } }, 'Colour') : st.live('q:' + id + c!.id, { op: 'add_effect', clip_id: c!.id, effect: id, params: { [p]: v }, id: 'q' + id.slice(0, 5) + c!.id.slice(0, 6) }, 'Colour') }
</script>
{#if !c}
  <div class="empty"><Icon n="sliders" s={26} /><p>{S.doc ? T('Select a clip to change its position, look and sound.') : ''}</p>
    {#if S.project}<div class="row wrap" style="justify-content:center"><span class="chip num">{S.project.settings.width}×{S.project.settings.height}</span><span class="chip num">{+st.fpsOf(S.fps).toFixed(2)} fps</span><button class="btn quiet" onclick={() => (S.modal = 'project')}>{T('Project settings')}</button></div>{/if}</div>
{:else}
  <div class="insp">
    <div class="hd"><span class="cut grow" title={c.name}>{many.length > 1 ? T('{0} clips', many.length) : c.name}</span><span class="dim sm num">{secs(c.duration).toFixed(2)}s</span></div>
    <div class="tabs" role="tablist">{#each tabs as [id, l]}<button role="tab" aria-selected={S.tab === id} class:on={S.tab === id} onclick={() => (S.tab = id)}>{T(l)}{#if id === 'effects' && c.effects.length}<i>{c.effects.length}</i>{/if}</button>{/each}</div>
    <div class="scroll grow">
      {#if S.tab === 'text' && c.content.type === 'text'}
        {#key c.id}<TextEdit clip={c} />{/key}
        <div style="padding:12px" class="row wrap"><button class="btn" onclick={() => st.savePreset('text', c.content.text, c.name)}><Icon n="star" />{T('Save as preset')}</button><button class="btn quiet" onclick={() => (S.ws = 'typography')}>{T('Open Typography Studio')}</button></div>
      {:else if S.tab === 'clip'}
        {#if vis && c.content.type !== 'adjustment'}
          <Section title={T('Position and size')}>
            {#snippet side()}<button class="ib sm" title={T('Reset')} aria-label={T('Reset')} onclick={() => st.edit([...['x', 'y', 'scale_x', 'scale_y', 'rotation', 'opacity'].filter((p) => c.keyframes?.[p]).map((prop) => ({ op: 'clear_keyframes', clip_id: c.id, prop })), { op: 'patch_clip', id: c.id, patch: { transform: { x: 0, y: 0, scale_x: 1, scale_y: 1, rotation: 0, opacity: 1 } } }], 'Reset transform')}><Icon n="reset" s={14} /></button>{/snippet}
            {#each XF as [p, l, a, b, k, u, s]}<Num label={l} value={val(c, p)} min={a} max={b} soft={[...s]} scale={k} unit={u} def={0} oninput={(v) => put({ [p]: v })} onend={st.seal} keyed={!!c.keyframes?.[p]?.length} atkey={!!near(c, p)} onkey={easy ? undefined : () => key(p)} />{/each}
            <Num label={lockScale ? T('Scale') : T('Width')} value={val(c, 'scale_x')} min={0} max={50} soft={[0, 3]} scale={100} unit="%" def={1} oninput={(v) => put(lockScale ? { scale_x: v, scale_y: (v * val(c, 'scale_y')) / (val(c, 'scale_x') || 1) || v } : { scale_x: v })} onend={st.seal} keyed={!!c.keyframes?.scale_x?.length} atkey={!!near(c, 'scale_x')} onkey={easy ? undefined : () => key('scale_x', ...(lockScale ? ['scale_y'] : []))} />
            {#if !lockScale}<Num label={T('Height')} value={val(c, 'scale_y')} min={0} max={50} soft={[0, 3]} scale={100} unit="%" def={1} oninput={(v) => put({ scale_y: v })} onend={st.seal} keyed={!!c.keyframes?.scale_y?.length} atkey={!!near(c, 'scale_y')} onkey={() => key('scale_y')} />{/if}
            <Num label={T('Rotation')} value={val(c, 'rotation')} min={-36000} max={36000} soft={[-180, 180]} unit="°" def={0} oninput={(v) => put({ rotation: v })} onend={st.seal} keyed={!!c.keyframes?.rotation?.length} atkey={!!near(c, 'rotation')} onkey={easy ? undefined : () => key('rotation')} />
            <Num label={T('Opacity')} value={val(c, 'opacity')} min={0} max={1} scale={100} unit="%" def={1} oninput={(v) => put({ opacity: v })} onend={st.seal} keyed={!!c.keyframes?.opacity?.length} atkey={!!near(c, 'opacity')} onkey={easy ? undefined : () => key('opacity')} />
            <div class="row wrap">{#if !easy}<label class="check sm"><input type="checkbox" bind:checked={lockScale} />{T('Keep proportions')}</label>{/if}
              <button class="btn sm end" class:on={c.transform.flip_h} aria-pressed={c.transform.flip_h} onclick={() => patchAll({ transform: { flip_h: !c.transform.flip_h } }, 'Flip')}>{T('Mirror')}</button><button class="btn sm" class:on={c.transform.flip_v} aria-pressed={c.transform.flip_v} onclick={() => patchAll({ transform: { flip_v: !c.transform.flip_v } }, 'Flip')}>{T('Upside down')}</button></div>
            {#if c.content.type === 'media'}<div class="seg">{#each [['fit', 'Fit'], ['fill', 'Fill'], ['stretch', 'Stretch']] as [v, l]}<button class="grow" class:on={c.transform.fit === v} aria-pressed={c.transform.fit === v} onclick={() => patchAll({ transform: { fit: v } }, 'Fit')}>{T(l)}</button>{/each}</div>{/if}
          </Section>
          {#if c.content.type === 'media'}<Section title={T('Crop')} open={['crop_l', 'crop_t', 'crop_r', 'crop_b'].some((p) => c.transform[p] || c.keyframes?.[p])}>{#each [['crop_l', 'Left'], ['crop_r', 'Right'], ['crop_t', 'Top'], ['crop_b', 'Bottom']] as [p, l]}<Num label={T(l)} value={val(c, p)} min={0} max={1} scale={100} unit="%" def={0} oninput={(v) => put({ [p]: v }, 'Crop')} onend={st.seal} keyed={!!c.keyframes?.[p]?.length} atkey={!!near(c, p)} onkey={easy ? undefined : () => key(p)} />{/each}</Section>{/if}
        {/if}
        {#if vis && c.content.type !== 'adjustment'}<Section title={T('Motion blur')} open={!!c.motion_blur}><label class="check sm"><input type="checkbox" checked={!!c.motion_blur} onchange={(e) => patchAll({ motion_blur: e.currentTarget.checked ? 0.5 : 0 }, 'Motion blur')} />{T('Blur this layer along its movement')}</label>
          {#if c.motion_blur}<Num label={T('Shutter')} value={c.motion_blur} min={0.05} max={4} soft={[0.05, 2]} def={0.5} scale={360} unit="°" oninput={(v) => patchAll({ motion_blur: v }, 'Motion blur', 'mb')} onend={st.seal} />{/if}</Section>{/if}
        {#if c.content.type === 'overlay'}{@const d = st.def('overlay', c.content.overlay_id)}{#if d}<Section title={N(d.name)}>
          {#snippet side()}<button class="ib sm" title={T('Save as preset')} aria-label={T('Save as preset')} onclick={() => st.savePreset('overlay', { content: c.content, blend: c.blend }, N(d.name))}><Icon n="star" s={14} /></button>{/snippet}
          {#if d.presets.length}<div class="row wrap" style="gap:4px">{#each d.presets as p}<button class="chip" onclick={() => st.patchClip(c, { content: { params: p.params } }, 'Overlay preset')}>{N(p.name)}</button>{/each}</div>{/if}
          <Params def={d} params={c.content.params} keyframes={keysIn(c, 'overlay')} {at} onchange={(p, v) => putIn(c, 'overlay.' + p, v)} onend={st.seal} onkey={easy ? undefined : (p) => void ly.toggleKey(c, ly.single(c, 'overlay.' + p))} />
          <Num label={T('Speed')} value={c.speed} min={0.05} max={20} soft={[0.1, 4]} unit="×" def={1} oninput={(v) => st.live('os:' + c.id, { op: 'set_speed', id: c.id, speed: v }, 'Speed')} onend={st.seal} /><p class="dim sm">{T('Overlays are generated, so they loop for as long as the clip lasts.')}</p></Section>{/if}{/if}
        {#if c.content.type === 'solid'}<Section title={T('Colour')}><label class="row"><input type="color" value={c.content.color} oninput={(e) => st.patchClip(c, { content: { color: e.currentTarget.value } }, 'Colour', 'solid')} onchange={st.seal} /><span class="num sm">{c.content.color}</span></label></Section>{/if}
        {#if vis}<Section title={T('Blend')} open={c.blend !== 'normal' || pro}><select class="in" aria-label={T('Blend mode')} value={c.blend} onchange={(e) => patchAll({ blend: e.currentTarget.value }, 'Blend mode')}>{#each S.boot.blend_modes as b}<option value={b}>{N(b)}</option>{/each}</select>
          {#if /stencil|silhouette/.test(c.blend)}<p class="dim sm">{T('This clip now masks the layers below it.')}</p>{/if}</Section>
          <Section title={T('Transitions')}>
            {#each [['start', c.transition_in, 'At the start'], ['end', c.transition_out, 'At the end']] as const as [edge, tr, l]}
              {#if tr}{@const d = st.def('transition', tr.kind)}<div class="tr"><div class="row"><b class="cut grow">{d ? N(d.name) : tr.kind}</b><span class="dim sm">{T(l)}</span><button class="ib sm" aria-label={T('Remove')} onclick={() => st.edit({ op: 'set_transition', clip_id: c.id, edge, transition: null })}><Icon n="x" s={13} /></button></div>
                <Num label={T('Length')} value={secs(tr.duration)} min={0.04} max={20} soft={[0.1, 3]} unit="s" def={0.6} oninput={(v) => st.live('td:' + c.id + edge, { op: 'set_transition', clip_id: c.id, edge, transition: { ...tr, duration: Math.min(c.duration, ticks(v)) } }, 'Transition length')} onend={st.seal} />
                {#if d && !easy}{@const w = edge === 'start' ? 'in' : 'out'}<KNum clip={c} prop={w + '.progress'} label={T('Progress')} scale={100} unit="%" /><Params def={d} params={tr?.params ?? {}} keyframes={keysIn(c, w)} {at} onchange={(p, v) => putIn(c, `${w}.${p}`, v)} onend={st.seal} onkey={(p) => void ly.toggleKey(c, ly.single(c, `${w}.${p}`))} />{/if}</div>{/if}
            {/each}
            {#if !c.transition_in && !c.transition_out}<button class="btn" onclick={() => { S.left = 'transitions'; S.ws = 'edit' }}><Icon n="swap" />{T('Choose a transition')}</button>{/if}</Section>{/if}
        <Section title={T('Timing')} open={!vis || !!c.speed_ramp?.length || c.speed !== 1}>
          <div class="row sm mut"><span>{T('Starts')}</span><span class="num">{st.timecode(c.start)}</span><span class="end">{T('Lasts')}</span><span class="num">{st.timecode(c.duration)}</span></div>
          {#if m && m.kind !== 'image' && !c.freeze || c.content.type === 'sequence'}<Num label={T('Speed')} value={c.speed} min={0.05} max={20} soft={[0.1, 4]} unit="×" def={1} oninput={(v) => st.live('sp:' + c.id, { op: 'set_speed', id: c.id, speed: v, ripple: !!S.settings.timeline.ripple }, 'Speed')} onend={st.seal} />
            <div class="row wrap"><button class="btn sm" onclick={() => (S.modal = 'speed')}><Icon n="clock" />{T('Speed ramp')}</button><button class="btn sm" class:on={c.reverse} aria-pressed={c.reverse} onclick={st.reverse}>{T('Reverse')}</button></div>
            {#if snd}<label class="check sm"><input type="checkbox" checked={c.audio.keep_pitch} onchange={(e) => patchAll({ audio: { keep_pitch: e.currentTarget.checked } }, 'Pitch')} />{T('Keep the pitch when speed changes')}</label>{/if}{/if}
        </Section>
        {#if Object.keys(c.keyframes ?? {}).length}<Section title={T('Keyframes')}>{#each Object.entries(c.keyframes!) as [p, k] (p)}{@const r = ly.range(c, p)}{#if k.length}<KeyGraph clip={c} prop={p} keys={k} min={r[0]} max={r[1]} label={p.includes('.') ? ly.nameOf(c, p) : N(p)} />{/if}{/each}</Section>{/if}
        {#if m && !easy}<Section title={T('File')} open={false}><div class="sm mut ltr path">{m.path}</div><div class="row wrap"><span class="chip num">{m.codec}</span>{#if m.width}<span class="chip num">{m.width}×{m.height}</span>{/if}{#if m.fps && m.kind === 'video'}<span class="chip num">{+st.fpsOf(m.fps).toFixed(3)} fps</span>{/if}</div><button class="btn sm" onclick={() => shell.reveal(m.path)}>{T('Show file')}</button></Section>{/if}
      {:else if S.tab === 'effects'}
        <div class="pad"><div class="row"><button class="btn grow" onclick={() => { S.left = 'effects'; S.ws = 'edit' }}><Icon n="plus" s={14} />{T('Add effect')}</button><button class="btn quiet" disabled={!c.effects.length} onclick={() => st.savePreset('stack', c.effects, c.name)}>{T('Save look')}</button></div>
          <EffectStack clip={c} />{#if !c.effects.length}<p class="mut sm" style="text-align:center;padding:16px">{T('No effects yet. Click one in the Effects panel, or drag it onto the clip.')}</p>{/if}</div>
      {:else if S.tab === 'color'}
        <Section title={T('Basic correction')}>{#each quick as [id, p, zero]}{@const d = st.def('effect', id)}{@const pd = d?.params.find((x) => x.id === p) ?? d?.params[0]}{#if d && pd}{@const e = c.effects.find((x) => x.effect === id)}<Num label={N(d.name)} value={+(e?.params[pd.id] ?? zero)} min={pd.min} max={pd.max} def={zero} oninput={(v) => quickSet(id, pd.id, v)} onend={st.seal} />{/if}{/each}</Section>
        <Section title={T('Grades')}><div class="row wrap" style="gap:4px">{#each S.boot.stacks.filter((s: any) => s.kind === 'grade') as g}<button class="chip" onclick={() => st.edit({ op: 'set_effects', clip_id: c.id, effects: [...c.effects.filter((e) => !colorIds.has(e.effect)), ...g.effects.map((e: any) => ({ ...e, id: st.uid() }))] }, 'Apply grade')}>{N(g.name)}</button>{/each}</div></Section>
        <div class="pad"><div class="row wrap">{#each [['curves', 'Curves'], ['color_wheels', 'Colour wheels'], ['selective_color', 'Selective colour'], ['lut', 'LUT']] as [id, l]}{#if st.def('effect', id)}<button class="btn sm" onclick={() => st.edit({ op: 'add_effect', clip_id: c.id, effect: id })}><Icon n="plus" s={13} />{T(l)}</button>{/if}{/each}</div><EffectStack clip={c} only={(d) => d.category === 'Color'} /></div>
      {:else if S.tab === 'audio'}
        <Section title={T('Level')}>
          <Num label={T('Volume')} value={val(c, 'volume')} min={-60} max={24} soft={[-40, 12]} unit="dB" def={0} oninput={(v) => put({ volume: v }, 'Volume')} onend={st.seal} keyed={!!c.keyframes?.volume?.length} atkey={!!near(c, 'volume')} onkey={easy ? undefined : () => key('volume')} />
          <Num label={T('Pan')} value={val(c, 'pan')} min={-1} max={1} scale={100} def={0} oninput={(v) => put({ pan: v }, 'Pan')} onend={st.seal} keyed={!!c.keyframes?.pan?.length} atkey={!!near(c, 'pan')} onkey={easy ? undefined : () => key('pan')} />
          <Num label={T('Fade in')} value={secs(c.audio.fade_in)} min={0} max={Math.max(0.1, secs(c.duration))} soft={[0, Math.min(10, secs(c.duration))]} unit="s" def={0} oninput={(v) => patchAll({ audio: { fade_in: ticks(v) } }, 'Fade', 'fi')} onend={st.seal} /><Num label={T('Fade out')} value={secs(c.audio.fade_out)} min={0} max={Math.max(0.1, secs(c.duration))} soft={[0, Math.min(10, secs(c.duration))]} unit="s" def={0} oninput={(v) => patchAll({ audio: { fade_out: ticks(v) } }, 'Fade', 'fo')} onend={st.seal} />
          <label class="check sm"><input type="checkbox" checked={c.audio.muted} onchange={(e) => patchAll({ audio: { muted: e.currentTarget.checked } }, 'Mute')} />{T('Mute')}</label></Section>
        <Section title={T('Ducking')} open={c.audio.duck > 0}><Num label={T('Lower by')} value={c.audio.duck} min={0} max={36} unit="dB" def={0} oninput={(v) => patchAll({ audio: { duck: v } }, 'Ducking', 'dk')} onend={st.seal} /><p class="dim sm">{T('This clip gets quieter while other clips are speaking or playing.')}</p></Section>
        <Section title={T('Processors')}><Chain chain={c.audio.chain} onchange={(ch) => st.patchClip(c, { audio: { chain: ch } }, 'Sound processing', 'chain')} onend={st.seal} /></Section>
        {#if m?.has_audio}<div class="pad"><button class="btn" onclick={() => st.attempt(() => rpc('beat_analyze', { media_id: m!.id }))}><Icon n="beat" />{T('Find beats')}</button></div>{/if}
      {/if}
    </div>
  </div>
{/if}
<style>.insp { display: flex; flex-direction: column; height: 100%; min-height: 0 } .hd { display: flex; gap: 8px; align-items: center; padding: 10px 14px 6px; font-weight: 600 } .hd .sm { font-weight: 400 } .tabs { display: flex; padding: 0 8px; border-bottom: 1px solid var(--line); flex: none } .tabs button { flex: 1; text-align: center; padding: 7px 4px; color: var(--fg2); border-bottom: 2px solid transparent } .tabs button:hover { color: var(--fg) } .tabs .on { color: var(--fg); border-color: var(--accent2) } .tabs i { font-style: normal; font-size: 11px; background: var(--s4); border-radius: 9px; padding: 0 5px; margin-inline-start: 4px } .pad { padding: 12px; display: grid; gap: 8px } .tr { background: var(--s2); border: 1px solid var(--line); border-radius: 8px; padding: 6px 8px; display: grid; gap: 4px } .path { overflow-wrap: anywhere; user-select: text }</style>
