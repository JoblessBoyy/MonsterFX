// The same curves as mfx-core/src/ease.rs, so sliders and graphs show what will be rendered.
import type { Clip, Key } from './types'
export function curve(e: any, x: number): number {
  if (e && typeof e === 'object') {
    const [x1, y1, x2, y2] = e.bezier, f = (p: number, q: number, u: number) => 3 * (1 - u) ** 2 * u * p + 3 * (1 - u) * u * u * q + u ** 3
    let a = 0, b = 1
    for (let i = 0; i < 24; i++) { const m = (a + b) / 2; if (f(x1, x2, m) < x) a = m; else b = m }
    return f(y1, y2, a)
  }
  switch (e) {
    case 'hold': return x < 1 ? 0 : 1
    case 'ease_in': return x ** 3
    case 'ease_out': return 1 - (1 - x) ** 3
    case 'ease_in_out': return x < 0.5 ? 4 * x ** 3 : 1 - (-2 * x + 2) ** 3 / 2
    case 'back': return 1 + 2.70158 * (x - 1) ** 3 + 1.70158 * (x - 1) ** 2
    case 'bounce': { const n = 7.5625, d = 2.75; return x < 1 / d ? n * x * x : x < 2 / d ? n * (x - 1.5 / d) ** 2 + 0.75 : x < 2.5 / d ? n * (x - 2.25 / d) ** 2 + 0.9375 : n * (x - 2.625 / d) ** 2 + 0.984375 }
    case 'elastic': return x === 0 || x === 1 ? x : 2 ** (-10 * x) * Math.sin(((x * 10 - 0.75) * Math.PI * 2) / 3) + 1
    default: return x
  }
}
export function interp(k: Key[], t: number): number {
  if (t <= k[0].t) return k[0].v
  const l = k[k.length - 1]
  if (t >= l.t) return l.v
  const i = k.findIndex((x) => x.t > t), a = k[i - 1], b = k[i]
  return a.v + (b.v - a.v) * curve(a.ease, (t - a.t) / (b.t - a.t))
}
/** Source ticks used after `t` ticks of a clip, as Clip::source_offset in the engine. */
export function sourceOffset(c: Clip, t: number): number {
  const p = c.speed_ramp ?? []
  if (p.length < 2) return t * c.speed
  const x = t / c.duration, l = p[p.length - 1]
  let a = Math.min(x, p[0].at) * p[0].speed
  for (let i = 1; i < p.length; i++) {
    const u = p[i - 1], v = p[i], n = v.at - u.at, e = Math.min(x, v.at)
    if (n > 0 && e > u.at) a += ((e - u.at) * (2 * u.speed + ((v.speed - u.speed) * (e - u.at)) / n)) / 2
  }
  if (x > l.at) a += (x - l.at) * l.speed
  return a * c.duration * c.speed
}
