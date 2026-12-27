// One transport for the desktop shell and the development server.
import { ask } from './ask.svelte'
type Invoke = (cmd: string, args?: any) => Promise<any>
const T = (window as any).__TAURI_INTERNALS__ as { invoke: Invoke } | undefined
export const desktop = !!T

export async function rpc<R = any>(cmd: string, args: any = {}): Promise<R> {
  if (T) {
    try { return await T.invoke('rpc', { cmd, args }) } catch (e) { throw new Error(typeof e === 'string' ? e : String(e)) }
  }
  const r = await fetch('/rpc/' + cmd, { method: 'POST', body: JSON.stringify(args) })
  if (!r.ok) throw new Error(await r.text())
  return (r.headers.get('content-type') ?? '').startsWith('application/json') ? r.json() : ((await r.arrayBuffer()) as any)
}

/** Pictures by request, remembered so that scrolling a library does not ask twice. */
const urls = new Map<string, Promise<string>>()
let busy = 0
const line: (() => void)[] = []
async function slot() { if (busy >= 3) await new Promise<void>((r) => line.push(r)); busy++ }
function free() { busy--; line.shift()?.() }
export function image(cmd: string, args: any): Promise<string> {
  const k = cmd + JSON.stringify(args)
  let p = urls.get(k)
  if (!p) {
    p = (async () => {
      await slot()
      try { return URL.createObjectURL(new Blob([await rpc<ArrayBuffer>(cmd, args)], { type: 'image/jpeg' })) } finally { free() }
    })()
    p.catch(() => urls.delete(k))
    urls.set(k, p)
  }
  return p
}
export function forget(part: string) { for (const k of urls.keys()) if (k.includes(part)) urls.delete(k) }

export type Filter = { name: string; extensions: string[] }
/** File dialogs and window control. */
export const shell = {
  async open(o: { title: string; filters?: Filter[]; multiple?: boolean; folder?: boolean }): Promise<string[]> {
    if (T) return (await T.invoke('pick', { kind: o.folder ? 'folder' : o.multiple ? 'files' : 'file', title: o.title, filters: o.filters ?? [], name: null })) ?? []
    const v = await ask({ title: o.title, input: '', hint: o.multiple ? 'One path per line' : 'Path', multiline: o.multiple })
    return v ? v.split('\n').map((x) => x.trim()).filter(Boolean) : []
  },
  async save(o: { title: string; name: string; filters?: Filter[] }): Promise<string | null> {
    if (T) return ((await T.invoke('pick', { kind: 'save', title: o.title, filters: o.filters ?? [], name: o.name })) ?? [])[0] ?? null
    return (await ask({ title: o.title, input: o.name, hint: 'Path' })) || null
  },
  reveal: (path: string) => T?.invoke('reveal', { path }),
  link: (url: string) => (T ? T.invoke('link', { url }) : void window.open(url, '_blank', 'noopener')),
  fullscreen: (on: boolean) => (T ? T.invoke('fullscreen', { on }) : on ? document.documentElement.requestFullscreen?.() : document.exitFullscreen?.()),
  close: () => T?.invoke('quit'),
  title: (t: string) => { document.title = t; T?.invoke('title', { text: t }) },
}
