//@ rgb_split|RGB Split|Glitch|light||rgb,shift,color
//# amount|Amount|0|120|18
//# angle|Angle|-180|180|0
//! Subtle|amount=6
//! Hard|amount=48
let d = dirv(angle) * rpx() * amount * k;
let c = s(uv);
return vec4f(s(uv + d).r, c.g, s(uv - d).b, max(c.a, max(s(uv + d).a, s(uv - d).a)));
//@ chromatic_aberration|Chromatic Aberration|Glitch|light||lens,fringe,color
//# amount|Amount|0|100|24
//# falloff|Edge falloff|0.5|4|1.5
let q = uv - 0.5; let r = pow(length(q * asp()), falloff) * amount * 0.0022;
var c = vec3f(0.0); var w = vec3f(0.0); var al = 0.0;
for (var i = 0; i < 9; i++) { let x = f32(i) / 8.0; let m = vec3f(sat1(1.0 - x * 2.0), 1.0 - abs(x * 2.0 - 1.0), sat1(x * 2.0 - 1.0)); let t = s(uv + q * r * (x * 2.0 - 1.0)); c += t.rgb * m; w += m; al = max(al, t.a); }
return vec4f(c / w, al);
//@ digital_glitch|Digital Glitch|Glitch|light||blocks,tear,aggressive
//# amount|Amount|0|1|0.5
//# blocks|Block size|4|120|28
//# speed|Speed|1|30|12
//# split|Color split|0|60|14
//! Aggressive|amount=0.9,split=36,speed=20
//! Occasional|amount=0.22,speed=6
let f = floor(u.time * speed); let line = floor(uv.y * blocks);
let g = step(1.0 - amount * 0.55, h21(vec2f(line, f))) * step(1.0 - amount, h11(f * 1.7 + 3.0) * 0.6 + 0.4);
let sh = (h21(vec2f(line * 1.3, f + 9.0)) - 0.5) * 0.28 * g;
let q = vec2f(mirror(uv + vec2f(sh, 0.0)).x, uv.y); let d = vec2f(rpx().x * split * (0.3 + g), 0.0);
var c = vec4f(s(q + d).r, s(q).g, s(q - d).b, s(q).a);
let cell = floor(uv * vec2f(blocks * 0.5, blocks)); let bad = step(1.0 - amount * 0.05, h21(cell + f * 3.1));
c = mix(c, vec4f(c.a - c.rgb, c.a), bad); return c;
//@ signal_interference|Signal Interference|Glitch|light||tv,wave,noise
//# amount|Amount|0|1|0.5
//# freq|Frequency|1|60|18
//# noise_amt|Static|0|1|0.3
let t = u.time; let w = sin(uv.y * freq * 6.0 + t * 9.0) * sin(uv.y * 3.1 - t * 4.0) * noise(vec2f(uv.y * freq, t * 8.0));
let c = s(mirror(uv + vec2f(w * amount * 0.12, 0.0)));
let n = h21(floor(uv * u.res / 2.0) + u.frame * 7.1); return vec4f(mix(c.rgb, vec3f(n) * c.a, noise_amt * 0.6 * noise(vec2f(uv.y * 5.0 - t * 6.0, t))), c.a);
//@ pixel_sort|Pixel Sorting|Glitch|heavy||sort,streak,melt
//# threshold|Threshold|0|1|0.35
//# span|Streak length|8|400|180
//# vertical|Direction|choice:Horizontal,Vertical|1
//# order|Order|choice:Bright first,Dark first|0
let dv = select(vec2f(1.0, 0.0), vec2f(0.0, 1.0), vertical > 0.5) * rpx() * span / 48.0;
if (luma(un(s(uv))) < threshold) { return s(uv); }
var lo = 0; var hi = 0;
for (var i = 1; i < 24; i++) { if (luma(un(s(uv - dv * f32(i)))) < threshold) { break; } lo = i; }
for (var i = 1; i < 24; i++) { if (luma(un(s(uv + dv * f32(i)))) < threshold) { break; } hi = i; }
let n = lo + hi + 1; var rank = f32(lo) / f32(max(n - 1, 1)); if (order < 0.5) { rank = 1.0 - rank; }
var a = threshold; var b = 1.0;
for (var j = 0; j < 7; j++) { let m = (a + b) * 0.5; var cnt = 0.0; for (var i = -lo; i <= hi; i++) { cnt += step(luma(un(s(uv + dv * f32(i)))), m); } if (cnt / f32(n) < rank) { a = m; } else { b = m; } }
let want = (a + b) * 0.5; var best = s(uv); var bd = 9.0;
for (var i = -lo; i <= hi; i++) { let c = s(uv + dv * f32(i)); let d = abs(luma(un(c)) - want); if (d < bd) { bd = d; best = c; } }
return best;
//@ digital_noise|Digital Noise|Glitch|light||static,grain
//# amount|Amount|0|1|0.35
//# size|Size|1|20|3
//# color|Color noise|0|1|0.6
let g = floor(uv / (rpx() * size)); let n = h21(g + u.frame * 1.37);
let c3 = vec3f(n, h21(g + u.frame * 2.11 + 40.0), h21(g + u.frame * 3.7 + 80.0)); let c = s(uv);
return vec4f(c.rgb + (mix(vec3f(n), c3, color) - 0.5) * amount * c.a, c.a);
//@ scanline_distortion|Scanline Distortion|Glitch|light||lines,crt,tear
//# amount|Amount|0|100|20
//# lines|Lines|40|1080|360
//# dark|Darkening|0|1|0.35
let l = floor(uv.y * lines); let n = (h21(vec2f(l, floor(u.time * 24.0))) - 0.5) * noise(vec2f(l * 0.03, u.time * 3.0));
let c = s(mirror(uv + vec2f(n * amount * rpx().x * 6.0, 0.0))); let m = 1.0 - dark * (0.5 + 0.5 * cos(uv.y * lines * TAU));
return vec4f(c.rgb * m, c.a);
//@ datamosh|Datamosh|Glitch|heavy|taps=5,dt=lag|mosh,compression,melt,motion
//# lag|Frame lag|0.02|0.5|0.12
//# block|Block size|8|96|32
//# smear|Smear|0|1|0.7
let b = rpx() * block; let cell = (floor(uv / b) + 0.5) * b; var off = vec2f(0.0); var c = tap(4, uv);
for (var i = 3; i >= 0; i--) {
  let e = rpx() * 10.0; let g = vec2f(luma(tap(i, cell + vec2f(e.x, 0.0)).rgb) - luma(tap(i, cell - vec2f(e.x, 0.0)).rgb), luma(tap(i, cell + vec2f(0.0, e.y)).rgb) - luma(tap(i, cell - vec2f(0.0, e.y)).rgb));
  let dt = luma(tap(i, cell).rgb) - luma(tap(i + 1, cell).rgb);
  off += -g * dt / (dot(g, g) + 0.02) * e * 3.0; let q = uv - off * smear;
  c = mix(tap(i, q), c, smear * (0.55 + 0.45 * step(0.25, h21(cell * 91.0)))); }
