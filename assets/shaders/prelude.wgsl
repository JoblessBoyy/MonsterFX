// Shared by every effect, overlay and transition. Colours are premultiplied.
struct U {
  res: vec2f, time: f32, k: f32,
  p: array<vec4f, 6>,
  pass_ix: f32, frame: f32, progress: f32, aux_n: f32,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var src: texture_2d<f32>;   // previous stage (transition: outgoing)
@group(0) @binding(3) var org: texture_2d<f32>;   // stage input   (transition: incoming)
@group(0) @binding(4) var aux: texture_2d_array<f32>; // earlier frames, LUT slices or a map image

struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
  let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return V(vec4f(q * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), q);
}
const PI = 3.14159265;
const TAU = 6.2831853;
fn s(uv: vec2f) -> vec4f { return textureSampleLevel(src, smp, uv, 0.0); }
fn o(uv: vec2f) -> vec4f { return textureSampleLevel(org, smp, uv, 0.0); }
fn inside(uv: vec2f) -> f32 { let q = step(vec2f(0.0), uv) * step(uv, vec2f(1.0)); return q.x * q.y; }
fn sz(uv: vec2f) -> vec4f { return s(uv) * inside(uv); }
fn mirror(uv: vec2f) -> vec2f { return 1.0 - abs(1.0 - (uv - 2.0 * floor(uv / 2.0))); }
fn sm(uv: vec2f) -> vec4f { return s(mirror(uv)); }
fn a_(uv: vec2f) -> vec4f { return s(uv); }
fn b_(uv: vec2f) -> vec4f { return o(uv); }
fn tap(i: i32, uv: vec2f) -> vec4f { return textureSampleLevel(aux, smp, uv, clamp(i, 0, i32(u.aux_n) - 1), 0.0); }
fn un(c: vec4f) -> vec3f { return c.rgb / max(c.a, 1e-4); }
fn pre(c: vec3f, a: f32) -> vec4f { return vec4f(c * a, a); }
fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
fn sat3(c: vec3f) -> vec3f { return clamp(c, vec3f(0.0), vec3f(1.0)); }
fn sat1(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn asp() -> vec2f { return vec2f(u.res.x / u.res.y, 1.0); }
// One reference pixel (at 1080 lines) in uv units, so looks match at every preview size.
fn rpx() -> vec2f { return vec2f(u.res.y / u.res.x, 1.0) / 1080.0; }
fn rot(a: f32) -> mat2x2f { let c = cos(a); let n = sin(a); return mat2x2f(c, n, -n, c); }
fn dirv(deg: f32) -> vec2f { let a = deg * PI / 180.0; return vec2f(cos(a), sin(a)); }
fn h11(x: f32) -> f32 { var p = fract(x * 0.1031); p *= p + 33.33; p *= p + p; return fract(p); }
fn h21(v: vec2f) -> f32 { var p = fract(vec3f(v.xyx) * 0.1031); p += dot(p, p.yzx + 33.33); return fract((p.x + p.y) * p.z); }
fn h22(v: vec2f) -> vec2f { var p = fract(vec3f(v.xyx) * vec3f(0.1031, 0.1030, 0.0973)); p += dot(p, p.yzx + 33.33); return fract((p.xx + p.yz) * p.zy); }
fn noise(v: vec2f) -> f32 {
  let i = floor(v); let f = fract(v); let w = f * f * (3.0 - 2.0 * f);
  return mix(mix(h21(i), h21(i + vec2f(1.0, 0.0)), w.x), mix(h21(i + vec2f(0.0, 1.0)), h21(i + vec2f(1.0, 1.0)), w.x), w.y);
}
fn fbm(v0: vec2f) -> f32 {
  var v = v0; var a = 0.5; var r = 0.0;
  for (var i = 0; i < 5; i++) { r += a * noise(v); v = rot(0.6) * v * 2.03 + 17.1; a *= 0.5; }
  return r;
}
fn warp(v: vec2f, t: f32) -> f32 {
  let q = vec2f(fbm(v + t * 0.21), fbm(v + vec2f(5.2, 1.3) - t * 0.17));
  return fbm(v + 2.4 * q + vec2f(t * 0.11, -t * 0.07));
}
fn hsv(c: vec3f) -> vec3f { // h,s,v -> rgb
  let p = abs(fract(vec3f(c.x) + vec3f(1.0, 0.6666667, 0.3333333)) * 6.0 - 3.0);
  return c.z * mix(vec3f(1.0), sat3(p - 1.0), c.y);
}
fn to_hsv(c: vec3f) -> vec3f {
  let K = vec4f(0.0, -0.3333333, 0.6666667, -1.0);
  let p = mix(vec4f(c.zy, K.wz), vec4f(c.yz, K.xy), step(c.z, c.y));
  let q = mix(vec4f(p.xyw, c.x), vec4f(c.x, p.yzx), step(p.x, c.x));
  let d = q.x - min(q.w, q.y);
  return vec3f(abs(q.z + (q.w - q.y) / (6.0 * d + 1e-6)), d / (q.x + 1e-6), q.x);
}
fn blur1(uv: vec2f, d: vec2f) -> vec4f { // gaussian along d; |d| is the radius in uv
  var r = s(uv); var w = 1.0;
  for (var i = 1; i <= 20; i++) {
    let x = f32(i) / 20.0; let g = exp(-4.5 * x * x);
    r += (s(uv + d * x) + s(uv - d * x)) * g; w += 2.0 * g;
  }
  return r / w;
}
fn disc(uv: vec2f, r: f32) -> vec4f { // round blur, r in reference pixels
  var c = s(uv); var w = 1.0; let q = rpx() * r;
  for (var i = 1; i < 48; i++) {
    let a = f32(i) * 2.399963; let d = sqrt(f32(i) / 48.0);
    c += s(uv + vec2f(cos(a), sin(a)) * d * q); w += 1.0;
  }
  return c / w;
}
fn blendc(m: i32, b: vec3f, t: vec3f) -> vec3f {
  switch m {
    case 1: { return b * t; }
    case 2: { return 1.0 - (1.0 - b) * (1.0 - t); }
    case 3: { return select(1.0 - 2.0 * (1.0 - b) * (1.0 - t), 2.0 * b * t, b < vec3f(0.5)); }
    case 4: { return min(b + t, vec3f(1.0)); }
    case 5: { return min(b, t); }
    case 6: { return max(b, t); }
    case 7: { return min(b / max(1.0 - t, vec3f(1e-4)), vec3f(1.0)); }
    case 8: { return 1.0 - min((1.0 - b) / max(t, vec3f(1e-4)), vec3f(1.0)); }
    case 9: { return select(1.0 - 2.0 * (1.0 - b) * (1.0 - t), 2.0 * b * t, t < vec3f(0.5)); }
    case 10: { return (1.0 - 2.0 * t) * b * b + 2.0 * t * b; }
    case 11: { return abs(b - t); }
    case 12: { return b + t - 2.0 * b * t; }
    case 13: { return max(b - t, vec3f(0.0)); }
    case 14: { let h = to_hsv(t); let q = to_hsv(b); return hsv(vec3f(h.x, q.y, q.z)); }
    case 15: { let h = to_hsv(t); let q = to_hsv(b); return hsv(vec3f(q.x, h.y, q.z)); }
    case 16: { let r = t + (luma(b) - luma(t)); return sat3(r); }
    case 17: { let r = b + (luma(t) - luma(b)); return sat3(r); }
    default: { return t; }
  }
}
fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let q = p - a; let d = b - a; return length(q - d * sat1(dot(q, d) / dot(d, d))); }
fn boxd(p: vec2f, b: vec2f) -> f32 { let d = abs(p) - b; return length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0); }
fn aa(d: f32) -> f32 { let w = 1.2 / u.res.y; return 1.0 - smoothstep(-w, w, d); }
