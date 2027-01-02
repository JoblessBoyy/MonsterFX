<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { T } from '../lib/i18n.svelte'
  import { rpc } from '../lib/rpc'
  import { C, loadAi, loadChats, openChat, send } from '../lib/chat.svelte'
  import Icon from './Icon.svelte'
  import Identity from './Identity.svelte'
  let { compact = false }: { compact?: boolean } = $props()
  let log: HTMLElement
  loadAi().catch(() => {})
  $effect(() => { void S.project?.id; loadChats().catch(() => {}) })
  $effect(() => { void [C.msgs, C.live, C.tools]; if (log && log.scrollHeight - log.scrollTop - log.clientHeight < 260) requestAnimationFrame(() => log && (log.scrollTop = log.scrollHeight)) })
  const conns = $derived((C.state?.connections ?? []).filter((c: any) => c.enabled))
  const MODES = [['ask', 'Ask', 'Answers only, never edits'], ['assist', 'Assist', 'Suggests edits and explains them'], ['edit', 'Edit', 'Carries out timeline edits'], ['beat', 'Beat Edit', 'Cuts to the music'], ['typography', 'Typography', 'Titles and lyrics'], ['effects', 'Effects', 'Looks and colour'], ['analyze', 'Analyze', 'Finds problems, never edits'], ['optimize', 'Optimize', 'Makes the project lighter']]
  const IDEAS: Record<string, string[]> = { ask: ['How do I fill a title with video?'], assist: ['Make the opening more dramatic', 'Add an Arabic title that says أهلا وسهلا'], edit: ['Split the selected clip every 2 seconds', 'Slow the last clip to half speed'], beat: ['Cut my clips to the beat of the song'], typography: ['Build a lyric video in the Night Carnival style', 'Look at my reference video and match its style', 'Add bilingual lyrics in a dark rap style'], effects: ['Give this clip a cold thriller look'], analyze: ['Check my project for problems'], optimize: ['What is making the preview slow?'] }
  const tool = (n: string) => T(n.replaceAll('_', ' ').replace(/^./, (c) => c.toUpperCase()))
  const STATE: Record<string, string> = { proposed: 'Waiting for your decision', applied: 'Applied', discarded: 'Discarded', undone: 'Undone' }
  const errs: Record<string, string> = { auth: 'Check the key in Settings, AI providers.', network: 'Check your internet connection, or that the local server is running.', timeout: 'The service took too long. Try again or raise the time limit.' }
