//! Audio processors used in clip and master chains.
use crate::model::AudioFx;
use anyhow::{anyhow, ensure, Result};
use rustfft::{num_complex::Complex, Fft, FftPlanner};
use serde::Serialize;
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub type S = [f32; 2];

#[derive(Serialize, Clone)]
pub struct Knob {
    pub id: &'static str,
    pub name: &'static str,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub unit: &'static str,
}
#[derive(Serialize, Clone)]
pub struct AudioDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub knobs: Vec<Knob>,
    pub presets: Vec<(&'static str, Vec<(&'static str, f64)>)>,
}
type K = (&'static str, &'static str, f64, f64, f64, &'static str);
fn def(id: &'static str, name: &'static str, category: &'static str, k: &[K], presets: &[(&'static str, &[(&'static str, f64)])]) -> AudioDef {
    AudioDef { id, name, category, knobs: k.iter().map(|k| Knob { id: k.0, name: k.1, min: k.2, max: k.3, default: k.4, unit: k.5 }).collect(), presets: presets.iter().map(|p| (p.0, p.1.to_vec())).collect() }
}

pub fn list() -> &'static [AudioDef] {
    static L: std::sync::OnceLock<Vec<AudioDef>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        vec![
            def("gain", "Gain", "Level", &[("db", "Gain", -36.0, 36.0, 0.0, "dB")], &[]),
            def("eq", "Equalizer", "Tone", &[("low", "Low", -18.0, 18.0, 0.0, "dB"), ("low_freq", "Low freq", 40.0, 500.0, 120.0, "Hz"), ("mid", "Mid", -18.0, 18.0, 0.0, "dB"), ("mid_freq", "Mid freq", 200.0, 6000.0, 1000.0, "Hz"), ("mid_q", "Mid width", 0.2, 8.0, 0.9, "Q"), ("high", "High", -18.0, 18.0, 0.0, "dB"), ("high_freq", "High freq", 2000.0, 14000.0, 6500.0, "Hz"), ("low_cut", "Low cut", 0.0, 400.0, 0.0, "Hz"), ("high_cut", "High cut", 1000.0, 20000.0, 20000.0, "Hz")],
                &[("Voice clarity", &[("low_cut", 90.0), ("mid", 2.5), ("mid_freq", 2800.0), ("high", 2.0)]), ("Warm", &[("low", 3.0), ("high", -2.5)]), ("Bright", &[("high", 5.0), ("low", -1.0)]), ("Telephone", &[("low_cut", 380.0), ("high_cut", 3200.0), ("mid", 6.0), ("mid_freq", 1500.0)])]),
            def("compressor", "Compressor", "Dynamics", &[("threshold", "Threshold", -60.0, 0.0, -20.0, "dB"), ("ratio", "Ratio", 1.0, 20.0, 4.0, ":1"), ("attack", "Attack", 0.1, 200.0, 8.0, "ms"), ("release", "Release", 10.0, 2000.0, 140.0, "ms"), ("knee", "Knee", 0.0, 24.0, 6.0, "dB"), ("makeup", "Makeup", 0.0, 24.0, 4.0, "dB")],
                &[("Vocal", &[("threshold", -22.0), ("ratio", 3.5), ("attack", 6.0)]), ("Punchy", &[("threshold", -18.0), ("ratio", 5.0), ("attack", 28.0), ("release", 90.0)]), ("Glue", &[("threshold", -14.0), ("ratio", 2.0), ("attack", 30.0), ("release", 300.0), ("makeup", 2.0)])]),
            def("limiter", "Limiter", "Dynamics", &[("ceiling", "Ceiling", -12.0, 0.0, -1.0, "dB"), ("drive", "Drive", 0.0, 18.0, 0.0, "dB"), ("release", "Release", 10.0, 1000.0, 120.0, "ms")], &[("Loud", &[("drive", 6.0)])]),
            def("reverb", "Reverb", "Space", &[("size", "Size", 0.0, 1.0, 0.6, ""), ("damp", "Damping", 0.0, 1.0, 0.4, ""), ("mix", "Mix", 0.0, 1.0, 0.25, ""), ("predelay", "Pre-delay", 0.0, 200.0, 12.0, "ms")], &[("Room", &[("size", 0.3), ("mix", 0.18)]), ("Hall", &[("size", 0.8), ("mix", 0.32), ("predelay", 28.0)]), ("Cathedral", &[("size", 0.95), ("damp", 0.2), ("mix", 0.45), ("predelay", 45.0)])]),
            def("echo", "Echo", "Space", &[("time", "Time", 20.0, 2000.0, 375.0, "ms"), ("feedback", "Feedback", 0.0, 0.95, 0.4, ""), ("mix", "Mix", 0.0, 1.0, 0.3, ""), ("tone", "Tone", 500.0, 16000.0, 5000.0, "Hz")], &[("Slapback", &[("time", 110.0), ("feedback", 0.1)]), ("Long tail", &[("time", 520.0), ("feedback", 0.65)])]),
            def("delay", "Stereo Delay", "Space", &[("left", "Left", 0.0, 1000.0, 250.0, "ms"), ("right", "Right", 0.0, 1000.0, 375.0, "ms"), ("feedback", "Feedback", 0.0, 0.9, 0.3, ""), ("mix", "Mix", 0.0, 1.0, 0.3, "")], &[("Widen", &[("left", 0.0), ("right", 18.0), ("feedback", 0.0), ("mix", 0.5)])]),
            def("distortion", "Distortion", "Color", &[("drive", "Drive", 0.0, 48.0, 14.0, "dB"), ("tone", "Tone", 500.0, 16000.0, 7000.0, "Hz"), ("mix", "Mix", 0.0, 1.0, 0.6, ""), ("bits", "Bit depth", 2.0, 16.0, 16.0, "bit")], &[("Warm drive", &[("drive", 8.0), ("mix", 0.5)]), ("Lo-fi", &[("bits", 6.0), ("drive", 4.0), ("tone", 3500.0), ("mix", 1.0)])]),
            def("pitch", "Pitch Shift", "Pitch", &[("semitones", "Semitones", -24.0, 24.0, 0.0, "st"), ("cents", "Fine", -100.0, 100.0, 0.0, "ct"), ("mix", "Mix", 0.0, 1.0, 1.0, "")], &[("Deep", &[("semitones", -5.0)]), ("Chipmunk", &[("semitones", 9.0)]), ("Octave under", &[("semitones", -12.0), ("mix", 0.5)])]),
            def("bass_boost", "Bass Boost", "Tone", &[("amount", "Amount", 0.0, 18.0, 7.0, "dB"), ("freq", "Frequency", 40.0, 250.0, 90.0, "Hz")], &[("Sub", &[("freq", 60.0), ("amount", 9.0)])]),
            def("width", "Stereo Width", "Space", &[("width", "Width", 0.0, 2.0, 1.4, "")], &[("Mono", &[("width", 0.0)])]),
            def("noise_reduction", "Noise Reduction", "Repair", &[("amount", "Reduction", 0.0, 40.0, 16.0, "dB"), ("sensitivity", "Sensitivity", 1.0, 8.0, 2.6, "")], &[("Strong", &[("amount", 30.0), ("sensitivity", 4.0)])]),
            def("voice", "Voice Effect", "Voice", &[("kind", "Type (0 robot, 1 radio, 2 megaphone, 3 whisper, 4 monster)", 0.0, 4.0, 0.0, ""), ("mix", "Mix", 0.0, 1.0, 1.0, "")], &[("Robot", &[("kind", 0.0)]), ("Radio", &[("kind", 1.0)]), ("Megaphone", &[("kind", 2.0)]), ("Whisper", &[("kind", 3.0)]), ("Monster", &[("kind", 4.0)])]),
        ]
    })
}
pub fn check(a: &mut AudioFx) -> Result<()> {
    let d = list().iter().find(|d| d.id == a.kind).ok_or_else(|| anyhow!("audio effect '{}' does not exist", a.kind))?;
    if a.id.is_empty() {
        a.id = crate::model::new_id();
    }
    for (k, v) in a.params.iter_mut() {
        let n = d.knobs.iter().find(|x| x.id == k).ok_or_else(|| anyhow!("{} has no parameter '{k}'", d.name))?;
        ensure!(v.is_finite(), "'{k}' must be a number");
        *v = v.clamp(n.min, n.max);
    }
    Ok(())
}

