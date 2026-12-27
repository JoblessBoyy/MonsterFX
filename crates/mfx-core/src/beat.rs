//! Music analysis (tempo, beats, bars, drops, sections) and the beat-synchronised edit planner.
use crate::commands::{media_clip, Command, Edge, Place};
use crate::media::PCM_RATE;
use crate::model::*;
use crate::time::{from_secs, secs, Ticks};
use anyhow::{anyhow, ensure, Result};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Beat {
    /// Position in the media file.
    pub t: Ticks,
    /// 0..1, relative to the strongest beat.
    pub strength: f32,
    pub downbeat: bool,
    pub strong: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub start: Ticks,
    pub end: Ticks,
    /// 0..1
    pub energy: f32,
    /// quiet | build | main | peak
    pub label: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeatAnalysis {
    pub bpm: f64,
    /// 0..1. Below 0.4 the result should be checked by the user.
    pub confidence: f64,
    /// Other plausible tempo readings (usually half or double).
    pub alternatives: Vec<f64>,
    /// True when the user corrected the tempo or grid.
    #[serde(default)]
    pub manual: bool,
    pub beats: Vec<Beat>,
    pub drops: Vec<Ticks>,
    pub breakdowns: Vec<(Ticks, Ticks)>,
    pub silences: Vec<(Ticks, Ticks)>,
    pub sections: Vec<Section>,
    /// Loudness curve, ten values per second, 0..1.
    pub energy: Vec<f32>,
}

const FPS: f64 = 100.0;
const HOP: usize = (PCM_RATE as f64 / FPS) as usize;
const WIN: usize = 2048;

struct Features {
    onset: Vec<f32>,
    low: Vec<f32>,
    rms: Vec<f32>,
    bass: Vec<f32>,
}

fn features(pcm: &[[f32; 2]]) -> Features {
    let n = pcm.len() / HOP;
    let fft = FftPlanner::new().plan_fft_forward(WIN);
    let win: Vec<f32> = (0..WIN).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WIN as f32).cos()).collect();
    // 32 bands, log-spaced from 30 Hz to 16 kHz.
    let edge: Vec<usize> = (0..=32).map(|i| (30.0 * (16000f64 / 30.0).powf(i as f64 / 32.0) * WIN as f64 / PCM_RATE as f64).round().max(1.0) as usize).collect();
    let mut prev = vec![0f32; 32];
    let (mut onset, mut low, mut rms, mut bass) = (vec![], vec![], vec![], vec![]);
    let mut buf = vec![Complex::new(0f32, 0.0); WIN];
    for f in 0..n {
        // Window centred on the frame time.
        let c = f * HOP;
        let mut e = 0f32;
        for (i, b) in buf.iter_mut().enumerate() {
            let s = (c + i).checked_sub(WIN / 2).and_then(|j| pcm.get(j)).map_or(0.0, |s| (s[0] + s[1]) * 0.5);
            e += s * s;
            *b = Complex::new(s * win[i], 0.0);
        }
        fft.process(&mut buf);
        let (mut o, mut l, mut bs) = (0.0, 0.0, 0.0);
        for k in 0..32 {
            let (a, z) = (edge[k], edge[k + 1].max(edge[k] + 1));
            let m = buf[a..z].iter().map(|x| x.norm()).sum::<f32>() / (z - a) as f32;
            let v = (1.0 + 20.0 * m).ln();
            let d = (v - prev[k]).max(0.0);
            prev[k] = v;
            o += d;
            if k < 8 {
                l += d;
                bs += m;
            }
        }
        onset.push(o);
        low.push(l);
        rms.push((e / WIN as f32).sqrt());
        bass.push(bs);
    }
    Features { onset: flatten(&onset), low: flatten(&low), rms, bass }
}
/// Subtract the local mean and normalise.
fn flatten(v: &[f32]) -> Vec<f32> {
    let w = 40;
    let mut out: Vec<f32> = (0..v.len())
        .map(|i| {
            let r = &v[i.saturating_sub(w)..(i + w).min(v.len())];
            (v[i] - r.iter().sum::<f32>() / r.len() as f32).max(0.0)
        })
        .collect();
    let sd = (out.iter().map(|x| x * x).sum::<f32>() / out.len().max(1) as f32).sqrt().max(1e-6);
    out.iter_mut().for_each(|x| *x /= sd);
    out
}
fn at(v: &[f32], x: f64) -> f32 {
    let i = x.floor();
    if i < 0.0 {
        return 0.0;
    }
    let (i, f) = (i as usize, (x - i) as f32);
    v.get(i).copied().unwrap_or(0.0) * (1.0 - f) + v.get(i + 1).copied().unwrap_or(0.0) * f
}
/// Peak near `x`, within `r` frames.
fn near(v: &[f32], x: f64, r: i64) -> f32 {
    (-r..=r).map(|d| at(v, x + d as f64)).fold(0.0, f32::max)
}

