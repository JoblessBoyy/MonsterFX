//@ smoke_drift|Drifting Smoke|Smoke|medium|blend=screen|grey,slow
//# scale|Scale|0.5|8|2.2
//# density|Density|0|2|1
//# color|Color|color|#c9cbd6
let n = warp(uv * asp() * scale + vec2f(0.0, u.time * 0.12), u.time * 0.9); return pre(color, sat1(smoothstep(0.38, 0.95, n) * density));
//@ smoke_rise|Rising Smoke|Smoke|medium|blend=screen|plume,column
//# density|Density|0|2|1.1
//# width|Width|0.05|1|0.28
//# color|Color|color|#dfe1ea
let y = 1.0 - uv.y; let x = (uv.x - 0.5) * asp().x + (fbm(vec2f(y * 2.0 - u.time * 0.5, 3.0)) - 0.48) * y * 0.8; let n = warp(vec2f(x * 3.0, uv.y * 2.0 + u.time * 0.45), u.time); let m = exp(-pow(x / (width * (0.25 + y)), 2.0)); return pre(color, sat1(m * smoothstep(0.25, 0.85, n) * density * (1.0 - y * 0.75)));
//@ fog_low|Ground Fog|Fog|medium|blend=screen|mist,horror
//# height|Height|0.1|1|0.5
//# density|Density|0|2|0.9
//# color|Color|color|#aab4cf
let n = fbm(uv * asp() * vec2f(1.6, 4.0) + vec2f(u.time * 0.09, 0.0)) * 0.6 + fbm(uv * asp() * vec2f(3.0, 6.0) - vec2f(u.time * 0.13, 0.0)) * 0.5; return pre(color, sat1(smoothstep(1.0 - height, 1.0, uv.y + (n - 0.5) * 0.35) * n * 1.5 * density));
//@ fog_full|Rolling Fog|Fog|medium|blend=screen|thick,cloud
//# density|Density|0|2|0.8
//# color|Color|color|#b8bfd2
return pre(color, sat1(warp(uv * asp() * 1.3 + vec2f(u.time * 0.07, 0.0), u.time * 0.4) * density));
//@ dust_motes|Floating Dust|Dust|medium|blend=screen|specks,sunlight
//# amount|Amount|0|2|1
//# size|Size|0.3|4|1.2
//# color|Color|color|#ffe9c4
var g = 0.0; for (var l = 0; l < 4; l++) { let z = 5.0 + f32(l) * 5.0; let q = uv * asp() * z + vec2f(u.time * 0.18 * f32(l + 1) * 0.6, -u.time * 0.12 + f32(l) * 9.1) + vec2f(sin(u.time * 0.4 + f32(l)), 0.0) * 0.4; let i = floor(q); let r = h22(i + f32(l) * 31.0); let d = length(fract(q) - 0.2 - r * 0.6); let tw = 0.5 + 0.5 * sin(u.time * (1.0 + r.x * 2.0) + r.y * 30.0); g += smoothstep(0.055 * size, 0.0, d) * step(0.45, r.x) * tw; } return pre(color, sat1(g * amount));
//@ dust_storm|Dust Storm|Dust|medium|blend=screen|sand,wind
//# speed|Wind|0.1|5|1.6
//# color|Color|color|#d9a766
let q = uv * asp(); let n = fbm(q * vec2f(1.5, 4.0) - vec2f(u.time * speed, 0.0)); let p1 = pow(noise(q * vec2f(12.0, 90.0) - vec2f(u.time * speed * 14.0, 0.0)), 12.0); return pre(color, sat1(n * 0.75 + p1 * 0.8));
//@ particles_rise|Rising Particles|Particles|medium|blend=add|magic,float
//# amount|Amount|0|2|1
//# speed|Speed|0|5|1
//# color|Color A|color|#a855f7
//# color2|Color B|color|#22d3ee
var c = vec3f(0.0); for (var l = 0; l < 4; l++) { let z = 6.0 + f32(l) * 4.0; let q = uv * asp() * z + vec2f(sin(u.time * 0.6 + f32(l) + uv.y * 3.0) * 0.3, u.time * speed * (0.7 + 0.3 * f32(l))); let r = h22(floor(q) + f32(l) * 17.0); let d = length(fract(q) - 0.25 - 0.5 * r); c += mix(color, color2, r.y) * (0.012 / (d * d + 0.004) * smoothstep(0.35, 0.0, d)) * step(0.55, r.x) * 0.4; } c *= amount; return vec4f(c, sat1(max(c.r, max(c.g, c.b))));
//@ snow|Snowfall|Particles|medium|blend=screen|winter,flakes
//# amount|Amount|0|2|1
//# wind|Wind|-3|3|0.4
var g = 0.0; for (var l = 0; l < 6; l++) { let z = 4.0 + f32(l) * 3.5; let q = uv * asp() * z - vec2f(u.time * wind + sin(u.time * 0.7 + f32(l) * 2.0) * 0.4, u.time * (1.2 + 0.12 * f32(l))); let r = h22(floor(q) + f32(l) * 13.0); g += smoothstep(0.09, 0.02, length(fract(q) - 0.2 - r * 0.6)) * step(0.5, r.x) * (1.0 - 0.1 * f32(l)); } return pre(vec3f(1.0), sat1(g * amount));
//@ rain|Rain|Particles|medium|blend=screen|storm,weather
//# amount|Amount|0|2|1
//# angle|Slant|-1|1|0.12
var g = 0.0; for (var l = 0; l < 4; l++) { let z = 14.0 + f32(l) * 12.0; var q = uv * asp(); q.x += q.y * angle; q = q * vec2f(z, z * 0.09) - vec2f(0.0, u.time * (5.5 - 0.6 * f32(l))); q.y += h11(floor(q.x) + f32(l) * 7.0) * 10.0; let r = h21(floor(q) + f32(l) * 11.0); let f = fract(q); g += smoothstep(0.1, 0.0, abs(f.x - 0.5)) * smoothstep(0.0, 0.5, f.y) * smoothstep(1.0, 0.8, f.y) * step(0.6, r) * (0.5 - 0.08 * f32(l)); } return pre(vec3f(0.78, 0.85, 1.0), sat1(g * amount));
//@ confetti|Confetti|Particles|medium|blend=normal|party,celebrate
//# amount|Amount|0|1|0.6
var c = vec4f(0.0); for (var l = 0; l < 4; l++) { let z = 6.0 + f32(l) * 3.0; var q = uv * asp() * z - vec2f(sin(u.time + f32(l)) * 0.3, u.time * (1.6 - 0.15 * f32(l))); let i = floor(q); let r = h22(i + f32(l) * 19.0); let f = rot(u.time * (r.x * 6.0 - 3.0) + r.y * 6.0) * (fract(q) - 0.5); let m = step(1.0 - amount * 0.6, r.x) * step(boxd(f, vec2f(0.16, 0.08 * abs(sin(u.time * 4.0 * r.y + r.x * 9.0)) + 0.01)), 0.0); c = mix(c, vec4f(hsv(vec3f(h21(i + 3.0), 0.75, 1.0)), 1.0), m); } return c;
//@ sparks|Sparks|Sparks|medium|blend=add|welding,hot
//# amount|Amount|0|2|1
//# color|Color|color|#ffb347
var g = 0.0; for (var i = 0; i < 48; i++) { let f = f32(i); let life = 0.8 + h11(f * 1.7) * 0.9; let t0 = u.time / life + h11(f * 9.1); let cyc = floor(t0); let t = fract(t0) * life; let r = h22(vec2f(f, cyc)); let v = vec2f((r.x - 0.5) * 1.9, -0.7 - r.y * 1.1); let q = vec2f(0.5 * asp().x, 0.85) + v * t + vec2f(0.0, 0.95) * t * t; let vel = v + vec2f(0.0, 1.9) * t; let d = seg(uv * asp(), q, q - vel * 0.02); g += smoothstep(0.0035, 0.0, d) * (1.0 - t / life) * 1.6 + 0.00006 / (d * d + 0.0002) * (1.0 - t / life) * 0.25; } let c = mix(color, vec3f(1.0), sat1(g - 0.7)) * g * amount; return vec4f(c, sat1(g * amount));
//@ embers|Embers|Sparks|medium|blend=add|fire,float
//# amount|Amount|0|2|1
//# color|Color|color|#ff6a1f
var g = 0.0; for (var l = 0; l < 5; l++) { let z = 4.0 + f32(l) * 3.0; let q = uv * asp() * z + vec2f(noise(vec2f(u.time * 0.6, f32(l) + uv.y * 2.0)) * 1.4, u.time * (0.9 + 0.15 * f32(l))); let r = h22(floor(q) + f32(l) * 23.0); let d = length(fract(q) - 0.2 - r * 0.6); g += smoothstep(0.07, 0.0, d) * step(0.6, r.x) * (0.5 + 0.5 * sin(u.time * 9.0 * r.y + r.x * 40.0)); } let c = mix(color, vec3f(1.0, 0.9, 0.6), sat1(g - 0.6)) * g * amount; return vec4f(c, sat1(g * amount));
//@ fire_wall|Wall of Fire|Fire|medium|blend=add|flames,burn
//# height|Height|0.1|1.5|0.7
//# speed|Speed|0|5|1.4
let q = uv * asp() * vec2f(2.6, 1.7) + vec2f(0.0, u.time * speed); let n = fbm(q + vec2f(fbm(q * 1.3 + u.time * 0.4), 0.0) * 0.9); let y = (1.0 - uv.y) / height; let f = sat1(n * 1.9 - y * 1.25); let c = vec3f(min(f * 2.6, 1.0), f * f * 1.7, pow(f, 4.0) * 1.6); return vec4f(c, sat1(f * 2.0));
//@ fire_edge|Burning Frame|Fire|medium|blend=add|border,flames
//# size|Size|0.02|0.6|0.24
let e = min(min(uv.x * asp().x, (1.0 - uv.x) * asp().x), min(uv.y, 1.0 - uv.y)); let n = fbm(uv * asp() * 4.0 + vec2f(0.0, u.time * 1.6)); let f = sat1(n * 1.7 - e / size); return vec4f(vec3f(min(f * 2.4, 1.0), f * f * 1.5, pow(f, 4.0)), sat1(f * 2.0));
//@ film_burn_loop|Film Burn|Film Burns|medium|blend=screen|orange,flare
//# amount|Amount|0|2|1
let t = u.time * 0.8; let n = warp(uv * asp() * vec2f(0.9, 0.5), t * 2.0); let sweep = 0.5 + 0.5 * sin(t * 1.7 + uv.x * 2.0); let f = sat1((n * 1.5 - 0.45) * (0.3 + sweep) * amount * 1.6); return vec4f(mix(vec3f(0.9, 0.12, 0.02), vec3f(1.0, 0.86, 0.5), f) * f, f);
//@ film_burn_edge|Edge Burn|Film Burns|medium|blend=screen|side,red
//# amount|Amount|0|2|1
let n = fbm(vec2f(uv.y * 2.0, u.time * 0.7)); let f = sat1(smoothstep(0.55 * n + 0.15, 0.0, uv.x) * amount * (0.7 + 0.3 * sin(u.time * 3.0))); return vec4f(mix(vec3f(0.85, 0.05, 0.02), vec3f(1.0, 0.8, 0.35), f * f) * f, f);
//@ leak_warm|Warm Leak|Light Leaks|light|blend=screen|orange,soft
//# amount|Amount|0|2|1
//# color|Color A|color|#ff8a3d
//# color2|Color B|color|#ff3d7f
let q = uv * asp(); let t = u.time * 0.5; let a = exp(-length(q - vec2f(0.1 + 0.3 * sin(t), 0.3 + 0.2 * cos(t * 1.3))) * 2.2); let b = exp(-length(q - vec2f(asp().x - 0.1 + 0.2 * cos(t * 0.8), 0.8 + 0.2 * sin(t))) * 2.0); let c = (color * a + color2 * b) * amount * 1.3; return vec4f(c, sat1(max(c.r, max(c.g, c.b))));
//@ leak_prism|Prism Leak|Light Leaks|light|blend=screen|rainbow,spectrum
//# amount|Amount|0|2|0.8
let x = dot((uv - 0.5) * asp(), dirv(28.0)) + 0.3 * sin(u.time * 0.6); let m = exp(-pow(x * 3.2, 2.0)) * (0.6 + 0.4 * noise(vec2f(uv.y * 5.0, u.time))); let c = hsv(vec3f(fract(0.55 + x * 1.1), 0.65, 1.0)) * m * amount; return vec4f(c, sat1(m * amount));
//@ flare_sweep|Sweeping Flare|Lens Flares|medium|blend=add|sun,lens
//# color|Color|color|#ffdca8
//# speed|Speed|0|3|0.4
let l = vec2f(sin(u.time * speed) * 0.7, -0.22 + 0.08 * cos(u.time * speed * 1.3)); let q = (uv - 0.5) * asp(); let d = q - l; let r = length(d); var c = color * 0.045 / (r + 0.03) * smoothstep(1.2, 0.0, r); for (var i = 1; i < 6; i++) { let f = f32(i); let g = length(q + l * f * 0.4) ; let w = 0.03 + 0.04 * h11(f * 5.0); c += hsv(vec3f(fract(f * 0.23), 0.5, 1.0)) * smoothstep(w, w * 0.8, g) * 0.07; } c += color * exp(-abs(d.y) * 160.0) * exp(-abs(d.x) * 2.4) * 0.5; return vec4f(c, sat1(max(c.r, max(c.g, c.b))));
//@ flare_anamorphic|Anamorphic Streaks|Lens Flares|light|blend=add|blue,scifi
//# color|Color|color|#4aa8ff
//# count|Streaks|1|8|4
var g = 0.0; for (var i = 0; i < 8; i++) { if (f32(i) < count) { let f = f32(i); let y = h11(f * 3.3 + 1.0); let x = 0.5 + 0.45 * sin(u.time * (0.2 + 0.15 * h11(f)) + f * 2.0); g += exp(-abs(uv.y - y) * 260.0) * exp(-abs(uv.x - x) * 3.2) * (0.5 + 0.5 * noise(vec2f(u.time * 2.0, f * 9.0))); } } return vec4f(color * g * 1.4 + pow(g, 3.0) * 0.4, sat1(g));
//@ glow_rings|Glowing Rings|Glowing Shapes|light|blend=add|circle,neon
//# color|Color|color|#a855f7
//# count|Rings|1|8|3
let r = length((uv - 0.5) * asp()); var g = 0.0; for (var i = 0; i < 8; i++) { if (f32(i) < count) { let q = fract(u.time * 0.25 + f32(i) / count); g += 0.004 / (abs(r - q * 0.75) + 0.002) * (1.0 - q); } } return vec4f(color * g, sat1(g));
//@ glow_triangle|Neon Triangle|Glowing Shapes|light|blend=add|retro,cyber
//# color|Color A|color|#f0abfc
//# color2|Color B|color|#22d3ee
//# size|Size|0.05|0.6|0.28
let q = rot(sin(u.time * 0.5) * 0.15) * ((uv - 0.5) * asp()); let a = vec2f(0.0, -size); let b = vec2f(size * 0.87, size * 0.5); let c = vec2f(-size * 0.87, size * 0.5); let d = min(seg(q, a, b), min(seg(q, b, c), seg(q, c, a))); let g = 0.006 / (d + 0.003) * (0.85 + 0.15 * sin(u.time * 9.0)); return vec4f(mix(color, color2, uv.y) * g, sat1(g));
//@ geo_grid|Perspective Grid|Geometric Shapes|light|blend=add|synthwave,floor
//# color|Color|color|#d946ef
//# speed|Speed|0|5|1
let y = uv.y - 0.52; if (y <= 0.0) { return vec4f(0.0); } let z = 0.12 / y; let q = vec2f((uv.x - 0.5) * asp().x * z * 8.0, z * 6.0 + u.time * speed); let f = abs(fract(q) - 0.5); let w = vec2f(0.02 + 0.006 * z); let g = max(smoothstep(0.5 - w.x * 1.6, 0.5, f.x), smoothstep(0.5 - w.y * 2.0, 0.5, f.y)) * smoothstep(0.0, 0.16, y); return pre(color, g);
//@ geo_shapes|Floating Shapes|Geometric Shapes|medium|blend=screen|outline,minimal
//# color|Color|color|#c4b5fd
//# size|Size|0.3|3|1
var g = 0.0; for (var i = 0; i < 14; i++) { let f = f32(i); let r = h22(vec2f(f, 5.0)); let p1 = vec2f(r.x * asp().x + sin(u.time * 0.3 + f) * 0.08, fract(r.y - u.time * (0.03 + 0.04 * h11(f)))); let q = rot(u.time * (h11(f * 3.0) - 0.5) * 1.6 + f) * (uv * asp() - p1); let w = (0.02 + 0.045 * h11(f * 7.0)) * size; var d = abs(length(q) - w); if (i % 3 == 1) { d = abs(boxd(q, vec2f(w))); } else if (i % 3 == 2) { d = min(seg(q, vec2f(-w, 0.0), vec2f(w, 0.0)), seg(q, vec2f(0.0, -w), vec2f(0.0, w))); } g = max(g, aa(d - 0.0022) * (0.35 + 0.65 * h11(f * 11.0))); } return pre(color, g);
//@ mg_burst|Line Burst|Motion Graphics|light|blend=normal|pop,accent
//# color|Color|color|#ffffff
//# rays|Rays|4|32|12
//# interval|Repeat every|0.3|4|1.2
let q = (uv - 0.5) * asp(); let t = fract(u.time / interval) * interval / 0.7; let r = length(q); let a = fract(atan2(q.y, q.x) / TAU * rays + 0.5) - 0.5; let o1 = 0.36 * (1.0 - pow(1.0 - sat1(t), 3.0)) + 0.06; let i1 = 0.36 * pow(sat1(t), 2.0) + 0.06; let d = abs(a) * r * TAU / rays; return pre(color, aa(d - 0.006) * step(i1, r) * step(r, o1) * step(t, 1.0));
//@ mg_hud|HUD Circle|Motion Graphics|light|blend=screen|tech,scifi,interface
//# color|Color|color|#67e8f9
let q = (uv - 0.5) * asp(); let r = length(q); let a = atan2(q.y, q.x) / TAU + 0.5; var g = aa(abs(r - 0.32) - 0.0015); g += aa(abs(r - 0.29) - 0.006) * step(0.35, fract(a * 3.0 + u.time * 0.12)); g += aa(abs(r - 0.35) - 0.008) * step(0.7, fract(a * 60.0)) * 0.7; g += aa(abs(r - 0.24) - 0.0025) * step(0.6, fract(a * 2.0 - u.time * 0.3)); g += aa(min(abs(q.x), abs(q.y)) - 0.0012) * step(0.02, r) * step(r, 0.08); return pre(color, sat1(g) * (0.8 + 0.2 * step(0.1, noise(vec2f(u.time * 12.0, 1.0)))));
//@ mg_equalizer|Equalizer Bars|Motion Graphics|light|blend=screen|music,bars
//# color|Color A|color|#7c3aed
//# color2|Color B|color|#22d3ee
//# bars|Bars|8|96|40
//# height|Height|0.05|1|0.35
let i = floor(uv.x * bars); let f = abs(fract(uv.x * bars) - 0.5); let h = height * (0.15 + 0.85 * pow(noise(vec2f(i * 0.45, u.time * 5.0)) * noise(vec2f(i * 1.7 + 4.0, u.time * 8.0)) * 1.8, 1.2)); return pre(mix(color, color2, sat1((1.0 - uv.y) / height)), step(1.0 - uv.y, h) * step(f, 0.36));
//@ bg_aurora|Aurora|Animated Backgrounds|medium|blend=normal|gradient,sky
//# color|Color A|color|#22d3ee
//# color2|Color B|color|#8b5cf6
//# base|Base|color|#07060f
let q = uv * asp(); var c = base; for (var i = 0; i < 4; i++) { let f = f32(i); let y = 0.35 + 0.12 * f + 0.22 * (fbm(vec2f(q.x * 1.1 + f * 3.0 + u.time * 0.08, u.time * 0.1)) - 0.5); let d = uv.y - y; c += mix(color, color2, f / 3.0) * exp(-abs(d) * select(5.0, 22.0, d > 0.0)) * (0.35 + 0.5 * noise(vec2f(q.x * 14.0 + f * 9.0, u.time * 0.6))) * 0.8; } return vec4f(sat3(c), 1.0);
//@ bg_gradient|Liquid Gradient|Animated Backgrounds|light|blend=normal|mesh,soft
//# color|Color A|color|#1e1b4b
//# color2|Color B|color|#7c3aed
//# color3|Color C|color|#ec4899
//# speed|Speed|0|3|0.5
var q = uv * asp() * 1.4; let t = u.time * speed; for (var i = 1; i < 5; i++) { let f = f32(i); q += vec2f(sin(q.y * f + t + f), cos(q.x * f - t * 0.8)) * 0.5 / f; } let a = 0.5 + 0.5 * sin(q.x * 1.7); let b = 0.5 + 0.5 * cos(q.y * 1.9 + 1.0); return vec4f(mix(mix(color, color2, a), color3, b * b * 0.75), 1.0);
//@ bg_starfield|Starfield|Animated Backgrounds|medium|blend=normal|space,warp
//# speed|Speed|0|5|0.8
//# color|Tint|color|#c7d2fe
var g = 0.0; for (var l = 0; l < 6; l++) { let z = fract(f32(l) / 6.0 + u.time * speed * 0.12); let q = (uv - 0.5) * asp() * mix(18.0, 0.6, z) + f32(l) * 41.0; let r = h22(floor(q)); let d = length(fract(q) - 0.2 - r * 0.6); g += smoothstep(0.045, 0.0, d) * step(0.8, r.x) * smoothstep(0.0, 0.3, z) * smoothstep(1.0, 0.8, z); } return vec4f(vec3f(0.01, 0.01, 0.03) + color * g, 1.0);
//@ border_film|Film Strip Border|Film Borders|light|blend=normal|35mm,sprocket
//# color|Color|color|#0a0a0c
//# scroll|Scroll|0|4|0
let e = min(uv.y, 1.0 - uv.y); let bar = step(e, 0.11); let q = vec2f(fract((uv.x * asp().x + u.time * scroll * 0.2) * 9.0) - 0.5, (e - 0.055) * 9.0); let hole = aa(boxd(q, vec2f(0.24, 0.2)) / 9.0); return pre(color, bar * (1.0 - hole));
//@ border_rough|Rough Edge|Film Borders|light|blend=normal|grunge,polaroid
//# size|Size|0.01|0.3|0.05
//# color|Color|color|#000000
let e = min(min(uv.x * asp().x, (1.0 - uv.x) * asp().x), min(uv.y, 1.0 - uv.y)); let n = fbm(uv * asp() * 14.0 + floor(u.time * 8.0) * 3.0); return pre(color, smoothstep(size * 0.5 + 0.01, size * 0.5 - 0.01, e - (n - 0.5) * size));
//@ letterbox|Cinema Bars|Film Borders|light|blend=normal|widescreen,2.39
//# ratio|Aspect ratio|1.4|3|2.39
//# color|Color|color|#000000
let h = 0.5 * (1.0 - asp().x / ratio); return pre(color, step(min(uv.y, 1.0 - uv.y), h));
//@ frame_camcorder|Camcorder Frame|Camera Frames|light|blend=normal|rec,viewfinder
//# color|Color|color|#ffffff
let q = (uv - 0.5) * asp(); let b = vec2f(asp().x * 0.5 - 0.07, 0.43); let d = abs(boxd(q, b)); let cor = step(b.x - 0.1, abs(q.x)) * step(b.y - 0.1, abs(q.y)); var g = aa(d - 0.0025) * cor; g = max(g, aa(min(abs(q.x), abs(q.y)) - 0.0015) * step(max(abs(q.x), abs(q.y)), 0.03)); let rec = aa(length(q - vec2f(-b.x + 0.05, -b.y + 0.05)) - 0.013) * step(fract(u.time), 0.6); let bat = q - vec2f(b.x - 0.07, -b.y + 0.05); g = max(g, aa(abs(boxd(bat, vec2f(0.035, 0.016))) - 0.0018)); g = max(g, aa(boxd(bat + vec2f(0.008, 0.0), vec2f(0.021, 0.009)))); return pre(mix(color, vec3f(1.0, 0.1, 0.12), rec), max(g, rec));
//@ frame_focus|Focus Brackets|Camera Frames|light|blend=normal|autofocus,dslr
//# color|Color|color|#fde047
let q = (uv - 0.5) * asp(); let p1 = 0.13 + 0.012 * exp(-fract(u.time * 0.5) * 6.0) * cos(u.time * 40.0); let d = abs(boxd(q, vec2f(p1 * 1.3, p1))); return pre(color, aa(d - 0.002) * step(p1 * 0.9, abs(q.x)) * step(p1 * 0.6, abs(q.y)));
//@ vhs_texture|VHS Tape|VHS Textures|light|blend=screen|noise,tracking
//# amount|Amount|0|2|1
let b = smoothstep(0.05, 0.0, abs(uv.y - fract(u.time * 0.17))) + smoothstep(0.02, 0.0, abs(uv.y - fract(0.7 - u.time * 0.09))); let n = h21(floor(uv * vec2f(300.0, 480.0)) + u.frame * 3.0); let st = step(0.8, noise(vec2f(uv.x * 20.0 + u.frame * 9.0, floor(uv.y * 300.0)))); return pre(vec3f(0.95), sat1((n * 0.13 + st * b * 0.8) * amount));
//@ vhs_osd|Tape Damage|VHS Textures|light|blend=screen|lines,head
//# amount|Amount|0|2|1
let y = floor(uv.y * 270.0); let on = step(0.965, h21(vec2f(y, floor(u.time * 12.0)))); let n = noise(vec2f(uv.x * 9.0 + h11(y) * 90.0 + u.frame, y)); return pre(vec3f(1.0), sat1(on * smoothstep(0.35, 0.8, n) * amount));
//@ crt_lines|CRT Scanlines|CRT Textures|light|blend=multiply|monitor,lines
//# lines|Lines|100|1080|400
//# amount|Amount|0|1|0.5
let m = 1.0 - amount * (0.5 + 0.5 * cos(uv.y * lines * TAU)); return vec4f(vec3f(m), 1.0);
//@ crt_glass|CRT Glass|CRT Textures|light|blend=screen|reflection,tube
//# amount|Amount|0|2|1
let q = (uv - 0.5) * asp(); let a = exp(-pow(length((q - vec2f(-0.35, -0.5)) * vec2f(0.8, 1.6)) * 2.2, 2.0)) * 0.35; let roll = smoothstep(0.25, 0.0, abs(uv.y - fract(u.time * 0.12) * 1.5 + 0.25)) * 0.07; return pre(vec3f(0.75, 0.88, 1.0), sat1((a + roll) * amount));
//@ tex_paper|Paper Grain|Abstract Textures|light|blend=multiply|craft,fiber
//# amount|Amount|0|1|0.5
let q = uv * asp(); let n = fbm(q * 40.0) * 0.5 + fbm(q * vec2f(8.0, 120.0)) * 0.25 + fbm(q * vec2f(120.0, 8.0)) * 0.25; return vec4f(vec3f(1.0 - amount * (0.75 - n)), 1.0);
//@ tex_marble|Ink Marble|Abstract Textures|medium|blend=overlay|liquid,art
//# color|Color A|color|#0f0a1f
//# color2|Color B|color|#c4b5fd
let n = warp(uv * asp() * 2.0, u.time * 0.4); return vec4f(mix(color, color2, smoothstep(0.35, 0.65, 0.5 + 0.5 * sin(n * 22.0)) * n * 1.5), 1.0);
//@ glitch_blocks|Glitch Blocks|Glitch Elements|light|blend=screen|digital,bars
//# amount|Amount|0|1|0.5
//# color|Color A|color|#22d3ee
//# color2|Color B|color|#f43f5e
let f = floor(u.time * 14.0); let c = floor(uv * vec2f(12.0, 36.0) + vec2f(h11(f) * 5.0, 0.0)); let r = h22(c + f * 3.7); let m = step(1.0 - amount * 0.18, r.x) * step(0.4, h11(f * 1.3)); return pre(mix(color, color2, step(0.5, r.y)), m * 0.85);
//@ glitch_static|Static Bursts|Glitch Elements|light|blend=screen|noise,cut
//# amount|Amount|0|1|0.6
let f = floor(u.time * 10.0); let on = step(1.0 - amount * 0.6, h11(f * 5.1)); let b = step(0.4, noise(vec2f(uv.y * 7.0, f * 3.0))); return pre(vec3f(h21(floor(uv * vec2f(400.0, 300.0)) + u.frame)), on * b * 0.8);
//@ atmo_moon|Moonlit Haze|Cinematic Atmospheres|medium|blend=screen|night,blue
//# color|Color|color|#6d8dff
let d = length((uv - vec2f(0.75, 0.15)) * asp()); let n = fbm(uv * asp() * 2.0 + u.time * 0.04); let g = exp(-d * 2.0) * 0.8 + n * 0.22; return pre(color, sat1(g));
//@ atmo_underwater|Underwater Caustics|Cinematic Atmospheres|medium|blend=screen|sea,light
//# color|Color|color|#5eead4
var q = uv * asp() * 5.0; var g = 1.0; let t = u.time * 0.7; var i0 = q; for (var n = 0; n < 4; n++) { let a = t * (1.0 - 3.5 / f32(n + 1)); i0 = q + vec2f(cos(a - i0.x) + sin(a + i0.y), sin(a - i0.y) + cos(a + i0.x)); g += 1.0 / length(vec2f(q.x / (sin(i0.x + a) / 0.12 + 1e-3), q.y / (cos(i0.y + a) / 0.12 + 1e-3)) + 1e-4) * 0.02; } let c = pow(abs(1.17 - pow(g / 4.0, 1.4)), 8.0); return pre(color, sat1(c * (1.0 - uv.y * 0.5)));
//@ energy_plasma|Plasma|Energy Effects|medium|blend=add|power,electric
//# color|Color A|color|#7c3aed
//# color2|Color B|color|#38bdf8
let n = warp(uv * asp() * 1.8, u.time * 1.8); let f = pow(1.0 - abs(n * 2.0 - 1.0), 9.0); return vec4f(mix(color, color2, n) * f * 1.6 + pow(f, 4.0), sat1(f * 1.5));
//@ energy_lightning|Lightning|Energy Effects|medium|blend=add|bolt,storm
//# color|Color|color|#a5b4fc
//# rate|Rate|0.5|12|4
let f = floor(u.time * rate); let on = step(0.45, h11(f * 3.1)) * exp(-fract(u.time * rate) * 3.0); var g = 0.0; for (var i = 0; i < 3; i++) { let s0 = f * 7.0 + f32(i) * 13.0; let x = 0.2 + 0.6 * h11(s0) + (fbm(vec2f(uv.y * 3.5 + s0, s0)) - 0.48) * 0.55; g += 0.0022 / (abs(uv.x - x) * asp().x + 0.0012) * step(uv.y, 0.5 + h11(s0 + 2.0)) * (1.0 - 0.3 * f32(i)); } g *= on; return vec4f(color * g + pow(g * 0.6, 3.0), sat1(g));
//@ flash_white|Strobe Flash|Screen Flash|light|blend=add|beat,white
//# color|Color|color|#ffffff
//# interval|Every|0.05|4|0.5
//# decay|Decay|0.02|1|0.12
let e = exp(-fract(u.time / interval) * interval / decay); return pre(color, e);
//@ flash_radial|Radial Flash|Screen Flash|light|blend=add|burst,impact
//# color|Color|color|#fff3d6
//# interval|Every|0.1|4|1
let t = fract(u.time / interval) * interval; let r = length((uv - 0.5) * asp()); let a = atan2(uv.y - 0.5, uv.x - 0.5); let g = exp(-t * 7.0) * (exp(-r * 2.2) + 0.4 * noise(vec2f(a * 9.0, floor(u.time / interval))) * exp(-r)); return pre(color, sat1(g * 1.4));
//@ wipe_shapes|Shape Wipe|Transitions and Wipes|light|blend=normal|cover,color
//# color|Color A|color|#7c3aed
//# color2|Color B|color|#1e1b4b
//# duration|Duration|0.3|3|0.9
let d = dot((uv - 0.5) * asp(), dirv(24.0)) / 1.9 + 0.5; let t = u.time / duration * 1.7; let m1 = step(d, t) * step(t - 0.72, d); let m2 = step(d, t - 0.14) * step(t - 0.58, d); return mix(pre(color, m1), vec4f(color2, 1.0), m2);
//@ wipe_ink|Ink Wipe|Transitions and Wipes|medium|blend=normal|organic,matte
//# color|Color|color|#08060f
//# duration|Duration|0.3|4|1.4
let t = u.time / duration; let n = warp(uv * asp() * 1.8, 1.0); let a = smoothstep(0.02, -0.02, n - t * 2.2) * smoothstep(-0.02, 0.02, n - (t * 2.2 - 1.2)); return pre(color, a);
//@ film_gate|Old Film Gate|Film Borders|light|blend=normal|rounded,8mm,projector,lyrics
//# size|Border|0|0.2|0.03
//# round_|Corner size|0|0.3|0.05
//# soft|Softness|0.001|0.05|0.008
//# wobble|Movement|0|1|0.4
//# color|Color|color|#050505
let f = floor(u.time * 12.0); let j = (h22(vec2f(f, 4.0)) - 0.5) * wobble * 0.004; let p = (uv - 0.5 + j) * asp(); let h = asp() * 0.5 - size - round_; let q = abs(p) - h; let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - round_ + (noise(p * 60.0 + f) - 0.5) * 0.004 * wobble; return pre(color, smoothstep(-soft, soft, d));
//@ film_hairlines|Hairline Scratches|Film Burns|light|blend=screen|vertical,lines,specks,old
//# amount|Lines|0|1|0.5
//# specks|Specks|0|1|0.5
//# bright|Brightness|0|1|0.35
let f = floor(u.time * 14.0); var m = 0.0; for (var i = 0; i < 7; i++) { let n = f32(i); let r = h22(vec2f(n * 3.1, floor(f / (3.0 + n)))); let x = r.x + sin(f * 0.3 + n) * 0.001; m += step(1.0 - amount, h11(n * 5.3 + floor(f / (2.0 + n)))) * smoothstep(rpx().x * 1.3, 0.0, abs(uv.x - x)) * (0.3 + 0.7 * noise(vec2f(uv.y * 9.0, n + f))); } for (var i = 0; i < 12; i++) { let r = h22(vec2f(f32(i) + 40.0, f)); m += step(1.0 - specks, h11(f32(i) * 3.0 + f)) * smoothstep(0.0022, 0.0006, length((uv - r) * asp())) * 2.5; } return pre(vec3f(0.9, 0.97, 1.0), sat1(m * bright));
//@ electric_line|Electric Line|Energy Effects|light|blend=add|underline,laser,title
//# y|Height|0|1|0.62
//# width|Width|0|1|0.45
//# rough|Roughness|0|1|0.4
//# grow|Grow in (seconds)|0|3|0.3
//# color|Color|color|#d8f6ff
let w = width * 0.5 * smoothstep(0.0, max(grow, 0.001), u.time); let x = abs(uv.x - 0.5); let n = (noise(vec2f(uv.x * 90.0, floor(u.time * 20.0))) - 0.5) * rough * 0.008; let d = abs(uv.y - y + n); let e = smoothstep(w, w * 0.85, x); let l = (smoothstep(0.0022, 0.0004, d) + 0.35 * exp(-d * 130.0)) * e; return pre(color, sat1(l));
//@ stock_carnival|Carnival Tent at Night|Stock Scenes|medium|blend=normal|circus,tent,horror,dark,lyrics
//# color|Light stripes|color|#9fc3cf
//# color2|Sky|color|#14181c
//# light|Light|0|2|0.8
//# decay|Worn look|0|1|0.6
//# x|Position|-0.5|0.5|0.1
let p = (uv - vec2f(0.5 + x, 0.5)) * asp(); let t = u.time; var c = color2 * (0.5 + 1.1 * fbm(p * 2.2 + vec2f(t * 0.03, 3.0))) * (1.0 - 0.5 * uv.y);
let hills = smoothstep(0.0, 0.02, uv.y - 0.5 - 0.14 * fbm(vec2f(uv.x * 7.0, 2.0)) + 0.06); c = mix(c, color2 * 0.25, hills);
let worn = mix(1.0, 0.35 + 0.95 * fbm(p * 14.0), decay); let ry = (p.y + 0.27) / 0.3; let hw = 0.028 + 0.40 * pow(sat1(ry), 1.55); let a = p.x / max(hw, 0.001); let roof = step(0.0, ry) * step(ry, 1.0) * smoothstep(1.0, 0.985, abs(a));
let st = smoothstep(-0.08, 0.08, sin(asin(clamp(a, -1.0, 1.0)) * 9.0 + 0.6)); let shade = (1.0 - 0.65 * abs(a + 0.15)) * (0.55 + 0.6 * ry); c = mix(c, mix(color2 * 0.5, color, st) * shade * worn * light, roof);
let sc = abs(fract(p.x * 13.0) - 0.5); let val = step(1.0, ry) * step(p.y, 0.055 + 0.025 * (1.0 - 2.0 * sc)) * step(abs(p.x), 0.435); c = mix(c, color2 * 0.45, val);
let wy = (p.y - 0.055) / 0.27; let wall = step(0.0, wy) * step(wy, 1.0) * step(abs(p.x), 0.40) * (1.0 - val); let door = smoothstep(0.0, 0.02, abs(p.x - 0.01) - 0.085 * sqrt(sat1(wy + 0.05))); let fold_ = 0.5 + 0.5 * sin(p.x * 46.0 + sin(p.y * 9.0) * 0.6); let ws = smoothstep(-0.1, 0.1, sin(p.x * 31.0 + 1.1)); let vines = smoothstep(0.50, 0.58, fbm(p * vec2f(20.0, 13.0) + 5.0) + 0.16 * wy); c = mix(c, mix(color2 * 0.4, color * 0.75, ws) * (0.35 + 0.65 * fold_) * (1.0 - 0.75 * wy) * worn * light * door * (1.0 - vines * 0.85 * decay), wall);
let bx = (p.x + 0.0) * 1.0; let ball = smoothstep(0.016, 0.012, length(p - vec2f(0.0, -0.285))); let cap = step(abs(bx), 0.045) * step(-0.285, p.y) * step(p.y, -0.262); c = mix(c, color * 0.35 * light, max(ball, cap)); let pole = smoothstep(0.0035, 0.002, abs(p.x)) * step(-0.38, p.y) * step(p.y, -0.285); let fl = step(0.0, p.x) * step(p.x, 0.07) * step(abs(p.y + 0.36 + 0.006 * sin(p.x * 70.0 - t * 5.0)), 0.016 * (1.0 - p.x / 0.075)); c = mix(c, color * 0.3 * light, max(pole, fl));
let fog = fbm(vec2f(p.x * 2.5 - t * 0.05, p.y * 5.0)) * smoothstep(0.1, 0.5, p.y); c = mix(c, color2 * 1.2, fog * 0.7); return vec4f(c * smoothstep(1.15, 0.25, length(p)), 1.0);
//@ stock_branches|Blurred Branches|Stock Scenes|light|blend=normal|foreground,leaves,depth,shadow,lyrics
//# side|Side|choice:Left,Right,Both|0
//# amount|Amount|0|1|0.6
//# blur|Blur|0.002|0.1|0.03
//# color|Color|color|#030506
//# edge|Edge light|color|#2b6f8c
var q = uv; if (side > 0.5 && side < 1.5) { q.x = 1.0 - q.x; } if (side > 1.5) { q.x = 0.5 - abs(q.x - 0.5); } let p = q * asp(); let t = u.time; var d = 10.0; for (var i = 0; i < 4; i++) { let n = f32(i); let bx = 0.05 + n * 0.11 * amount + 0.05 * sin(p.y * 3.0 + n * 1.7) + 0.006 * sin(t * 0.8 + n); d = min(d, abs(p.x - bx - (0.5 - p.y) * 0.12 * (n - 1.0)) - 0.006); for (var j = 0; j < 7; j++) { let r = h22(vec2f(n * 7.0, f32(j) + 2.0)); let c = vec2f(bx + (r.x - 0.5) * 0.22, (f32(j) + r.y) / 7.0) + vec2f(sin(t * 0.7 + r.x * 9.0), cos(t * 0.6 + r.y * 9.0)) * 0.005; let v = rot(r.y * TAU) * (p - c); let a = atan2(v.y, v.x); d = min(d, length(v) - (0.03 + 0.03 * r.x) * (0.7 + 0.3 * cos(a * 5.0))); } } let m = smoothstep(blur, -blur * 0.6, d) * smoothstep(0.55 * amount + 0.15, 0.1, q.x); let e = smoothstep(blur * 2.5, 0.0, d) * (1.0 - m) * smoothstep(0.35, 0.0, q.x) * 0.35; return vec4f(color * m + edge * e, sat1(m + e * 0.5));
//@ stock_eye|Staring Eye|Stock Scenes|medium|blend=normal|face,horror,black and white,lyrics
//# color|Light|color|#f4f4ec
//# iris|Iris size|0.05|0.3|0.16
//# open|Open|0|1|0.75
//# look|Look sideways|-1|1|0
//# blink|Blinking|0|1|0.6
let p = (uv - vec2f(0.5, 0.5)) * asp(); let t = u.time; let bl = 1.0 - blink * smoothstep(0.9, 1.0, sin(t * 1.9) * sin(t * 0.73 + 1.0)); let h = 0.2 * open * bl; let x = p.x / 0.5; let up = -h * pow(sat1(1.0 - x * x), 0.8) * (1.0 + 0.2 * x); let lo = h * 0.72 * pow(sat1(1.0 - x * x), 1.1); let inn = smoothstep(-0.004, 0.006, min(p.y - up, lo - p.y)) * step(abs(x), 1.0);
let c = vec2f(look * 0.14 + (noise(vec2f(t * 1.3, 2.0)) - 0.5) * 0.03, -0.015); let v = p - c; let r = length(v); let a = atan2(v.y, v.x); let ir = smoothstep(iris, iris - 0.012, r); let fib = 0.16 + 0.4 * noise(vec2f(a * 14.0, r * 18.0)) * smoothstep(iris * 0.4, iris * 0.9, r); let pu = smoothstep(iris * 0.42, iris * 0.38, r); let ball = (1.0 - 0.8 * smoothstep(0.1, 0.48, abs(p.x))) * (0.55 + 0.9 * smoothstep(up, up + 0.13, p.y)) * (0.9 - 0.35 * smoothstep(0.6, 0.7, noise(vec2f(atan2(p.y, p.x) * 30.0, r * 6.0)))); var l = mix(ball, fib, ir) * (1.0 - pu); l += smoothstep(0.024, 0.014, length(v - vec2f(0.05, -0.055))) + 0.5 * smoothstep(0.03, 0.0, length(v - vec2f(-0.04, 0.07))); let skin = (0.16 + 0.2 * fbm(p * 26.0)) * exp(-abs(length(p * vec2f(0.8, 1.7)) - 0.34) * 7.0); let lash = smoothstep(0.55, 0.75, noise(vec2f(p.x * 60.0 + p.y * 26.0 * sign(p.x), 4.0))) * smoothstep(0.09, 0.0, up - p.y) * step(p.y, up); return vec4f(color * sat1(mix(skin * (1.0 - lash), l, inn)), 1.0);
//@ stock_red_shapes|Red Shapes in the Dark|Stock Scenes|medium|blend=normal|rage,blur,street,gritty,lyrics
//# color|Color|color|#e00808
//# speed|Speed|0|4|1
//# blur|Blur|0.01|0.3|0.08
//# lines|Lines|0|1|0.5
let p = (uv - 0.5) * asp(); let t = u.time * speed; var m = 0.0; for (var i = 0; i < 5; i++) { let n = f32(i); let c = vec2f(sin(t * 0.5 + n * 2.1) * 0.75, cos(t * 0.37 + n * 1.7) * 0.4); let q = rot(n * 1.3 + t * 0.15) * (p - c); let s0 = vec2f(0.10 + 0.13 * h11(n + 2.0), 0.05 + 0.16 * h11(n + 7.0)); let d = length(max(abs(q) - s0, vec2f(0.0))); m = max(m, smoothstep(blur * (0.4 + h11(n + 11.0)), 0.0, d) * (0.35 + 0.65 * fbm(q * 7.0 + n))); } var l = 0.0; for (var i = 0; i < 6; i++) { let n = f32(i); let a = h11(n + 20.0) * PI; let d = abs(dot(p, vec2f(sin(a), cos(a))) - (h11(n + 30.0) - 0.5) + 0.02 * sin(t * 0.4 + n)); l += smoothstep(0.004, 0.0008, d) * noise(vec2f(p.x * 5.0 + t, n)) * step(0.4, h11(n + floor(t * 1.5))); } let g = 0.75 + 0.5 * h21(uv * u.res + u.frame); return vec4f(sat3(color * (m * 1.25 + l * lines * 0.8) * g), 1.0);
//@ stock_halftone|Drifting Halftone Wall|Stock Scenes|medium|blend=normal|dots,mosaic,texture,dark,lyrics
//# color|Dots|color|#8f8a84
//# color2|Background|color|#0b0b0c
//# size|Dot size|2|40|10
//# speed|Speed|0|3|0.6
//# amount|Amount|0|1|0.55
let px = rpx() * size; let id = floor(uv / px); let q = (id + 0.5) * px; let p = (q - 0.5) * asp(); let n = warp(p * 1.3, u.time * speed * 1.6); let v = smoothstep(0.5, 0.95, n + (amount - 0.5) * 0.7); let f = (fract(uv / px) - 0.5); let r = length(f); let d = smoothstep(0.02, -0.1, r - sqrt(v) * 0.55); let g = 0.85 + 0.3 * h21(uv * u.res + u.frame); return vec4f(mix(color2, color, d * v) * g, 1.0);
//@ stock_meadow|Storybook Meadow|Stock Scenes|medium|blend=normal|flowers,collage,sky,rainbow,lyrics
//# color|Sky|color|#3f7fe0
//# color2|Grass|color|#2f8f2f
//# flowers|Flowers|0|1|0.7
//# speed|Speed|0|3|0.6
let p = uv * asp(); let t = u.time * speed; let hz = 0.52 + 0.05 * sin(p.x * 3.0 + 0.5); var c = mix(color, vec3f(0.85, 0.94, 1.0), sat1(uv.y / hz) * 0.8); let cl = smoothstep(0.48, 0.72, fbm(vec2f(p.x * 2.6 + t * 0.12, p.y * 5.0))); c = mix(c, vec3f(1.0), cl * 0.9); let rb = length(p - vec2f(asp().x * 0.55, 0.72)) - 0.46; if (rb > 0.0 && rb < 0.09) { c = mix(c, hsv(vec3f(0.8 - rb / 0.09 * 0.8, 0.75, 1.0)), 0.5 * smoothstep(0.0, 0.01, rb) * smoothstep(0.09, 0.08, rb)); } let tree = smoothstep(0.0, 0.006, uv.y - hz + 0.10 * fbm(vec2f(p.x * 11.0, 1.0))); c = mix(c, color2 * 0.35 * (0.7 + 0.8 * fbm(p * 30.0)), tree); let gr = smoothstep(0.0, 0.004, uv.y - hz); let dep = sat1((uv.y - hz) / (1.0 - hz)); c = mix(c, color2 * (0.65 + 0.6 * noise(vec2f(p.x * 130.0, p.y * 22.0)) + 0.35 * (1.0 - dep)), gr); for (var i = 0; i < 34; i++) { let n = f32(i); let r = h22(vec2f(n, 3.0)); let z = f32(i) / 33.0; let o0 = vec2f(r.x * asp().x + 0.006 * sin(t * 2.0 + n) * z, hz + 0.05 + z * 0.43 * (1.0 - 0.1 * r.y)); let v = p - o0; let R = 0.008 + 0.034 * z; let a = atan2(v.y, v.x) + n; let pt = smoothstep(R, R * 0.8, length(v) / (0.65 + 0.35 * abs(cos(a * 2.5)))) * step(1.0 - flowers, h11(n + 50.0)); c = mix(c, hsv(vec3f(h11(n * 1.7) * 0.25 + 0.85, 0.75 * step(0.25, r.y), 1.0)), pt); c = mix(c, vec3f(1.0, 0.8, 0.1), pt * smoothstep(R * 0.35, R * 0.28, length(v))); } return vec4f(c, 1.0);
//@ stock_speed_lines|Speed Lines|Stock Scenes|light|blend=normal|manga,action,focus,burst
//# color|Lines|color|#111111
//# color2|Background|color|#f5f5f0
//# amount|Amount|0|1|0.55
//# clear_|Clear centre|0|1|0.4
//# speed|Changes per second|0|30|12
let p = (uv - 0.5) * asp(); let a = atan2(p.y, p.x) / TAU * 90.0; let f = floor(u.time * speed); let n = h11(floor(a) + f * 7.0 + 100.0); let w = abs(fract(a) - 0.5) * 2.0; let r = length(p); let on = step(1.0 - amount, n) * smoothstep(clear_ * 0.8 + n * 0.2, clear_ * 0.8 + n * 0.2 + 0.3, r + 0.1) ; return vec4f(mix(color2, color, smoothstep(0.0, 0.25, on - w * 0.95)), 1.0);
//@ stock_monitor|Old Monitor Frame|Stock Frames|light|blend=normal|computer,screen,90s,desk,collage
//# color|Case|color|#c9c2b0
//# color2|Room|color|#3a2420
//# size|Screen size|0.4|0.95|0.78
//# curve|Curvature|0|0.3|0.12
//# glass|Glass shine|0|1|0.35
let p = (uv - vec2f(0.5, 0.47)) * 2.0; let q = p * (1.0 + curve * p.yx * p.yx) / size; let r0 = 0.12; let d = length(max(abs(q) - 1.0 + r0, vec2f(0.0))) - r0; let hole = smoothstep(0.006, -0.006, d); let c0 = p / size / vec2f(1.14, 1.2) - vec2f(0.0, 0.05); let d2 = length(max(abs(c0) - 1.0 + 0.07, vec2f(0.0))) - 0.07; let case_ = smoothstep(0.006, -0.006, d2); var c = color2 * (0.5 + 0.6 * noise(vec2f(uv.x * 3.0, uv.y * 40.0))) * (1.1 - 0.6 * uv.y); var b = color * (0.72 - 0.25 * c0.y + 0.05 * noise(uv * 500.0)); b *= 1.0 - 0.75 * smoothstep(0.09, 0.0, d); let led = smoothstep(0.018, 0.012, length((c0 - vec2f(0.82, 0.93)) * vec2f(1.6, 1.0))); b = mix(b, vec3f(0.3, 1.0, 0.4), led); let bt = step(abs(c0.y - 0.93), 0.018) * step(abs(fract(c0.x * 12.0) - 0.5), 0.3) * step(abs(c0.x - 0.4), 0.25); b *= 1.0 - 0.45 * bt; c = mix(c, b, case_); let sh = glass * 0.35 * hole * smoothstep(0.45, 0.0, abs(q.x * 0.6 + q.y + 0.75)) ; let ed = hole * 0.5 * smoothstep(-0.25, 0.0, d); let al = 1.0 - hole; return vec4f(c * al + vec3f(sh), sat1(al + sh * 0.6 + ed * (1.0 - al)));
//@ stock_storm|Storm behind the Ridge|Stock Scenes|heavy|blend=normal|clouds,night,silhouette,dark,lyrics
//# color|Clouds|color|#8fa9ad
//# color2|Glow|color|#f0b3c4
//# x|Peak position|-0.8|0.8|-0.06
//# light|Light|0|2|1
let p = (uv - 0.5) * asp(); let t = u.time; let c = warp(p * vec2f(1.5, 2.3) + vec2f(t * 0.03, 3.0), t * 0.35); let g = exp(-length((p - vec2f(x + 0.16, -0.3)) * vec2f(1.0, 1.3)) * 3.4); let fl = 0.8 + 0.2 * noise(vec2f(t * 2.0, 1.0)); var r = color * pow(c, 2.0) * (0.16 + 1.5 * g) * smoothstep(0.35, -0.25, p.y) + color2 * pow(sat1(c * 1.25), 5.0) * g * 2.6 * fl; r *= light; let ax = abs(p.x - x); let top = -0.2 + ax * (1.05 - 0.35 * smoothstep(0.1, 0.5, ax)) + 0.13 * (fbm(vec2f(p.x * 6.0, 2.0)) - 0.5) + 0.05 * (fbm(vec2f(p.x * 26.0, 8.0)) - 0.5); let rock = smoothstep(0.0, 0.006, p.y - top) * 0.93; let rl = 0.15 + 0.11 * fbm(vec2f(p.x * 3.0, 1.0)) + 0.03 * fbm(vec2f(p.x * 22.0, 4.0)) - 0.05 * exp(-abs(p.x - x) * 4.0); let rim = smoothstep(0.016, 0.0, abs(p.y - rl)) * g * 1.6; let m = max(rock, smoothstep(0.0, 0.01, p.y - rl)); let gr = color * (0.02 + 0.07 * fbm(p * vec2f(9.0, 40.0))) * smoothstep(0.55, 0.15, p.y) * smoothstep(0.0, 0.05, p.y - rl) * light; return vec4f(r * (1.0 - m) + gr + color * rim * 0.25 * light, 1.0);
//@ stock_red_marks|Scattered Red Marks|Stock Scenes|medium|blend=normal|shapes,drift,dark,gritty,lyrics
//# color|Color|color|#e8102c
//# amount|Amount|0|1|0.3
//# size|Size|0.3|3|1
//# speed|Speed|0|4|1
//# clear|Clear centre|0|1|1
let p = (uv - 0.5) * asp(); let t = u.time * speed; var v = 0.0; for (var i = 0; i < 3; i++) { let n = f32(i); let z = (5.0 + n * 3.5) / size; let q = p * z + vec2f(t * (0.16 - n * 0.13), n * 7.3 + t * 0.07 * (n - 1.0)); let id = floor(q); for (var oy = -1; oy < 2; oy++) { for (var ox = -1; ox < 2; ox++) { let c = id + vec2f(f32(ox), f32(oy)); let r = h22(c + n * 31.0); let r2 = h22(c * 1.7 + 9.0 + n * 13.0); if (r2.x < amount * 0.62) { var e = rot((r.y - 0.5) * 0.9) * (q - c - 0.25 - r * 0.5); e.y *= 0.55; let l = length(e); let a = atan2(e.y, e.x); var d = abs(l - 0.2 - 0.06 * r.x) - 0.035 - 0.03 * sin(a + r.x * TAU); if (r.y > 0.45) { d = l - 0.05 - 0.13 * r.x; } if (r2.y > 0.6) { d = max(d, sin(a * 1.5 + r.y * 9.0) * 0.2); } let wear = smoothstep(0.25, 0.5, noise(q * 7.0 + r * 50.0)); let on = step(0.16, noise(vec2f(t * 1.8 + r.x * 40.0, c.y))); v = max(v, smoothstep(0.05, -0.02, d) * (0.35 + 0.65 * wear) * on * (1.0 - n * 0.22)); } } } } v *= mix(1.0, smoothstep(0.14, 0.42, length(p * vec2f(0.72, 1.1))), clear); return vec4f(color * v + 0.008, 1.0);
//@ stock_curtain|Flowing Light Curtain|Stock Scenes|medium|blend=normal|teal,aurora,stretch,abstract,lyrics
//# color|Color|color|#4fa3a6
//# color2|Accent|color|#4338c9
//# speed|Speed|0|4|1
//# contrast|Contrast|0.5|4|2
let p = (uv - 0.5) * asp(); let t = u.time * speed; let w = p.x * 3.2 + 0.9 * noise(vec2f(p.y * 1.1 + t * 0.25, t * 0.3)) + 0.5 * noise(vec2f(p.x * 2.0, p.y * 0.8 - t * 0.4)); let a = fbm(vec2f(w, p.y * 0.35 + t * 0.15)); let b = fbm(vec2f(w * 2.3 + 7.0, p.y * 0.25 - t * 0.1)); let e = pow(sat1(1.0 - abs(a - 0.5) * 5.0), 3.0); let v = pow(sat1(a * 1.5 - 0.2), contrast) * 0.8 + e * 0.7; return vec4f(color * v * (0.35 + b) + color2 * pow(b, 3.0) * 1.1 * sat1(v + 0.15), 1.0);
//@ monster_claws|Monster Claws|Glitch|light|blend=screen|slash,scratch,violet,beat,monster
//# color|Color|color|#a855f7
//# speed|Slashes per second|0.1|4|0.8
//# size|Size|0.3|2|1
//# rough|Roughness|0|1|0.6
let n0 = floor(u.time * speed); let t = fract(u.time * speed); let r = h22(vec2f(n0 + 3.0, 7.0)); let p = (uv - 0.5 - (r - 0.5) * vec2f(0.5, 0.3)) * asp() / size; let q = rot((r.x - 0.5) * 1.8 + 0.5) * p; var v = 0.0; var h = 0.0; for (var i = 0; i < 4; i++) { let n = f32(i) - 1.5; let len = 0.42 - abs(n) * 0.06; let y1 = -len + 2.0 * len * sat1(t * 9.0 - f32(i) * 0.25); let x0 = n * 0.13 + 0.1 * q.y * q.y * sign(n) + (noise(vec2f(q.y * 40.0, n + n0)) - 0.5) * 0.016 * rough; let ta = pow(sat1(1.0 - abs(q.y) / len), 0.6); let d = abs(q.x - x0) - 0.016 * ta; let on = step(-len, q.y) * step(q.y, y1); v = max(v, on * smoothstep(0.004, -0.002, d) * ta); h = max(h, on * exp(-max(d, 0.0) * 26.0) * ta); } let f = pow(1.0 - t, 1.8); let c = (mix(color, vec3f(1.0), 0.75) * v + color * h * 0.75) * f; return vec4f(c, sat1(max(v, h) * f));
//@ monster_static|Monster Static|Glitch|light|blend=screen|violet,blocks,noise,signal,monster
//# color|Color A|color|#8b5cf6
//# color2|Color B|color|#22d3ee
//# amount|Amount|0|1|0.4
//# speed|Speed|1|30|12
let fr = floor(u.time * speed); let row = floor(uv.y * 54.0); let a = h21(vec2f(row, fr)); let w = h22(vec2f(row * 3.0, fr + 5.0)); let on = step(1.0 - amount * 0.22, a) * step(w.x - 0.05, uv.x) * step(uv.x, w.x + w.y * 0.5); let cell = h21(floor(uv * vec2f(160.0, 108.0)) + fr); let band = exp(-abs(uv.y - fract(u.time * 0.21)) * 26.0) * 0.35 * amount * (0.5 + 0.5 * h21(vec2f(floor(uv.y * 540.0), fr))); let c = mix(color, color2, step(0.5, w.y)) * on * (0.35 + 0.65 * cell) + color * band; return vec4f(c, sat1(max(c.r, max(c.g, c.b))));
//@ torn_frame|Torn Paper Frame|Film Borders|medium|blend=normal|rough,paper,edge,scrapbook,monster
//# color|Paper|color|#efe9dd
//# size|Width|0.01|0.3|0.07
//# rough|Roughness|0|1|0.6
//# speed|Changes per second|0|12|4
let fr = floor(u.time * speed) * 3.7; let p = uv * asp(); let j = vec2f(fbm(vec2f(p.y * 5.0, fr)), fbm(vec2f(p.x * 5.0, fr + 9.0))) - 0.5; let j2 = vec2f(noise(vec2f(p.y * 60.0, fr)), noise(vec2f(p.x * 60.0, fr + 5.0))) - 0.5; let e = min(uv, 1.0 - uv) * asp() - (j * 0.16 + j2 * 0.02) * rough; let d = min(e.x, e.y); let m = smoothstep(size + 0.002, size - 0.002, d); let sh = smoothstep(size + 0.05, size, d) * 0.45 * (1.0 - m); let g = 0.9 + 0.14 * fbm(p * 24.0) - 0.1 * smoothstep(size - 0.02, size, d); return vec4f(color * g * m, max(m, sh));
//@ stock_paper_wall|Lit Paper Wall|Stock Scenes|medium|blend=normal|bright,warm,vintage,texture,lyrics
//# color|Light|color|#fff6ea
//# color2|Edges|color|#8a4f38
//# light|Light|0.3|1.5|1
//# speed|Speed|0|4|1
let p = (uv - 0.5) * asp(); let t = u.time * speed; let l = p - vec2f(0.1 * sin(t * 0.4), 0.06 * cos(t * 0.31)); let v = exp(-dot(l, l) * 2.6) * (0.95 + 0.05 * noise(vec2f(t * 5.0, 1.0))); let st = smoothstep(0.35, 0.8, fbm(p * 2.2 + 4.0)) * 0.3 * (1.0 - v); let fold = abs(fbm(p * vec2f(1.3, 2.1) + 11.0) - 0.5); let cr = smoothstep(0.02, 0.0, fold) * 0.12; let fib = fbm(p * vec2f(60.0, 46.0)) - 0.5; var c = mix(color2 * 0.45, color * 0.9, smoothstep(0.1, 0.95, v)) * (1.0 - st) - cr; c *= (1.0 + 0.16 * fib) * light * (1.0 - 0.1 * smoothstep(0.3, 0.7, fbm(p * 3.1))); return vec4f(clamp(c, vec3f(0.0), vec3f(1.0)), 1.0);
