<script lang="ts">
  // Who answered. Only what the service reported; never a guess.
  import { T } from '../lib/i18n.svelte'
  let { i, open = false }: { i: any; open?: boolean } = $props()
</script>
<details {open}><summary class="sm"><span class="ltr">{i.actual_model ?? i.requested}</span>{#if i.actual_provider}<span class="dim"> · {i.actual_provider}</span>{/if}{#if !i.actual_model}<span class="dim"> · {T('actual model not reported')}</span>{/if}</summary>
  <dl class="sm"><dt>{T('Connection')}</dt><dd>{i.connection}</dd><dt>{T('Selected model')}</dt><dd class="ltr">{i.selected}</dd><dt>{T('Requested model')}</dt><dd class="ltr">{i.requested}</dd><dt>{T('Actual model')}</dt><dd class="ltr">{i.actual_model ?? T('Not reported by provider')}</dd><dt>{T('Actual provider')}</dt><dd class="ltr">{i.actual_provider ?? T('Not reported by provider')}</dd>{#if i.source}<dt>{T('Reported in')}</dt><dd class="ltr">{i.source}</dd>{/if}</dl></details>
<style>summary { color: var(--fg2); cursor: pointer; list-style-position: outside } dl { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 2px 12px; padding: 6px 0 } dt { color: var(--fg3) } dd { overflow-wrap: anywhere; text-align: start } .ltr { display: inline-block }</style>