pub fn analyze(pcm: &[[f32; 2]]) -> Result<BeatAnalysis> {
    ensure!(pcm.len() > PCM_RATE as usize * 3, "at least 3 seconds of audio are needed to find a beat");
    let f = features(pcm);
    let n = f.onset.len();
    let energy = loudness(&f.rms);
    let silences = silences(&f.rms);
    ensure!(f.rms.iter().any(|r| *r > 1e-3), "this audio is silent");

    // Autocorrelation of the onset curve with harmonic support and a mild preference for 120 BPM.
    let maxlag = (60.0 / 50.0 * FPS * 4.0) as usize;
    // Slight smoothing keeps tempos whose period is not a whole number of frames competitive.
    let soft: Vec<f32> = (0..n).map(|i| (-3i64..=3).map(|d| f.onset.get((i as i64 + d) as usize).copied().unwrap_or(0.0) * [1.0, 0.8, 0.41, 0.135][d.unsigned_abs() as usize]).sum::<f32>()).collect();
    let ac: Vec<f64> = (0..maxlag.min(n / 2)).map(|l| soft[..n - l].iter().zip(&soft[l..]).map(|(a, b)| (*a * *b) as f64).sum::<f64>() / (n - l) as f64).collect();
    let acf = |x: f64| -> f64 {
        let i = x as usize;
        if i + 1 >= ac.len() { 0.0 } else { ac[i] + (ac[i + 1] - ac[i]) * x.fract() }
    };
    let score = |bpm: f64| -> f64 {
        let l = 60.0 / bpm * FPS;
        let prior = (-0.5 * ((bpm / 120.0).log2() / 0.85).powi(2)).exp();
        (acf(l) + 0.6 * acf(2.0 * l) + 0.3 * acf(3.0 * l) + 0.4 * acf(4.0 * l) - 0.35 * acf(1.5 * l)).max(0.0) * prior
    };
    let cand: Vec<(f64, f64)> = (0..).map(|i| 55.0 + i as f64 * 0.25).take_while(|b| *b <= 215.0).map(|b| (b, score(b))).collect();
    let best = cand.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    ensure!(best.1 > 0.0, "no steady rhythm was found in this audio");
    let mut peaks: Vec<(f64, f64)> = cand.windows(3).filter(|w| w[1].1 > w[0].1 && w[1].1 >= w[2].1).map(|w| w[1]).collect();
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut period = 60.0 / best.0 * FPS;
    // Equally strong kicks halfway between the beats mean the tempo was read at half speed.
    if best.0 < 105.0 {
        let (mut on, mut mid) = (0f64, 0f64);
        let block = period * 16.0;
        let mut s = 0.0;
        while s + block <= n as f64 {
            let sum = |o: f64| (0..15).map(|i| near(&f.low, s + o + i as f64 * period, 1) as f64).sum::<f64>();
            let ph = (0..period as usize).max_by(|a, b| sum(*a as f64).total_cmp(&sum(*b as f64))).unwrap_or(0) as f64;
            on += sum(ph);
            mid += sum(ph + period / 2.0);
            s += block;
        }
        if on > 0.0 && mid > 0.5 * on {
            period /= 2.0;
        }
    }

    // Dynamic-programming beat tracker.
    let mut cum = vec![0f64; n];
    let mut back = vec![usize::MAX; n];
    for i in 0..n {
        let (lo, hi) = ((i as f64 - 2.0 * period).max(0.0) as usize, (i as f64 - period / 2.0).max(0.0) as usize);
        let mut b = (0.0, usize::MAX);
        for j in lo..hi {
            let d = ((i - j) as f64 / period).ln();
            let s = cum[j] - 100.0 * d * d;
            if s > b.0 {
                b = (s, j);
            }
        }
        cum[i] = f.onset[i] as f64 + b.0;
        back[i] = b.1;
    }
    let tail = (n as f64 - period * 1.5).max(0.0) as usize;
    let mut i = (tail..n).max_by(|a, b| cum[*a].total_cmp(&cum[*b])).unwrap_or(n - 1);
    let mut bt = vec![i as f64];
    while back[i] != usize::MAX {
        i = back[i];
        bt.push(i as f64);
    }
    bt.reverse();
    ensure!(bt.len() >= 4, "no steady rhythm was found in this audio");

    // Straight-line fit: steady music gets an exact grid, live playing keeps its tracked beats.
    let (mut a, mut b) = fit(&bt);
    let resid = |a: f64, b: f64, bt: &[f64]| -> Vec<f64> { bt.iter().enumerate().map(|(i, x)| x - (a + b * i as f64)).collect() };
    let r = resid(a, b, &bt);
    let mut med: Vec<f64> = r.iter().map(|x| x.abs()).collect();
    med.sort_by(f64::total_cmp);
    let spread = med[med.len() * 7 / 10] / FPS;
    let steady = spread < 0.030;
    if steady {
        // Search phase and period for the grid that collects the most onset energy.
        let span = bt.len() as f64;
        let grid = |a: f64, b: f64| -> f64 { (0..bt.len()).map(|i| at(&f.onset, a + b * i as f64) as f64).sum() };
        let mut top = (grid(a, b), a, b);
        for db in -20..=20 {
            for da in -16..=16 {
                let (b2, a2) = (b + db as f64 * 0.25 / span, a + da as f64 * 0.25);
                let a2 = a2 - db as f64 * 0.125;
                let g = grid(a2, b2);
                if g > top.0 {
                    top = (g, a2, b2);
                }
            }
        }
        (a, b) = (top.1, top.2);
        // A first beat a hair before the file starts is still the first beat.
        let first = (a / b + 0.06).floor();
        let mut t = a - first * b;
        bt.clear();
        while t < n as f64 {
            bt.push(t);
            t += b;
        }
    }
    let bpm = 60.0 * FPS / b;

    let on_beat = bt.iter().map(|x| near(&f.onset, *x, 2) as f64).sum::<f64>() / bt.len() as f64;
    let off_beat = bt.windows(2).map(|w| near(&f.onset, w[0] + (w[1] - w[0]) * 0.29, 1) as f64).sum::<f64>() / bt.len() as f64;
    let contrast = ((on_beat - off_beat) / (on_beat + off_beat + 0.2)).clamp(0.0, 1.0);
    let rhythm = (acf(period) / ac[0].max(1e-9)).clamp(0.0, 1.0);
    let evenness = (1.0 - spread / 0.08).clamp(0.0, 1.0);
    let confidence = ((0.5 * contrast + 0.5 * evenness) * (0.3 + 0.7 * (rhythm * 2.2).min(1.0))).clamp(0.0, 1.0);

    // Bar position: the kick and the biggest changes fall on beat one.
    let st: Vec<f32> = bt.iter().map(|x| near(&f.onset, *x, 3)).collect();
    let lo: Vec<f32> = bt.iter().map(|x| near(&f.low, *x, 3)).collect();
    let phase = (0..4)
        .max_by(|p, q| {
            let s = |p: usize| (p..bt.len()).step_by(4).map(|i| lo[i] * 1.5 + st[i]).sum::<f32>() / ((bt.len() - p) as f32 / 4.0).max(1.0);
            s(*p).total_cmp(&s(*q))
        })
        .unwrap();
    let top = st.iter().zip(&lo).map(|(a, b)| a + b).fold(1e-6, f32::max);
    let mut sorted: Vec<f32> = st.iter().zip(&lo).map(|(a, b)| a + b).collect();
    sorted.sort_by(f32::total_cmp);
    let q = sorted[sorted.len() * 6 / 10];
    let beats: Vec<Beat> = bt
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let s = st[i] + lo[i];
            Beat { t: from_secs((x / FPS).max(0.0)), strength: s / top, downbeat: i % 4 == phase, strong: s > q.max(top * 0.25) }
        })
        .collect();
    let (sections, drops, breakdowns) = structure(&f, &beats, n);
    let mut alternatives: Vec<f64> = [bpm / 2.0, bpm * 2.0].into_iter().filter(|b| (50.0..=220.0).contains(b)).collect();
    alternatives.extend(peaks.iter().take(4).map(|p| p.0).filter(|p| [0.5, 1.0, 2.0].iter().all(|k| (p / (bpm * k) - 1.0).abs() > 0.04)).take(1));
    alternatives.iter_mut().for_each(|x| *x = (*x * 100.0).round() / 100.0);
    Ok(BeatAnalysis { bpm: (bpm * 100.0).round() / 100.0, confidence: (confidence * 100.0).round() / 100.0, alternatives, manual: false, beats, drops, breakdowns, silences, sections, energy })
}
fn fit(v: &[f64]) -> (f64, f64) {
    let n = v.len() as f64;
    let (mx, my) = ((n - 1.0) / 2.0, v.iter().sum::<f64>() / n);
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for (i, y) in v.iter().enumerate() {
        sxy += (i as f64 - mx) * (y - my);
        sxx += (i as f64 - mx).powi(2);
    }
    let b = sxy / sxx.max(1e-9);
    (my - b * mx, b)
}
fn loudness(rms: &[f32]) -> Vec<f32> {
    let v: Vec<f32> = rms.chunks(10).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let m = v.iter().copied().fold(1e-6, f32::max);
    v.iter().map(|x| (x / m * 1000.0).round() / 1000.0).collect()
}
fn silences(rms: &[f32]) -> Vec<(Ticks, Ticks)> {
    let mut out = vec![];
    let mut s = None;
    for (i, r) in rms.iter().copied().chain([1.0]).enumerate() {
        match (r < 0.0032, s) {
            (true, None) => s = Some(i),
            (false, Some(a)) => {
                if i - a >= 30 {
                    out.push((from_secs(a as f64 / FPS), from_secs(i as f64 / FPS)));
                }
                s = None;
            }
            _ => {}
        }
    }
    out
}
#[allow(clippy::type_complexity)]
fn structure(f: &Features, beats: &[Beat], n: usize) -> (Vec<Section>, Vec<Ticks>, Vec<(Ticks, Ticks)>) {
    let norm = |v: &[f32]| {
        let mut s = v.to_vec();
        s.sort_by(f32::total_cmp);
        let m = s[s.len() * 95 / 100].max(1e-6);
        v.iter().map(|x| (x / m).min(1.2)).collect::<Vec<f32>>()
    };
    let (r, b) = (norm(&f.rms), norm(&f.bass));
    let level: Vec<f32> = r.iter().zip(&b).map(|(a, b)| 0.55 * a + 0.45 * b).collect();
    let mut sum = vec![0f64];
    level.iter().for_each(|x| sum.push(sum[sum.len() - 1] + *x as f64));
    let mean = |a: i64, z: i64| {
        let (a, z) = (a.clamp(0, n as i64) as usize, z.clamp(0, n as i64) as usize);
        if z > a { (sum[z] - sum[a]) / (z - a) as f64 } else { 0.0 }
    };
    // Compare four seconds either side of each beat; keep the locally largest jumps.
    let w = 400;
    let jump: Vec<(usize, f64)> = beats.iter().enumerate().map(|(i, b)| { let x = (secs(b.t) * FPS) as i64; (i, if x < 100 || x > n as i64 - 100 { 0.0 } else { mean(x, x + w) - mean(x - w, x) }) }).collect();
    let mut cuts: Vec<(Ticks, f64)> = vec![];
    for &(i, j) in &jump {
        let lo = i.saturating_sub(8);
        let hi = (i + 9).min(jump.len());
        if j.abs() > 0.16 && jump[lo..hi].iter().all(|x| x.1.abs() <= j.abs()) {
            // Snap to the bar line when one is a beat away.
            let k = (i.saturating_sub(1)..(i + 2).min(beats.len())).find(|k| beats[*k].downbeat && jump[*k].1.abs() > j.abs() * 0.85).unwrap_or(i);
            if cuts.last().is_none_or(|c| beats[k].t - c.0 > from_secs(2.0)) {
                cuts.push((beats[k].t, j));
            }
        }
    }
    let end = from_secs(n as f64 / FPS);
    let mut marks: Vec<Ticks> = vec![0];
    marks.extend(cuts.iter().map(|c| c.0));
    marks.push(end);
    marks.dedup();
    let sections: Vec<Section> = marks
        .windows(2)
        .map(|w| {
            let e = mean((secs(w[0]) * FPS) as i64, (secs(w[1]) * FPS) as i64) as f32;
            let (a, z) = ((secs(w[0]) * FPS) as i64, (secs(w[1]) * FPS) as i64);
            let rising = mean((a + z) / 2, z) - mean(a, (a + z) / 2) > 0.12;
            let label = if e < 0.35 { "quiet" } else if rising { "build" } else if e > 0.78 { "peak" } else { "main" };
            Section { start: w[0], end: w[1], energy: e.min(1.0), label: label.into() }
        })
        .collect();
    let drops = cuts.iter().filter(|c| c.1 > 0.28).map(|c| c.0).collect();
    let breakdowns = cuts.iter().filter(|c| c.1 < -0.28).map(|c| (c.0, sections.iter().find(|s| s.start == c.0).map_or(end, |s| s.end))).collect();
    (sections, drops, breakdowns)
}

