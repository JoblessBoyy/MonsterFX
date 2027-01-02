<script lang="ts">
  // A slider for one number of a clip, with its keyframes: a clip property, `text.…`, `overlay.…`, `in.…` or `out.…`.
  import * as ly from '../lib/layers.svelte'
  import { S, clamp, seal } from '../lib/store.svelte'
  import type { Clip } from '../lib/types'
  import Num from './Num.svelte'
  let { clip, prop, label, soft, scale = 1, unit = '', def, step }: { clip: Clip; prop: string; label: string; soft?: [number, number]; scale?: number; unit?: string; def?: number; step?: number } = $props()
  const q = $derived(ly.single(clip, prop)), r = $derived(ly.range(clip, prop)), keys = $derived(ly.keysOf(clip, undefined, prop))
</script>
<Num {label} value={ly.val(clip, undefined, prop)} min={r[0]} max={r[1]} {soft} {scale} {unit} {def} {step} oninput={(v) => ly.put(clip, q, { [prop]: v })} onend={seal} keyed={!!keys.length} atkey={!!ly.near(keys, clamp(ly.local(clip), 0, clip.duration))} onkey={S.mode === 'easy' ? undefined : () => void ly.toggleKey(clip, q)} />
