//! Timeline mixer. Playback and export call the same `Mixer::mix`, block by block.
pub mod dsp;
use crate::ease::eval_keys;
use crate::media::{Pcm, PcmStore, PCM_RATE};
use crate::model::*;
use crate::time::{from_samples, from_secs, secs, to_samples, Ticks, TPS};
use dsp::{db, Proc, S};
use std::collections::HashMap;
use std::sync::Arc;

struct Stretch {
    prev_src: f64,
    grain: i64,
    /// Source start (48 kHz samples) of the current and previous grain.
    starts: [f64; 2],
}
struct Voice {
    next: i64,
    chain: Vec<Proc>,
    stretch: Option<Stretch>,
    seen: u64,
}
#[derive(Default)]
pub struct Mixer {
    voices: HashMap<String, Voice>,
    master: Vec<Proc>,
    duck_env: f32,
    clock: u64,
    /// Peak per track id for meters, from the last block.
    pub peaks: HashMap<String, f32>,
    pub loading: bool,
}
const STEP: usize = 64;
const GRAIN: usize = 1920; // 40 ms at 48 kHz
const HOP: usize = GRAIN / 2;

fn build(chain: &[AudioFx], rate: u32) -> Vec<Proc> {
    chain.iter().filter(|a| a.enabled).filter_map(|a| Proc::new(a, rate)).collect()
}
/// Keep processor state when only parameters changed.
fn sync(have: &mut Vec<Proc>, want: &[AudioFx], rate: u32) {
    let on: Vec<&AudioFx> = want.iter().filter(|a| a.enabled).collect();
    if have.len() == on.len() && have.iter().zip(&on).all(|(h, w)| h.kind == w.kind) {
        have.iter_mut().zip(on).for_each(|(h, w)| h.set(&w.params));
    } else {
        *have = build(want, rate);
    }
}

fn read(pcm: &[S], pos: f64) -> S {
    if pos < 0.0 {
        return [0.0; 2];
    }
    let i = pos as usize;
    let f = pos.fract() as f32;
    let g = |i: usize| pcm.get(i).copied().unwrap_or([0.0; 2]);
    let (b, c) = (g(i), g(i + 1));
    if f == 0.0 {
        return b;
    }
    let (a, d) = (if i > 0 { g(i - 1) } else { b }, g(i + 2));
    // Catmull-Rom
    std::array::from_fn(|k| b[k] + 0.5 * f * (c[k] - a[k] + f * (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k] + f * (3.0 * (b[k] - c[k]) + d[k] - a[k]))))
}

impl Mixer {
    pub fn reset(&mut self) {
        *self = Mixer::default();
    }
    /// Fill `out` with the mix starting at project sample `start`. When `wait` is false, audio
    /// that is still being decoded plays as silence instead of blocking.
    pub fn mix(&mut self, p: &Project, scope: Option<&str>, start: i64, out: &mut [S], store: &Arc<PcmStore>, wait: bool) {
        self.clock += 1;
        self.peaks.clear();
        self.loading = false;
        out.fill([0.0; 2]);
        let tracks = scope.and_then(|s| p.sequence(s)).map_or(&p.tracks, |s| &s.tracks);
        self.tracks(p, tracks, "", start, out, store, wait, 0);
        if scope.is_none() {
            sync(&mut self.master, &p.master_chain, p.settings.sample_rate);
            let g = db(p.master_volume as f32);
            out.iter_mut().for_each(|s| *s = [s[0] * g, s[1] * g]);
            self.master.iter_mut().for_each(|m| m.run(out));
        }
        let c = self.clock;
        self.voices.retain(|_, v| v.seen == c);
    }