/// Rebuild the grid from a tempo and first-beat position chosen by the user.
pub fn regrid(a: &BeatAnalysis, bpm: f64, first: Ticks, beats_per_bar: usize, len: Ticks) -> Result<BeatAnalysis> {
    ensure!((30.0..=300.0).contains(&bpm), "BPM must be between 30 and 300");
    let step = 60.0 / bpm;
    let bar = beats_per_bar.clamp(1, 12);
    let f = secs(first);
    let k0 = (f / step).floor() as i64;
    let mut out = a.clone();
    out.beats = (-k0..)
        .map(|k| (k, f + k as f64 * step))
        .take_while(|x| x.1 < secs(len))
        .map(|(k, t)| {
            let t = from_secs(t.max(0.0));
            let old = a.beats.iter().min_by_key(|b| (b.t - t).abs()).filter(|b| (b.t - t).abs() < from_secs(step * 0.3));
            let down = k.rem_euclid(bar as i64) == 0;
            Beat { t, strength: old.map_or(0.3, |b| b.strength), downbeat: down, strong: old.map_or(down, |b| b.strong) }
        })
        .collect();
    out.bpm = bpm;
    out.manual = true;
    out.confidence = 1.0;
    Ok(out)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct BeatEdit {
    /// Clip on the timeline whose music drives the edit.
    pub music_clip: String,
    /// Media to cut between (new track), or empty to cut the clips in `clip_ids` in place.
    pub media_ids: Vec<String>,
    pub clip_ids: Vec<String>,
    /// every_beat | every_2 | every_4 | strong | drops | custom | random | cinematic | aggressive | music_video
    pub pattern: String,
    /// Beats per cut for `custom`.
    pub interval: u32,
    /// zoom_punch | camera_shake | flash | glitch | transitions | text | overlay | color | speed_ramp
    pub actions: Vec<String>,
    /// 0..1
    pub intensity: f64,
    pub seed: u32,
    pub markers: bool,
    pub range: Option<(Ticks, Ticks)>,
}
impl Default for BeatEdit {
    fn default() -> Self {
        BeatEdit { music_clip: String::new(), media_ids: vec![], clip_ids: vec![], pattern: "every_2".into(), interval: 3, actions: vec!["zoom_punch".into()], intensity: 0.6, seed: 1, markers: true, range: None }
    }
}
struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f64 / 16777216.0
    }
    fn pick(&mut self, n: usize) -> usize {
        ((self.f() * n as f64) as usize).min(n.saturating_sub(1))
    }
}

