/** Questions to the user, answered by the dialog in Dialogs.svelte. */
export type Question = { title: string; text?: string; input?: string; hint?: string; multiline?: boolean; yes?: string; no?: string; other?: string; danger?: boolean; list?: string[] }
class Asker { q = $state.raw<(Question & { done: (v: string | null) => void }) | null>(null) }
export const asker = new Asker()
export function ask(q: Question): Promise<string | null> {
  asker.q?.done(null)
  return new Promise((r) => { asker.q = { ...q, done: (v) => { asker.q = null; r(v) } } })
}
/** true, false, or null when dismissed. */
export async function confirm(q: Question): Promise<boolean | null> {
  const v = await ask(q)
  return v === null ? null : v === 'yes'
}