return mix(s(uv), c, 0.35 + 0.65 * smear);
//@ vhs_glitch|VHS Glitch|Glitch|medium||tape,retro,tracking
//# amount|Amount|0|1|0.5
//# bleed|Color bleed|0|60|16
//# noise_amt|Tape noise|0|1|0.35
let t = u.time; let band = smoothstep(0.06, 0.0, abs(uv.y - fract(t * 0.23)) ) + smoothstep(0.03, 0.0, abs(uv.y - fract(0.4 - t * 0.11)));
let j = (noise(vec2f(uv.y * 90.0, t * 14.0)) - 0.5) * 0.008 + band * (noise(vec2f(uv.y * 240.0, t * 30.0)) - 0.5) * 0.12;
let q = mirror(uv + vec2f(j * amount, 0.0)); let y = s(q); var cr = vec3f(0.0);
for (var i = 0; i < 8; i++) { cr += s(q - vec2f(rpx().x * bleed * f32(i) / 5.0, 0.0)).rgb; } cr /= 8.0;
var c = cr + (luma(y.rgb) - luma(cr)); c += (h21(vec2f(floor(uv.x * 320.0), floor(uv.y * 480.0)) + u.frame) - 0.5) * noise_amt * (0.35 + band * 1.6);
return vec4f(max(c, vec3f(0.0)) * vec3f(1.03, 1.0, 0.97), y.a);
//@ compression|Compression Artifacts|Glitch|medium||jpeg,blocks,lofi
//# block|Block size|4|64|16
//# amount|Amount|0|1|0.7
let b = rpx() * block; let c0 = floor(uv / b) * b; var avg = vec4f(0.0);
for (var y = 0; y < 4; y++) { for (var x = 0; x < 4; x++) { avg += s(c0 + b * (vec2f(f32(x), f32(y)) + 0.5) / 4.0); } } avg /= 16.0;
let c = s(uv); let f = (uv - c0) / b; let ring = cos(f.x * PI * 3.0) * cos(f.y * PI * 2.0) * abs(luma(c.rgb) - luma(avg.rgb)) * 0.6;
let q = floor((c.rgb - avg.rgb) * 6.0 + 0.5) / 6.0; let ch = mix(c.rgb, avg.rgb + q + ring, amount);
return vec4f(max(ch, vec3f(0.0)), c.a);
//@ data_corruption|Data Corruption|Glitch|light||corrupt,blocks,digital
//# amount|Amount|0|1|0.4
//# size|Block size|8|160|48
//# speed|Speed|1|30|8
let f = floor(u.time * speed); let b = rpx() * size * vec2f(2.0, 1.0); let cell = floor(uv / b); let r = h22(cell + f * 5.3);
let hit = step(1.0 - amount * 0.4, r.x); let from_ = (floor(h22(cell * 1.7 + f) / b)) * b; let q = mix(uv, fract(from_ + (uv - cell * b)), hit);
let c = s(q); let ch = step(0.7, r.y) * hit; return mix(c, vec4f(c.gbr * vec3f(1.2, 0.8, 1.4), c.a), ch);
//@ channel_separation|Channel Separation|Glitch|light||rgb,offset
//# rx|Red X|-100|100|-14
//# ry|Red Y|-100|100|0
//# gx|Green X|-100|100|0
//# gy|Green Y|-100|100|6
//# bx|Blue X|-100|100|14
//# by_|Blue Y|-100|100|0
let p1 = rpx() * k; let r = s(uv + vec2f(rx, ry) * p1); let g = s(uv + vec2f(gx, gy) * p1); let b = s(uv + vec2f(bx, by_) * p1);
return vec4f(r.r, g.g, b.b, max(r.a, max(g.a, b.a)));
//@ digital_flicker|Digital Flicker|Glitch|light||strobe,flash
//# amount|Amount|0|1|0.5
//# speed|Speed|1|60|18
//# invert|Invert chance|0|1|0.12
let f = floor(u.time * speed); let c = s(uv); let m = 1.0 - amount * h11(f * 3.3 + 1.0);
let inv = step(1.0 - invert, h11(f * 7.7 + 5.0)); return vec4f(mix(c.rgb * m * (1.0 + amount * 0.4), c.a - c.rgb, inv), c.a);
//@ pixel_displacement|Pixel Displacement|Glitch|light||shatter,mosaic
//# amount|Amount|0|200|40
//# size|Cell size|1|80|10
//# speed|Speed|0|30|6
let g = floor(uv / (rpx() * size)); let r = h22(g + floor(u.time * speed) * 3.0) - 0.5; return sm(uv + r * rpx() * amount * k);

