<script lang="ts">
  // Library picture that plays on hover. Frames sit side by side in one image.
  import { image } from '../lib/rpc'
  let { cmd, args, n = 10, alt = '', ratio = 16 / 9, w = 200, playing = false }: { cmd: string; args: any; n?: number; alt?: string; ratio?: number; w?: number; playing?: boolean } = $props()
  let el: HTMLElement, near = $state(false), still = $state(''), strip = $state(''), hover = $state(false), failed = $state(false), f = $state(0)
  $effect(() => {
    const o = new IntersectionObserver((e) => { if (e.some((x) => x.isIntersecting)) { near = true; o.disconnect() } }, { rootMargin: '120px' })
    o.observe(el)
    return () => o.disconnect()
  })
  const key = $derived(JSON.stringify(args))
  $effect(() => { void key; if (!near) return; let live = true; failed = false; image(cmd, { ...args, n: 1, w }).then((u) => live && (still = u)).catch(() => live && (failed = true)); return () => (live = false) })
  $effect(() => {
    void key
    if (!(hover || playing) || !near) { f = 0; return }
    let live = true, timer: any
    image(cmd, { ...args, n, w }).then((u) => { if (!live) return; strip = u; timer = setInterval(() => (f = (f + 1) % n), 95) }).catch(() => {})
    return () => { live = false; clearInterval(timer); strip = '' }
  })
</script>
<span class="th" bind:this={el} style:aspect-ratio={ratio} role="img" aria-label={alt} onpointerenter={() => (hover = true)} onpointerleave={() => (hover = false)}>
  {#if strip}<i style:background-image="url({strip})" style:background-size="{n * 100}% 100%" style:background-position="{(f / (n - 1)) * 100}% 0"></i>
  {:else if still}<i style:background-image="url({still})" style:background-size="cover"></i>{:else if failed}<b class="dim">—</b>{/if}
</span>
<style>
  .th { display: block; position: relative; width: 100%; background: var(--s3); overflow: hidden; border-radius: inherit } i { position: absolute; inset: 0; background-position: center } b { position: absolute; inset: 0; display: grid; place-items: center }
</style>
