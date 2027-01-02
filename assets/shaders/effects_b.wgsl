//@ film_grain|Film Grain|Cinematic|light||noise,texture,film
//# amount|Amount|0|1|0.22
//# size|Size|0.5|8|1.6
//# shadows|Shadow bias|0|1|0.5
let q = uv / (rpx() * size); let r = floor(h11(u.frame) * 997.0); let n = (noise(q + r) + noise(q * 1.9 + r * 1.7) - 1.0); let c = s(uv); let w = mix(1.0, 1.0 - sat1(luma(un(c))), shadows); return vec4f(max(c.rgb + n * amount * w * c.a, vec3f(0.0)), c.a);
//@ halation|Halation|Cinematic|heavy|passes=2|film,red,glow
//# amount|Amount|0|3|0.8
//# radius|Radius|2|150|38
//# threshold|Threshold|0|1|0.7
//# color|Color|color|#ff4a1c
if (pass_i == 0) { let t = blur1(uv, vec2f(rpx().x * radius, 0.0)); return t * smoothstep(threshold - 0.25, threshold + 0.1, luma(t.rgb)); }
let g = blur1(uv, vec2f(0.0, rpx().y * radius)); let b = o(uv); return vec4f(b.rgb + color * luma(g.rgb) * amount * (1.0 - luma(b.rgb) * 0.7), b.a);
//@ vignette|Vignette|Cinematic|light||dark,edges,focus
//# amount|Amount|0|1|0.55
//# size|Size|0|1|0.45
//# feather|Feather|0.05|1.5|0.7
//# round_|Roundness|0|1|0.5
//# color|Color|color|#000000
let q = (uv - 0.5) * 2.0 * mix(vec2f(1.0), asp() / asp().x * 1.2, round_); let v = smoothstep(size, size + feather, length(q) * 0.75); let c = s(uv); return vec4f(mix(c.rgb, color * c.a, v * amount), c.a);
//@ film_dust|Film Dust|Cinematic|light||old,specks,hair
//# amount|Amount|0|1|0.5
//# size|Size|0.5|6|2
let c = s(uv); var m = 0.0; for (var i = 0; i < 14; i++) { let r = h22(vec2f(f32(i) * 7.3, floor(u.time * 12.0) * 1.9)); let on = step(1.0 - amount, h11(f32(i) + floor(u.time * 12.0) * 3.7)); let d = (uv - r) * asp(); let w = size * 0.005 * (0.4 + h11(f32(i) * 9.0 + r.x)); m = max(m, on * smoothstep(w, w * 0.4, length(d * vec2f(1.0, 0.5 + r.y)) + 0.0012 * noise(d * 300.0) * size)); } return vec4f(mix(c.rgb, vec3f(step(0.55, h11(floor(u.time * 12.0)))) * c.a, m * 0.8), c.a);
//@ film_scratches|Film Scratches|Cinematic|light||old,lines,damage
//# amount|Amount|0|1|0.4
//# width|Width|0.5|6|1.4
let f = floor(u.time * 14.0); let c = s(uv); var m = 0.0; for (var i = 0; i < 6; i++) { let r = h22(vec2f(f32(i) * 3.1, floor(f / 4.0))); let x = r.x + (noise(vec2f(uv.y * 3.0 + r.y * 40.0, f)) - 0.5) * 0.004; m += step(1.0 - amount, h11(f32(i) * 5.0 + floor(f / 3.0))) * smoothstep(width * rpx().x, 0.0, abs(uv.x - x)) * step(0.25, noise(vec2f(uv.y * 8.0, f32(i) + f))); } return vec4f(c.rgb + sat1(m) * 0.45 * c.a, c.a);
//@ cinematic_haze|Cinematic Haze|Cinematic|medium||fog,mist,diffusion
//# amount|Amount|0|1|0.45
//# radius|Diffusion|0|80|26
//# lift|Black lift|0|0.4|0.08
//# color|Color|color|#b9c4e6
let c = s(uv); let g = disc(uv, radius); let n = 0.7 + 0.5 * fbm(uv * asp() * 2.0 + u.time * 0.05); let l = 1.0 - (1.0 - min(c.rgb, vec3f(1.0))) * (1.0 - min(g.rgb * 0.55 * amount, vec3f(1.0))); return vec4f(l + color * lift * n * c.a, c.a);
//@ film_burn|Film Burn|Cinematic|medium||fire,edge,transition
//# amount|Amount|0|1|0.4
//# speed|Speed|0|4|0.8
let q = uv * asp(); let n = warp(q * 1.6, u.time * speed * 2.0); let e = 1.0 - min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)) * 2.0; let b = smoothstep(1.15 - amount, 1.4 - amount * 0.7, n * 0.75 + e * 0.55); let c = s(uv); let hot = mix(vec3f(1.0, 0.18, 0.02), vec3f(1.0, 0.85, 0.45), b); return vec4f(1.0 - (1.0 - min(c.rgb, vec3f(1.0))) * (1.0 - min(hot * b * 1.3, vec3f(1.0))), c.a);
//@ gate_weave|Gate Weave|Cinematic|light|geo|projector,sway,film
//# amount|Amount|0|40|6
//# speed|Speed|0.5|24|5
let t = u.time * speed; let d = vec2f(noise(vec2f(t, 1.0)) - 0.5, noise(vec2f(t, 9.0)) - 0.5) * 2.0; return sm((uv - 0.5) * (1.0 - amount * k * 0.001) + 0.5 + d * amount * k * rpx());
//@ vintage_film|Vintage Film|Cinematic|medium||old,sepia,70s
//# amount|Fade|0|1|0.7
//# warmth|Warmth|0|1|0.6
//# grain|Grain|0|1|0.3
let c = s(uv); var x = un(c); x = mix(x, vec3f(luma(x)), 0.35 * amount); x = mix(x, x * vec3f(1.12, 1.0, 0.78) + vec3f(0.05, 0.03, 0.0), warmth); x = mix(x, x * 0.82 + 0.09, amount); x += (noise(uv / (rpx() * 1.8) + h11(u.frame) * 500.0) - 0.5) * grain * 0.4; let v = smoothstep(0.5, 1.1, length((uv - 0.5) * asp())); return pre(sat3(x * (1.0 - v * 0.5 * amount)), c.a);
//@ analog_texture|Analog Texture|Cinematic|light||paper,emulsion,texture
//# amount|Amount|0|1|0.35
//# scale|Scale|1|20|5
let q = uv * asp() * scale; let n = fbm(q * 6.0) * 0.6 + fbm(q * vec2f(1.0, 40.0)) * 0.4 + 0.2 * h21(floor(uv * u.res)) ; let c = s(uv); return vec4f(c.rgb * (1.0 + (n - 0.55) * 1.6 * amount), c.a);

