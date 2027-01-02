<script lang="ts">
  // Lyric video: paste words, tap them along with the song, pick one style for the whole video.
  import { untrack } from 'svelte'
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import { rpc } from '../lib/rpc'
  import { TPS, type LyricEdit, type LyricLine } from '../lib/types'
  import Icon from './Icon.svelte'
  import Num from './Num.svelte'
  import Section from './Section.svelte'
  import Thumb from './Thumb.svelte'
  const NEW: LyricEdit = { style: 'night_carnival', lines: [], font_arabic: '', font_latin: '', color: '', size: 1, intensity: 0.7, background: 'stock', media_ids: [], folder: '' }
  const write = (l: LyricLine[]) => l.map((x, i) => (x.section && i ? '\n' : '') + x.text).join('\n')
  const split = (s: string) => s.replaceAll('/', ' ').split(/\s+/).filter(Boolean)
  let o = $state.raw<LyricEdit>(NEW), text = $state(''), times = $state.raw<number[]>([]), busy = $state(false), seen = ''
  // Follow the project: opening another one, undo, or an edit by Monster AI.
  $effect(() => { const l = S.project?.lyrics, k = S.project?.id + JSON.stringify(l ?? null); untrack(() => { if (k === seen) return; const first = !seen; seen = k; if (l) { o = l; text = write(l.lines); times = l.lines.flatMap((x) => x.words) } else if (!first) { o = { ...o, folder: '' } } }) })
  const rows = $derived.by(() => { let i = 0; return text.split('\n').map((t) => t.trim()).filter((t) => split(t).length).map((t) => { const words = split(t), at = i; i += words.length; return { text: t, words, at } }) })
  const all = $derived(rows.flatMap((r) => r.words)), timed = $derived(all.length > 0 && times.length === all.length)
  const hasBeats = $derived(S.tracks.some((t) => t.clips.some((c) => c.content.type === 'media' && S.project?.beats[c.content.media_id])))
  const pics = $derived((S.project?.media ?? []).filter((m) => m.kind !== 'audio'))
  const song = $derived(S.tracks.some((t) => t.clips.some((c) => st.hasSound(c))))
  let end = $derived(Math.max(S.duration, (times.at(-1) ?? 0) + TPS))
  const arabic = $derived(S.fonts.filter((f) => f.arabic))

  // Tapping: `tap.from` is the first word being timed and `tap.to` the one after the last.
  let tap = $state.raw<{ from: number; to: number; got: number[] } | null>(null)
  async function start(from = 0, to = all.length) {
    const t = from && timed ? Math.max(times[from - 1], times[from] - 2 * TPS) : to < all.length && timed ? Math.max(0, times[from] - 2 * TPS) : S.t >= S.duration - TPS ? 0 : S.t
    tap = { from, to, got: [] }; st.seek(t); await st.play()
  }
  function hit() {
    if (!tap) return
    const got = [...tap.got, Math.max(tap.got.at(-1) ?? 0, Math.round(S.t))]
    if (got.length < tap.to - tap.from) return void (tap = { ...tap, got })
    const next = [...times]; next.length = all.length; got.forEach((v, i) => (next[tap!.from + i] = v))
    tap = null; void st.pause(); times = ordered(next)
  }
  const ordered = (l: number[]) => { let a = 0; return l.map((v) => (a = Math.max(a, v ?? 0))) }
  const cancel = () => { tap = null; void st.pause() }
  function keys(e: KeyboardEvent) { if (!tap) return; if (e.code === 'Space' || e.key === 'Enter') { e.preventDefault(); e.stopImmediatePropagation(); if (!e.repeat) hit() } else if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); cancel() } }
  const flat = (l: LyricLine[]) => l.flatMap((x) => x.words)
  const spread = () => st.attempt(async () => { const from = S.t < S.duration - TPS ? S.t : 0; times = flat(await rpc('lyric_times', { text, from, to: S.duration > from + TPS ? S.duration : from + all.length * 0.5 * TPS, snap: hasBeats })) })
  const snap = () => st.attempt(async () => { times = flat(await rpc('lyric_times', { text, times, to: end, snap: true })) })
  const shift = (i: number, d: number) => (times = times.map((v, j) => (j === i ? st.clamp(v + d * st.frameLen(), times[i - 1] ?? 0, times[i + 1] ?? Infinity) : v)))
  const moveAll = (d: number) => (times = ordered(times.map((v) => Math.max(0, v + d * st.frameLen()))))
  async function build() {
    busy = true
    await st.attempt(async () => {
      const lines = await rpc<LyricLine[]>('lyric_times', { text, times, to: end })
      await rpc('lyric_build', { options: { ...o, lines } })
      await st.reload(); st.toast(T('The lyric video is on the timeline. Every layer can be edited.'), 'ok')
      if (S.t < times[0] || S.t > end) st.seek(times[0] + 0.5 * TPS)
    })
    busy = false
  }
  let open = $state(-1)