</script>
<div class="chat" class:compact>
  <div class="bar3 row">{#if compact || C.list.length}<select class="in grow" aria-label={T('Conversation')} value={C.id ?? ''} onchange={(e) => openChat(e.currentTarget.value || null)}><option value="">{T('New conversation')}</option>{#each C.list as c}<option value={c.id}>{c.title}</option>{/each}</select>{/if}
    <button class="ib" title={T('New conversation')} aria-label={T('New conversation')} onclick={() => openChat(null)}><Icon n="plus" /></button>{#if C.id}<button class="ib" title={T('Delete conversation')} aria-label={T('Delete conversation')} onclick={async () => { C.list = await rpc('ai_conversation_delete', { id: C.id }); await openChat(null) }}><Icon n="trash" /></button>{/if}</div>
  <div class="log scroll" bind:this={log} aria-live="polite">
    {#if C.state && !conns.length}<div class="empty"><Icon n="link" s={30} /><h2>{T('Connect an AI service')}</h2><p>{T('Monster AI works with FreeLLMAPI, OpenAI, Claude, Gemini, Ollama and others. Your key stays in {0}.', T(C.state.key_store))}</p><button class="btn pri" onclick={() => { S.settingsPage = 'ai'; S.ws = 'settings' }}>{T('Add a service')}</button></div>
    {:else if !C.msgs.length}<div class="empty"><Icon n="ai" s={30} /><p>{T('Describe what you want. Edits are shown as a preview first, and nothing changes until you apply them.')}</p><div class="row wrap" style="justify-content:center">{#each IDEAS[C.mode] ?? [] as i}<button class="chip" onclick={() => (C.text = T(i))}>{T(i)}</button>{/each}</div></div>{/if}
    {#each C.msgs as m (m.id)}
      <article class={m.role}><p class="tx" dir="auto">{m.text}</p>
        {#if m.role === 'error' && errs[m.meta?.error]}<p class="sm mut">{T(errs[m.meta.error])}</p>{/if}
        {#each m.meta?.notices ?? [] as n}<p class="sm warnt"><Icon n="info" s={13} />{T(n)}</p>{/each}
        {#if m.meta?.changes?.length}<div class="ch"><div class="row"><b>{T('{0} changes', m.meta.changes.length)}</b><span class="chip {m.meta.state === 'applied' ? 'ok' : ''} end">{T(STATE[m.meta.state] ?? m.meta.state)}</span></div><ul class="sm">{#each m.meta.changes as c}<li><bdi>{T(c)}</bdi></li>{/each}</ul>
          {#if m.meta.state === 'proposed' && S.draft?.message === m.id}<div class="row"><button class="btn pri" onclick={() => st.attempt(async () => { await rpc('draft_apply'); S.draft = null; await st.reload() })}>{T('Apply')}</button><button class="btn" onclick={async () => { await rpc('draft_discard'); S.draft = null }}>{T('Discard')}</button></div>{/if}</div>{/if}
        {#if m.meta?.identity}<Identity i={m.meta.identity} />{/if}</article>
    {/each}
    {#if C.busy}<article class="assistant">{#if C.live}<p class="tx" dir="auto">{C.live}</p>{/if}
      {#each C.tools as t (t.id)}<div class="tl sm" class:bad={t.state === 'failed'}><Icon n={t.state === 'running' ? 'clock' : t.state === 'ok' ? 'check' : 'x'} s={13} />{tool(t.name)}{#if t.note}<span class="dim cut" title={t.note}>{t.note}</span>{/if}</div>{/each}
      {#each C.notes as n}<p class="sm warnt"><Icon n="info" s={13} />{T(n)}</p>{/each}{#if C.identity}<Identity i={C.identity} />{/if}<div class="bar wait" style="width:90px"><i></i></div></article>{/if}
  </div>
  {#if conns.length}<form onsubmit={(e) => { e.preventDefault(); void send() }}>
    {#if S.selected.length}<div class="row sm mut"><Icon n="check" s={13} />{T('Knows about {0} selected clips', S.selected.length)}</div>{/if}
    <div class="box"><textarea rows={compact ? 3 : 2} dir="auto" placeholder={T('Message Monster AI')} aria-label={T('Message Monster AI')} bind:value={C.text} onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); void send() } }}></textarea>
      <div class="row wrap"><select class="mini" aria-label={T('Mode')} title={T(MODES.find((m) => m[0] === C.mode)![2])} bind:value={C.mode}>{#each MODES as [k, l]}<option value={k}>{T(l)}</option>{/each}</select>
        <select class="mini" aria-label={T('Model')} bind:value={C.who}><option value="">{T('Assigned model')}</option>{#each conns as c}<optgroup label={c.name}>{#each c.models.length ? c.models : [{ id: c.model, name: c.model }] as m}{#if m.id}<option value="{c.id}|{m.id}">{m.name || m.id}</option>{/if}{/each}</optgroup>{/each}</select>
        <button type="button" class="ib sm" class:on={C.frame} aria-pressed={C.frame} title={T('Send the current frame with the message')} aria-label={T('Send the current frame with the message')} onclick={() => (C.frame = !C.frame)}><Icon n="image" s={15} /></button>
        {#if C.busy}<button type="button" class="btn end" onclick={() => rpc('ai_stop')}><Icon n="stop" />{T('Stop')}</button>{:else}<button class="btn pri end" disabled={!C.text.trim()} aria-label={T('Send')}><Icon n="send" flip /></button>{/if}</div></div>
    <p class="dim sm">{T(MODES.find((m) => m[0] === C.mode)![2])}{#if C.frame}. {T('The frame at the playhead will be sent to the service.')}{/if}</p></form>{/if}
</div>
<style>.chat { height: 100%; display: flex; flex-direction: column; min-height: 0 } .bar3 { padding: 10px 12px; border-bottom: 1px solid var(--line) } .log { flex: 1; padding: 16px; display: flex; flex-direction: column; gap: 14px } .compact .log { padding: 12px } article { max-width: 720px; width: 100%; margin-inline: auto; display: grid; gap: 7px } .user { background: var(--s3); border-radius: 12px; padding: 9px 13px; width: auto; margin-inline-end: max(0px, calc(50% - 360px)); max-width: 560px } .error { border: 1px solid var(--bad); border-radius: 10px; padding: 9px 13px } .tx { white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.6; user-select: text; -webkit-user-select: text }
  .ch { background: var(--s2); border: 1px solid var(--line); border-radius: 10px; padding: 10px 12px; display: grid; gap: 8px } ul { padding-inline-start: 18px; max-height: 180px; overflow: auto } .warnt { display: flex; gap: 6px; align-items: start; color: var(--warn) } .tl { display: flex; align-items: center; gap: 7px; color: var(--fg2) } .tl.bad { color: var(--warn) }
  form { padding: 10px 14px 12px; display: grid; gap: 6px; width: 100%; max-width: 760px; margin: 0 auto } .box { background: var(--bg); border: 1px solid var(--line2); border-radius: 12px; padding: 8px 10px; display: grid; gap: 6px } .box:focus-within { border-color: var(--accent) } textarea { background: none; border: 0; outline: 0; resize: none; width: 100%; line-height: 1.5 } .mini { background: var(--s2); border: 0; border-radius: 6px; font-size: 12px; min-height: 26px; max-width: 150px }</style>
