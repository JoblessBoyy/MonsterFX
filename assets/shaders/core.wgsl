//== place
// Fit source media into the layer: p0 = fit scale xy, flip xy; p1 = crop ltrb; p2 = premultiplied?, minify
fn one_(uv: vec2f) -> vec4f {
  var q = (uv - 0.5) / u.p[0].xy + 0.5;
  let c = u.p[1]; let w = fwidth_(uv);
  let lo = smoothstep(c.xy - w, c.xy + w * 0.01, q); let hi = 1.0 - smoothstep(1.0 - c.zw - w * 0.01, 1.0 - c.zw + w, q);
  if (u.p[0].z > 0.5) { q.x = 1.0 - q.x; } if (u.p[0].w > 0.5) { q.y = 1.0 - q.y; }
  let t = s(q); let m = lo.x * lo.y * hi.x * hi.y;
  if (u.p[2].x > 0.5) { return t * m; } return vec4f(t.rgb * t.a, t.a) * m;
}
fn fwidth_(uv: vec2f) -> vec2f { return 1.0 / (u.res * u.p[0].xy); }
@fragment fn fs(v: V) -> @location(0) vec4f {
  if (u.p[2].y < 0.5) { return one_(v.uv); }
  let d = 0.25 / u.res; return (one_(v.uv + d) + one_(v.uv - d) + one_(v.uv + vec2f(d.x, -d.y)) + one_(v.uv + vec2f(-d.x, d.y))) * 0.25;
}
//== composite
// src = layer, org = backdrop. p0 = inverse 2x2, p1 = offset xy, opacity, blend; p2.x = minify samples
fn lay(uv: vec2f) -> vec4f {
  let d = (uv - 0.5) * asp() - u.p[1].xy; let r = vec2f(dot(u.p[0].xy, d), dot(u.p[0].zw, d)); let q = r / asp() + 0.5;
  let w = 0.75 / u.res * u.p[2].y; let m = smoothstep(-w, w * 0.01, q) * (1.0 - smoothstep(1.0 - w * 0.01, 1.0 + w, q));
  return s(q) * m.x * m.y;
}
@fragment fn fs(v: V) -> @location(0) vec4f {
  var l = vec4f(0.0); let n = i32(u.p[2].x);
  if (n <= 1) { l = lay(v.uv); } else { for (var y = 0; y < n; y++) { for (var x = 0; x < n; x++) { l += lay(v.uv + (vec2f(f32(x), f32(y)) + 0.5) / f32(n) / u.res - 0.5 / u.res); } } l /= f32(n * n); }
  l *= u.p[1].z; let b = o(v.uv); let m = i32(u.p[1].w);
  if (m == 0) { return l + b * (1.0 - l.a); }
  if (m == 18) { return b * l.a; }
  if (m == 19) { return b * luma(l.rgb); }
  if (m == 20) { return b * (1.0 - l.a); }
  if (m == 21) { return b + l * (1.0 - b.a); }
  let cl = sat3(un(l)); let cb = sat3(un(b)); let mixd = mix(cl, blendc(m, cb, cl), b.a);
  return vec4f(mixd * l.a + b.rgb * (1.0 - l.a), l.a + b.a * (1.0 - l.a));
}
//== adjust
// src = processed, org = untouched
@fragment fn fs(v: V) -> @location(0) vec4f { return mix(o(v.uv), s(v.uv), u.p[0].x); }
//== flatten
@fragment fn fs(v: V) -> @location(0) vec4f { let c = s(v.uv); return vec4f(sat3(c.rgb + u.p[0].rgb * (1.0 - sat1(c.a))), 1.0); }
//== copy
@fragment fn fs(v: V) -> @location(0) vec4f { return s(v.uv); }
//== gather
// Adds src at a weight to what is in org.
@fragment fn fs(v: V) -> @location(0) vec4f { return o(v.uv) + s(v.uv) * u.p[0].x; }