//@ vhs|VHS|Retro|medium||tape,80s,camcorder
//# softness|Softness|0|20|5
//# bleed|Color bleed|0|80|22
//# noise_amt|Noise|0|1|0.25
//# lines|Scanlines|0|1|0.25
//# washed|Washed color|0|1|0.4
//! Home video|washed=0.6,noise_amt=0.35
//! Clean tape|noise_amt=0.1,softness=3
let w = (noise(vec2f(uv.y * 60.0, u.time * 6.0)) - 0.5) * 0.0025; let q = uv + vec2f(w, 0.0); var y = 0.0; var c3 = vec3f(0.0); for (var i = -6; i <= 6; i++) { let x = f32(i) / 6.0; y += luma(s(q + vec2f(x * softness * rpx().x, 0.0)).rgb); c3 += s(q + vec2f((x + 0.7) * bleed * rpx().x, 0.0)).rgb; } y /= 13.0; c3 /= 13.0;
var c = c3 - luma(c3) + y; c = mix(c, c * 0.8 + vec3f(0.09, 0.07, 0.1), washed); c += (h21(floor(uv * vec2f(360.0, 480.0)) + u.frame * 3.0) - 0.5) * noise_amt * 0.5; c *= 1.0 - lines * 0.35 * (0.5 + 0.5 * sin(uv.y * 480.0 * TAU)); let tear = smoothstep(0.985, 1.0, uv.y) * (h21(vec2f(floor(uv.x * 160.0), u.frame)) - 0.2); return vec4f(max(c + tear, vec3f(0.0)), s(q).a);
//@ crt|CRT|Retro|light||monitor,tube,arcade
//# curve|Curvature|0|1|0.35
//# mask_|Phosphor mask|0|1|0.45
//# lines|Scanlines|0|1|0.5
//# bright|Brightness|0.5|3|1.35
var q = uv * 2.0 - 1.0; q *= 1.0 + curve * 0.16 * (q.yx * q.yx); let v = q * 0.5 + 0.5; let c = sz(v); let sl = 1.0 - lines * 0.55 * (0.5 + 0.5 * cos(v.y * 360.0 * TAU)); let m = floor(v.x / rpx().x / 1.5) % 3.0; let ph = mix(vec3f(1.0), vec3f(step(m, 0.5), step(abs(m - 1.0), 0.5), step(1.5, m)) * 1.9 + 0.3, mask_ * 0.7); let e = smoothstep(0.0, 0.03, min(min(v.x, 1.0 - v.x), min(v.y, 1.0 - v.y))); let ins = inside(v); return vec4f(c.rgb * sl * ph * bright * e, max(c.a, 1.0 - ins));
//@ retro_tv|Retro Television|Retro|medium||tv,broadcast,60s
//# roll|Vertical roll|0|1|0.15
//# noise_amt|Static|0|1|0.3
//# mono|Black and white|0|1|0.8
let r = fract(u.time * 0.13) ; let bar = smoothstep(0.12, 0.0, abs(uv.y - r)); let q = vec2f(uv.x + bar * 0.02 * sin(uv.y * 80.0 + u.time * 30.0), fract(uv.y + roll * step(0.93, noise(vec2f(u.time * 0.9, 2.0))) * u.time)); let c = s(q); let y = luma(c.rgb); var x = mix(c.rgb, vec3f(y) * vec3f(0.93, 1.0, 1.02), mono); x += (h21(floor(uv * vec2f(480.0, 360.0)) + u.frame) - 0.5) * noise_amt * (0.5 + bar); x *= 0.88 + 0.12 * sin(uv.y * 360.0 * TAU) + bar * 0.15; let d = boxd((uv - 0.5), vec2f(0.42)) - 0.06; return vec4f(max(x, vec3f(0.0)) * smoothstep(0.02, -0.03, d), max(c.a, step(0.0, d)));
//@ old_camera|Old Camera|Retro|medium|geo|8mm,silent,home
//# amount|Amount|0|1|0.7
//# shake|Shake|0|20|5
let f = floor(u.time * 16.0); let q = uv + (h22(vec2f(f, 3.0)) - 0.5) * shake * k * rpx(); let c = sm(q); var x = un(c); let y = luma(x); x = mix(x, vec3f(y) * vec3f(1.08, 0.96, 0.76), amount * k); x *= 1.0 - 0.18 * amount * k * h11(f * 3.0); x += (noise(uv / (rpx() * 2.4) + h11(f) * 300.0) - 0.5) * 0.3 * amount * k; x *= 1.0 - smoothstep(0.35, 0.85, length((uv - 0.5) * vec2f(1.25, 1.05))) * amount * k; let ln = smoothstep(1.5 * rpx().x, 0.0, abs(uv.x - h11(floor(f / 5.0)))) * 0.25 * amount * k; return pre(sat3(x + ln), c.a);
//@ film_countdown|Film Countdown|Retro|light||leader,intro,number
//# from_|Start number|1|9|5
//# opacity|Opacity|0|1|1
let n = i32(clamp(from_ - floor(u.time), 0.0, 9.0)); let q = (uv - 0.5) * asp(); let a = atan2(q.x, -q.y); let sw = step(fract(a / TAU + 1.0), fract(u.time)); var g = mix(0.78, 0.55, sw); let r = length(q); g = mix(g, 0.12, aa(abs(r - 0.36) - 0.005) + aa(abs(r - 0.31) - 0.005)); g = mix(g, 0.12, max(aa(abs(q.x) - 0.0015), aa(abs(q.y) - 0.0015)));
var m = array<i32, 10>(119, 36, 93, 109, 46, 107, 123, 37, 127, 111); let b = m[n]; let w = 0.09; let h = 0.15; var d = 9.0;
if ((b & 1) != 0) { d = min(d, seg(q, vec2f(-w, -h), vec2f(w, -h))); } if ((b & 2) != 0) { d = min(d, seg(q, vec2f(-w, -h), vec2f(-w, 0.0))); } if ((b & 4) != 0) { d = min(d, seg(q, vec2f(w, -h), vec2f(w, 0.0))); } if ((b & 8) != 0) { d = min(d, seg(q, vec2f(-w, 0.0), vec2f(w, 0.0))); } if ((b & 16) != 0) { d = min(d, seg(q, vec2f(-w, 0.0), vec2f(-w, h))); } if ((b & 32) != 0) { d = min(d, seg(q, vec2f(w, 0.0), vec2f(w, h))); } if ((b & 64) != 0) { d = min(d, seg(q, vec2f(-w, h), vec2f(w, h))); }
g = mix(g, 0.06, aa(d - 0.024)); g += (h21(floor(uv * u.res * 0.5) + u.frame) - 0.5) * 0.12; let c = s(uv); let v = opacity * step(u.time, from_); return mix(c, vec4f(vec3f(g) * vec3f(1.0, 0.97, 0.88), 1.0), v);
//@ analog_noise|Analog Noise|Retro|light||snow,static,tv
//# amount|Amount|0|1|0.45
//# streak|Streaks|0|1|0.5
let a = h21(floor(uv * vec2f(480.0, 360.0)) + u.frame * 2.3); let b = noise(vec2f(uv.x * 30.0 + u.frame * 17.0, floor(uv.y * 360.0) * 3.1)); let c = s(uv); return vec4f(mix(c.rgb, vec3f(mix(a, b, streak * 0.6)) * c.a, amount * 0.8), c.a);
//@ tape_tracking|Tape Tracking|Retro|light||vhs,lines,error
//# amount|Amount|0|1|0.6
//# speed|Speed|-3|3|0.4
//# height|Band height|0.02|0.5|0.14
let y = fract(uv.y - u.time * speed); let b = smoothstep(0.0, 0.02, y) * smoothstep(height, height * 0.6, y); let n = noise(vec2f(floor(uv.y * 300.0) * 0.7, u.time * 40.0)); let c = s(mirror(uv + vec2f((n - 0.5) * 0.2 * b * amount, 0.0))); let l = step(0.72, noise(vec2f(uv.x * 14.0 + u.frame * 5.0, floor(uv.y * 300.0)))) * b * amount; return vec4f(mix(mix(c.rgb, vec3f(luma(c.rgb)), b * amount), vec3f(0.9) * c.a, l), c.a);
//@ retro_color|Retro Color|Retro|light||palette,80s,synthwave
//# look|Look|choice:Synthwave,Polaroid,Technicolor,Cross process,Sepia|0
//# amount|Amount|0|1|0.85
let c = s(uv); let x = un(c); let y = luma(x); var r = x; let m = i32(look); if (m == 0) { r = mix(vec3f(0.10, 0.02, 0.28), vec3f(1.0, 0.18, 0.62), smoothstep(0.0, 0.6, y)); r = mix(r, vec3f(0.35, 0.95, 1.0), smoothstep(0.55, 1.0, y)); r = mix(x, r, 0.72); } else if (m == 1) { r = pow(x, vec3f(0.92, 0.98, 1.12)) * vec3f(0.95, 0.93, 0.82) + vec3f(0.05, 0.05, 0.09); } else if (m == 2) { r = sat3(vec3f(x.r * 1.3 - (x.g + x.b) * 0.15, x.g * 1.25 - (x.r + x.b) * 0.125, x.b * 1.3 - (x.r + x.g) * 0.15)); } else if (m == 3) { r = vec3f(smoothstep(0.05, 0.95, x.r), smoothstep(0.0, 0.95, x.g), x.b * 0.7 + 0.17); } else { r = vec3f(y) * vec3f(1.12, 0.93, 0.68) + vec3f(0.03, 0.01, 0.0); } return pre(sat3(mix(x, r, amount)), c.a);
//@ pixel_display|Pixel Display|Retro|light||led,mosaic,8bit
//# size|Pixel size|2|80|12
//# gap|Gap|0|0.6|0.18
//# levels|Color levels|2|32|12
//# shape|Shape|choice:Square,Round|0
let b = rpx() * size; let ce = (floor(uv / b) + 0.5) * b; let c = s(ce); let f = abs(fract(uv / b) - 0.5) * 2.0; var m = step(max(f.x, f.y), 1.0 - gap); if (shape > 0.5) { m = smoothstep(1.0, 0.85, length(f) + gap); } return vec4f(floor(c.rgb * levels + 0.5) / levels * m, c.a);