//@ gaussian_blur|Gaussian Blur|Blur|medium|passes=2|soft,smooth
//# radius|Radius|0|200|24
//! Light|radius=8
//! Heavy|radius=90
let r = radius * k; if (pass_i == 0) { return blur1(uv, vec2f(rpx().x * r, 0.0)); } return blur1(uv, vec2f(0.0, rpx().y * r));
//@ directional_blur|Directional Blur|Blur|medium||motion,streak
//# length_|Length|0|300|60
//# angle|Angle|-180|180|0
return blur1(uv, dirv(angle) * rpx() * length_ * k);
//@ motion_blur|Motion Blur|Blur|heavy|taps=6,dt=shutter|shutter,smooth,frames
//# shutter|Shutter step|0.004|0.1|0.017
//# mix_|Blend|0|1|1
var c = s(uv); for (var i = 0; i < 6; i++) { c += tap(i, uv); } return mix(s(uv), c / 7.0, mix_);
//@ radial_blur|Radial Blur|Blur|medium||spin,rotate
//# amount|Amount|0|90|14
//# cx|Center X|0|1|0.5
//# cy|Center Y|0|1|0.5
let ce = vec2f(cx, cy); let q = (uv - ce) * asp(); var c = vec4f(0.0);
for (var i = 0; i < 32; i++) { let a = (f32(i) / 31.0 - 0.5) * amount * k * PI / 180.0; c += sm(ce + (rot(a) * q) / asp()); } return c / 32.0;
//@ zoom_blur|Zoom Blur|Blur|medium||burst,speed,impact
//# amount|Amount|0|1|0.25
//# cx|Center X|0|1|0.5
//# cy|Center Y|0|1|0.5
let ce = vec2f(cx, cy); var c = vec4f(0.0); let j = h21(uv * u.res) / 32.0;
for (var i = 0; i < 32; i++) { c += s(ce + (uv - ce) * (1.0 - amount * k * (f32(i) / 32.0 + j))); } return c / 32.0;
//@ lens_blur|Lens Blur|Blur|heavy||bokeh,defocus,camera
//# radius|Radius|0|100|24
//# highlights|Highlight boost|0|8|3
var c = vec4f(0.0); var w = 0.0; let q = rpx() * radius * k;
for (var i = 0; i < 96; i++) { let a = f32(i) * 2.399963; let d = sqrt((f32(i) + 0.5) / 96.0); let t = s(uv + vec2f(cos(a), sin(a)) * d * q); let g = 1.0 + highlights * pow(luma(t.rgb), 6.0) * 4.0; c += t * g; w += g; } return c / w;
//@ focus_blur|Focus Blur|Blur|medium||depth,spot
//# radius|Blur|0|100|30
//# cx|Focus X|0|1|0.5
//# cy|Focus Y|0|1|0.5
//# size|Focus size|0|1|0.25
//# feather|Feather|0.01|1|0.3
let d = length((uv - vec2f(cx, cy)) * asp()); return disc(uv, radius * k * smoothstep(size, size + feather, d));
//@ background_blur|Background Blur|Blur|medium||fill,vertical,social
//# radius|Blur|0|120|50
//# dim|Dim|0|1|0.35
//# zoom|Zoom|1|4|1.8
let c = s(uv); if (c.a > 0.999) { return c; } var b = vec4f(0.0);
for (var i = 0; i < 64; i++) { let a = f32(i) * 2.399963; let r = sqrt(f32(i) / 64.0); b += o(clamp((uv - 0.5) / zoom + 0.5, vec2f(0.0), vec2f(1.0)) + vec2f(cos(a), sin(a)) * r * rpx() * radius); }
let g = pre(un(b) * (1.0 - dim), step(0.01, b.a)); return c + g * (1.0 - c.a);
//@ tilt_shift|Tilt-Shift|Blur|medium||miniature,depth
//# radius|Blur|0|100|28
//# pos|Position|0|1|0.5
//# width|Focus width|0|1|0.18
//# angle|Angle|-90|90|0
let d = abs(dot((uv - vec2f(0.5, pos)) * asp(), dirv(angle + 90.0))); return disc(uv, radius * k * smoothstep(width * 0.5, width * 0.5 + 0.3, d));
//@ bokeh|Bokeh|Blur|heavy||lights,discs,dreamy
//# radius|Disc size|2|120|40
//# threshold|Threshold|0|1|0.7
//# amount|Amount|0|4|1.4
//# sides|Shape|choice:Round,Hexagon|0
var c = vec3f(0.0); let q = rpx() * radius;
for (var i = 0; i < 96; i++) { let a = f32(i) * 2.399963; var d = sqrt((f32(i) + 0.5) / 96.0); if (sides > 0.5) { let m = (a - floor(a / (PI / 3.0)) * (PI / 3.0)) - PI / 6.0; d *= 0.866 / cos(m); } let t = s(uv + vec2f(cos(a), sin(a)) * d * q).rgb; c += t * smoothstep(threshold, threshold + 0.15, luma(t)); }
let b = s(uv); return vec4f(b.rgb + c / 96.0 * amount * 4.0 * b.a, b.a);
//@ selective_blur|Selective Blur|Blur|heavy||skin,denoise,surface
//# radius|Radius|0|60|14
//# threshold|Edge threshold|0.01|1|0.12
let c0 = s(uv); var c = c0; var w = 1.0; let q = rpx() * radius;
for (var i = 1; i < 64; i++) { let a = f32(i) * 2.399963; let t = s(uv + vec2f(cos(a), sin(a)) * sqrt(f32(i) / 64.0) * q); let d = distance(t.rgb, c0.rgb) / threshold; let g = exp(-d * d); c += t * g; w += g; } return c / w;