/// Beats of a music clip in timeline time.
pub fn timeline_beats(c: &Clip, a: &BeatAnalysis) -> Vec<Beat> {
    // Invert source_time numerically so ramps and speed changes are honoured.
    a.beats
        .iter()
        .filter_map(|b| {
            let want = b.t;
            if c.reverse || want < c.source_in || want >= c.source_in + c.source_len() {
                return None;
            }
            let (mut lo, mut hi) = (0, c.duration);
            while hi - lo > 1 {
                let m = (lo + hi) / 2;
                if c.source_time(c.start + m) < want { lo = m } else { hi = m }
            }
            let off = if c.source_time(c.start + lo) >= want { lo } else { hi };
            Some(Beat { t: c.start + off, ..*b })
        })
        .collect()
}

/// Cut points for a pattern, always including the first beat.
fn cut_points(o: &BeatEdit, beats: &[Beat], drops: &[Ticks], sections: &[(Ticks, Ticks, f32)], rng: &mut Rng) -> Vec<usize> {
    let first_down = beats.iter().position(|b| b.downbeat).unwrap_or(0);
    let every = |n: usize| -> Vec<usize> { (0..beats.len()).filter(|i| (*i as i64 - first_down as i64).rem_euclid(n as i64) == 0).collect() };
    let energy = |t: Ticks| sections.iter().find(|s| t >= s.0 && t < s.1).map_or(0.6, |s| s.2);
    let near_drop = |t: Ticks| drops.iter().any(|d| (d - t).abs() < from_secs(0.2));
    let mut v = match o.pattern.as_str() {
        "every_beat" => every(1),
        "every_2" => every(2),
        "every_4" => every(4),
        "custom" => every(o.interval.clamp(1, 64) as usize),
        "strong" => (0..beats.len()).filter(|i| beats[*i].strong).collect(),
        "drops" => (0..beats.len()).filter(|i| near_drop(beats[*i].t)).collect(),
        "cinematic" => (0..beats.len()).filter(|i| { let n = if energy(beats[*i].t) > 0.75 { 4 } else { 8 }; (*i as i64 - first_down as i64).rem_euclid(n) == 0 || near_drop(beats[*i].t) }).collect(),
        "aggressive" => (0..beats.len()).filter(|i| energy(beats[*i].t) > 0.45 || (*i as i64 - first_down as i64).rem_euclid(2) == 0).collect(),
        "music_video" => (0..beats.len())
            .filter(|i| {
                let k = (*i as i64 - first_down as i64).rem_euclid(8);
                let e = energy(beats[*i].t);
                if e > 0.78 { k % 2 == 0 || k == 7 } else if e > 0.5 { k == 0 || k == 4 || k == 6 } else { k == 0 }
            })
            .collect(),
        "random" => {
            let mut out = vec![];
            let mut i = first_down;
            while i < beats.len() {
                out.push(i);
                i += [1, 1, 2, 2, 2, 3, 4, 4][rng.pick(8)];
            }
            out
        }
        _ => vec![],
    };
    if v.first() != Some(&0) && !beats.is_empty() {
        v.insert(0, 0);
    }
    v
}