//@ camera_shake|Camera Shake|Motion|light|geo|shake,action,beat
//# amount|Amount|0|200|30
//# speed|Speed|0.5|40|10
//# rotation|Rotation|0|20|1.5
//# zoom|Edge zoom|1|1.5|1.06
//! Earthquake|amount=90,speed=18,rotation=4
//! Gentle|amount=10,speed=3
let t = u.time * speed; let d = vec2f(noise(vec2f(t, 1.0)) + 0.5 * noise(vec2f(t * 2.1, 5.0)) - 0.75, noise(vec2f(t, 11.0)) + 0.5 * noise(vec2f(t * 2.3, 15.0)) - 0.75) * 1.6; let a = (noise(vec2f(t, 23.0)) - 0.5) * 2.0 * rotation * k * PI / 180.0; let z = mix(1.0, zoom, k); return sm(rot(a) * ((uv - 0.5) * asp()) / asp() / z + 0.5 + d * amount * k * rpx());
//@ camera_jitter|Camera Jitter|Motion|light|geo|vibrate,nervous
//# amount|Amount|0|60|8
//# rate|Rate|4|60|24
let d = h22(vec2f(floor(u.time * rate), 7.0)) - 0.5; return sm(uv + d * 2.0 * amount * k * rpx());
//@ zoom_punch|Zoom Punch|Motion|medium|geo|beat,impact,scale
//# amount|Zoom|0|1.5|0.25
//# decay|Decay|0.05|2|0.3
//# interval|Repeat every (0 = once)|0|4|0
//# blur|Motion blur|0|1|0.4
//! Hard hit|amount=0.5,decay=0.22,blur=0.8
//! Soft pulse|amount=0.1,decay=0.5,blur=0
var t = u.time; if (interval > 0.01) { t = fract(t / interval) * interval; } let e = exp(-t / decay * 3.2) * k; let z = 1.0 + amount * e; var c = vec4f(0.0); for (var i = 0; i < 12; i++) { c += sm((uv - 0.5) / (z * (1.0 + blur * e * amount * 0.6 * f32(i) / 11.0)) + 0.5); } return c / 12.0;
//@ impact_shake|Impact Shake|Motion|light|geo|hit,bass,beat
//# amount|Amount|0|300|70
//# decay|Decay|0.05|2|0.35
//# freq|Frequency|2|40|16
//# angle|Direction|-180|180|90
//# interval|Repeat every (0 = once)|0|4|0
var t = u.time; if (interval > 0.01) { t = fract(t / interval) * interval; } let e = exp(-t / decay * 3.2) * k; let z = 1.0 + 0.08 * e; return sm((uv - 0.5) / z + 0.5 + (dirv(angle) * cos(t * freq * TAU) + dirv(angle + 90.0) * 0.3 * sin(t * freq * 1.3 * TAU)) * amount * e * rpx());
//@ motion_trails|Motion Trails|Motion|heavy|taps=6,dt=spacing|ghost,streak,light
//# spacing|Spacing|0.01|0.3|0.05
//# decay|Decay|0.1|1|0.75
//# mode|Mode|choice:Lighten,Blend|0
var c = s(uv); var w = 1.0; var sum = c; var tw = 1.0; for (var i = 0; i < 6; i++) { w *= decay; let t = tap(i, uv); c = max(c, t * w); sum += t * w; tw += w; } return select(c, sum / tw, mode > 0.5);
//@ motion_echo|Motion Echo|Motion|heavy|taps=4,dt=spacing|clone,afterimage,color
//# spacing|Spacing|0.02|0.6|0.12
//# color|Tint|color|#8b5cf6
//# amount|Amount|0|1|0.6
var c = s(uv); for (var i = 0; i < 4; i++) { let t = tap(i, uv + vec2f(f32(i + 1) * 0.008, 0.0)); let d = sat1(distance(t.rgb, s(uv).rgb) * 2.0); c = vec4f(c.rgb + t.rgb * mix(vec3f(1.0), color * 1.6, f32(i + 1) / 4.0) * d * amount * (0.6 - 0.12 * f32(i)), max(c.a, t.a * d * amount)); } return c;
//@ directional_zoom|Directional Zoom|Motion|medium|geo|push,whip,move
//# amount|Amount|0|2|0.35
//# angle|Direction|-180|180|0
//# duration|Duration|0.1|5|0.6
//# blur|Blur|0|1|0.5
let x = sat1(u.time / duration); let e = 1.0 - pow(1.0 - x, 3.0); let z = 1.0 + amount * e * k; let v = (1.0 - x) * blur * amount * k * 0.25; var c = vec4f(0.0); for (var i = 0; i < 16; i++) { let j = f32(i) / 15.0 - 0.5; c += sm((uv - 0.5) / z + 0.5 + dirv(angle) * (amount * e * k * 0.2 / z + j * v)); } return c / 16.0;
//@ smooth_zoom|Smooth Zoom|Motion|light|geo|ken burns,slow,push in
//# from_|From|0.5|3|1
//# to|To|0.5|3|1.25
//# duration|Duration|0.2|30|5
//# cx|Center X|0|1|0.5
//# cy|Center Y|0|1|0.5
let x = sat1(u.time / duration); let e = x * x * (3.0 - 2.0 * x); let ce = vec2f(cx, cy); return sz(ce + (uv - ce) / mix(1.0, mix(from_, to, e), k));
//@ handheld|Handheld Camera|Motion|light|geo|documentary,natural,sway
//# amount|Amount|0|80|14
//# speed|Speed|0.1|5|1
let t = u.time * speed; let d = vec2f(sin(t * 1.1) + 0.6 * sin(t * 2.7 + 1.0) + 0.25 * sin(t * 6.1), cos(t * 0.9) + 0.5 * sin(t * 2.2 + 2.0) + 0.3 * sin(t * 5.3)) * 0.6; let a = 0.004 * sin(t * 1.3) * k; return sm(rot(a) * ((uv - 0.5) * asp()) / asp() / (1.0 + amount * k * 0.0016) + 0.5 + d * amount * k * rpx());