//@ wave_warp|Wave Warp|Distortion|light|geo|wave,wobble
//# amount|Height|0|200|24
//# width|Width|10|1000|260
//# speed|Speed|-10|10|1
//# angle|Direction|-180|180|0
let d = dirv(angle); let x = dot(uv / rpx(), d) / width * TAU; return sm(uv + vec2f(-d.y, d.x) * sin(x + u.time * speed * 4.0) * amount * k * rpx());
//@ ripple|Ripple|Distortion|light|geo|water,rings
//# amount|Amount|0|100|18
//# freq|Rings|1|80|24
//# speed|Speed|-10|10|2
//# cx|Center X|0|1|0.5
//# cy|Center Y|0|1|0.5
let q = (uv - vec2f(cx, cy)) * asp(); let r = length(q); return sm(uv + q / max(r, 1e-3) * sin(r * freq * TAU - u.time * speed * 5.0) * amount * k * rpx() * exp(-r * 1.4));
//@ fisheye|Fisheye|Distortion|light|geo|lens,wide,skate
//# amount|Amount|0|2|0.8
//# zoom|Zoom|0.5|2|1.1
let q = (uv - 0.5) * 2.0 / zoom; let r2 = dot(q * asp(), q * asp()) / (1.0 + asp().x * asp().x); return sz(0.5 + q * (1.0 + amount * k * r2) * 0.5 / (1.0 + amount * k * 0.25));
//@ displacement|Displacement|Distortion|light|geo|noise,turbulent
//# amount|Amount|0|300|50
//# scale|Scale|1|40|6
//# speed|Speed|0|5|0.5
let q = uv * asp() * scale; let t = u.time * speed; return sm(uv + (vec2f(fbm(q + t), fbm(q + vec2f(31.0, 7.0) - t)) - 0.48) * 2.0 * amount * k * rpx());
//@ heat_distortion|Heat Distortion|Distortion|light|geo|haze,fire,air
//# amount|Amount|0|60|9
//# scale|Scale|2|80|26
//# speed|Rise speed|0|10|2.5
let q = uv * asp() * scale * vec2f(1.0, 0.45) + vec2f(0.0, u.time * speed); return sm(uv + (vec2f(noise(q), noise(q + 19.0)) - 0.5) * amount * k * 2.0 * rpx() * smoothstep(0.0, 0.5, uv.y));
//@ turbulence|Turbulence|Distortion|medium|geo|smoke,swirl,melt
//# amount|Amount|0|400|90
//# scale|Scale|1|20|3
//# speed|Speed|0|5|0.6
let q = uv * asp() * scale; return sm(uv + (vec2f(warp(q, u.time * speed * 3.0), warp(q + 9.7, u.time * speed * 3.0)) - 0.48) * 2.0 * amount * k * rpx());
//@ liquid|Liquid Distortion|Distortion|light|geo|water,fluid,flow
//# amount|Amount|0|200|46
//# scale|Scale|1|20|4
//# speed|Speed|0|5|1
var q = uv * asp() * scale; let t = u.time * speed; for (var i = 1; i < 6; i++) { let f = f32(i); q += vec2f(sin(q.y * f * 0.9 + t * 0.7 + f), cos(q.x * f * 0.8 - t * 0.6 + f * 2.0)) * 0.42 / f; }
return sm(uv + (q - uv * asp() * scale) * amount * k * rpx() * 0.8);
//@ bulge|Bulge|Distortion|light|geo|magnify,big
//# amount|Amount|0|1|0.5
//# size|Radius|0.05|1.5|0.45
//# cx|Center X|0|1|0.5
//# cy|Center Y|0|1|0.5
let ce = vec2f(cx, cy); let q = (uv - ce) * asp(); let r = length(q) / size; let m = select(1.0, mix(1.0, pow(max(r, 1e-3), amount * k), 1.0 - smoothstep(0.7, 1.0, r)), r < 1.0); return s(ce + (uv - ce) * m);
//@ pinch|Pinch|Distortion|light|geo|squeeze,suck
//# amount|Amount|0|1|0.4
//# size|Radius|0.05|1.5|0.5
//# cx|Center X|0|1|0.5
//# cy|Center Y|0|1|0.5
let ce = vec2f(cx, cy); let r = length((uv - ce) * asp()) / size; let m = 1.0 + amount * k * 2.0 * pow(1.0 - sat1(r), 2.0); return sm(ce + (uv - ce) * m);
//@ perspective|Perspective Distortion|Distortion|light|geo|3d,tilt
//# tilt_x|Tilt X|-80|80|0
//# tilt_y|Tilt Y|-80|80|30
//# zoom|Zoom|0.2|3|1
let ax = tilt_x * k * PI / 180.0; let ay = tilt_y * k * PI / 180.0; let q = (uv - 0.5) * asp() / zoom; let dir = vec3f(q, 1.6);
let nx = vec3f(cos(ay), 0.0, sin(ay)); let ny = vec3f(sin(ax) * sin(ay), cos(ax), -sin(ax) * cos(ay)); let nn = cross(nx, ny); let t = 1.6 * nn.z / dot(dir, nn);
let hit = dir * t - vec3f(0.0, 0.0, 1.6); if (t <= 0.0) { return vec4f(0.0); } return sz(vec2f(dot(hit, nx), dot(hit, ny)) / asp() + 0.5);
//@ lens_distortion|Camera Lens Distortion|Distortion|light|geo|barrel,pincushion
//# k1|Barrel / pincushion|-1|1|-0.25
//# k2|Edge|-1|1|0
//# zoom|Zoom|0.5|2|1
let q = (uv - 0.5) * asp() / zoom; let r2 = dot(q, q); return sz(0.5 + q * (1.0 + k * (k1 * r2 + k2 * r2 * r2)) / asp());

