<script lang="ts">
  import { S } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import Library from './Library.svelte'
  import type { Kind } from '../lib/types'
  let kind = $state<Kind>('effect')
</script>
<div class="fp"><div class="seg">{#each [['effect', 'Effects'], ['transition', 'Transitions'], ['overlay', 'Overlays']] as const as [k, l]}<button class="grow" class:on={kind === k} onclick={() => (kind = k)}>{T(l)}</button>{/each}</div><div class="grow" style="min-height:0"><Library {kind} only={S.favs[kind] ?? []} /></div></div>
<style>.fp { display: flex; flex-direction: column; height: 100% } .seg { margin: 12px 12px 0 }</style>