    #[allow(clippy::too_many_arguments)]
    fn tracks(&mut self, p: &Project, tracks: &[Track], path: &str, start: i64, out: &mut [S], store: &Arc<PcmStore>, wait: bool, depth: u32) {
        if depth > 8 {
            return;
        }
        let rate = p.settings.sample_rate;
        let solo = tracks.iter().any(|t| t.solo);
        let (t0, t1) = (from_samples(start, rate), from_samples(start + out.len() as i64, rate));
        let mut ducked: Vec<(Vec<S>, f32)> = vec![];
        let mut tmp = vec![[0.0f32; 2]; out.len()];
        for tr in tracks {
            if tr.muted || (solo && !tr.solo) {
                continue;
            }
            let tg = db(tr.volume as f32);
            let mut peak = 0f32;
            for (ci, c) in tr.clips.iter().enumerate() {
                if c.start >= t1 {
                    break;
                }
                if c.audio.muted || c.freeze {
                    continue;
                }
                // A crossfading transition keeps the outgoing clip sounding past its cut.
                let cross = tr.clips.get(ci + 1).filter(|n| n.start == c.end()).and_then(|n| n.transition_in.as_ref()).map_or(0, |t| t.duration);
                let tail = c.audio.chain.iter().filter(|a| a.enabled).filter_map(|a| Proc::new(a, 8000)).map(|x| x.tail()).fold(0.0, f32::max);
                if c.end() + cross.max(from_secs(tail as f64)) <= t0 {
                    continue;
                }
                let lead = c.transition_in.as_ref().filter(|_| ci > 0 && tr.clips[ci - 1].end() == c.start).map_or(0, |t| t.duration);
                tmp.fill([0.0; 2]);
                if !self.clip(p, c, path, start, &mut tmp, store, wait, depth, cross, lead) {
                    continue;
                }
                for s in tmp.iter_mut() {
                    *s = [s[0] * tg, s[1] * tg];
                    peak = peak.max(s[0].abs()).max(s[1].abs());
                }
                if c.audio.duck < 0.0 {
                    ducked.push((tmp.clone(), c.audio.duck as f32));
                } else {
                    out.iter_mut().zip(&tmp).for_each(|(o, s)| *o = [o[0] + s[0], o[1] + s[1]]);
                }
            }
            if depth == 0 {
                self.peaks.insert(tr.id.clone(), peak);
            }
        }
        if ducked.is_empty() {
            return;
        }
        let (at, re) = (1.0 - (-1.0 / (0.015 * rate as f32)).exp(), 1.0 - (-1.0 / (0.35 * rate as f32)).exp());
        for (i, o) in out.iter_mut().enumerate() {
            let on = (o[0].abs().max(o[1].abs()) / 0.02).min(1.0);
            self.duck_env += (on - self.duck_env) * if on > self.duck_env { at } else { re };
            for (b, d) in &ducked {
                let g = db(d * self.duck_env);
                *o = [o[0] + b[i][0] * g, o[1] + b[i][1] * g];
            }
        }
    }