//@ cartoon|Cartoon|Stylize|heavy||toon,anime,cel
//# levels|Levels|2|12|5
//# edges|Edges|0|3|1.2
//# smooth_|Smoothing|0|20|6
let c0 = s(uv); var c = vec4f(0.0); var w = 0.0; for (var i = 0; i < 40; i++) { let a = f32(i) * 2.399963; let t = s(uv + vec2f(cos(a), sin(a)) * sqrt(f32(i) / 40.0) * rpx() * smooth_); let d = distance(t.rgb, c0.rgb) * 5.0; let g = exp(-d * d); c += t * g; w += g; } c /= w; var h = to_hsv(un(c)); h.z = (floor(h.z * levels) + smoothstep(0.35, 0.65, fract(h.z * levels))) / levels; h.y = min(h.y * 1.35, 1.0); let e = rpx() * 1.3; let gx = luma(s(uv + vec2f(e.x, 0.0)).rgb) - luma(s(uv - vec2f(e.x, 0.0)).rgb); let gy = luma(s(uv + vec2f(0.0, e.y)).rgb) - luma(s(uv - vec2f(0.0, e.y)).rgb); return pre(hsv(h) * (1.0 - sat1(smoothstep(0.1, 0.3, length(vec2f(gx, gy))) * edges)), c0.a);
//@ posterize|Posterize|Stylize|light||levels,poster,flat
//# levels|Levels|2|24|5
//# gamma|Gamma|0.3|2|0.8
let c = s(uv); let x = pow(sat3(un(c)), vec3f(gamma)); return pre(pow(floor(x * levels + 0.5) / levels, vec3f(1.0 / gamma)), c.a);
//@ edge_detection|Edge Detection|Stylize|light||sobel,lines
//# width|Width|0.5|8|1.4
//# gain|Gain|0.5|10|3
//# invert|Colors|choice:White on black,Black on white,Source color|0
let e = rpx() * width; var g = vec2f(0.0); for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let l = luma(s(uv + vec2f(f32(x), f32(y)) * e).rgb); g += l * vec2f(f32(x) * f32(2 - abs(y)), f32(y) * f32(2 - abs(x))); } } let m = sat1(length(g) * gain * 0.5); let c = s(uv); if (invert > 1.5) { return vec4f(c.rgb * m * 1.8, c.a); } return pre(vec3f(select(m, 1.0 - m, invert > 0.5)), c.a);
//@ sketch|Sketch|Stylize|medium||pencil,drawing,hatch
//# density|Hatching|0|2|1
//# scale|Line scale|2|20|6
//# color|Ink|color|#1b1b24
//# paper|Paper|color|#f4f0e6
let c = s(uv); let y = luma(un(c)); let q = uv / rpx(); let j = noise(q * 0.02) * 6.0; let h1 = smoothstep(0.35, 0.65, abs(fract((q.x + q.y + j) / scale) - 0.5) * 2.0); let h2 = smoothstep(0.35, 0.65, abs(fract((q.x - q.y + j) / scale) - 0.5) * 2.0); let e = rpx() * 1.4; let g = length(vec2f(luma(s(uv + vec2f(e.x, 0.0)).rgb) - luma(s(uv - vec2f(e.x, 0.0)).rgb), luma(s(uv + vec2f(0.0, e.y)).rgb) - luma(s(uv - vec2f(0.0, e.y)).rgb))); var ink = smoothstep(0.05, 0.3, g); ink = max(ink, h1 * smoothstep(0.55, 0.25, y) * density * 0.75); ink = max(ink, h2 * smoothstep(0.32, 0.1, y) * density * 0.85); return pre(mix(paper, color, sat1(ink)), c.a);
//@ comic_book|Comic Book|Stylize|medium||pop art,dots,ink
//# dot_size|Dot size|3|30|8
//# levels|Levels|2|10|4
//# ink|Ink|0|3|1.5
let c = s(uv); var h = to_hsv(un(c)); h.y = min(h.y * 1.6, 1.0); let z = h.z; h.z = ceil(h.z * levels) / levels; let q = rot(0.7) * (uv / rpx()) / dot_size; let d = length(fract(q) - 0.5); let r = sqrt(sat1(1.0 - z)) * 0.62; var x = hsv(h) * mix(1.0, 0.72, smoothstep(r + 0.06, r - 0.06, d)); let e = rpx() * 1.5; let g = length(vec2f(luma(s(uv + vec2f(e.x, 0.0)).rgb) - luma(s(uv - vec2f(e.x, 0.0)).rgb), luma(s(uv + vec2f(0.0, e.y)).rgb) - luma(s(uv - vec2f(0.0, e.y)).rgb))); return pre(x * (1.0 - sat1(smoothstep(0.08, 0.26, g) * ink)), c.a);
//@ halftone|Halftone|Stylize|light||print,dots,newspaper
//# size|Dot size|3|60|10
//# angle|Angle|0|90|30
//# mode|Mode|choice:Mono,CMYK|1
let c = s(uv); let q = uv / rpx(); if (mode < 0.5) { let g = rot(angle * PI / 180.0) * q / size; let y = luma(un(c)); return pre(vec3f(smoothstep(-0.05, 0.05, length(fract(g) - 0.5) - sqrt(1.0 - y) * 0.68)), c.a); }
var r = vec3f(1.0); let x = un(c); for (var i = 0; i < 3; i++) { let a = (angle + f32(i) * 30.0) * PI / 180.0; let g = rot(a) * q / size; let v = 1.0 - x[i]; r[i] = smoothstep(-0.06, 0.06, length(fract(g) - 0.5) - sqrt(v) * 0.68); } return pre(r, c.a);
//@ duotone|Duotone|Stylize|light||two color,spotify
//# dark|Shadows|color|#1b0b4a
//# light|Highlights|color|#ff5fa2
//# contrast|Contrast|0.5|3|1.2
let c = s(uv); let y = sat1((luma(un(c)) - 0.5) * contrast + 0.5); return pre(mix(dark, light, y), c.a);
//@ silhouette|Silhouette|Stylize|light||shadow,black
//# threshold|Threshold|0|1|0.45
//# soft|Softness|0.001|0.5|0.06
//# color|Subject|color|#050308
//# back|Background|color|#7c3aed
let c = s(uv); return pre(mix(color, back, smoothstep(threshold - soft, threshold + soft, luma(un(c)))), c.a);
//@ color_isolation|Color Isolation|Stylize|light||pop,sin city,selective
//# color|Keep color|color|#e11d2e
//# range|Range|0.01|0.5|0.1
//# soft|Softness|0.01|0.3|0.06
let c = s(uv); let x = un(c); let h = to_hsv(x); let t = to_hsv(color); let d = abs(fract(h.x - t.x + 0.5) - 0.5); let m = (1.0 - smoothstep(range, range + soft, d)) * smoothstep(0.12, 0.3, h.y); return pre(mix(vec3f(luma(x)), x, m), c.a);
//@ threshold|Threshold|Stylize|light||black white,stencil
//# level|Level|0|1|0.5
//# soft|Softness|0|0.3|0.01
let c = s(uv); return pre(vec3f(smoothstep(level - soft - 0.001, level + soft + 0.001, luma(un(c)))), c.a);
//@ outline|Outline|Stylize|medium||stroke,sticker,cutout
//# width|Width|0|60|10
//# color|Color|color|#ffffff
let c = s(uv); var m = 0.0; for (var r = 1; r <= 3; r++) { for (var i = 0; i < 24; i++) { let a = f32(i) / 24.0 * TAU; m = max(m, sz(uv + vec2f(cos(a), sin(a)) * rpx() * width * k * f32(r) / 3.0).a); } } return c + pre(color, m) * (1.0 - c.a);

