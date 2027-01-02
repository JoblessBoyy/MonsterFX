<script lang="ts">
  // Every property of a title. Works on a clip or on a free-standing style.
  import { S, secs, ticks } from '../lib/store.svelte'
  import * as st from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import { rpc } from '../lib/rpc'
  import { TPS } from '../lib/types'
  import Num from './Num.svelte'
  import Section from './Section.svelte'
  import Icon from './Icon.svelte'
  let { text, duration, start = 0, onchange, onend }: { text: any; duration: number; start?: number; onchange: (patch: any) => void; onend: () => void } = $props()
  const once = (p: any) => { onchange(p); onend() }
  const latin = $derived(S.fonts), arabic = $derived(S.fonts.filter((f) => f.arabic)), weights = $derived([...new Set([text.font_latin, text.font_arabic].flatMap((n) => S.fonts.find((f) => f.name === n)?.weights ?? []))].sort((a, b) => a - b))
  const ANIMS = [['none', 'None'], ['fade', 'Fade'], ['slide_up', 'Slide up'], ['slide_down', 'Slide down'], ['slide_side', 'Slide in reading direction'], ['pop', 'Pop'], ['zoom', 'Zoom'], ['write', 'Write on'], ['typewriter', 'Typewriter'], ['blur', 'Blur'], ['spin', 'Spin'], ['drop', 'Drop'], ['wipe', 'Wipe'], ['explode', 'Explode'], ['glitch', 'Glitch']]
  const UNITS = [['all', 'Everything'], ['line', 'Each line'], ['word', 'Each word'], ['char', 'Each letter']]
  const LOOPS = [['none', 'None'], ['pulse', 'Pulse'], ['wave', 'Wave'], ['float', 'Float'], ['shake', 'Shake'], ['flicker', 'Flicker']]
  const words = $derived(String(text.text).split(/\s+/).filter(Boolean))
  let taps = $state.raw<number[] | null>(null)
  async function even() { const t = await st.attempt(() => rpc('word_times', { text: text.text, duration })); if (t) once({ word_times: t }) }
  function startTaps() { taps = []; st.seek(start); void st.play() }
  function tap() { if (!taps) return; taps = [...taps, Math.max(0, Math.round(S.t - start))]; if (taps.length >= words.length) { once({ word_times: taps }); taps = null; void st.pause() } }
