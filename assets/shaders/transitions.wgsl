//@ cross_dissolve|Cross Dissolve|Basic|light||fade,mix
return mix(a_(uv), b_(uv), P);
//@ dip_to_color|Dip to Color|Basic|light||black,white,fade
//# color|Color|color|#000000
let c = vec4f(color, 1.0); return select(mix(c, b_(uv), P * 2.0 - 1.0), mix(a_(uv), c, P * 2.0), P < 0.5);
//@ additive_dissolve|Additive Dissolve|Basic|light||light,film
let a = a_(uv); let b = b_(uv); let g = sin(P * PI) * 0.6; let c = mix(a, b, smoothstep(0.2, 0.8, P)); return vec4f(min(c.rgb * (1.0 + g * 1.5) + g * 0.12, vec3f(1.0)), c.a);
//@ wipe|Wipe|Wipe|light||linear,edge
//# angle|Angle|-180|180|0
//# soft|Softness|0|1|0.05
let d = dirv(angle); let e = abs(d.x) + abs(d.y); let x = dot(uv - 0.5, d) / e + 0.5; return mix(b_(uv), a_(uv), smoothstep(P * (1.0 + soft) - soft, P * (1.0 + soft) + 0.0001, x));
//@ radial_wipe|Clock Wipe|Wipe|light||clock,sweep
let q = (uv - 0.5) * asp(); let a = fract(atan2(q.x, -q.y) / TAU + 1.0); return mix(b_(uv), a_(uv), smoothstep(P - 0.002, P + 0.002, a) * step(P, 0.9999));
//@ iris|Iris|Wipe|light||circle,cartoon
//# soft|Softness|0|0.5|0.02
let r = length((uv - 0.5) * asp()) / length(asp() * 0.5); return mix(b_(uv), a_(uv), smoothstep(P * (1.0 + soft) - soft, P * (1.0 + soft) + 0.001, r));
//@ blinds|Blinds|Wipe|light||stripes,venetian
//# count|Count|2|40|12
//# angle|Angle|-90|90|0
let x = fract(dot((uv - 0.5) * asp(), dirv(angle)) * count + 0.5); return select(a_(uv), b_(uv), x < P);
//@ push|Push|Slide|light||slide,move
//# angle|Direction|choice:Left,Right,Up,Down|0
var d = vec2f(1.0, 0.0); if (angle > 2.5) { d = vec2f(0.0, -1.0); } else if (angle > 1.5) { d = vec2f(0.0, 1.0); } else if (angle > 0.5) { d = vec2f(-1.0, 0.0); } let e = 1.0 - pow(1.0 - P, 3.0); let q = uv + d * e; return select(b_(q - d), a_(q), inside(q) > 0.5);
//@ slide_over|Slide Over|Slide|light||cover,card
//# angle|Direction|choice:Left,Right,Up,Down|0
var d = vec2f(1.0, 0.0); if (angle > 2.5) { d = vec2f(0.0, -1.0); } else if (angle > 1.5) { d = vec2f(0.0, 1.0); } else if (angle > 0.5) { d = vec2f(-1.0, 0.0); } let e = 1.0 - pow(1.0 - P, 3.0); let q = uv - d * (1.0 - e); let sh = smoothstep(0.0, 0.12, abs(dot(uv, d) - select(1.0 - e, -e, dot(d, vec2f(1.0)) < 0.0))); return select(vec4f(a_(uv + d * e * 0.25).rgb * mix(0.5, 1.0, sh), a_(uv).a), b_(q), inside(q) > 0.5);
//@ whip_pan|Whip Pan|Motion|medium||fast,blur,camera
//# angle|Angle|-180|180|0
//# blur|Blur|0|1|0.6
let e = P * P * (3.0 - 2.0 * P); let v = sin(P * PI) * blur * 0.5; let d = dirv(angle); var c = vec4f(0.0); for (var i = 0; i < 28; i++) { let q = uv + d * (e * 2.0 + (f32(i) / 27.0 - 0.5) * v); let m = mirror(q); c += select(a_(m), b_(m), e + (f32(i) / 27.0 - 0.5) * 0.1 > 0.5); } return c / 28.0;
//@ zoom_through|Zoom Through|Motion|medium||punch,scale,blur
//# amount|Zoom|0.2|4|1.6
let e = P * P * (3.0 - 2.0 * P); var c = vec4f(0.0); for (var i = 0; i < 24; i++) { let j = f32(i) / 23.0 * sin(P * PI) * 0.35; let za = 1.0 + amount * e + j; let zb = 1.0 / (1.0 + amount * (1.0 - e)) + j * 0.5; c += mix(a_((uv - 0.5) / za + 0.5), b_(mirror((uv - 0.5) / zb + 0.5)), smoothstep(0.35, 0.65, e)); } return c / 24.0;
//@ spin|Spin|Motion|medium||rotate,twist
//# turns|Degrees|10|360|120
let e = P * P * (3.0 - 2.0 * P); let q = (uv - 0.5) * asp(); var c = vec4f(0.0); for (var i = 0; i < 24; i++) { let j = (f32(i) / 23.0 - 0.5) * sin(P * PI) * 0.4; let aa_ = (e * turns * PI / 180.0) + j; let ab = ((e - 1.0) * turns * PI / 180.0) + j; let z = 1.0 + sin(P * PI) * 0.35; c += mix(a_(mirror(rot(aa_) * q / z / asp() + 0.5)), b_(mirror(rot(ab) * q / z / asp() + 0.5)), smoothstep(0.4, 0.6, e)); } return c / 24.0;
//@ shake_cut|Shake Cut|Motion|light||impact,beat
//# amount|Amount|10|300|90
let e = exp(-abs(P - 0.5) * 7.0); let d = (h22(vec2f(u.frame, 4.0)) - 0.5) * amount * e * 2.0 * rpx(); let q = mirror((uv - 0.5) / (1.0 + e * 0.12) + 0.5 + d); return select(a_(q), b_(q), P > 0.5);
//@ glitch_cut|Glitch Cut|Glitch|light||digital,rgb
//# amount|Amount|0|1|0.7
let e = sin(P * PI) * amount; let f = floor(u.time * 20.0); let l = floor(uv.y * 24.0); let g = step(1.0 - e, h21(vec2f(l, f))); let q = mirror(uv + vec2f((h21(vec2f(l, f + 3.0)) - 0.5) * 0.4 * g, 0.0)); let sw = step(h21(vec2f(l * 1.9, f + 8.0)), smoothstep(0.2, 0.8, P)); let d = vec2f(0.02 * e, 0.0); let a = vec4f(a_(q + d).r, a_(q).g, a_(q - d).b, a_(q).a); let b = vec4f(b_(q + d).r, b_(q).g, b_(q - d).b, b_(q).a); return mix(a, b, sw);
//@ pixelate|Pixelate|Glitch|light||mosaic,8bit
//# size|Block size|8|200|80
let e = 1.0 - abs(P * 2.0 - 1.0); let b = rpx() * max(size * e, 1.0); let q = (floor(uv / b) + 0.5) * b; let m = step(0.5, P); return mix(a_(q), b_(q), m);
//@ rgb_burst|RGB Burst|Glitch|medium||chromatic,zoom
//# amount|Amount|0|1|0.5
let e = sin(P * PI) * amount; let m = smoothstep(0.4, 0.6, P); var r = vec4f(0.0); for (var i = 0; i < 3; i++) { let q = (uv - 0.5) * (1.0 - e * 0.3 * f32(i + 1)) + 0.5; let c = mix(a_(q), b_(q), m); r[i] = c[i]; r.a = max(r.a, c.a); } return r;
//@ film_burn_cut|Film Burn|Light|medium||fire,organic
let n = warp(uv * asp() * 1.7, P * 3.0); let e = P * 1.5 - 0.2; let m = smoothstep(e - 0.12, e + 0.02, n); let h = smoothstep(0.22, 0.0, abs(n - e)) * step(0.001, P) * step(P, 0.999); let c = mix(b_(uv), a_(uv), m); return vec4f(min(c.rgb + mix(vec3f(1.0, 0.25, 0.03), vec3f(1.0, 0.9, 0.6), h) * h * 1.6, vec3f(1.0)), c.a);
//@ flash_cut|Flash Cut|Light|light||white,beat,strobe
//# color|Color|color|#ffffff
let e = exp(-abs(P - 0.4) * 9.0); let c = select(a_(uv), b_(uv), P > 0.4); return mix(c, vec4f(color, 1.0), e);
//@ light_leak_cut|Light Leak|Light|medium||warm,film
let x = uv.x + 0.25 * fbm(uv * asp() * 2.0 + P); let l = exp(-pow((x - P * 1.6 + 0.2) * 3.0, 2.0)); let c = mix(b_(uv), a_(uv), smoothstep(P * 1.6 - 0.35, P * 1.6 - 0.1, x)); return vec4f(min(c.rgb + mix(vec3f(1.0, 0.3, 0.1), vec3f(1.0, 0.75, 0.35), l) * l * 1.3 * sat1(P * 8.0) * sat1((1.0 - P) * 8.0), vec3f(1.0)), c.a);
//@ luma_melt|Luma Melt|Organic|light||brightness,dissolve
//# soft|Softness|0.01|1|0.2
let y = luma(a_(uv).rgb); return mix(b_(uv), a_(uv), smoothstep(P * (1.0 + soft) - soft, P * (1.0 + soft), y + 0.0001));
//@ ink|Ink Bleed|Organic|medium||paint,liquid
let n = warp(uv * asp() * 2.2, 2.0) * 0.7 + 0.3 * length((uv - 0.5) * asp()); let e = P * 1.25 - 0.1; return mix(b_(uv), a_(uv), smoothstep(e - 0.03, e + 0.03, n));
//@ ripple_cut|Ripple|Organic|light||water
let q = (uv - 0.5) * asp(); let r = length(q); let w = sin(r * 40.0 - P * 20.0) * sin(P * PI) * 0.03; let v = mirror(uv + q / max(r, 0.001) * w); return mix(a_(v), b_(v), smoothstep(0.0, 1.0, P));
//@ blur_dissolve|Blur Dissolve|Organic|heavy||soft,focus
//# radius|Blur|5|150|60
let r = sin(P * PI) * radius * rpx(); var c = vec4f(0.0); for (var i = 0; i < 48; i++) { let a = f32(i) * 2.399963; let d = vec2f(cos(a), sin(a)) * sqrt(f32(i) / 48.0) * r; c += mix(a_(uv + d), b_(uv + d), smoothstep(0.2, 0.8, P)); } return c / 48.0;
//@ hex_reveal|Hexagon Reveal|Shapes|light||tiles,geometric
//# size|Size|2|30|8
let q = uv * asp() * size; let r = vec2f(1.0, 1.7320508); let a = (q - r * floor(q / r)) - r * 0.5; let q2 = q - r * 0.5; let b = (q2 - r * floor(q2 / r)) - r * 0.5; let g = select(b, a, dot(a, a) < dot(b, b)); let id = q - g; let t = sat1(P * 2.0 - id.x / (size * asp().x)); let h = max(abs(g.x), dot(abs(g), vec2f(0.5, 0.8660254))); return select(a_(uv), b_(uv), h < t * 0.51 && t > 0.0);
//@ cube|Cube Turn|3D|medium||box,rotate
let an = (P * P * (3.0 - 2.0 * P)) * PI * 0.5; let z0 = asp().x * 0.5; let q = (uv - 0.5) * asp(); let D = 1.6 + z0; let ro = vec3f(0.0, 0.0, -D - sin(P * PI) * 0.35); let rd = vec3f(q, 1.6); var best = vec4f(0.0, 0.0, 0.0, 1.0); var bt = 1e9; for (var i = 0; i < 2; i++) { let a = an - f32(i) * PI * 0.5; let n = vec3f(-sin(a), 0.0, -cos(a)); let x = vec3f(cos(a), 0.0, -sin(a)); let dn = dot(rd, n); if (dn < -1e-4) { let t = (z0 - dot(ro, n)) / dn; let p = ro + rd * t; let v = vec2f(dot(p, x), p.y) / asp() + 0.5; if (t > 0.0 && t < bt && inside(v) > 0.5) { bt = t; let c = select(b_(v), a_(v), i == 0); best = vec4f(c.rgb * (0.45 + 0.55 * abs(n.z)), c.a); } } } return best;
//@ vertical_smear|Vertical Smear|Motion|medium||whip,stretch,curtain
//# length_|Length|0.1|3|1.4
let e = sin(P * PI); let l = length_ * e * e * 0.5; var c = vec4f(0.0); var w = 0.0; for (var i = 0; i < 32; i++) { let x = f32(i) / 31.0 - 0.5; let q = mirror(vec2f(uv.x, uv.y + x * l)); let g = 1.0 - abs(x) * 1.2; c += select(a_(q), b_(q), P + x * 0.08 > 0.5) * g; w += g; } return c / w;
//@ spiral|Spiral|Motion|medium||twirl,vortex,swirl
//# turns|Turns|0.2|4|1.2
let e = P * P * (3.0 - 2.0 * P); let d = (uv - 0.5) * asp(); let f = sat1(1.15 - length(d)); var c = vec4f(0.0); for (var i = 0; i < 12; i++) { let j = (f32(i) / 11.0 - 0.5) * 0.12 * sin(P * PI); let qa = mirror((rot((e + j) * turns * TAU * f * f) * d) / asp() / (1.0 + e) + 0.5); let qb = mirror((rot((e - 1.0 + j) * turns * TAU * f * f) * d) / asp() / (2.0 - e) + 0.5); c += mix(a_(qa), b_(qb), smoothstep(0.35, 0.65, P)); } return c / 12.0;
//@ negative_flash|Negative Flash|Light|light||invert,strobe,beat
//# flashes|Flashes|1|6|2
let c = select(a_(uv), b_(uv), P > 0.5); let on = step(0.5, fract(P * flashes)); return pre(mix(un(c), 1.0 - sat3(un(c)), on * step(P, 0.97)), c.a);
//@ claw_rip|Claw Rip|Glitch|medium||monster,slash,tear,scratch
//# color|Glow|color|#a855f7
//# angle|Angle|-90|90|28
//# rough|Roughness|0|1|0.5
let p = (uv - 0.5) * asp(); let q = rot(angle * PI / 180.0) * p; var m = 0.0; var e = 0.0; for (var i = 0; i < 7; i++) { let n = f32(i) - 3.0; let go = sat1(P * 2.6 - abs(n) * 0.13 - 0.05); let y1 = -1.3 + 2.8 * go; let wide = 0.006 + 0.19 * pow(sat1(P * 1.5 - 0.42), 2.0); let x0 = n * 0.27 + 0.05 * sin(q.y * 2.5 + n) + (noise(vec2f(q.y * 16.0, n * 9.0)) - 0.5) * 0.05 * rough + (noise(vec2f(q.y * 70.0, n * 5.0)) - 0.5) * 0.018 * rough; let w = wide * smoothstep(0.0, 0.5, y1 - q.y); let d = abs(q.x - x0) - w; let on = step(q.y, y1); m = max(m, on * smoothstep(0.003, -0.003, d)); e = max(e, on * exp(-max(d, 0.0) * 42.0) * step(0.0, d)); } m = max(m, smoothstep(0.86, 1.0, P)); let shade = 1.0 - 0.35 * e; let c = mix(a_(uv) * vec4f(vec3f(shade), 1.0), b_(uv), m); let g = e * (1.0 - m) * sin(sat1(P * 1.15) * PI); return vec4f(c.rgb + color * g * 1.3, max(c.a, sat1(g)));