pub struct Plan {
    pub commands: Vec<Command>,
    pub notes: Vec<String>,
}

/// Turn a beat edit request into ordinary, individually editable timeline commands.
pub fn plan(p: &Project, o: &BeatEdit) -> Result<Plan> {
    let music = p.clip(&o.music_clip).ok_or_else(|| anyhow!("choose the music clip on the timeline first"))?;
    let mid = music.media_id().ok_or_else(|| anyhow!("the music clip has no media"))?;
    let an = p.beats.get(mid).ok_or_else(|| anyhow!("analyse the music first"))?;
    let known = ["every_beat", "every_2", "every_4", "strong", "drops", "custom", "random", "cinematic", "aggressive", "music_video"];
    ensure!(known.contains(&o.pattern.as_str()), "pattern must be one of {}", known.join(", "));
    let acts = ["zoom_punch", "camera_shake", "flash", "glitch", "transitions", "text", "overlay", "color", "speed_ramp"];
    if let Some(a) = o.actions.iter().find(|a| !acts.contains(&a.as_str())) {
        anyhow::bail!("unknown action '{a}'; available: {}", acts.join(", "));
    }
    let (r0, r1) = o.range.unwrap_or((music.start, music.end()));
    let map = |t: Ticks| music.start + ((t - music.source_in) as f64 / music.speed).round() as Ticks;
    let beats: Vec<Beat> = timeline_beats(music, an).into_iter().filter(|b| b.t >= r0 && b.t < r1).collect();
    ensure!(beats.len() > 1, "no beats were found in the chosen range");
    let drops: Vec<Ticks> = an.drops.iter().map(|d| map(*d)).collect();
    let sections: Vec<(Ticks, Ticks, f32)> = an.sections.iter().map(|s| (map(s.start), map(s.end), s.energy)).collect();
    let mut rng = Rng(o.seed.wrapping_mul(7919).wrapping_add(17));
    let cuts = cut_points(o, &beats, &drops, &sections, &mut rng);
    let fps = p.settings.fps;
    let k = o.intensity.clamp(0.0, 1.0);
    let mut cmds = vec![];
    let mut notes = vec![];
    if an.confidence < 0.4 && !an.manual {
        notes.push(format!("The beat was hard to read (confidence {:.0}%). Check the BPM before applying.", an.confidence * 100.0));
    }
    if o.pattern == "drops" && cuts.len() <= 1 {
        notes.push("No clear drops were found in this range, so there is nothing to cut on.".into());
    }

    // (new clip id, start, end, is a strong beat, is a drop)
    let mut made: Vec<(String, Ticks, Ticks, bool, bool)> = vec![];
    let hit = |t: Ticks| beats.iter().min_by_key(|b| (b.t - t).abs()).is_some_and(|b| b.strong || b.downbeat);
    let is_drop = |t: Ticks| drops.iter().any(|d| (d - t).abs() < from_secs(0.2));
    if !o.media_ids.is_empty() {
        let media: Vec<&Media> = o.media_ids.iter().map(|i| p.media(i).filter(|m| m.kind != MediaKind::Audio).ok_or_else(|| anyhow!("media {i} is not a picture or video"))).collect::<Result<_>>()?;
        let mut times: Vec<Ticks> = cuts.iter().map(|i| fps.snap(beats[*i].t)).collect();
        times[0] = fps.snap(r0);
        times.push(fps.snap(r1));
        times.dedup();
        let tid = new_id();
        cmds.push(Command::AddTrack { kind: TrackKind::Video, name: Some("Beat Edit".into()), index: None, id: Some(tid.clone()) });
        let mut cursor = vec![0f64; media.len()];
        let mut last = usize::MAX;
        for (i, w) in times.windows(2).enumerate() {
            let d = w[1] - w[0];
            if d < fps.frame_len() {
                continue;
            }
            let mut mi = if o.pattern == "random" { rng.pick(media.len()) } else { i % media.len() };
            if mi == last && media.len() > 1 {
                mi = (mi + 1) % media.len();
            }
            last = mi;
            let m = media[mi];
            let mut c = media_clip(m, w[0]);
            c.duration = d;
            c.audio.muted = true;
            c.transform.fit = "fill".into();
            if m.duration > 0 {
                // Walk through the footage in golden-ratio steps so shots do not repeat early.
                let room = (m.duration - d).max(0);
                cursor[mi] = (cursor[mi] + 0.618034 + rng.f() * 0.08).fract();
                c.source_in = fps.snap((room as f64 * cursor[mi]) as Ticks).min(room);
                if d > m.duration {
                    c.speed = (m.duration as f64 / d as f64).max(0.05);
                }
            }
            made.push((c.id.clone(), w[0], w[1], hit(w[0]), is_drop(w[0])));
            cmds.push(Command::AddClip { track_id: Some(tid.clone()), clip: c, mode: Place::Free });
        }
    } else {
        ensure!(!o.clip_ids.is_empty(), "choose media or clips to cut");
        // Dry-run the splits so later commands can refer to the pieces by id.
        let mut sim = p.clone();
        for id in &o.clip_ids {
            let mut cur = id.clone();
            let c = p.clip(id).ok_or_else(|| anyhow!("clip {id} does not exist"))?;
            let (s, e) = (c.start, c.end());
            let mut from = s;
            for t in cuts.iter().map(|i| fps.snap(beats[*i].t)).filter(|t| *t > s + fps.frame_len() && *t < e - fps.frame_len()) {
                let (ti, ci) = sim.find_clip(&cur).unwrap();
                let cmd = Command::SplitClips { ids: vec![cur.clone()], t };
                let new = crate::commands::apply(&mut sim, cmd)?;
                // Re-express the split deterministically: trim the original and add the tail with a known id.
                let tail = sim.clip(&new[0]).unwrap().clone();
                cmds.push(Command::TrimClip { id: cur.clone(), edge: Edge::End, t, ripple: false });
                cmds.push(Command::AddClip { track_id: Some(sim.tracks[ti].id.clone()), clip: tail.clone(), mode: Place::Free });
                let _ = ci;
                made.push((cur.clone(), from, t, hit(from), is_drop(from)));
                from = t;
                cur = tail.id;
            }
            made.push((cur, from, e, hit(from), is_drop(from)));
        }
    }
    ensure!(!made.is_empty(), "there is nothing to cut in this range");
    let num = |v: f64| Param::Num(v);
    let fxadd = |clip: &str, effect: &str, params: Params| Command::AddEffect { clip_id: clip.into(), effect: effect.into(), params, intensity: None, keyframes: Default::default(), id: None };
    let on = |a: &str| o.actions.iter().any(|x| x == a);
    let looks = [("#1d2b8f", "#a55cf5"), ("#0f5a66", "#ff9a4d"), ("#3b0764", "#f43f5e"), ("#052e2b", "#fde68a")];
    let kinds = ["whip_pan", "zoom_through", "glitch_cut", "flash_cut", "spin", "rgb_burst"];
    for (i, (id, s, e, strong, drop)) in made.iter().enumerate() {
        let len = secs(e - s);
        let power = if *drop { 1.0 } else if *strong { 0.75 } else { 0.45 };
        if on("zoom_punch") && (*strong || *drop) {
            cmds.push(fxadd(id, "zoom_punch", [("amount".to_string(), num(0.35 * k * power + 0.05)), ("decay".into(), num((len * 0.6).clamp(0.12, 0.5)))].into()));
        }
        if on("camera_shake") && (*drop || *strong && i % 2 == 0) {
            cmds.push(fxadd(id, "impact_shake", [("amount".to_string(), num(120.0 * k * power)), ("decay".into(), num((len * 0.7).clamp(0.15, 0.6))), ("angle".into(), num(rng.f() * 360.0 - 180.0))].into()));
        }
        if on("flash") && (*drop || i % 4 == 0) {
            cmds.push(fxadd(id, "flash", [("amount".to_string(), num(0.9 * k * power)), ("decay".into(), num(0.22))].into()));
        }
        if on("glitch") && (*drop || rng.f() < 0.3 * k + 0.1) {
            let end = from_secs((len * 0.5).min(0.3));
            cmds.push(Command::AddEffect {
                clip_id: id.clone(),
                effect: "digital_glitch".into(),
                params: [("amount".to_string(), num(0.4 + 0.5 * k)), ("speed".into(), num(20.0))].into(),
                intensity: Some(1.0),
                // Only the first moments after the beat glitch.
                keyframes: [("intensity".to_string(), vec![crate::ease::Key { t: 0, v: 1.0, ease: crate::ease::Ease::Hold }, crate::ease::Key { t: end, v: 0.0, ease: crate::ease::Ease::Hold }])].into(),
                id: None,
            });
        }
        if on("color") {
            let l = looks[(i / 4) % looks.len()];
            cmds.push(fxadd(id, "split_toning", [("shadow".to_string(), Param::Str(l.0.into())), ("highlight".into(), Param::Str(l.1.into())), ("amount".into(), num(0.25 + 0.35 * k))].into()));
        }
        if on("transitions") && i > 0 && len > 0.25 && (*drop || i % 4 == 0) {
            let kind = kinds[(i / 4 + o.seed as usize) % kinds.len()];
            cmds.push(Command::SetTransition { clip_id: id.clone(), edge: Edge::Start, transition: Some(Transition { kind: kind.into(), duration: from_secs((len * 0.5).min(0.35)), params: Default::default() }) });
        }
        if on("speed_ramp") && len > 0.5 && i % 2 == 0 {
            // Average speed 1, so the shot still ends on the next cut.
            let f = 1.0 + 0.9 * k;
            cmds.push(Command::SetSpeedRamp { id: id.clone(), points: vec![SpeedPoint { at: 0.0, speed: f }, SpeedPoint { at: 1.0, speed: (2.0 - f).max(0.1) }] });
        }
        if on("overlay") && (*drop || i % 8 == 0) {
            let ov = ["flash_radial", "film_burn_loop", "glitch_blocks", "leak_warm"][(i / 8) % 4];
            let mut c = Clip::new(Content::Overlay { overlay_id: ov.into(), params: Default::default() }, &crate::fx::overlay(ov).unwrap().name, *s, (e - s).min(from_secs(1.2)));
            c.blend = "screen".into();
            c.transform.opacity = 0.4 + 0.5 * k;
            c.keyframes.insert("opacity".into(), vec![crate::ease::Key { t: 0, v: c.transform.opacity, ease: crate::ease::Ease::EaseOut }, crate::ease::Key { t: c.duration, v: 0.0, ease: crate::ease::Ease::Linear }]);
            cmds.push(Command::AddClip { track_id: None, clip: c, mode: Place::Free });
        }
    }
    if on("text") {
        let mut n = 0;
        for c in p.tracks.iter().flat_map(|t| &t.clips).filter(|c| c.start < r1 && c.end() > r0) {
            if let Content::Text { text } = &c.content {
                let words = crate::text::word_count(&text.text);
                let bs: Vec<Ticks> = beats.iter().map(|b| b.t - c.start).filter(|t| *t >= 0 && *t < c.duration).collect();
                if words > 0 && !bs.is_empty() {
                    let times: Vec<Ticks> = (0..words).map(|i| bs.get(i).copied().unwrap_or(*bs.last().unwrap())).collect();
                    cmds.push(Command::PatchClip { id: c.id.clone(), patch: serde_json::json!({"content": {"text": {"word_times": times}}}) });
                    n += 1;
                }
            }
        }
        if n == 0 {
            notes.push("There are no text clips in this range to animate.".into());
        }
    }
    if o.markers {
        cmds.push(Command::ClearMarkers { kinds: vec!["beat".into(), "downbeat".into(), "drop".into(), "section".into()] });
        cmds.extend(marker_commands(&beats, &drops, r0, r1));
    }
    notes.insert(0, format!("{} shots on {:.1} BPM music", made.len(), an.bpm));
    Ok(Plan { commands: cmds, notes })
}