//@ exposure|Exposure|Color|light||brightness,light
//# stops|Exposure (stops)|-5|5|0.5
//# offset|Offset|-0.5|0.5|0
let c = s(uv); return pre(pow(max(pow(un(c), vec3f(2.2)) * exp2(stops) , vec3f(0.0)), vec3f(1.0 / 2.2)) + offset, c.a);
//@ contrast|Contrast|Color|light||punch,levels
//# amount|Contrast|-1|1|0.25
//# pivot|Pivot|0|1|0.45
let c = s(uv); let x = un(c); let g = select(1.0 + amount, 1.0 + amount * 2.0, amount > 0.0); return pre(sat3((x - pivot) * g + pivot), c.a);
//@ highlights|Highlights|Color|light||recover,bright
//# amount|Highlights|-1|1|-0.3
let c = s(uv); let x = un(c); let m = smoothstep(0.4, 1.0, luma(x)); return pre(sat3(x + m * amount * 0.5 * select(x, 1.0 - x * 0.5, amount > 0.0)), c.a);
//@ shadows|Shadows|Color|light||lift,dark
//# amount|Shadows|-1|1|0.3
let c = s(uv); let x = un(c); let m = 1.0 - smoothstep(0.0, 0.55, luma(x)); return pre(sat3(x + m * amount * 0.4 * select(x * 1.6, 0.25 + x, amount > 0.0)), c.a);
//@ temperature|Temperature|Color|light||white balance,warm,cool
//# amount|Temperature|-1|1|0.25
let c = s(uv); let x = un(c); let g = vec3f(1.0 + amount * 0.3, 1.0 + amount * 0.04, 1.0 - amount * 0.35); let r = x * g; return pre(sat3(r * (luma(x) + 1e-4) / (luma(r) + 1e-4)), c.a);
//@ tint|Tint|Color|light||green,magenta
//# amount|Green / magenta|-1|1|0.2
let c = s(uv); let x = un(c); let r = x * vec3f(1.0 + amount * 0.14, 1.0 - amount * 0.22, 1.0 + amount * 0.14); return pre(sat3(r), c.a);
//@ saturation|Saturation|Color|light||color,vivid
//# amount|Saturation|0|3|1.3
let c = s(uv); let x = un(c); return pre(sat3(mix(vec3f(luma(x)), x, amount)), c.a);
//@ vibrance|Vibrance|Color|light||natural,skin
//# amount|Vibrance|-1|2|0.5
let c = s(uv); let x = un(c); let sa = max(x.r, max(x.g, x.b)) - min(x.r, min(x.g, x.b)); return pre(sat3(mix(vec3f(luma(x)), x, 1.0 + amount * (1.0 - sa))), c.a);
//@ curves|Curves|Color|light||tone,rgb
//# m0|Master 0%|0|1|0
//# m1|Master 25%|0|1|0.22
//# m2|Master 50%|0|1|0.5
//# m3|Master 75%|0|1|0.79
//# m4|Master 100%|0|1|1
//# r1|Red shadows|-0.5|0.5|0
//# r2|Red mids|-0.5|0.5|0
//# r3|Red highlights|-0.5|0.5|0
//# g1|Green shadows|-0.5|0.5|0
//# g2|Green mids|-0.5|0.5|0
//# g3|Green highlights|-0.5|0.5|0
//# b1|Blue shadows|-0.5|0.5|0
//# b2|Blue mids|-0.5|0.5|0
//# b3|Blue highlights|-0.5|0.5|0
//! Faded film|m0=0.1,m1=0.28,m4=0.94,b1=0.05
//! Deep contrast|m1=0.15,m3=0.86
let c = s(uv); let x = sat3(un(c)); var pts = array<f32, 7>(2.0 * m0 - m1, m0, m1, m2, m3, m4, 2.0 * m4 - m3); var r = vec3f(0.0); for (var i = 0; i < 3; i++) { let v = min(x[i], 0.99999) * 4.0; let j = i32(floor(v)); let f = fract(v); let p0 = pts[j]; let p1 = pts[j + 1]; let p2 = pts[j + 2]; let p3 = pts[min(j + 3, 6)]; r[i] = p1 + 0.5 * f * (p2 - p0 + f * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + f * (3.0 * (p1 - p2) + p3 - p0))); }
let lo = pow(1.0 - r, vec3f(2.0)) * r * 4.0; let mi = r * (1.0 - r) * 2.0; let hi = r * r * (1.0 - r) * 4.0; r += lo * vec3f(r1, g1, b1) + mi * vec3f(r2, g2, b2) + hi * vec3f(r3, g3, b3); return pre(sat3(r), c.a);
//@ color_wheels|Color Wheels|Color|light||lift,gamma,gain,grade
//# lift|Lift|color|#808080
//# lift_l|Lift level|-0.5|0.5|0
//# gam|Gamma|color|#808080
//# gam_l|Gamma level|-0.5|0.5|0
//# gain|Gain|color|#808080
//# gain_l|Gain level|-0.5|0.5|0
//! Teal and orange|lift=#5f8492,gain=#94806a
//! Night|lift=#707c98,gam=#74808f,gam_l=-0.08
let c = s(uv); var x = sat3(un(c)); let l = (lift - 0.50196) * 0.6 + lift_l * 0.5; let g = (gam - 0.50196) * 1.2 + gam_l; let h = (gain - 0.50196) * 1.2 + gain_l; x = x + l * (1.0 - x); x = pow(max(x, vec3f(0.0)), exp2(-g * 1.6)); x = x * (1.0 + h); return pre(sat3(x), c.a);
//@ hsl|HSL|Color|light||hue,saturation,lightness
//# range|Range|choice:All,Reds,Yellows,Greens,Cyans,Blues,Magentas|0
//# hue|Hue|-180|180|0
//# sat|Saturation|-1|1|0.2
//# light|Lightness|-1|1|0
let c = s(uv); let x = un(c); var h = to_hsv(sat3(x)); var m = 1.0; if (range > 0.5) { m = 1.0 - smoothstep(0.07, 0.13, abs(fract(h.x - (range - 1.0) / 6.0 + 0.5) - 0.5)); } h.x = fract(h.x + hue / 360.0 * m + 1.0); h.y = sat1(h.y * (1.0 + sat * m)); var r = hsv(h); r = mix(r, select(vec3f(0.0), vec3f(1.0), light > 0.0), abs(light) * m); return pre(r, c.a);
//@ lut|LUT|Color|light|asset=lut|cube,look,grade
//# amount|Strength|0|1|1
//# asset|LUT file (.cube)|asset|
let c = s(uv); let n = u.aux_n; if (n < 2.0) { return c; } let x = sat3(un(c)); let q = (x.rg * (n - 1.0) + 0.5) / n; let z = x.b * (n - 1.0); let i = i32(floor(z)); let r = mix(tap(i, q).rgb, tap(i + 1, q).rgb, fract(z)); return pre(mix(x, r, amount), c.a);
//@ split_toning|Split Toning|Color|light||shadows,highlights,tint
//# shadow|Shadows|color|#1e3a8a
//# highlight|Highlights|color|#f5a35c
//# balance|Balance|-1|1|0
//# amount|Amount|0|1|0.4
//! Blue and purple|shadow=#1d2b8f,highlight=#a55cf5,amount=0.55
//! Teal and orange|shadow=#0f5a66,highlight=#ff9a4d
let c = s(uv); let x = un(c); let y = luma(x); let m = smoothstep(0.0, 1.0, y - balance * 0.4); let t = mix(shadow, highlight, m); let r = t + (y - luma(t)); return pre(sat3(mix(x, mix(x, sat3(r), 0.8), amount)), c.a);
//@ selective_color|Selective Color|Color|light||target,replace,hue
//# target_|Target|color|#3fae49
//# range|Range|0.01|0.5|0.12
//# hue|Hue shift|-180|180|40
//# sat|Saturation|-1|1|0
//# light|Lightness|-1|1|0
let c = s(uv); let x = sat3(un(c)); var h = to_hsv(x); let t = to_hsv(target_); let m = (1.0 - smoothstep(range * 0.7, range * 1.3, abs(fract(h.x - t.x + 0.5) - 0.5))) * smoothstep(0.08, 0.25, h.y); h.x = fract(h.x + hue / 360.0 + 1.0); h.y = sat1(h.y * (1.0 + sat)); h.z = sat1(h.z * (1.0 + light)); return pre(mix(x, hsv(h), m), c.a);
//@ film_emulation|Film Emulation|Color|light||stock,cinematic,look
//# stock|Film stock|choice:Warm print,Cool tungsten,Bleach bypass,Mono silver,Pastel negative,Night blue|0
//# amount|Amount|0|1|0.8
//# fade|Fade|0|0.3|0.04
let c = s(uv); let x = sat3(un(c)); let y = luma(x); var r = x; let m = i32(stock); let sc = x * x * (3.0 - 2.0 * x); if (m == 0) { r = mix(x, sc, 0.6) * vec3f(1.07, 1.0, 0.88); } else if (m == 1) { r = mix(x, sc, 0.5) * vec3f(0.9, 1.0, 1.13); r += vec3f(-0.01, 0.01, 0.035) * (1.0 - y); } else if (m == 2) { r = mix(vec3f(y), x, 0.45); r = blendc(3, r, vec3f(y)); } else if (m == 3) { let g = dot(x, vec3f(0.36, 0.52, 0.12)); r = vec3f(g * g * (3.0 - 2.0 * g)); } else if (m == 4) { r = pow(mix(vec3f(y), x, 0.8), vec3f(0.82)) * vec3f(1.02, 0.99, 0.98) * 0.93 + vec3f(0.05, 0.04, 0.06); } else { r = mix(vec3f(y), x, 0.55) * vec3f(0.55, 0.72, 1.12) * 0.85; } return pre(sat3(mix(x, r * (1.0 - fade) + fade, amount)), c.a);

