<script lang="ts">
  import { untrack } from 'svelte'
  import * as st from '../lib/store.svelte'
  import { S, set } from '../lib/store.svelte'
  import { T, date } from '../lib/i18n.svelte'
  import { rpc, shell } from '../lib/rpc'
  import { confirm } from '../lib/ask.svelte'
  import { C, loadAi } from '../lib/chat.svelte'
  import Icon from './Icon.svelte'
  import Identity from './Identity.svelte'
  loadAi().catch(() => {})
  let ed = $state<any>(null), key = $state(''), more = $state(false), saving = $state(false)
  let test = $state.raw<{ id: string; job: string | null; steps: any[]; result: any } | null>(null), log = $state.raw<any[] | null>(null)
  const A = $derived(C.state), info = (id: string) => A?.providers.find((p: any) => p.id === id)
  const blank = (p: any) => ({ id: '', provider: p.id, name: p.name, base_url: p.base_url, model: p.routes?.[0] ?? '', auth: 'default', header: '', timeout: 120, retries: 3, max_tokens: 4096, temperature: null, stream: true, tools: 'auto', vision: 'auto', allow_http: false, models: [], enabled: true })
  $effect(() => { const s = S.testStep; untrack(() => { if (s && test && s.connection === test.id) test = { ...test, steps: [...test.steps.filter((x) => x.id !== s.step.id), s.step] } }) })
  $effect(() => { const j = S.jobs.find((j) => j.id === test?.job); if (j && j.state !== 'running' && test && !test.result) { test = { ...test, steps: j.detail?.steps ?? test.steps, result: j.state === 'done' ? j.detail : { ok: false, error: j.error } }; void loadAi() } })
  function start(c: any) { ed = JSON.parse(JSON.stringify(c)); key = ''; more = false }
  async function save(then = false) {
    saving = true
    const r = await st.attempt(async () => { const { has_key, key_error, private: _p, encrypted, ...c } = ed; return rpc('ai_save', { connection: c, key: key ? key : undefined }) })
    saving = false
    if (!r) return
    key = ''; ed = null
    await loadAi()
    if (then) await run(r)
  }
  async function run(c: any) {
    if (info(c.provider)?.id.startsWith('custom') || (!c.encrypted && !c.private)) { if (!(await confirm({ title: T('Send test requests to {0}?', new URL(c.base_url).host), text: T('Your key and short test messages go to this address. Continue only if you trust it.') + (!c.encrypted && !c.private ? ' ' + T('The connection is not encrypted, so others on the network could read the key.') : ''), yes: T('Test connection') }))) return }
    test = { id: c.id, job: null, steps: [], result: null }
    const job = await st.attempt(() => rpc('ai_test', { id: c.id }))
    if (job) test = { ...test, job }; else test = null
  }
  async function remove(c: any) { if (await confirm({ title: T('Remove {0}?', c.name), text: T('Its key is deleted from {0}. To cancel the key itself, also revoke it on the provider’s website.', T(A.key_store)), yes: T('Remove'), danger: true })) { C.state = await rpc('ai_remove', { id: c.id }); if (test?.id === c.id) test = null } }
  const assign = async (task: string, v: string) => { const [connection, model] = v.split('|'); const a = { ...A.assign }; if (v) a[task] = { connection, model }; else delete a[task]; await st.attempt(() => rpc('settings_replace', { section: 'ai', key: 'assign', value: a })); await loadAi() }
  const choices = $derived((A?.connections ?? []).filter((c: any) => c.enabled).flatMap((c: any) => [...new Set([c.model, ...c.models.map((m: any) => m.id)])].filter(Boolean).map((m) => ({ v: `${c.id}|${m}`, l: `${c.name}: ${m}` }))))
  const val = (x: any) => (x?.connection ? `${x.connection}|${x.model}` : '')
  async function fallback(l: any[]) { await set({ ai: { fallback: l } }); await loadAi() }
  const mark: Record<string, string> = { ok: 'check', warning: 'warn', failed: 'x' }
  const insecure = $derived.by(() => { try { const u = new URL(ed?.base_url); return u.protocol === 'http:' && !/^(localhost|127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|\[::1\])/.test(u.hostname) } catch { return false } })