</script>
<svelte:window onkeydowncapture={keys} />
<div class="lp scroll">
  <div class="p">
    <h3>{T('1. Lyrics')}</h3>
    <textarea class="in" rows="7" dir="auto" aria-label={T('Lyrics')} placeholder={T('Paste the lyrics here')} bind:value={text} disabled={!!tap}></textarea>
    <p class="dim sm">{T('One line for each phrase. An empty line starts a new verse, and / starts a new row.')}</p>
    <h3>{T('2. Timing')}</h3>
    {#if tap}
      <button class="btn pri hit" onpointerdown={hit}><bdi>{all[tap.from + tap.got.length]}</bdi><small>{T('Press Space, or click here, when this word is sung')}</small></button>
      <div class="row"><span class="num sm mut">{tap.got.length} / {tap.to - tap.from}</span><span class="grow cut sm mut" dir="auto">{all.slice(tap.from + tap.got.length + 1, tap.from + tap.got.length + 5).join(' ')}</span><button class="btn quiet" onclick={cancel}>{T('Cancel')}</button></div>
    {:else}
      {#if !song}<p class="warn sm">{T('Put your song on the timeline first, so that you can hear it while tapping.')}</p>{/if}
      <div class="row wrap"><button class="btn" class:pri={!timed} disabled={!all.length || !S.duration} onclick={() => start()}><Icon n="beat" />{T('Tap along')}</button><button class="btn" disabled={!all.length} onclick={spread}>{T('Spread evenly')}</button>{#if hasBeats}<button class="btn" disabled={!timed} onclick={snap}>{T('Snap to beats')}</button>{/if}</div>
      <p class="dim sm">{T('Tapping starts at the playhead: {0}', st.timecode(S.t))}</p>
      {#if times.length && !timed}<p class="warn sm">{T('The words changed, so they need new times.')}</p>{/if}
      {#if timed}
        <div class="row sm"><span class="mut grow">{T('Move all words')}</span><button class="btn sm" aria-label={T('Earlier')} title={T('Earlier')} onclick={() => moveAll(-1)}>−</button><button class="btn sm" aria-label={T('Later')} title={T('Later')} onclick={() => moveAll(1)}>+</button></div>
        <div class="lines">{#each rows as r, i (i)}
          <div class="ln" class:on={S.t >= times[r.at] && S.t < (times[r.at + r.words.length] ?? Infinity)}><button class="grow row" onclick={() => { open = open === i ? -1 : i; st.seek(times[r.at]) }} aria-expanded={open === i}><span class="num dim sm">{st.clock(times[r.at] / TPS)}</span><bdi class="cut">{r.text}</bdi></button><button class="ib sm" title={T('Tap this line again')} aria-label={T('Tap this line again')} onclick={() => start(r.at, r.at + r.words.length)}><Icon n="reset" s={13} /></button></div>
          {#if open === i}<div class="wd">{#each r.words as w, j}{@const k = r.at + j}<bdi class="cut">{w}</bdi><button class="btn sm" aria-label={T('{0} earlier', w)} onclick={() => shift(k, -1)}>−</button><input class="in num" type="number" step="0.05" min="0" aria-label={T('Time of {0}', w)} value={+(times[k] / TPS).toFixed(2)} onchange={(e) => { const v = e.currentTarget.valueAsNumber; if (v >= 0) times = ordered(times.map((x, n) => (n === k ? Math.round(v * TPS) : x))) }} /><button class="btn sm" aria-label={T('{0} later', w)} onclick={() => shift(k, 1)}>+</button>{/each}</div>{/if}
        {/each}</div>{/if}
    {/if}
    <h3>{T('3. Style for the whole video')}</h3>
    <div class="st">{#each S.boot.lyric_styles as x (x.id)}<button class:on={o.style === x.id} aria-pressed={o.style === x.id} onclick={() => (o = { ...o, style: x.id })} title={T(x.description)}><Thumb cmd="sample_project" args={{ kind: 'lyrics', id: x.id }} n={18} w={280} /><span>{T(x.name)}</span></button>{/each}</div>
    <p class="mut sm">{T(S.boot.lyric_styles.find((x: any) => x.id === o.style)?.description ?? '')}</p>
  </div>
  <Section title={T('Background')}>
    <div class="seg">{#each [['stock', 'Drawn scenes'], ['media', 'My media'], ['none', 'Keep mine']] as const as [v, l]}<button class="grow" class:on={o.background === v} aria-pressed={o.background === v} onclick={() => (o = { ...o, background: v })}>{T(l)}</button>{/each}</div>
    {#if o.background === 'media'}{#if pics.length}<p class="dim sm">{T('One is used for each verse, in this order.')}</p><div class="md">{#each pics as m (m.id)}<label class="check sm"><input type="checkbox" checked={o.media_ids.includes(m.id)} onchange={(e) => (o = { ...o, media_ids: e.currentTarget.checked ? [...o.media_ids, m.id] : o.media_ids.filter((x) => x !== m.id) })} /><span class="cut">{m.name}</span>{#if o.media_ids.includes(m.id)}<b class="num">{o.media_ids.indexOf(m.id) + 1}</b>{/if}</label>{/each}</div>{:else}<button class="btn" onclick={() => st.importMedia()}><Icon n="import" />{T('Import media')}</button>{/if}
    {:else if o.background === 'none'}<p class="dim sm">{T('The layers already under the lyrics stay visible.')}</p>{/if}
  </Section>
  <Section title={T('Words')}>
    <Num label={T('Size')} value={o.size} min={0.2} max={4} soft={[0.4, 2]} scale={100} unit="%" def={1} oninput={(v) => (o = { ...o, size: v })} />
    <Num label={T('Hits')} value={o.intensity} min={0} max={1} scale={100} unit="%" def={0.7} oninput={(v) => (o = { ...o, intensity: v })} />
    <label><span class="mut sm">{T('Arabic font')}</span><select class="in" value={o.font_arabic} onchange={(e) => (o = { ...o, font_arabic: e.currentTarget.value })}><option value="">{T('From the style')}</option>{#each arabic as f}<option>{f.name}</option>{/each}</select></label>
    <label><span class="mut sm">{T('Latin font')}</span><select class="in" value={o.font_latin} onchange={(e) => (o = { ...o, font_latin: e.currentTarget.value })}><option value="">{T('From the style')}</option>{#each S.fonts as f}<option>{f.name}</option>{/each}</select></label>
    <div class="row sm"><label class="check"><input type="checkbox" checked={!!o.color} onchange={(e) => (o = { ...o, color: e.currentTarget.checked ? '#ffffff' : '' })} />{T('Own colour')}</label>{#if o.color}<input type="color" aria-label={T('Colour')} value={o.color} oninput={(e) => (o = { ...o, color: e.currentTarget.value })} />{/if}<button class="btn quiet sm end" onclick={() => st.installFonts()}><Icon n="plus" s={14} />{T('Font')}</button></div>
  </Section>
</div>
<div class="go"><button class="btn pri" disabled={!timed || busy || !!tap || !!S.draft || (o.background === 'media' && !o.media_ids.length)} onclick={build}>{busy ? T('Building…') : S.project?.lyrics ? T('Update the whole video') : T('Build lyric video')}</button>
  {#if !all.length}<p class="dim sm">{T('Paste the lyrics to begin.')}</p>{:else if !timed}<p class="dim sm">{T('Give the words their times to continue.')}</p>{:else if S.project?.lyrics}<p class="dim sm">{T('This replaces the lyric layers, including changes made to them by hand. Undo brings them back.')}</p>{/if}</div>
<style>
  .lp { flex: 1; min-height: 0 } .p { padding: 10px 12px; display: grid; gap: 8px } h3 { font-size: 13px; margin-top: 4px } textarea { font-size: 15px; line-height: 1.6; resize: vertical } .warn { color: var(--warn) }
  .hit { height: 96px; display: grid; place-items: center; align-content: center; gap: 4px } .hit bdi { font-size: 26px; font-weight: 700 } .hit small { font-weight: 400; opacity: .85; white-space: normal }
  .lines { max-height: 240px; overflow: auto; border: 1px solid var(--line); border-radius: 8px; padding: 4px } .ln { display: flex; align-items: center; border-radius: 6px } .ln:hover { background: var(--s2) } .ln.on { background: var(--s3) } .ln > button:first-child { gap: 10px; padding: 5px 8px; min-width: 0; text-align: start }
  .wd { display: grid; grid-template-columns: 1fr 26px 74px 26px; gap: 4px; align-items: center; padding: 4px 8px 8px }
  .st { display: grid; grid-template-columns: 1fr 1fr; gap: 8px } .st button { border-radius: 8px; overflow: hidden; outline: 1px solid var(--line); text-align: start } .st span { display: block; padding: 5px 8px; font-size: 12px; font-weight: 600 } .st :global(.th) { padding: 0; border-radius: 0 } .st .on { outline: 2px solid var(--accent) }
  .md { display: grid; gap: 4px; max-height: 160px; overflow: auto } .md label { min-width: 0 } .md b { margin-inline-start: auto; color: var(--accent2) } label > span.mut { display: block; margin-bottom: 3px }
  .go { padding: 10px 12px; border-top: 1px solid var(--line); display: grid; gap: 6px }
</style>