//@ fractal_noise|Fractal Noise|Advanced|medium||clouds,procedural,texture
//# scale|Scale|0.5|30|4
//# speed|Evolution|0|5|0.4
//# contrast|Contrast|0.2|5|1.6
//# mode|Blend|choice:Replace,Multiply,Screen,Overlay|2
//# color|Color|color|#ffffff
//# amount|Amount|0|1|0.6
let n = sat1((warp(uv * asp() * scale, u.time * speed * 2.0) - 0.45) * contrast + 0.45); let c = s(uv); let t = color * n; let x = un(c); var m = i32(mode); return pre(mix(x, blendc(m, x, t), amount), max(c.a, select(0.0, amount, m == 0)));
//@ feedback|Feedback|Advanced|heavy|taps=6,dt=spacing|tunnel,infinite,psychedelic
//# spacing|Delay|0.01|0.4|0.05
//# zoom|Zoom|0.8|1.3|1.06
//# spin|Spin|-30|30|2
//# decay|Decay|0.1|1|0.82
//# hue|Hue drift|0|1|0.05
var c = s(uv); var w = 1.0; for (var i = 0; i < 6; i++) { let f = f32(i + 1); w *= decay; let q = rot(spin * f * PI / 180.0) * ((uv - 0.5) * asp()) / asp() * pow(zoom, -f) + 0.5; let t = tap(i, q) * inside(q); var h = to_hsv(un(t)); h.x = fract(h.x + hue * f); c = max(c, pre(hsv(h), t.a) * w); } return c;
//@ echo|Echo|Advanced|heavy|taps=6,dt=delay|repeat,time,ghost
//# delay|Delay|0.02|0.5|0.1
//# decay|Decay|0.1|1|0.6
//# mode|Operator|choice:Add,Maximum,Average,Behind|1
let b = s(uv); var c = b; var w = 1.0; var tw = 1.0; for (var i = 0; i < 6; i++) { w *= decay; tw += w; let t = tap(i, uv) * w; if (mode < 0.5) { c += t * 0.5; } else if (mode < 1.5) { c = max(c, t); } else if (mode < 2.5) { c += t; } else { c += t * (1.0 - c.a); } } if (mode > 1.5 && mode < 2.5) { c /= tw; } return min(c, vec4f(1.0));
//@ displacement_map|Displacement Map|Advanced|medium|geo,asset=image|map,refract,glass
//# asset|Map image (empty = own brightness)|asset|
//# x|Horizontal|-300|300|60
//# y|Vertical|-300|300|60
//# soft|Map softness|0|40|6
var m = vec2f(0.0); if (u.aux_n > 0.5 && textureDimensions(aux).x > 1u) { let t = tap(0, uv); m = t.rg - 0.5; } else { let t = disc(uv, soft); m = vec2f(luma(t.rgb)) - 0.5; } return sm(uv + m * vec2f(x, y) * k * rpx());
//@ time_displacement|Time Displacement|Advanced|heavy|taps=6,dt=step_|slitscan,delay,warp
//# step_|Time step|0.01|0.3|0.05
//# mode|Pattern|choice:Vertical,Horizontal,Brightness,Radial|0
//# soft|Blend steps|0|1|1
var x = uv.y; if (mode > 2.5) { x = length((uv - 0.5) * asp()); } else if (mode > 1.5) { x = luma(s(uv).rgb); } else if (mode > 0.5) { x = uv.x; } let v = sat1(x) * 6.0; let i = i32(floor(v)); let f = mix(step(0.5, fract(v)), fract(v), soft); var a = s(uv); if (i > 0) { a = tap(i - 1, uv); } return mix(a, tap(i, uv), f);
//@ luma_key|Luma Key|Advanced|light||transparent,black,remove
//# low|Threshold|0|1|0.12
//# soft|Softness|0.001|0.5|0.1
//# invert|Remove|choice:Dark areas,Bright areas|0
let c = s(uv); var m = smoothstep(low, low + soft, luma(un(c))); if (invert > 0.5) { m = 1.0 - smoothstep(low - soft, low, luma(un(c))); } return c * m;
//@ chroma_key|Chroma Key|Advanced|light||green screen,remove,background
//# color|Key color|color|#00d43b
//# tolerance|Tolerance|0|1|0.28
//# soft|Softness|0.001|0.6|0.12
//# spill|Spill removal|0|1|0.7
let c = s(uv); let x = un(c); let cb = vec2f(dot(x, vec3f(-0.1146, -0.3854, 0.5)), dot(x, vec3f(0.5, -0.4542, -0.0458))); let kb = vec2f(dot(color, vec3f(-0.1146, -0.3854, 0.5)), dot(color, vec3f(0.5, -0.4542, -0.0458))); let d = distance(cb, kb); let m = smoothstep(tolerance * 0.6, tolerance * 0.6 + soft, d); let kn = normalize(kb + 1e-5); let sp = max(dot(cb, kn), 0.0) * spill * (1.0 - smoothstep(0.0, 0.5, d - tolerance * 0.6)); let cc = cb - kn * sp; let y = luma(x); let r = vec3f(y + 1.5748 * cc.y, y - 0.1873 * cc.x - 0.4681 * cc.y, y + 1.8556 * cc.x); return pre(sat3(r), c.a * m);
//@ mask|Mask|Advanced|light||shape,cut,reveal
//# shape|Shape|choice:Ellipse,Rectangle,Linear,Diamond|0
//# x|X|-0.5|1.5|0.5
//# y|Y|-0.5|1.5|0.5
//# w|Width|0|2|0.6
//# h|Height|0|2|0.6
//# rotation|Rotation|-180|180|0
//# feather|Feather|0|1|0.05
//# invert|Invert|choice:No,Yes|0
let q = rot(-rotation * PI / 180.0) * ((uv - vec2f(x, y)) * asp()); let b = vec2f(w * asp().x, h) * 0.5; var d = 0.0; if (shape < 0.5) { d = (length(q / max(b, vec2f(1e-4))) - 1.0) * min(b.x, b.y); } else if (shape < 1.5) { d = boxd(q, b); } else if (shape < 2.5) { d = q.y; } else { d = (abs(q.x) / max(b.x, 1e-4) + abs(q.y) / max(b.y, 1e-4) - 1.0) * min(b.x, b.y) * 0.7; } let f = feather * 0.5 + 0.0008; var m = 1.0 - smoothstep(-f, f, d); if (invert > 0.5) { m = 1.0 - m; } return s(uv) * m;
//@ color_blend|Blend Modes|Advanced|light||fill,overlay,multiply
//# color|Color|color|#7c3aed
//# mode|Mode|choice:Normal,Multiply,Screen,Overlay,Add,Darken,Lighten,Color dodge,Color burn,Hard light,Soft light,Difference,Exclusion,Subtract,Hue,Saturation,Color,Luminosity|3
//# amount|Amount|0|1|0.5
let c = s(uv); let x = sat3(un(c)); return pre(mix(x, blendc(i32(mode), x, color), amount), c.a);
//@ edge_glow|Edge Glow|Advanced|heavy|passes=3|neon,outline,energy
//# amount|Amount|0|6|2.5
//# radius|Radius|1|80|16
//# color|Color|color|#a855f7
//# pulse|Pulse|0|1|0.3
if (pass_i == 0) { let e = rpx() * 1.5; let gx = s(uv + vec2f(e.x, 0.0)) - s(uv - vec2f(e.x, 0.0)); let gy = s(uv + vec2f(0.0, e.y)) - s(uv - vec2f(0.0, e.y)); return vec4f(smoothstep(0.12, 0.6, length(gx) + length(gy))); } if (pass_i == 1) { return blur1(uv, vec2f(rpx().x * radius, 0.0)); } let g = blur1(uv, vec2f(0.0, rpx().y * radius)).r * amount * (1.0 - pulse * (0.5 + 0.5 * sin(u.time * 5.0))); let c = o(uv); return vec4f(c.rgb + color * g, max(c.a, sat1(g)));
//@ procedural_texture|Procedural Textures|Advanced|medium||grid,wood,marble,cells
//# kind|Texture|choice:Cells,Marble,Grid,Hexagons,Brushed metal|0
//# scale|Scale|1|60|10
//# amount|Amount|0|1|0.5
//# color|Color|color|#c4b5fd
//# mode|Blend|choice:Normal,Multiply,Screen,Overlay|3
let q = uv * asp() * scale; var n = 0.0; let m = i32(kind); if (m == 0) { var d = 9.0; let i0 = floor(q); for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let g = i0 + vec2f(f32(x), f32(y)); d = min(d, length(g + 0.5 + 0.45 * sin(u.time + TAU * h22(g)) - q)); } } n = sat1(d); } else if (m == 1) { n = 0.5 + 0.5 * sin(q.x * 1.5 + 9.0 * fbm(q * 0.6)); } else if (m == 2) { let f = abs(fract(q) - 0.5); n = smoothstep(0.44, 0.49, max(f.x, f.y)); } else if (m == 3) { let r = vec2f(1.0, 1.7320508); let a = (q - r * floor(q / r)) - r * 0.5; let q2 = q - r * 0.5; let b = (q2 - r * floor(q2 / r)) - r * 0.5; let g = abs(select(b, a, dot(a, a) < dot(b, b))); n = smoothstep(0.42, 0.49, max(g.x, dot(g, vec2f(0.5, 0.8660254)))); } else { n = fbm(q * vec2f(0.4, 60.0)); } let c = s(uv); let x = sat3(un(c)); return pre(mix(x, blendc(i32(mode), x, color * n), amount), c.a);
//@ invert|Invert|Stylize|light||negative,flash,x-ray
//# tint|Tint|color|#ffffff
//! Cyan negative|tint=#bff4ff
let c = s(uv); return pre((1.0 - sat3(un(c))) * tint, c.a);
//@ mirror_image|Mirror|Distortion|light|geo|reflect,symmetry,eyes
//# side|Keep|choice:Left,Right,Top,Bottom,Four corners|0
//# at|Mirror line|0.1|0.9|0.5
var q = uv; let m = i32(side); let l = at; if (m == 0 || m == 4) { q.x = l - abs(q.x - l); } if (m == 1) { q.x = l + abs(q.x - l); } if (m == 2 || m == 4) { q.y = l - abs(q.y - l); } if (m == 3) { q.y = l + abs(q.y - l); } return sm(mix(uv, q, step(0.001, k)));
//@ repeat_grid|Repeat Grid|Stylize|light|geo|tile,multiply,copies
//# copies|Copies|1|12|3
//# offset|Row offset|0|1|0.5
//# vary|Size variation|0|1|0.25
//# drift|Movement|0|1|0.15
var g = (uv - 0.5) * copies + 0.5; let row = floor(g.y); g.x += offset * (row % 2.0) + (h11(row + 3.0) - 0.5) * 2.0 * u.time * drift; let id = floor(g); let z = 1.0 + (h21(id + 9.0) - 0.5) * vary; return mix(s(uv), sz((fract(g) - 0.5) / z + 0.5), k);
//@ twirl|Twirl|Distortion|light|geo|spiral,swirl,vortex
//# angle|Angle|-1080|1080|180
//# size|Radius|0.05|2|0.8
//# cx|Center X|0|1|0.5
//# cy|Center Y|0|1|0.5
let ce = vec2f(cx, cy); let d = (uv - ce) * asp(); let f = sat1(1.0 - length(d) / size); return sm(ce + (rot(angle * k * PI / 180.0 * f * f) * d) / asp());
//@ light_streak|Light Streak|Lighting|heavy||rays,smear,long exposure,words
//# amount|Amount|0|3|1.2
//# length_|Length|0|1|0.5
//# shape|Direction|choice:From the centre,One way,Both ways|0
//# angle|Angle|-180|180|0
//# threshold|Threshold|0|1|0.5
//# color|Tint|color|#fff6e8
//! Vertical smear|shape=2,angle=90,length_=0.6
let c = s(uv); var g = vec3f(0.0); var w = 0.0; let j = h21(uv * u.res) * 0.8; for (var i = 0; i < 48; i++) { let x = (f32(i) + j) / 48.0; var q = uv; if (shape < 0.5) { q = (uv - 0.5) * (1.0 - x * length_) + 0.5; } else if (shape < 1.5) { q = uv - dirv(angle) / asp() * x * length_; } else { q = uv + dirv(angle) / asp() * (x - 0.5) * length_; } let t = s(q); let f = exp(-2.2 * select(x, abs(x - 0.5) * 2.0, shape > 1.5)); g += t.rgb * smoothstep(threshold - 0.15, threshold + 0.15, luma(t.rgb)) * f; w += f; } let l = sat3(g / w * amount * 2.2 * color); return vec4f(1.0 - (1.0 - min(c.rgb, vec3f(1.0))) * (1.0 - l), max(c.a, sat1(luma(l) * 1.3)));
//@ dither_mosaic|Dither Mosaic|Stylize|light||pixel,dots,1-bit,texture
//# size|Dot size|2|40|7
//# levels|Levels|1|6|2
//# contrast|Contrast|0|2|1.1
//# mono|Black and white|0|1|1
let px = rpx() * size; let id = floor(uv / px); let c = s((id + 0.5) * px); let b = vec2i(i32(id.x) & 3, i32(id.y) & 3); let x = b.x ^ b.y; let bay = f32(((x & 1) << 3u) | ((b.y & 1) << 2u) | ((x & 2) ) | ((b.y & 2) >> 1u)) / 16.0; var v = un(c); v = mix(v, vec3f(luma(v)), mono); v = sat3((v - 0.5) * contrast + 0.5); return pre(sat3(floor(v * levels + bay + 0.03) / levels), c.a);
//@ low_frame_rate|Low Frame Rate|Motion|light|hold=fps|choppy,stop motion,18 fps,stepped
//# fps|Frames per second|4|30|12
//! Hand-drawn|fps=8
//! Gritty edit|fps=18
return s(uv);
//@ scan_lines|Fine Scan Lines|Retro|light||screen,lines,monitor
//# amount|Amount|0|1|0.25
//# gap|Line gap|2|12|4
let c = s(uv); let l = 0.5 + 0.5 * cos(uv.y / (rpx().y * gap) * TAU); return vec4f(c.rgb * (1.0 - amount * l), c.a);
//@ focus_hit|Focus Hit|Motion|heavy||rack focus,blur in,beat
//# amount|Blur|0|200|60
//# decay|Decay|0.05|2|0.3
//# interval|Repeat every (0 = once)|0|4|0
var t = u.time; if (interval > 0.01) { t = fract(t / interval) * interval; } return disc(uv, amount * exp(-t / decay * 3.2));
//@ color_delay|Color Delay|Glitch|heavy|taps=2,dt=delay|rgb,time,ghost,trail,lyrics
//# delay|Delay|0.005|0.3|0.034
//# order|First color|choice:Red,Green,Blue,Red then blue|0
//! Long trails|delay=0.1
//! Cool|order=2
let a = s(uv); let b = tap(0, uv); let c = tap(1, uv); var r = vec3f(a.r, b.g, c.b); if (order > 0.5 && order < 1.5) { r = vec3f(c.r, a.g, b.b); } else if (order > 1.5 && order < 2.5) { r = vec3f(c.r, b.g, a.b); } else if (order > 2.5) { r = vec3f(a.r, c.g, b.b); } return vec4f(r, max(a.a, max(b.a, c.a)));
//@ camera_whip|Camera Whip|Motion|medium|geo|pan,tile,blur,snap,lyrics
//# x|Move X|-3|3|0
//# y|Move Y|-3|3|0.12
//# blur|Blur X|0|2|0
//# blur_y|Blur Y|0|2|0.25
//! Fast up|y=-0.4,blur_y=0.8
//! Fast sideways|x=0.4,blur=0.8,y=0,blur_y=0
let q = uv - vec2f(x, y) * k; let d = vec2f(blur, blur_y) * k; if (abs(d.x) + abs(d.y) < 0.0005) { return s(select(fract(q), q, abs(x) + abs(y) < 0.00001)); } var c = vec4f(0.0); var w = 0.0; let j = h21(uv * u.res) - 0.5; for (var i = 0; i < 40; i++) { let e = (f32(i) + 0.5 + j) / 40.0 - 0.5; let g = 1.0 - abs(e) * 1.3; c += s(fract(q + d * e)) * g; w += g; } return c / w;
//@ torn_edges|Torn Edges|Glitch|medium|geo|rip,paper,jagged,monster,text,lyrics
//# amount|Amount|0|160|40
//# size|Rip size|3|160|34
//# speed|Changes per second|0|30|9
//# fringe|Color fringe|0|60|7
//! Light|amount=16,fringe=4
//! Shredded|amount=110,size=60,fringe=16
let p = uv / rpx(); let fr = floor(u.time * speed); let n = vec2f(fr * 7.31 + 0.5, fr * 3.17 + 40.5); let ca = vec2f(noise(vec2f(p.y / size, n.x)), noise(vec2f(p.x / size, n.y))) - 0.5; let cb = vec2f(noise(vec2f(p.y / size * 4.0, n.x + 9.0)), noise(vec2f(p.x / size * 4.0, n.y + 9.0))) - 0.5; let cc = vec2f(noise(vec2f(p.y / size * 12.0, n.x + 21.0)), noise(vec2f(p.x / size * 12.0, n.y + 21.0))) - 0.5; let q = uv + (ca * abs(ca) * 3.0 + cb * 0.45 + cc * 0.22) * vec2f(1.0, 0.7) * rpx() * amount * k; let f = vec2f(fringe * k * rpx().x, 0.0); let a = s(q - f); let g = s(q); let b = s(q + f); return vec4f(a.r, g.g, b.b, max(g.a, max(a.a, b.a)));
//@ light_burst|Light Burst|Lighting|light||flare,white out,opening,monster
//# amount|Amount|0|1|0.5
//# color|Color|color|#cfe4ff
//# x|Center X|0|1|0.5
//# y|Center Y|0|1|0.5
//! White out|amount=1
let c = s(uv); let p = (uv - vec2f(x, y)) * asp(); let a = amount; let beam = 0.016 / (abs(p.y) + 0.012) * exp(-abs(p.x) * (4.2 - 3.4 * a)); let core = 0.055 / (length(p * vec2f(0.8, 1.1)) + 0.05); let v = (beam + core) * a * (0.6 + 2.4 * a * a) + smoothstep(0.7, 1.0, a) * 1.6; let l = color * v + vec3f(1.0) * sat1(v - 0.7); return vec4f(min(c.rgb + l, vec3f(1.0)), max(c.a, sat1(v)));
