// The conversation with Monster AI. Shared by the side panel and the workspace.
import { S, aiHeard, attempt, uid } from './store.svelte'
import { rpc } from './rpc'
export type Msg = { id: any; role: string; text: string; meta: any; at: number }
class Chat {
  state = $state.raw<any>(null)
  list = $state.raw<any[]>([])
  id = $state<string | null>(null)
  msgs = $state.raw<Msg[]>([])
  mode = $state('assist')
  frame = $state(false)
  text = $state('')
  /** connection|model, or empty for the assigned one. */
  who = $state('')
  busy = $state(false)
  live = $state('')
  tools = $state.raw<any[]>([])
  notes = $state.raw<string[]>([])
  identity = $state.raw<any>(null)
  project = ''
}
export const C = new Chat()
export async function loadAi() { C.state = await rpc('ai') }
export async function loadChats(force = false) {
  const p = S.project?.id ?? ''
  if (p === C.project && !force) return
  if (p !== C.project) { C.project = p; C.id = null; C.msgs = [] }
  C.list = p ? await rpc('ai_conversations') : []
}
export async function openChat(id: string | null) { C.id = id; C.msgs = id ? await rpc('ai_conversation', { id }) : [] }
const reset = () => { C.live = ''; C.tools = []; C.notes = []; C.identity = null }
export async function send(text = C.text) {
  if (!text.trim() || C.busy) return
  C.text = ''
  C.busy = true
  reset()
  const old = C.msgs
  C.msgs = [...old, { id: uid(), role: 'user', text, meta: {}, at: Date.now() }]
  const [connection, model] = C.who.split('|')
  const r = await attempt(() => rpc('ai_ask', { ask: { conversation: C.id, text, mode: C.mode, selection: S.sel, t: Math.round(S.t), scope: S.scope, frame: C.frame, connection: connection || null, model: model || null } }))
  if (!r) { C.busy = false; C.msgs = old; C.text = text; return }
  C.id = r.conversation
}
aiHeard.add((d) => {
  if (d.kind === 'state') { if (C.id) void openChat(C.id); return }
  if (!C.busy && !['done', 'failed'].includes(d.kind)) return
  switch (d.kind) {
    case 'text': C.live += d.text; break
    case 'said': C.live = d.text ? d.text + '\n\n' : C.live; break
    case 'reset': C.live = ''; break
    case 'tool': C.tools = [...C.tools.filter((t) => t.id !== d.id), d]; break
    case 'notice': C.notes = [...C.notes, d.text]; break
    case 'retry': C.notes = [...C.notes, d.text]; break
    case 'identity': C.identity = d.identity; break
    case 'done': case 'failed': C.busy = false; if (d.conversation === C.id || !C.id) C.msgs = [...C.msgs, d.message]; reset(); void loadChats(true); void loadAi(); break
  }
})