pub fn db(v: f32) -> f32 {
    10f32.powf(v / 20.0)
}

#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [[f32; 2]; 2],
}
impl Biquad {
    fn set(&mut self, b: [f32; 3], a: [f32; 3]) {
        self.b = b.map(|x| x / a[0]);
        self.a = [a[1] / a[0], a[2] / a[0]];
    }
    fn w(rate: f32, f: f32, q: f32) -> (f32, f32) {
        let w = TAU * (f / rate).min(0.49);
        (w.cos(), w.sin() / (2.0 * q))
    }
    pub fn lowpass(&mut self, rate: f32, f: f32, q: f32) {
        let (c, al) = Self::w(rate, f, q);
        self.set([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]);
    }
    pub fn highpass(&mut self, rate: f32, f: f32, q: f32) {
        let (c, al) = Self::w(rate, f, q);
        self.set([(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]);
    }
    pub fn peak(&mut self, rate: f32, f: f32, q: f32, g: f32) {
        let (c, al) = Self::w(rate, f, q);
        let a = 10f32.powf(g / 40.0);
        self.set([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a]);
    }
    pub fn shelf(&mut self, rate: f32, f: f32, g: f32, high: bool) {
        let (c, al) = Self::w(rate, f, 0.707);
        let a = 10f32.powf(g / 40.0);
        let (k, s) = (2.0 * a.sqrt() * al, if high { -1.0 } else { 1.0 });
        self.set(
            [a * ((a + 1.0) - s * (a - 1.0) * c + k), s * 2.0 * a * ((a - 1.0) - s * (a + 1.0) * c), a * ((a + 1.0) - s * (a - 1.0) * c - k)],
            [(a + 1.0) + s * (a - 1.0) * c + k, -s * 2.0 * ((a - 1.0) + s * (a + 1.0) * c), (a + 1.0) + s * (a - 1.0) * c - k],
        );
    }
    #[inline]
    pub fn run(&mut self, s: S) -> S {
        let mut o = [0.0; 2];
        for c in 0..2 {
            let y = self.b[0] * s[c] + self.z[c][0];
            self.z[c][0] = self.b[1] * s[c] - self.a[0] * y + self.z[c][1];
            self.z[c][1] = self.b[2] * s[c] - self.a[1] * y;
            o[c] = y;
        }
        o
    }
}

struct Line {
    buf: Vec<S>,
    pos: usize,
}
impl Line {
    fn new(n: usize) -> Self {
        Line { buf: vec![[0.0; 2]; n.max(2)], pos: 0 }
    }
    fn push(&mut self, s: S) {
        self.pos = (self.pos + 1) % self.buf.len();
        self.buf[self.pos] = s;
    }
    fn at(&self, d: f32) -> S {
        let n = self.buf.len();
        let d = d.clamp(0.0, (n - 2) as f32);
        let (i, f) = (d as usize, d.fract());
        let (a, b) = (self.buf[(self.pos + n - i) % n], self.buf[(self.pos + n - i - 1) % n]);
        [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
    }
}

/// Two crossfading taps sweeping through a short delay line.
struct Shifter {
    line: Line,
    ph: f32,
    win: f32,
}
impl Shifter {
    fn new(rate: f32) -> Self {
        let win = rate * 0.06;
        Shifter { line: Line::new(win as usize + 8), ph: 0.0, win }
    }
    fn run(&mut self, s: S, ratio: f32) -> S {
        self.line.push(s);
        self.ph = (self.ph + (1.0 - ratio) / self.win).rem_euclid(1.0);
        let p2 = (self.ph + 0.5).fract();
        let (a, b) = (self.line.at(self.ph * self.win), self.line.at(p2 * self.win));
        let g = (PI * self.ph).sin().powi(2);
        [a[0] * g + b[0] * (1.0 - g), a[1] * g + b[1] * (1.0 - g)]
    }
}

struct Comb {
    buf: Vec<f32>,
    i: usize,
    lp: f32,
}
struct Reverb {
    combs: [Vec<Comb>; 2],
    aps: [Vec<Comb>; 2],
    pre: Line,
}
impl Reverb {
    fn new(rate: f32) -> Self {
        let k = rate / 44100.0;
        let mk = |v: &[usize], sp: usize| -> Vec<Comb> { v.iter().map(|n| Comb { buf: vec![0.0; ((n + sp) as f32 * k) as usize], i: 0, lp: 0.0 }).collect() };
        let c = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        let a = [556, 441, 341, 225];
        Reverb { combs: [mk(&c, 0), mk(&c, 23)], aps: [mk(&a, 0), mk(&a, 23)], pre: Line::new((rate * 0.21) as usize) }
    }
    fn run(&mut self, s: S, size: f32, damp: f32, pre: f32) -> S {
        self.pre.push(s);
        let p = self.pre.at(pre);
        let x = (p[0] + p[1]) * 0.018;
        let fb = 0.7 + size * 0.28;
        let mut o = [0.0; 2];
        for c in 0..2 {
            let mut y = 0.0;
            for m in &mut self.combs[c] {
                let v = m.buf[m.i];
                m.lp = v * (1.0 - damp * 0.4) + m.lp * damp * 0.4;
                m.buf[m.i] = x + m.lp * fb;
                m.i = (m.i + 1) % m.buf.len();
                y += v;
            }
            for m in &mut self.aps[c] {
                let v = m.buf[m.i];
                m.buf[m.i] = y + v * 0.5;
                m.i = (m.i + 1) % m.buf.len();
                y = v - y;
            }
            o[c] = y;
        }
        o
    }
}

const N: usize = 1024;
const HOP: usize = 256;
/// Spectral gate with a tracked noise floor per bin.
struct Denoise {
    fwd: Arc<dyn Fft<f32>>,
    inv: Arc<dyn Fft<f32>>,
    win: Vec<f32>,
    input: [Vec<f32>; 2],
    out: [Vec<f32>; 2],
    fill: usize,
    floor: Vec<f32>,
    /// Smoothed magnitude: single noisy frames are a poor guide to the noise level.
    avg: Vec<f32>,
    gain: Vec<f32>,
    seen: u32,
}
impl Denoise {
    fn new() -> Self {
        let mut p = FftPlanner::new();
        Denoise {
            fwd: p.plan_fft_forward(N),
            inv: p.plan_fft_inverse(N),
            win: (0..N).map(|i| (0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()).sqrt()).collect(),
            input: [vec![0.0; N], vec![0.0; N]],
            out: [vec![0.0; N + HOP], vec![0.0; N + HOP]],
            fill: 0,
            floor: vec![0.0; N / 2 + 1],
            avg: vec![0.0; N / 2 + 1],
            gain: vec![1.0; N / 2 + 1],
            seen: 0,
        }
    }
    fn run(&mut self, s: S, amount: f32, sens: f32) -> S {
        let i = self.fill;
        let o = [self.out[0][i], self.out[1][i]];
        for c in 0..2 {
            self.input[c][N - HOP + i] = s[c];
        }
        self.fill += 1;
        if self.fill == HOP {
            self.fill = 0;
            self.frame(amount, sens);
        }
        o
    }
    fn frame(&mut self, amount: f32, sens: f32) {
        // Both channels go through one complex FFT; the real gain keeps them separable.
        let mut x: Vec<Complex<f32>> = (0..N).map(|i| Complex::new(self.input[0][i], self.input[1][i]) * self.win[i]).collect();
        self.fwd.process(&mut x);
        self.seen += 1;
        let min_g = db(-amount);
        for k in 0..=N / 2 {
            let m = ((x[k].norm_sqr() + x[(N - k) % N].norm_sqr()) * 0.5).sqrt();
            let a = &mut self.avg[k];
            *a = if self.seen == 1 { m } else { *a * 0.85 + m * 0.15 };
            let m = m.max(*a).min(*a * 4.0);
            let a = *a;
            let f = &mut self.floor[k];
            if self.seen < 5 {
                *f = a;
            } else if a < *f {
                *f += (a - *f) * 0.2;
            } else {
                *f *= 1.0 + 0.0035; // rises slowly, so speech is not learnt as noise
                *f = f.min(a.max(1e-9));
            }
            let g = ((m - *f * sens) / m.max(1e-9)).clamp(0.0, 1.0).max(min_g);
            let a = if g > self.gain[k] { 0.6 } else { 0.25 };
            self.gain[k] += (g - self.gain[k]) * a;
        }
        for k in 0..N {
            let g = self.gain[k.min(N - k)];
            x[k] *= g;
        }
        self.inv.process(&mut x);
        for c in 0..2 {
            self.out[c].copy_within(HOP.., 0);
            let l = self.out[c].len();
            self.out[c][l - HOP..].fill(0.0);
            for i in 0..N {
                let v = if c == 0 { x[i].re } else { x[i].im };
                self.out[c][i] += v * self.win[i] / (N as f32 * 2.0);
            }
            self.input[c].copy_within(HOP.., 0);
        }
    }
}

enum Unit {
    Gain,
    Eq([Biquad; 5]),
    Comp(f32),
    Limit { line: Line, env: f32 },
    Reverb(Box<Reverb>),
    Echo { line: Line, lp: Biquad },
    Delay(Line, Line),
    Dist(Biquad),
    Pitch(Shifter),
    Bass(Biquad),
    Width,
    Denoise(Box<Denoise>),
    Voice { ph: f32, hp: Biquad, lp: Biquad, sh: Shifter, noise: u32, env: f32 },
}

pub struct Proc {
    pub kind: String,
    p: BTreeMap<String, f64>,
    rate: f32,
    u: Unit,
}
impl Proc {
    pub fn new(a: &AudioFx, rate: u32) -> Option<Self> {
        let r = rate as f32;
        let b = Biquad::default();
        let u = match a.kind.as_str() {
            "gain" => Unit::Gain,
            "eq" => Unit::Eq([b; 5]),
            "compressor" => Unit::Comp(0.0),
            "limiter" => Unit::Limit { line: Line::new((r * 0.005) as usize + 4), env: 1.0 },
            "reverb" => Unit::Reverb(Box::new(Reverb::new(r))),
            "echo" => Unit::Echo { line: Line::new((r * 2.02) as usize), lp: b },
            "delay" => Unit::Delay(Line::new((r * 1.02) as usize), Line::new((r * 1.02) as usize)),
            "distortion" => Unit::Dist(b),
            "pitch" => Unit::Pitch(Shifter::new(r)),
            "bass_boost" => Unit::Bass(b),
            "width" => Unit::Width,
            "noise_reduction" => Unit::Denoise(Box::new(Denoise::new())),
            "voice" => Unit::Voice { ph: 0.0, hp: b, lp: b, sh: Shifter::new(r), noise: 1, env: 0.0 },
            _ => return None,
        };
        let mut s = Proc { kind: a.kind.clone(), p: BTreeMap::new(), rate: r, u };
        s.set(&a.params);
        Some(s)
    }
    fn g(&self, k: &str) -> f32 {
        let d = || list().iter().find(|d| d.id == self.kind).and_then(|d| d.knobs.iter().find(|x| x.id == k)).map_or(0.0, |k| k.default);
        self.p.get(k).copied().unwrap_or_else(d) as f32
    }
    /// Change parameters without losing the processor's state.
    pub fn set(&mut self, p: &BTreeMap<String, f64>) {
        self.p = p.clone();
        let r = self.rate;
        let v: BTreeMap<&str, f32> = list().iter().find(|d| d.id == self.kind).into_iter().flat_map(|d| &d.knobs).map(|k| (k.id, self.g(k.id))).collect();
        match &mut self.u {
            Unit::Eq(b) => {
                b[0].shelf(r, v["low_freq"], v["low"], false);
                b[1].peak(r, v["mid_freq"], v["mid_q"], v["mid"]);
                b[2].shelf(r, v["high_freq"], v["high"], true);
                b[3].highpass(r, v["low_cut"].max(5.0), 0.707);
                b[4].lowpass(r, v["high_cut"].min(r * 0.48), 0.707);
            }
            Unit::Echo { lp, .. } => lp.lowpass(r, v["tone"], 0.707),
            Unit::Dist(b) => b.lowpass(r, v["tone"], 0.707),
            Unit::Bass(b) => b.shelf(r, v["freq"], v["amount"], false),
            Unit::Voice { hp, lp, .. } => {
                let (a, b) = match v["kind"].round() as i32 {
                    1 => (420.0, 3400.0),
                    2 => (600.0, 4200.0),
                    3 => (900.0, 9000.0),
                    _ => (60.0, 8000.0),
                };
                hp.highpass(r, a, 0.9);
                lp.lowpass(r, b, 0.9);
            }
            _ => {}
        }
    }
    /// Samples of delay the processor adds.
    pub fn latency(&self) -> usize {
        match &self.u {
            Unit::Denoise(_) => N,
            Unit::Limit { .. } => (self.rate * 0.005) as usize,
            _ => 0,
        }
    }
    /// How long it keeps sounding after its input stops, in seconds.
    pub fn tail(&self) -> f32 {
        let fb = |t: f32, f: f32| if f <= 0.01 { t } else { (t * (-60.0 / (20.0 * f.log10())).max(1.0)).min(8.0) };
        match &self.u {
            Unit::Reverb(_) => 1.0 + self.g("size") * 5.0,
            Unit::Echo { .. } => fb(self.g("time") / 1000.0, self.g("feedback")),
            Unit::Delay(..) => fb(self.g("left").max(self.g("right")) / 1000.0, self.g("feedback")),
            _ => 0.0,
        }
    }
    pub fn run(&mut self, buf: &mut [S]) {
        let r = self.rate;
        let ms = |v: f32| 1.0 - (-1.0 / (v.max(0.01) * 0.001 * r)).exp();
        let mix = |a: S, b: S, m: f32| [a[0] + (b[0] - a[0]) * m, a[1] + (b[1] - a[1]) * m];
        let ks: Vec<f32> = list().iter().find(|d| d.id == self.kind).unwrap().knobs.iter().map(|k| self.g(k.id)).collect();
        match &mut self.u {
            Unit::Gain => {
                let g = db(ks[0]);
                buf.iter_mut().for_each(|s| *s = [s[0] * g, s[1] * g]);
            }
            Unit::Eq(b) => {
                let (lc, hc) = (ks[7] > 5.0, ks[8] < 19900.0);
                for s in buf.iter_mut() {
                    let mut x = b[0].run(*s);
                    x = b[1].run(x);
                    x = b[2].run(x);
                    if lc {
                        x = b[3].run(x);
                    }
                    if hc {
                        x = b[4].run(x);
                    }
                    *s = x;
                }
            }
            Unit::Comp(env) => {
                let (th, ratio, at, re, knee, mk) = (ks[0], ks[1], ms(ks[2]), ms(ks[3]), ks[4], ks[5]);
                for s in buf.iter_mut() {
                    let l = 20.0 * s[0].abs().max(s[1].abs()).max(1e-6).log10() - th;
                    let over = if l < -knee / 2.0 { 0.0 } else if l > knee / 2.0 { l } else { (l + knee / 2.0).powi(2) / (2.0 * knee.max(0.01)) };
                    let want = over * (1.0 - 1.0 / ratio);
                    *env += (want - *env) * if want > *env { at } else { re };
                    let g = db(mk - *env);
                    *s = [s[0] * g, s[1] * g];
                }
            }
            Unit::Limit { line, env } => {
                let (c, d, re) = (db(ks[0]), db(ks[1]), ms(ks[2]));
                let la = r * 0.005;
                let at = 1.0 - (-5.0 / la).exp();
                for s in buf.iter_mut() {
                    let x = [s[0] * d, s[1] * d];
                    line.push(x);
                    let want = (c / x[0].abs().max(x[1].abs()).max(1e-9)).min(1.0);
                    *env += (want - *env) * if want < *env { at } else { re };
                    let y = line.at(la.floor());
                    *s = [(y[0] * *env).clamp(-c, c), (y[1] * *env).clamp(-c, c)];
                }
            }
            Unit::Reverb(rv) => {
                for s in buf.iter_mut() {
                    let w = rv.run(*s, ks[0], ks[1], ks[3] * 0.001 * r);
                    *s = [s[0] * (1.0 - ks[2] * 0.5) + w[0] * ks[2] * 3.0, s[1] * (1.0 - ks[2] * 0.5) + w[1] * ks[2] * 3.0];
                }
            }
            Unit::Echo { line, lp } => {
                let d = ks[0] * 0.001 * r;
                for s in buf.iter_mut() {
                    let e = lp.run(line.at(d));
                    line.push([s[0] + e[0] * ks[1], s[1] + e[1] * ks[1]]);
                    *s = [s[0] + e[0] * ks[2], s[1] + e[1] * ks[2]];
                }
            }
            Unit::Delay(a, b) => {
                let (dl, dr) = (ks[0] * 0.001 * r, ks[1] * 0.001 * r);
                for s in buf.iter_mut() {
                    let e = [a.at(dl)[0], b.at(dr)[1]];
                    // Cross-fed so repeats bounce between the sides.
                    a.push([s[0] + e[1] * ks[2], 0.0]);
                    b.push([0.0, s[1] + e[0] * ks[2]]);
                    *s = mix(*s, e, ks[3]);
                }
            }
            Unit::Dist(lp) => {
                let d = db(ks[0]);
                let q = 2f32.powf(ks[3] - 1.0);
                let norm = 1.0 / d.powf(0.35);
                for s in buf.iter_mut() {
                    let mut x = s.map(|v| (v * d).tanh() * norm);
                    if ks[3] < 15.9 {
                        x = x.map(|v| (v * q).round() / q);
                    }
                    *s = mix(*s, lp.run(x), ks[2]);
                }
            }
            Unit::Pitch(sh) => {
                let ratio = 2f32.powf((ks[0] + ks[1] / 100.0) / 12.0);
                if (ratio - 1.0).abs() > 1e-4 {
                    for s in buf.iter_mut() {
                        *s = mix(*s, sh.run(*s, ratio), ks[2]);
                    }
                }
            }
            Unit::Bass(b) => buf.iter_mut().for_each(|s| *s = b.run(*s)),
            Unit::Width => {
                for s in buf.iter_mut() {
                    let (m, d) = ((s[0] + s[1]) * 0.5, (s[0] - s[1]) * 0.5 * ks[0]);
                    *s = [m + d, m - d];
                }
            }
            Unit::Denoise(d) => buf.iter_mut().for_each(|s| *s = d.run(*s, ks[0], ks[1])),
            Unit::Voice { ph, hp, lp, sh, noise, env } => {
                let kind = ks[0].round() as i32;
                for s in buf.iter_mut() {
                    let m = (s[0] + s[1]) * 0.5;
                    *noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
                    let nz = (*noise >> 8) as f32 / 8388608.0 - 1.0;
                    *env += (m.abs() - *env) * 0.004;
                    let x = match kind {
                        0 => {
                            *ph = (*ph + 55.0 / r).fract();
                            let c = if *ph < 0.5 { 1.0 } else { -1.0 };
                            let y = m * (0.35 + 0.65 * c * (TAU * *ph).sin().abs());
                            [y * 1.5, y * 1.5]
                        }
                        1 => {
                            let y = (m * 4.0).tanh() * 0.5 + nz * 0.012;
                            lp.run(hp.run([y, y]))
                        }
                        2 => {
                            let y = (m * 9.0).clamp(-0.8, 0.8) * 0.6;
                            lp.run(hp.run([y, y]))
                        }
                        3 => {
                            let y = nz * *env * 3.0;
                            lp.run(hp.run([y, y]))
                        }
                        _ => {
                            let y = sh.run([m, m], 0.62)[0];
                            *ph = (*ph + 31.0 / r).fract();
                            let z = ((y * 3.0).tanh() * 0.6) * (0.8 + 0.2 * (TAU * *ph).sin());
                            [z, z]
                        }
                    };
                    *s = mix(*s, x, ks[1]);
                }
            }
        }
        for s in buf.iter_mut() {
            if !s[0].is_finite() || !s[1].is_finite() {
                *s = [0.0; 2];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fx(kind: &str, p: &[(&str, f64)]) -> Proc {
        Proc::new(&AudioFx { id: "a".into(), kind: kind.into(), enabled: true, params: p.iter().map(|(k, v)| (k.to_string(), *v)).collect() }, 48000).unwrap()
    }
    fn sine(f: f32, n: usize, a: f32) -> Vec<S> {
        (0..n).map(|i| [a * (TAU * f * i as f32 / 48000.0).sin(); 2]).collect()
    }
    fn rms(b: &[S]) -> f32 {
        (b.iter().map(|s| s[0] * s[0]).sum::<f32>() / b.len() as f32).sqrt()
    }
    fn freq(b: &[S]) -> f32 {
        let z = b.windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count();
        z as f32 * 48000.0 / b.len() as f32
    }
    #[test]
    fn every_processor_runs_and_stays_finite() {
        for d in list() {
            let mut p = fx(d.id, &[]);
            let mut b = sine(440.0, 48000, 0.5);
            p.run(&mut b);
            assert!(b.iter().all(|s| s[0].is_finite() && s[0].abs() < 8.0), "{}", d.id);
            assert!(rms(&b) > 0.001, "{} is silent", d.id);
        }
    }
    #[test]
    fn processors_do_what_they_say() {
        let mut b = sine(440.0, 48000, 0.25);
        fx("gain", &[("db", 6.0206)]).run(&mut b);
        assert!((rms(&b) / (0.25 / 2f32.sqrt()) - 2.0).abs() < 0.01);
        let mut b = sine(100.0, 48000, 0.2);
        fx("eq", &[("low_cut", 400.0)]).run(&mut b);
        assert!(rms(&b[24000..]) < 0.02);
        let mut b = sine(60.0, 48000, 0.1);
        fx("bass_boost", &[("amount", 12.0), ("freq", 150.0)]).run(&mut b);
        assert!(rms(&b[24000..]) > 0.2);
        let mut b = sine(440.0, 48000, 1.0);
        fx("limiter", &[("ceiling", -6.0), ("drive", 12.0)]).run(&mut b);
        assert!(b.iter().all(|s| s[0].abs() <= db(-6.0) + 1e-4));
        let mut b = sine(440.0, 96000, 0.9);
        fx("compressor", &[("threshold", -20.0), ("ratio", 10.0), ("makeup", 0.0)]).run(&mut b);
        assert!(rms(&b[48000..]) < 0.15);
        let mut b = sine(440.0, 96000, 0.5);
        fx("pitch", &[("semitones", 12.0)]).run(&mut b);
        assert!((freq(&b[24000..]) / 880.0 - 1.0).abs() < 0.03, "{}", freq(&b[24000..]));
    }
    #[test]
    fn noise_reduction_lowers_noise_and_keeps_tone() {
        let mut x = 1u32;
        let mut noise = |a: f32| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); ((x >> 8) as f32 / 8388608.0 - 1.0) * a };
        let mut b: Vec<S> = (0..192000).map(|i| { let n = noise(0.02); let t = if i > 96000 { 0.4 * (TAU * 440.0 * i as f32 / 48000.0).sin() } else { 0.0 }; [t + n; 2] }).collect();
        let before = rms(&b[60000..90000]);
        fx("noise_reduction", &[("amount", 24.0), ("sensitivity", 4.0)]).run(&mut b);
        assert!(rms(&b[60000..90000]) < before * 0.3, "{} -> {}", before, rms(&b[60000..90000]));
        assert!(rms(&b[120000..180000]) > 0.24);
    }
}