    /// Render one clip. Returns false when it contributes nothing.
    #[allow(clippy::too_many_arguments)]
    fn clip(&mut self, p: &Project, c: &Clip, path: &str, start: i64, buf: &mut [S], store: &Arc<PcmStore>, wait: bool, depth: u32, cross: Ticks, lead: Ticks) -> bool {
        let rate = p.settings.sample_rate;
        enum Src {
            Pcm(Arc<Pcm>),
            Seq(String),
        }
        let src = match &c.content {
            Content::Media { media_id } => {
                let Some(m) = p.media(media_id).filter(|m| m.has_audio) else { return false };
                match store.ready(m) {
                    Some(x) => Src::Pcm(x),
                    None if wait => match store.load(m) {
                        Ok(x) => Src::Pcm(x),
                        Err(e) => {
                            log::warn!("{e:#}");
                            return false;
                        }
                    },
                    None => {
                        self.loading = true;
                        let (s, m) = (store.clone(), m.clone());
                        std::thread::spawn(move || s.load(&m).map(|_| ()));
                        return false;
                    }
                }
            }
            Content::Sequence { sequence_id } => Src::Seq(sequence_id.clone()),
            _ => return false,
        };
        let key = format!("{path}/{}", c.id);
        let c0 = to_samples(c.start, rate);
        let c1 = to_samples(c.end(), rate);
        let v = self.voices.remove(&key).filter(|v| (v.next - start).abs() <= 4);
        let fresh = v.is_none();
        let mut v = v.unwrap_or_else(|| Voice { next: start, chain: build(&c.audio.chain, rate), stretch: None, seen: 0 });
        sync(&mut v.chain, &c.audio.chain, rate);
        let lat: usize = v.chain.iter().map(|x| x.latency()).sum();
        let sound_end = c1 + to_samples(cross, rate);
        let fill = |s: &mut Self, v: &mut Voice, at: i64, b: &mut [S]| {
            // `at` can precede the clip or run past it; both are silence.
            let a = (c0 - at).clamp(0, b.len() as i64) as usize;
            let e = (sound_end - at).clamp(a as i64, b.len() as i64) as usize;
            b[..a].fill([0.0; 2]);
            b[e..].fill([0.0; 2]);
            if e > a {
                match &src {
                    Src::Pcm(x) => source(c, x.samples(), at + a as i64, rate, &mut b[a..e], &mut v.stretch),
                    Src::Seq(id) => s.sequence(p, c, id, &key, at + a as i64, &mut b[a..e], store, wait, depth),
                }
            }
        };
        if fresh && lat > 0 {
            let mut warm = vec![[0.0; 2]; lat];
            fill(self, &mut v, start, &mut warm);
            v.chain.iter_mut().for_each(|x| x.run(&mut warm));
        }
        fill(self, &mut v, start + lat as i64, buf);
        v.chain.iter_mut().for_each(|x| x.run(buf));
        v.next = start + buf.len() as i64;
        v.seen = self.clock;
        self.voices.insert(key, v);

        let (kv, kp) = (c.keyframes.get("volume"), c.keyframes.get("pan"));
        let (fi, fo) = (c.audio.fade_in.max(lead), c.audio.fade_out);
        for (bi, block) in buf.chunks_mut(STEP).enumerate() {
            let at = |i: usize| from_samples(start + (bi * STEP + i) as i64, rate) - c.start;
            let env = |t: Ticks| -> (f32, f32) {
                let mut g = db(kv.map_or(c.audio.volume, |k| eval_keys(k, t)) as f32);
                if fi > 0 && t < fi {
                    g *= ((t as f64 / fi as f64).clamp(0.0, 1.0) as f32 * std::f32::consts::FRAC_PI_2).sin();
                }
                if cross > 0 && t > c.duration {
                    g *= ((1.0 - (t - c.duration) as f64 / cross as f64).clamp(0.0, 1.0) as f32 * std::f32::consts::FRAC_PI_2).sin();
                } else if fo > 0 && t > c.duration - fo {
                    g *= (((c.duration - t) as f64 / fo as f64).clamp(0.0, 1.0) as f32 * std::f32::consts::FRAC_PI_2).sin();
                }
                (g, kp.map_or(c.audio.pan, |k| eval_keys(k, t)).clamp(-1.0, 1.0) as f32)
            };
            let (a, b) = (env(at(0)), env(at(STEP)));
            for (i, s) in block.iter_mut().enumerate() {
                let f = i as f32 / STEP as f32;
                let (g, pan) = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
                *s = [s[0] * g * (1.0 - pan).min(1.0), s[1] * g * (1.0 + pan).min(1.0)];
            }
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn sequence(&mut self, p: &Project, c: &Clip, id: &str, key: &str, at: i64, out: &mut [S], store: &Arc<PcmStore>, wait: bool, depth: u32) {
        let Some(s) = p.sequence(id) else { return };
        let rate = p.settings.sample_rate;
        let pos = |n: i64| secs(c.source_time(from_samples(n, rate))) * rate as f64;
        let plain = c.speed == 1.0 && c.speed_ramp.is_empty() && !c.reverse;
        if plain {
            let a = at - to_samples(c.start, rate) + to_samples(c.source_in, rate);
            return self.tracks(p, &s.tracks, key, a, out, store, wait, depth + 1);
        }
        let (a, b) = (pos(at), pos(at + out.len() as i64));
        let (lo, hi) = (a.min(b).floor() as i64, a.max(b).ceil() as i64 + 2);
        let mut inner = vec![[0.0; 2]; (hi - lo).clamp(1, 48000 * 60) as usize];
        self.tracks(p, &s.tracks, key, lo, &mut inner, store, wait, depth + 1);
        let n = out.len() as f64;
        for (i, o) in out.iter_mut().enumerate() {
            *o = read(&inner, a + (b - a) * i as f64 / n - lo as f64);
        }
    }
}

/// Read clip audio at its (possibly ramped or reversed) speed.
fn source(c: &Clip, pcm: &[S], at: i64, rate: u32, out: &mut [S], st: &mut Option<Stretch>) {
    let pos = |n: f64| -> f64 {
        let t = c.start + (n * TPS as f64 / rate as f64) as Ticks;
        c.source_time(t) as f64 / TPS as f64 * PCM_RATE as f64
    };
    let plain = c.speed == 1.0 && c.speed_ramp.is_empty();
    let base = at - to_samples(c.start, rate);
    if plain && !c.reverse && rate == PCM_RATE {
        // Straight copy: sample-exact.
        let off = base + to_samples(c.source_in, PCM_RATE);
        for (i, o) in out.iter_mut().enumerate() {
            *o = usize::try_from(off + i as i64).ok().and_then(|i| pcm.get(i)).copied().unwrap_or([0.0; 2]);
        }
        return;
    }
    if plain || !c.audio.keep_pitch {
        for (bi, b) in out.chunks_mut(STEP).enumerate() {
            let n = (base + (bi * STEP) as i64) as f64;
            let (x, y) = (pos(n), pos(n + STEP as f64));
            for (i, o) in b.iter_mut().enumerate() {
                *o = read(pcm, x + (y - x) * i as f64 / STEP as f64);
            }
        }
        return;
    }
    // Overlap-add with a short search so successive grains line up in phase (WSOLA).
    let dir = if c.reverse { -1.0 } else { 1.0 };
    let k = PCM_RATE as f64 / rate as f64;
    let hop = HOP as f64 / k;
    for (i, o) in out.iter_mut().enumerate() {
        let n = (base + i as i64) as f64;
        let g = (n / hop).floor() as i64;
        let s = st.get_or_insert_with(|| {
            let a = pos((g - 1) as f64 * hop);
            Stretch { prev_src: a, grain: g - 1, starts: [a, a] }
        });
        while s.grain < g {
            s.grain += 1;
            let want = pos(s.grain as f64 * hop);
            // Where the previous grain would naturally continue.
            let cont = s.starts[1] + dir * HOP as f64;
            let mut best = (f32::MIN, want);
            if s.prev_src != want {
                let mut d = -480.0;
                while d <= 480.0 {
                    let (mut dot, mut ea, mut eb) = (0f32, 1e-9f32, 1e-9f32);
                    let mut j = 0.0;
                    while j < HOP as f64 {
                        let (a, b) = (read(pcm, (cont + dir * j).floor()), read(pcm, (want + d + dir * j).floor()));
                        let (a, b) = (a[0] + a[1], b[0] + b[1]);
                        dot += a * b;
                        ea += a * a;
                        eb += b * b;
                        j += 16.0;
                    }
                    let score = dot / (ea * eb).sqrt();
                    if score > best.0 {
                        best = (score, want + d);
                    }
                    d += 12.0;
                }
            }
            s.starts = [s.starts[1], best.1];
            s.prev_src = want;
        }
        let x = (n - g as f64 * hop) * k;
        let w = (0.5 - 0.5 * (std::f64::consts::PI * x / HOP as f64).cos()) as f32;
        let (a, b) = (read(pcm, s.starts[0] + dir * (x + HOP as f64)), read(pcm, s.starts[1] + dir * x));
        *o = [a[0] * (1.0 - w) + b[0] * w, a[1] * (1.0 - w) + b[1] * w];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sine(f: f64, n: usize) -> Vec<S> {
        (0..n).map(|i| [(std::f64::consts::TAU * f * i as f64 / 48000.0).sin() as f32 * 0.5; 2]).collect()
    }
    fn freq(b: &[S]) -> f64 {
        b.windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count() as f64 * 48000.0 / b.len() as f64
    }
    fn clip(speed: f64) -> Clip {
        let mut c = Clip::new(Content::Media { media_id: "m".into() }, "", 0, TPS * 2);
        c.speed = speed;
        c
    }
    #[test]
    fn stretch_keeps_pitch_and_resample_does_not() {
        let pcm = sine(440.0, 48000 * 6);
        for sp in [0.5, 1.5, 2.0] {
            let mut out = vec![[0.0; 2]; 48000];
            source(&clip(sp), &pcm, 4800, 48000, &mut out, &mut None);
            assert!((freq(&out) / 440.0 - 1.0).abs() < 0.02, "{sp}: {}", freq(&out));
            let mut c = clip(sp);
            c.audio.keep_pitch = false;
            source(&c, &pcm, 4800, 48000, &mut out, &mut None);
            assert!((freq(&out) / (440.0 * sp) - 1.0).abs() < 0.02, "{sp}: {}", freq(&out));
        }
    }
    #[test]
    fn blocks_join_exactly() {
        let pcm = sine(300.0, 48000 * 4);
        for (sp, rev) in [(1.0, false), (1.0, true), (1.7, false), (0.6, true)] {
            let mut c = clip(sp);
            c.reverse = rev;
            let mut whole = vec![[0.0; 2]; 24000];
            source(&c, &pcm, 0, 48000, &mut whole, &mut None);
            let mut st = None;
            let mut parts = vec![[0.0; 2]; 24000];
            for (i, b) in parts.chunks_mut(1024).enumerate() {
                source(&c, &pcm, i as i64 * 1024, 48000, b, &mut st);
            }
            assert!(whole.iter().zip(&parts).all(|(a, b)| (a[0] - b[0]).abs() < 1e-3), "{sp} {rev}");
        }
    }
}
