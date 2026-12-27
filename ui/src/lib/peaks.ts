import { rpc } from './rpc'
const m = new Map<string, Promise<Int8Array>>()
/** Min/max pairs, 100 per second. */
export function peaks(id: string): Promise<Int8Array> {
  let p = m.get(id)
  if (!p) { p = rpc<ArrayBuffer>('peaks', { id }).then((b) => new Int8Array(b)); p.catch(() => m.delete(id)); m.set(id, p) }
  return p
}
export const forgetPeaks = () => m.clear()
