<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from './Icon.svelte'
  let { title, open = true, side, children }: { title: string; open?: boolean; side?: Snippet; children: Snippet } = $props()
  // svelte-ignore state_referenced_locally
  let show = $state(open)
</script>
<section><header><button class="h" aria-expanded={show} onclick={() => (show = !show)}><Icon n={show ? 'down' : 'right'} s={13} flip={!show} /><h3>{title}</h3></button>{@render side?.()}</header>{#if show}<div class="b">{@render children()}</div>{/if}</section>
<style>section { border-bottom: 1px solid var(--line); padding: 6px 12px } header { display: flex; align-items: center; gap: 4px; min-height: 30px } .h { display: flex; align-items: center; gap: 6px; flex: 1; min-height: 28px } .h :global(svg) { color: var(--fg3) } .b { padding: 2px 0 8px; display: flex; flex-direction: column; gap: 4px }</style>
