<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import TemplateGrid from '../parts/TemplateGrid.svelte'
</script>
<div class="page col"><div class="row wrap"><div class="grow"><h1>{T('Templates')}</h1><p class="mut">{T('Each one opens as a normal project: drop your media on the empty slots and change anything you like.')}</p></div><button class="btn" onclick={() => st.importPresets()}>{T('Import')}</button><button class="btn" disabled={!S.doc} onclick={() => st.savePreset('template', null, S.project!.name)}>{T('Save this project as template')}</button></div><TemplateGrid /></div>
<style>.col { gap: 20px }</style>