</script>
{#if A}
  <p class="mut">{T('Keys are kept in {0}. They are never written to projects, logs or reports, and each key is sent only to its own service.', T(A.key_store))}</p>
  {#each A.connections as c (c.id)}
    <div class="card cn" class:off={!c.enabled}><div class="row wrap"><Icon n={c.private ? 'cpu' : 'link'} /><div class="grow"><b>{c.name}</b> <span class="dim sm ltr">{c.base_url}</span><div class="row wrap sm" style="gap:5px;margin-top:4px"><span class="chip ltr">{c.model || T('no model chosen')}</span><span class="chip {c.has_key ? 'ok' : ''}">{c.has_key ? T('Key saved') : T('No key')}</span>{#if c.checked?.ok}<span class="chip ok">{T('Working')}</span>{#each [['tools', 'Tools'], ['vision', 'Vision'], ['stream', 'Live replies']] as [k, l]}{#if c.checked[k]}<span class="chip">{T(l)}</span>{/if}{/each}{:else}<span class="chip warn">{T('Not tested')}</span>{/if}</div>{#if c.key_error}<p class="sm" style="color:var(--bad)">{c.key_error}</p>{/if}</div>
      <button class="btn pri" onclick={() => run(c)} disabled={!!test && test.id === c.id && !test.result}>{T('Test connection')}</button><button class="btn" onclick={() => start(c)}>{T('Edit')}</button><button class="ib" title={T('Remove')} aria-label={T('Remove {0}?', c.name)} onclick={() => remove(c)}><Icon n="trash" /></button></div>
      {#if test && test.id === c.id}<ol class="steps">{#each test.steps as s (s.id)}<li class={s.state}><Icon n={mark[s.state] ?? 'info'} s={14} /><b>{T(s.name)}</b><span class="mut grow" dir="auto">{T(s.detail ?? '')}</span>{#if s.ms != null}<span class="dim sm num">{s.ms} ms</span>{/if}</li>{/each}{#if !test.result}<li><div class="bar wait" style="width:100px"><i></i></div></li>{/if}</ol>
        {#if test.result}<p style:color={test.result.ok ? 'var(--ok)' : 'var(--bad)'}>{test.result.ok ? T('This connection works.') : (test.result.error && T(test.result.error)) ?? T('The connection does not work yet. See the step marked above.')}</p>{#if test.result.identity}<Identity i={test.result.identity} open />{/if}{/if}{/if}</div>
  {/each}
  {#if ed}{@const p = info(ed.provider)}
    <form class="card cn" onsubmit={(e) => { e.preventDefault(); void save(true) }}><h2 style="margin:0">{ed.id ? T('Edit connection') : p.name}</h2>{#if p.note}<p class="mut sm">{T(p.note)}</p>{/if}
      <div class="fields"><label for="cn">{T('Name')}</label><input id="cn" class="in" bind:value={ed.name} />
        <label for="cu">{T('Address')}</label><div><input id="cu" class="in ltr" bind:value={ed.base_url} placeholder="https://example.com/v1" />{#if insecure}<label class="check sm" style="color:var(--warn)"><input type="checkbox" bind:checked={ed.allow_http} />{T('This address is not encrypted. Send my key anyway.')}</label>{/if}</div>
        <label for="ck">{T('API key')}</label><div><input id="ck" class="in ltr" type="password" autocomplete="off" spellcheck="false" placeholder={ed.has_key ? T('Saved. Type to replace it.') : p.needs_key ? '' : T('Only if the service asks for one')} bind:value={key} />{#if p.key_url}<button type="button" class="btn quiet sm" onclick={() => shell.link(p.key_url)}>{T('Get a key')}</button>{/if}</div>
        <label for="cm">{T('Model')}</label><div><input id="cm" class="in ltr" list="models" placeholder={T('Found by the test, or type a name')} bind:value={ed.model} /><datalist id="models">{#each [...new Set([...(p.routes ?? []), ...ed.models.map((m: any) => m.id)])] as m}<option value={m}></option>{/each}</datalist></div>
        {#if more}<label for="ct">{T('Time limit')}</label><input id="ct" class="in num" type="number" min="5" max="3600" bind:value={ed.timeout} /><label for="cr">{T('Retries')}</label><input id="cr" class="in num" type="number" min="0" max="8" bind:value={ed.retries} /><label for="cx">{T('Longest reply (tokens)')}</label><input id="cx" class="in num" type="number" min="16" bind:value={ed.max_tokens} /><label for="cp">{T('Temperature')}</label><input id="cp" class="in num" type="number" min="0" max="2" step="0.1" placeholder={T('Service default')} bind:value={ed.temperature} />
          <label for="ca">{T('Key is sent as')}</label><select id="ca" class="in" bind:value={ed.auth}><option value="default">{T('Automatic')}</option><option value="bearer">Authorization: Bearer</option><option value="header">{T('Custom header')}</option><option value="none">{T('Not sent')}</option></select>{#if ed.auth === 'header'}<label for="ch">{T('Header name')}</label><input id="ch" class="in ltr" bind:value={ed.header} />{/if}
          {#each [['tools', 'Tools'], ['vision', 'Vision']] as [k, l]}<label for="c{k}">{T(l)}</label><select id="c{k}" class="in" bind:value={ed[k]}><option value="auto">{T('Detect')}</option><option value="on">{T('On')}</option><option value="off">{T('Off')}</option></select>{/each}<span>{T('Live replies')}</span><input type="checkbox" aria-label={T('Live replies')} bind:checked={ed.stream} /><span>{T('Enabled')}</span><input type="checkbox" aria-label={T('Enabled')} bind:checked={ed.enabled} />{/if}</div>
      <div class="row wrap"><button type="button" class="btn quiet" onclick={() => (more = !more)}>{more ? T('Fewer options') : T('More options')}</button><button type="button" class="btn end" onclick={() => (ed = null)}>{T('Cancel')}</button><button type="button" class="btn" disabled={saving || !ed.base_url} onclick={() => save()}>{T('Save')}</button><button class="btn pri" disabled={saving || !ed.base_url}>{T('Save and test')}</button></div></form>
  {:else}<h2>{T('Add a service')}</h2><div class="pr">{#each A.providers as p}<button class="card" class:first={p.id === 'freellmapi'} onclick={() => start(blank(p))}><b>{p.name}</b><span class="dim sm">{p.local ? T('On your computer') : p.id.startsWith('custom') ? T('Any address') : p.router ? T('Many models, one key') : T('Cloud')}</span></button>{/each}</div>{/if}
  {#if A.connections.length}
    <h2>{T('Which model does what')}</h2><div class="fields">{#each A.tasks as [id, name]}<label for="as{id}">{T(name)}</label><select id="as{id}" class="in" value={val(A.assign[id])} onchange={(e) => assign(id, e.currentTarget.value)}><option value="">{id === 'chat' ? T('First working connection') : T('Same as questions and advice')}</option>{#each choices as c}<option value={c.v}>{c.l}</option>{/each}</select>{/each}</div>
    <h2>{T('If a service fails')}</h2><p class="mut sm">{T('MonsterFX tries these in order and always tells you when it switched.')}</p>{#each A.fallback as f, i}<div class="row"><span class="num dim">{i + 1}</span><span class="grow cut">{choices.find((c: any) => c.v === val(f))?.l ?? val(f)}</span><button class="ib sm" aria-label={T('Remove')} onclick={() => fallback(A.fallback.filter((_: any, j: number) => j !== i))}><Icon n="x" s={13} /></button></div>{/each}
    <select class="in" style="max-width:360px" aria-label={T('Add a fallback')} value="" onchange={(e) => { const [connection, model] = e.currentTarget.value.split('|'); e.currentTarget.value = ''; if (connection) void fallback([...A.fallback, { connection, model }]) }}><option value="">+ {T('Add a fallback')}</option>{#each choices.filter((c: any) => !A.fallback.some((f: any) => val(f) === c.v)) as c}<option value={c.v}>{c.l}</option>{/each}</select>
    <div class="row"><h2 class="grow">{T('Recent requests')}</h2><button class="btn quiet" onclick={async () => (log = log ? null : await rpc('ai_log'))}>{log ? T('Hide') : T('Show')}</button></div>
    {#if log}<div class="lg scroll ltr sm">{#each log as r}<pre>{Object.entries(r).filter(([, v]) => v !== null && v !== '').map(([k, v]) => `${k}: ${k === 'at' ? date(v as number) : v}`).join('   ')}</pre>{:else}<p class="mut">{T('None yet.')}</p>{/each}</div>{/if}{/if}
{/if}
<style>.cn { padding: 14px 16px; display: grid; gap: 12px; margin-bottom: 4px } .off { opacity: .6 } .pr { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 8px } .pr button { padding: 10px 14px; display: grid; gap: 2px } .pr button:hover { border-color: var(--accent2) } .first { border-color: var(--accent) } .steps { list-style: none; padding: 0; display: grid; gap: 5px } .steps li { display: flex; gap: 9px; align-items: baseline } .steps b { min-width: 104px; font-weight: 600 } .steps .grow { overflow-wrap: anywhere } .steps :global(svg) { translate: 0 2px } .ok :global(svg) { color: var(--ok) } .failed :global(svg) { color: var(--bad) } .warning :global(svg) { color: var(--warn) } .lg { max-height: 260px; background: var(--s1); border: 1px solid var(--line); border-radius: 8px; padding: 8px 12px } pre { white-space: pre-wrap; padding: 4px 0; border-bottom: 1px solid var(--line); font-family: Consolas, monospace; user-select: text } h2 { margin-top: 16px }</style>
