<script lang="ts">
  // Filmstrip and waveform of a clip, drawn only for the part that is on screen.
  import { S, secs, mediaOf } from '../lib/store.svelte'
  import { image } from '../lib/rpc'
  import { sourceOffset } from '../lib/ease'
  import { peaks } from '../lib/peaks'
  import { TPS, type Clip } from '../lib/types'
  let { clip, width, height, from, view, px, sound }: { clip: Clip; width: number; height: number; from: number; view: number; px: number; sound: boolean } = $props()
  let cv = $state<HTMLCanvasElement>()
  const m = $derived(mediaOf(clip)), pic = $derived(!!m && m.kind !== 'audio' && !sound && !S.missing.has(m.id) && S.settings.timeline?.thumbs !== false), wave = $derived(!!m?.has_audio && !S.missing.has(m.id) && S.settings.timeline?.waveforms !== false && (sound || height > 44))
  const x0 = $derived(Math.max(0, Math.floor(from / 256) * 256)), w = $derived(Math.max(0, Math.min(width - x0, view + 512)))
  let strip = $state.raw<ImageBitmap | null>(null), pk = $state.raw<Int8Array | null>(null)
  const n = $derived(!m || m.kind === 'image' ? 1 : Math.min(60, Math.max(2, Math.ceil(secs(m.duration) / Math.max(1, secs(m.duration) / 60)))))
  $effect(() => { if (!pic || !m) { strip = null; return } let live = true; image('strip', { id: m.id, n, h: 72 }).then((u) => fetch(u)).then((r) => r.blob()).then(createImageBitmap).then((b) => live && (strip = b)).catch(() => {}); return () => (live = false) })
  $effect(() => { if (!wave || !m) { pk = null; return } let live = true; peaks(m.id).then((p) => live && (pk = p)).catch(() => {}); return () => (live = false) })
  const src = (t: number) => clip.source_in + (clip.freeze ? 0 : sourceOffset(clip, t))
  const len = $derived(src(clip.duration) - clip.source_in)
  const at = (x: number) => { const t = src(Math.min(clip.duration, (x / px) * TPS)); return clip.reverse ? clip.source_in * 2 + len - t : t }
  $effect(() => {
    if (!cv || w < 1) return
    const d = devicePixelRatio || 1
    cv.width = w * d; cv.height = height * d
    const g = cv.getContext('2d')!
    g.scale(d, d)
    if (strip && m) {
      const fw = strip.width / n, tw = Math.max(20, (height * fw) / strip.height)
      for (let x = Math.floor(x0 / tw) * tw; x < x0 + w; x += tw) { const i = m.duration ? Math.min(n - 1, Math.max(0, Math.floor((at(x + tw / 2) / m.duration) * n))) : 0; g.drawImage(strip, i * fw, 0, fw, strip.height, x - x0, 0, tw, height) }
    }
    if (pk && m) {
      const wh = sound ? height : Math.min(18, height * 0.36), mid = height - wh / 2, a = clip.audio, gain = 10 ** (a.volume / 20)
      if (!sound) { g.fillStyle = '#000a'; g.fillRect(0, height - wh, w, wh) }
      g.fillStyle = a.muted ? '#ffffff40' : sound ? '#a7f3d0' : '#d8ccff'
      let p = at(x0)
      for (let x = 0; x < w; x++) {
        const q = at(x0 + x + 1); let lo = 0, hi = 0
        const i0 = Math.max(0, Math.floor((Math.min(p, q) / TPS) * 100)), i1 = Math.min(pk.length / 2 - 1, Math.floor((Math.max(p, q) / TPS) * 100))
        for (let i = i0; i <= i1; i++) { lo = Math.min(lo, pk[i * 2]); hi = Math.max(hi, pk[i * 2 + 1]) }
        p = q
        const t = ((x0 + x) / px) * TPS, f = Math.min(1, a.fade_in ? t / a.fade_in : 1, a.fade_out ? (clip.duration - t) / a.fade_out : 1) * gain
        const y0 = Math.max(-1, Math.min(0, (lo / 127) * f)), y1 = Math.min(1, Math.max(0, (hi / 127) * f))
        g.fillRect(x, mid - (y1 * wh) / 2, 1, Math.max(1, ((y1 - y0) * wh) / 2))
      }
    }
  })
</script>
<canvas bind:this={cv} style:left="{x0}px" style:width="{w}px" style:height="{height}px"></canvas>
<style>canvas { position: absolute; top: 0; pointer-events: none }</style>
