// Dragging inside the window. Pointer events are used because Windows' web view hands native drag
// and drop to the operating system when file drops are enabled.
export type Payload = { kind: 'media' | 'effect' | 'transition' | 'overlay' | 'text' | 'stack' | 'asset' | 'solid' | 'adjustment'; ids?: string[]; id?: string; data?: any; label: string }
class Drag { p = $state.raw<Payload | null>(null); x = $state(0); y = $state(0) }
export const drag = new Drag()
type Target = { over?: (p: Payload, x: number, y: number) => void; drop: (p: Payload, x: number, y: number) => void; out?: () => void }
const targets = new Map<HTMLElement, Target>()
export function droppable(el: HTMLElement, t: Target) {
  targets.set(el, t)
  return { update(n: Target) { targets.set(el, n) }, destroy() { targets.delete(el) } }
}
function under(x: number, y: number): Target | undefined {
  for (let e = document.elementFromPoint(x, y) as HTMLElement | null; e; e = e.parentElement) { const t = targets.get(e); if (t) return t }
}
/** Starts after a few pixels, so a plain click still clicks. */
export function startDrag(e: PointerEvent, make: () => Payload) {
  if (e.button) return
  const x0 = e.clientX, y0 = e.clientY
  let on = false, last: Target | undefined
  const move = (m: PointerEvent) => {
    if (!on && Math.hypot(m.clientX - x0, m.clientY - y0) < 6) return
    if (!on) { on = true; drag.p = make(); document.body.classList.add('dragging') }
    drag.x = m.clientX; drag.y = m.clientY
    const t = under(m.clientX, m.clientY)
    if (last && last !== t) last.out?.()
    last = t
    t?.over?.(drag.p!, m.clientX, m.clientY)
  }
  const stop = (u: PointerEvent | KeyboardEvent) => {
    removeEventListener('pointermove', move); removeEventListener('pointerup', stop); removeEventListener('pointercancel', stop); removeEventListener('keydown', esc, true)
    document.body.classList.remove('dragging')
    const p = drag.p
    drag.p = null
    last?.out?.()
    if (on && p && u instanceof PointerEvent && u.type === 'pointerup') under(u.clientX, u.clientY)?.drop(p, u.clientX, u.clientY)
  }
  const esc = (k: KeyboardEvent) => { if (k.key === 'Escape') { k.stopPropagation(); stop(k) } }
  addEventListener('pointermove', move); addEventListener('pointerup', stop); addEventListener('pointercancel', stop); addEventListener('keydown', esc, true)
}
/** Follow the pointer until release. */
export function track(e: PointerEvent, move: (dx: number, dy: number, e: PointerEvent) => void, done?: (moved: boolean, e: PointerEvent) => void) {
  const x0 = e.clientX, y0 = e.clientY
  let moved = false
  const m = (p: PointerEvent) => { if (!moved && Math.hypot(p.clientX - x0, p.clientY - y0) < 3) return; moved = true; move(p.clientX - x0, p.clientY - y0, p) }
  const u = (p: PointerEvent) => { removeEventListener('pointermove', m); removeEventListener('pointerup', u); removeEventListener('pointercancel', u); done?.(moved, p) }
  addEventListener('pointermove', m); addEventListener('pointerup', u); addEventListener('pointercancel', u)
}