//@ glow|Glow|Lighting|heavy|passes=2|shine,soft,light
//# amount|Amount|0|4|1.1
//# radius|Radius|2|300|70
//# threshold|Threshold|0|1|0.55
//# color|Tint|color|#ffffff
//! Dreamy|amount=0.8,radius=160,threshold=0.2
//! Violet|color=#a855f7,amount=1.8
if (pass_i == 0) { var c = vec4f(0.0); for (var i = -20; i <= 20; i++) { let x = f32(i) / 20.0; let t = s(uv + vec2f(rpx().x * radius * x, 0.0)); c += t * smoothstep(threshold - 0.1, threshold + 0.2, luma(t.rgb)) * exp(-4.5 * x * x); } return c / 16.7; }
let g = blur1(uv, vec2f(0.0, rpx().y * radius)); let b = o(uv); let l = g.rgb * color * amount; return vec4f(1.0 - (1.0 - min(b.rgb, vec3f(1.0))) * (1.0 - min(l, vec3f(1.0))), max(b.a, sat1(luma(l) * 1.5)));
//@ bloom|Bloom|Lighting|heavy|passes=3|hdr,glow,cinematic
//# amount|Amount|0|4|0.9
//# radius|Radius|2|400|140
//# threshold|Threshold|0|1|0.65
if (pass_i == 0) { let t = disc(uv, radius * 0.12); return t * smoothstep(threshold - 0.05, 1.0, luma(t.rgb)); }
if (pass_i == 1) { return blur1(uv, vec2f(rpx().x * radius, 0.0)); }
let g = blur1(uv, vec2f(0.0, rpx().y * radius)); let b = o(uv); return vec4f(b.rgb + g.rgb * amount * 1.6 * (1.0 - 0.4 * b.rgb), max(b.a, g.a));
//@ lens_flare|Lens Flare|Lighting|medium||sun,optical,camera
//# x|X|0|1|0.72
//# y|Y|0|1|0.26
//# amount|Brightness|0|3|1
//# size|Size|0.2|3|1
//# color|Color|color|#ffd9a0
let c = s(uv); let l = (vec2f(x, y) - 0.5) * asp(); let q = (uv - 0.5) * asp(); let d = q - l; let r = length(d) / size; let an = atan2(d.y, d.x);
var f = color * (0.055 / (r + 0.03) * smoothstep(1.4, 0.0, r)) * (1.0 + 0.35 * noise(vec2f(an * 6.0, 1.0)) * smoothstep(0.6, 0.05, r)); f += color * exp(-pow((r - 0.22) * 34.0, 2.0)) * 0.16;
for (var i = 1; i < 7; i++) { let fi = f32(i); let g = q + l * (fi * 0.42 - 0.35); let sz2 = (0.03 + 0.055 * h11(fi * 3.7)) * size; f += hsv(vec3f(fract(fi * 0.17 + 0.05), 0.55, 1.0)) * smoothstep(sz2, sz2 * 0.82, length(g)) * 0.075; }
f += color * exp(-abs(d.y) * 140.0) * exp(-abs(d.x) * 2.0) * 0.4; return vec4f(c.rgb + f * amount, max(c.a, sat1(luma(f * amount))));
//@ light_leaks|Light Leaks|Lighting|light||film,warm,organic
//# amount|Amount|0|2|0.8
//# speed|Speed|0|4|0.6
//# color|Color A|color|#ff7a2f
//# color2|Color B|color|#ff2f6d
let q = uv * asp(); let t = u.time * speed; let e = smoothstep(0.55, 0.0, min(uv.x, 1.0 - uv.x) + 0.25 * noise(vec2f(uv.y * 2.0, t)));
let n = smoothstep(0.35, 0.85, fbm(q * 1.1 + vec2f(t * 0.4, -t * 0.2))) * (0.35 + e); let c = s(uv); let l = mix(color, color2, noise(q * 1.6 - t)) * n * amount;
return vec4f(1.0 - (1.0 - min(c.rgb, vec3f(1.0))) * (1.0 - min(l, vec3f(1.0))) , c.a);
//@ light_rays|Light Rays|Lighting|medium||beams,shine
//# amount|Amount|0|3|0.8
//# x|Source X|-0.5|1.5|0.5
//# y|Source Y|-0.5|1.5|-0.1
//# density|Ray density|2|60|18
//# color|Color|color|#fff1cc
let d = (uv - vec2f(x, y)) * asp(); let a = atan2(d.x, d.y); let n = noise(vec2f(a * density, u.time * 0.4)) * noise(vec2f(a * density * 2.3 + 7.0, -u.time * 0.6)); let c = s(uv);
return vec4f(c.rgb + color * n * 2.2 * amount * exp(-length(d) * 1.1) * c.a, c.a);
//@ god_rays|God Rays|Lighting|heavy||volumetric,shafts,sun
//# amount|Amount|0|3|1
//# x|Source X|-0.5|1.5|0.5
//# y|Source Y|-0.5|1.5|0.2
//# threshold|Threshold|0|1|0.6
//# length_|Length|0|1|0.8
let p0 = vec2f(x, y); var c = vec3f(0.0); var w = 1.0; let j = h21(uv * u.res); for (var i = 0; i < 48; i++) { let t = s(mix(uv, p0, (f32(i) + j) / 48.0 * length_)).rgb; c += t * smoothstep(threshold, threshold + 0.2, luma(t)) * w; w *= 0.965; }
let b = s(uv); return vec4f(b.rgb + c / 24.0 * amount * b.a, b.a);
//@ neon_glow|Neon Glow|Lighting|heavy|passes=3|edges,cyber,tron
//# amount|Amount|0|6|2.4
//# radius|Radius|1|100|26
//# color|Color|color|#c026ff
//# color2|Second color|color|#22d3ee
//# dim|Dim footage|0|1|0.6
if (pass_i == 0) { let e = rpx() * 1.6; let gx = luma(s(uv + vec2f(e.x, 0.0)).rgb) - luma(s(uv - vec2f(e.x, 0.0)).rgb); let gy = luma(s(uv + vec2f(0.0, e.y)).rgb) - luma(s(uv - vec2f(0.0, e.y)).rgb); let m = smoothstep(0.06, 0.4, length(vec2f(gx, gy)) * 2.0); return vec4f(mix(color, color2, uv.y) * m, m); }
if (pass_i == 1) { return max(blur1(uv, vec2f(rpx().x * radius, 0.0)) * 1.6, s(uv) * 0.5); }
let g = blur1(uv, vec2f(0.0, rpx().y * radius)); let b = o(uv); return vec4f(b.rgb * (1.0 - dim) + (g.rgb + s(uv).rgb * 0.7) * amount, max(b.a, sat1(g.a * amount)));
//@ anamorphic_flare|Anamorphic Flare|Lighting|medium||streak,cinema,scifi
//# amount|Amount|0|4|1.2
//# threshold|Threshold|0|1|0.75
//# length_|Length|20|1500|700
//# color|Color|color|#4aa8ff
var c = vec3f(0.0); for (var i = -40; i <= 40; i++) { let x = f32(i) / 40.0; let t = s(uv + vec2f(x * abs(x) * length_ * rpx().x, 0.0)).rgb; c += smoothstep(threshold, 1.0, luma(t)) * exp(-3.0 * abs(x)); }
let b = s(uv); return vec4f(b.rgb + color * c / 14.0 * amount * b.a, b.a);
//@ light_sweep|Light Sweep|Lighting|light||shine,logo,gloss
//# speed|Speed|0.05|4|0.6
//# width|Width|0.01|1|0.12
//# angle|Angle|-90|90|25
//# amount|Amount|0|3|0.9
//# color|Color|color|#ffffff
let d = dot((uv - 0.5) * asp(), dirv(angle)); let x = (fract(u.time * speed) * 2.0 - 1.0) * (asp().x * 0.6 + width); let g = exp(-pow((d - x) / width * 1.8, 2.0)); let c = s(uv); return vec4f(c.rgb + color * g * amount * c.a * (0.35 + luma(c.rgb)), c.a);
//@ flash|Flash|Lighting|light||strobe,beat,white
//# amount|Amount|0|1|1
//# decay|Decay|0.02|2|0.25
//# interval|Repeat every (0 = once)|0|4|0
//# color|Color|color|#ffffff
var t = u.time; if (interval > 0.01) { t = fract(t / interval) * interval; } let c = s(uv); return vec4f(mix(c.rgb, color * c.a, amount * exp(-t / decay * 3.0)), c.a);
//@ flicker|Flicker|Lighting|light||lamp,old,horror
//# amount|Amount|0|1|0.4
//# speed|Speed|1|40|14
let n = noise(vec2f(u.time * speed, 3.0)) * 0.7 + 0.3 * h11(floor(u.time * speed * 2.0)); let c = s(uv); return vec4f(c.rgb * (1.0 - amount * n), c.a);
//@ volumetric_light|Volumetric Light|Lighting|medium||fog,spotlight,stage
//# amount|Amount|0|3|0.9
//# x|Source X|0|1|0.5
//# angle|Angle|-80|80|0
//# spread|Spread|2|80|24
//# color|Color|color|#9d7bff
let d = (uv - vec2f(x, -0.08)) * asp(); let a = atan2(d.x, d.y) * 180.0 / PI - angle; let r = length(d); let cone = smoothstep(spread, spread * 0.25, abs(a)) * exp(-r * 1.3); let f = 0.45 + 0.9 * fbm(uv * asp() * 3.0 + vec2f(u.time * 0.1, -u.time * 0.06)); let c = s(uv);
return vec4f(c.rgb + color * cone * f * amount, max(c.a, sat1(cone * f * amount)));