</script>
<div class="tx-main">
  <textarea class="in" rows="3" dir="auto" aria-label={T('Text')} value={text.text} oninput={(e) => onchange({ text: e.currentTarget.value })} onchange={onend}></textarea>
  <div class="two"><label><span class="mut sm">{T('Latin font')}</span><select class="in" value={text.font_latin} onchange={(e) => once({ font_latin: e.currentTarget.value })}>{#each latin as f}<option>{f.name}</option>{/each}</select></label>
    <label><span class="mut sm">{T('Arabic font')}</span><select class="in" value={text.font_arabic} onchange={(e) => once({ font_arabic: e.currentTarget.value })}>{#each arabic as f}<option>{f.name}</option>{/each}</select></label></div>
  <div class="row wrap">
    <select class="in" style="width:auto" aria-label={T('Weight')} value={String(text.weight)} onchange={(e) => once({ weight: +e.currentTarget.value })}>{#each weights.length ? weights : [400, 700] as w}<option value={String(w)}>{w}</option>{/each}</select>
    <div class="seg" role="group" aria-label={T('Alignment')}>{#each [['start', 'Start'], ['center', 'Centre'], ['end', 'End']] as [a, l]}<button class:on={text.align === a} aria-pressed={text.align === a} onclick={() => once({ align: a })}>{T(l)}</button>{/each}</div>
    <button class="btn quiet" onclick={() => st.installFonts()}><Icon n="plus" s={14} />{T('Font')}</button>
  </div>
  <Num label={T('Size')} value={text.size} min={8} max={800} soft={[16, 400]} def={96} oninput={(v) => onchange({ size: v })} {onend} />
</div>
<Section title={T('Arabic and layout')}>
  <div class="two">
    <label><span class="mut sm">{T('Direction')}</span><select class="in" value={text.direction} onchange={(e) => once({ direction: e.currentTarget.value })}><option value="auto">{T('Automatic')}</option><option value="rtl">{T('Right to left')}</option><option value="ltr">{T('Left to right')}</option></select></label>
    <label><span class="mut sm">{T('Digits')}</span><select class="in" value={text.digits} onchange={(e) => once({ digits: e.currentTarget.value })}><option value="as_typed">{T('As typed')}</option><option value="arabic">٠١٢٣٤</option><option value="persian">۰۱۲۳۴</option><option value="latin">01234</option></select></label>
  </div>
  <Num label={T('Kashida')} value={text.kashida} min={0} max={12} step={1} def={0} oninput={(v) => onchange({ kashida: Math.round(v) })} {onend} />
  <Num label={T('Letter spacing')} value={text.letter_spacing} min={-20} max={200} soft={[-10, 60]} def={0} oninput={(v) => onchange({ letter_spacing: v })} {onend} />
  <Num label={T('Word spacing')} value={text.word_spacing} min={-50} max={300} soft={[-20, 120]} def={0} oninput={(v) => onchange({ word_spacing: v })} {onend} />
  <Num label={T('Line spacing')} value={text.line_spacing} min={0.5} max={4} soft={[0.6, 2.5]} def={1.2} oninput={(v) => onchange({ line_spacing: v })} {onend} />
  <Num label={T('Line width')} value={text.wrap} min={0.1} max={1.5} def={0.9} scale={100} unit="%" oninput={(v) => onchange({ wrap: v })} {onend} />
  <Num label={T('Scatter words')} value={text.scatter ?? 0} min={0} max={1} def={0} scale={100} unit="%" oninput={(v) => onchange({ scatter: v })} {onend} />
  <p class="dim sm">{T('Spacing never breaks joined Arabic letters. Kashida stretches the joins instead.')}</p>
</Section>
<Section title={T('Fill and outline')}>
  <div class="row wrap"><label class="row sm"><input type="color" value={text.color} oninput={(e) => onchange({ color: e.currentTarget.value })} onchange={onend} />{T('Colour')}</label>
    <label class="check sm"><input type="checkbox" checked={text.gradient.length > 0} onchange={(e) => once({ gradient: e.currentTarget.checked ? [{ at: 0, color: text.color }, { at: 1, color: '#8b5cf6' }] : [] })} />{T('Gradient')}</label></div>
  {#if text.gradient.length}
    <div class="row wrap">{#each text.gradient as g, i}<input type="color" aria-label={T('Gradient colour {0}', i + 1)} value={g.color} oninput={(e) => onchange({ gradient: text.gradient.map((x: any, j: number) => (j === i ? { ...x, color: e.currentTarget.value } : x)) })} onchange={onend} />{/each}
      {#if text.gradient.length < 6}<button class="ib sm" aria-label={T('Add colour')} onclick={() => { const n = text.gradient.length; once({ gradient: [...text.gradient, { at: 1, color: '#22d3ee' }].map((x: any, i) => ({ ...x, at: i / n })) }) }}><Icon n="plus" s={14} /></button>{/if}
      {#if text.gradient.length > 2}<button class="ib sm" aria-label={T('Remove colour')} onclick={() => { const n = text.gradient.length - 2; once({ gradient: text.gradient.slice(0, -1).map((x: any, i: number) => ({ ...x, at: i / n })) }) }}><Icon n="x" s={14} /></button>{/if}</div>
    <Num label={T('Angle')} value={text.gradient_angle} min={-360} max={360} soft={[0, 360]} unit="°" def={90} oninput={(v) => onchange({ gradient_angle: v })} {onend} />
  {/if}
  <Num label={T('Outline')} value={text.stroke_width} min={0} max={60} soft={[0, 24]} def={0} oninput={(v) => onchange({ stroke_width: v })} {onend} />
  {#if text.stroke_width > 0}<label class="row sm"><input type="color" value={text.stroke_color} oninput={(e) => onchange({ stroke_color: e.currentTarget.value })} onchange={onend} />{T('Outline colour')}</label>{/if}
</Section>
<Section title={T('Shadow, glow and depth')} open={false}>
  <Num label={T('Shadow')} value={text.shadow_opacity} min={0} max={1} scale={100} unit="%" def={0} oninput={(v) => onchange({ shadow_opacity: v })} {onend} />
  {#if text.shadow_opacity > 0}<Num label={T('Blur')} value={text.shadow_blur} min={0} max={200} soft={[0, 80]} def={12} oninput={(v) => onchange({ shadow_blur: v })} {onend} /><Num label="X" value={text.shadow_x} min={-200} max={200} soft={[-60, 60]} def={0} oninput={(v) => onchange({ shadow_x: v })} {onend} /><Num label="Y" value={text.shadow_y} min={-200} max={200} soft={[-60, 60]} def={4} oninput={(v) => onchange({ shadow_y: v })} {onend} /><label class="row sm"><input type="color" value={text.shadow_color} oninput={(e) => onchange({ shadow_color: e.currentTarget.value })} onchange={onend} />{T('Shadow colour')}</label>{/if}
  <Num label={T('Glow')} value={text.glow} min={0} max={5} def={0} oninput={(v) => onchange({ glow: v })} {onend} />
  {#if text.glow > 0}<Num label={T('Glow size')} value={text.glow_radius} min={1} max={200} soft={[1, 100]} def={24} oninput={(v) => onchange({ glow_radius: v })} {onend} /><label class="row sm"><input type="color" value={text.glow_color} oninput={(e) => onchange({ glow_color: e.currentTarget.value })} onchange={onend} />{T('Glow colour')}</label>{/if}
  <Num label={T('3D depth')} value={text.extrude} min={0} max={200} soft={[0, 80]} def={0} oninput={(v) => onchange({ extrude: v })} {onend} />
  {#if text.extrude > 0}<Num label={T('Depth angle')} value={text.extrude_angle} min={-360} max={360} soft={[0, 360]} unit="°" def={45} oninput={(v) => onchange({ extrude_angle: v })} {onend} /><label class="row sm"><input type="color" value={text.extrude_color} oninput={(e) => onchange({ extrude_color: e.currentTarget.value })} onchange={onend} />{T('Depth colour')}</label>{/if}
  <Num label={T('Box')} value={text.box_opacity} min={0} max={1} scale={100} unit="%" def={0} oninput={(v) => onchange({ box_opacity: v })} {onend} />
  {#if text.box_opacity > 0}<Num label={T('Padding')} value={text.box_padding} min={0} max={200} soft={[0, 80]} def={20} oninput={(v) => onchange({ box_padding: v })} {onend} /><Num label={T('Corners')} value={text.box_radius} min={0} max={200} soft={[0, 80]} def={12} oninput={(v) => onchange({ box_radius: v })} {onend} /><label class="row sm"><input type="color" value={text.box_color} oninput={(e) => onchange({ box_color: e.currentTarget.value })} onchange={onend} />{T('Box colour')}</label>{/if}
</Section>
<Section title={T('Animation')}>
  {#each [['anim_in', 'In'], ['anim_out', 'Out']] as [k, l]}
    {@const a = text[k]}
    <div class="two"><label><span class="mut sm">{T(l)}</span><select class="in" value={a.kind} onchange={(e) => once({ [k]: { kind: e.currentTarget.value } })}>{#each ANIMS as [v, n]}<option value={v}>{T(n)}</option>{/each}</select></label>
      <label><span class="mut sm">{T('Animate')}</span><select class="in" value={a.unit} disabled={a.kind === 'none'} onchange={(e) => once({ [k]: { unit: e.currentTarget.value } })}>{#each UNITS as [v, n]}<option value={v}>{T(n)}</option>{/each}</select></label></div>
    {#if a.kind !== 'none'}<Num label={T('Length')} value={secs(a.duration)} min={0.05} max={20} soft={[0.05, Math.max(1, secs(duration))]} unit="s" def={0.6} oninput={(v) => onchange({ [k]: { duration: ticks(v) } })} {onend} />{#if a.unit !== 'all'}<Num label={T('Stagger')} value={a.stagger} min={0} max={1} scale={100} unit="%" def={0.6} oninput={(v) => onchange({ [k]: { stagger: v } })} {onend} />{/if}{/if}
  {/each}
  <label><span class="mut sm">{T('While on screen')}</span><select class="in" value={text.anim_loop} onchange={(e) => once({ anim_loop: e.currentTarget.value })}>{#each LOOPS as [v, n]}<option value={v}>{T(n)}</option>{/each}</select></label>
  {#if text.anim_loop !== 'none'}<Num label={T('Amount')} value={text.loop_amount} min={0} max={3} def={1} oninput={(v) => onchange({ loop_amount: v })} {onend} /><Num label={T('Speed')} value={text.loop_speed} min={0.05} max={8} def={1} oninput={(v) => onchange({ loop_speed: v })} {onend} />{/if}
</Section>
<Section title={T('Lyric timing')} open={text.word_times.length > 0}>
  <p class="mut sm">{T('Words light up or appear at their own time. Tap along with the song, or spread them evenly and adjust.')}</p>
  {#if taps}<button class="btn pri big" onpointerdown={tap}>{T('Tap on each word')}: <bdi>{words[taps.length]}</bdi></button><div class="row"><span class="num sm mut">{taps.length} / {words.length}</span><button class="btn quiet end" onclick={() => { taps = null; void st.pause() }}>{T('Cancel')}</button></div>
  {:else}<div class="row wrap"><button class="btn" onclick={startTaps} disabled={!words.length || !duration}><Icon n="beat" />{T('Tap along')}</button><button class="btn" onclick={even}>{T('Spread evenly')}</button>{#if text.word_times.length}<button class="btn quiet" onclick={() => once({ word_times: [] })}>{T('Clear')}</button>{/if}</div>{/if}
  {#if text.word_times.length}<div class="seg">{#each [['light', 'Light up'], ['appear', 'Appear']] as [v, l]}<button class="grow" class:on={(text.word_mode ?? 'light') === v} aria-pressed={(text.word_mode ?? 'light') === v} onclick={() => once({ word_mode: v })}>{T(l)}</button>{/each}</div>
    <label class="row sm"><input type="color" value={text.highlight_color} oninput={(e) => onchange({ highlight_color: e.currentTarget.value })} onchange={onend} />{T('Highlight colour')}</label>
    <div class="wt">{#each words.slice(0, text.word_times.length) as w, i}<bdi class="cut">{w}</bdi><input class="in num" type="number" step="0.05" min="0" aria-label={T('Time of {0}', w)} value={+(text.word_times[i] / TPS).toFixed(2)} onchange={(e) => once({ word_times: text.word_times.map((x: number, j: number) => (j === i ? Math.round(e.currentTarget.valueAsNumber * TPS) || 0 : x)) })} />{/each}</div>{/if}
</Section>
<style>.tx-main { padding: 12px; display: grid; gap: 8px; border-bottom: 1px solid var(--line) } textarea { font-size: 15px } .two { display: grid; grid-template-columns: 1fr 1fr; gap: 8px } label > span { display: block; margin-bottom: 3px } .wt { display: grid; grid-template-columns: 1fr 84px; gap: 4px 10px; align-items: center; max-height: 220px; overflow: auto; margin-top: 6px }</style>