pub fn marker_commands(beats: &[Beat], drops: &[Ticks], r0: Ticks, r1: Ticks) -> Vec<Command> {
    let mut v: Vec<Command> = beats.iter().map(|b| Command::AddMarker { t: b.t, kind: if b.downbeat { "downbeat" } else { "beat" }.into(), label: String::new(), color: String::new() }).collect();
    v.extend(drops.iter().filter(|d| **d >= r0 && **d < r1).map(|d| Command::AddMarker { t: *d, kind: "drop".into(), label: "Drop".into(), color: String::new() }));
    v
}

/// Synthetic drum loop used by tests, the sample project and the self-test.
pub fn demo_track(bpm: f64, len: f64, offset: f64, drop_at: Option<f64>) -> Vec<[f32; 2]> {
    let n = (len * PCM_RATE as f64) as usize;
    let mut out = vec![[0f32; 2]; n];
    let mut rng = Rng(99);
    let step = 60.0 / bpm;
    let mut add = |t: f64, d: f64, f: &mut dyn FnMut(f64) -> f64| {
        let a = (t * PCM_RATE as f64) as usize;
        for i in 0..(d * PCM_RATE as f64) as usize {
            if let Some(o) = out.get_mut(a + i) {
                let v = f(i as f64 / PCM_RATE as f64) as f32;
                o[0] += v;
                o[1] += v;
            }
        }
    };
    let tau = std::f64::consts::TAU;
    let scale = [55.0, 55.0, 65.41, 49.0];
    for b in 0..((len - offset) / step) as usize + 1 {
        let t = offset + b as f64 * step;
        let full = drop_at.is_none_or(|d| t >= d - 0.01);
        let g = if full { 1.0 } else { 0.35 };
        if full || b % 4 == 0 {
            let k = if b % 4 == 0 { 0.9 } else { 0.65 };
            add(t, 0.28, &mut |x| k * g * (tau * (48.0 * x + 5.5 * (1.0 - (-x * 32.0).exp()))).sin() * (-x * 11.0).exp());
        }
        if b % 2 == 1 && full {
            add(t, 0.16, &mut |x| 0.3 * (rng.f() * 2.0 - 1.0) * (-x * 24.0).exp());
        }
        for h in 0..2 {
            add(t + h as f64 * step / 2.0, 0.04, &mut |x| 0.10 * g * (rng.f() * 2.0 - 1.0) * (-x * 90.0).exp());
        }
        let f = scale[(b / 4) % 4];
        if full {
            add(t, step * 0.9, &mut |x| 0.16 * ((tau * f * x).sin() + 0.4 * (tau * f * 2.0 * x).sin()) * (1.0 - (-x * 60.0).exp()) * (-x * 2.0).exp());
        }
        add(t, step * 0.8, &mut |x| 0.035 * ((tau * f * 4.0 * x).sin() + (tau * f * 6.0 * x).sin()) * (-x * 3.0).exp());
    }
    out.iter_mut().for_each(|s| *s = s.map(|v| (v * 0.9).tanh()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_tempo_and_beats() {
        for (bpm, off) in [(90.0, 0.31), (100.0, 0.0), (120.0, 0.12), (128.0, 0.4), (140.0, 0.05), (174.0, 0.2)] {
            let a = analyze(&demo_track(bpm, 24.0, off, None)).unwrap();
            assert!((a.bpm - bpm).abs() < 0.4, "{bpm}: got {}", a.bpm);
            assert!(a.confidence > 0.5, "{bpm}: confidence {}", a.confidence);
            let step = 60.0 / bpm;
            let mid: Vec<f64> = a.beats.iter().map(|b| secs(b.t)).filter(|t| *t > 2.0 && *t < 22.0).collect();
            let worst = mid.iter().map(|t| { let x = (t - off) / step; (x - x.round()).abs() * step }).fold(0.0, f64::max);
            assert!(worst < 0.025, "{bpm}: beats off by {worst:.3}s");
        }
    }
    #[test]
    fn finds_drop_silence_and_downbeat() {
        let mut pcm = demo_track(128.0, 32.0, 0.0, Some(15.0));
        pcm.extend(vec![[0.0; 2]; PCM_RATE as usize * 2]);
        let a = analyze(&pcm).unwrap();
        assert_eq!(a.drops.len(), 1, "{:?}", a.drops.iter().map(|d| secs(*d)).collect::<Vec<_>>());
        assert!((secs(a.drops[0]) - 15.0).abs() < 0.6, "{}", secs(a.drops[0]));
        assert!(a.silences.iter().any(|s| secs(s.1 - s.0) > 1.0));
        let bar = 4.0 * 60.0 / 128.0;
        let d: Vec<f64> = a.beats.iter().filter(|b| b.downbeat && secs(b.t) > 16.0 && secs(b.t) < 30.0).map(|b| secs(b.t) / bar).collect();
        assert!(d.iter().all(|x| (x - x.round()).abs() < 0.05), "{d:?}");
    }
    #[test]
    fn low_confidence_on_noise_and_clear_errors() {
        let mut r = Rng(5);
        let noise: Vec<[f32; 2]> = (0..48000 * 10).map(|_| [(r.f() - 0.5) as f32 * 0.4; 2]).collect();
        if let Ok(a) = analyze(&noise) {
            assert!(a.confidence < 0.45, "{}", a.confidence);
        }
        assert!(analyze(&vec![[0.0; 2]; 48000 * 5]).is_err());
        assert!(analyze(&[[0.0; 2]; 100]).is_err());
    }
}
