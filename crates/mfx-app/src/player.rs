//! Playback. A worker mixes ahead into a ring buffer and the audio device's own clock drives the
//! picture, so sound and image cannot drift apart. Without a device a wall clock is used.
use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use mfx_core::audio::Mixer;
use mfx_core::media::PcmStore;
use mfx_core::model::Project;
use mfx_core::time::{from_samples, to_samples, Ticks};
use parking_lot::{Condvar, Mutex};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

type S = [f32; 2];
struct St {
    project: Arc<Project>,
    scope: Option<String>,
    playing: bool,
    rate: f64,
    /// Project sample position at `at`.
    pos: f64,
    at: Instant,
    /// Audio drives the clock (otherwise the wall clock does).
    audio: bool,
    generation: u64,
    range: Option<(i64, i64)>,
    looped: bool,
    device: String,
    device_changed: bool,
    error: Option<String>,
    peaks: HashMap<String, f32>,
    master: f32,
    loading: bool,
    quit: bool,
}
impl St {
    fn sr(&self) -> u32 {
        self.project.settings.sample_rate
    }
    fn end(&self) -> i64 {
        let d = match self.scope.as_deref().and_then(|s| self.project.sequence(s)) {
            Some(s) => mfx_core::model::tracks_duration(&s.tracks),
            None => self.project.duration(),
        };
        self.range.map_or(to_samples(d, self.sr()), |r| r.1)
    }
    fn begin(&self) -> i64 {
        self.range.map_or(0, |r| r.0)
    }
    fn raw(&self) -> f64 {
        if !self.playing {
            return self.pos;
        }
        let dt = Instant::now().checked_duration_since(self.at).map_or_else(|| -self.at.duration_since(Instant::now()).as_secs_f64(), |d| d.as_secs_f64());
        self.pos + dt * self.rate * self.sr() as f64
    }
}
#[derive(Default)]
struct Ring {
    q: VecDeque<(S, f64)>,
    primed: bool,
}
struct Inner {
    st: Mutex<St>,
    cv: Condvar,
    ring: Mutex<Ring>,
    store: Arc<PcmStore>,
}
#[derive(Clone)]
pub struct Player(Arc<Inner>);

#[derive(Serialize)]
pub struct Status {
    pub playing: bool,
    pub t: Ticks,
    pub rate: f64,
    pub audio: bool,
    pub error: Option<String>,
    pub peaks: HashMap<String, f32>,
    pub master: f32,
    pub loading: bool,
}

pub fn devices() -> Vec<String> {
    cpal::default_host().output_devices().map(|d| d.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
}

fn open(inner: &Arc<Inner>, name: &str) -> Result<(cpal::Stream, u32)> {
    let host = cpal::default_host();
    let dev = (!name.is_empty())
        .then(|| host.output_devices().ok()?.find(|d| d.name().is_ok_and(|n| n == name)))
        .flatten()
        .or_else(|| host.default_output_device())
        .ok_or_else(|| anyhow!("no audio output device was found"))?;
    let cfg = dev.default_output_config()?;
    let rate = cfg.sample_rate().0;
    let ch = cfg.channels() as usize;
    let conf: cpal::StreamConfig = cfg.clone().into();
    fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(dev: &cpal::Device, conf: &cpal::StreamConfig, ch: usize, rate: u32, inner: Arc<Inner>) -> Result<cpal::Stream> {
        let e = inner.clone();
        Ok(dev.build_output_stream(
            conf,
            move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
                let ts = info.timestamp();
                let delay = ts.playback.duration_since(&ts.callback).unwrap_or_default().min(Duration::from_millis(400));
                let mut first = None;
                {
                    let mut r = inner.ring.lock();
                    let ready = r.primed;
                    for f in out.chunks_mut(ch) {
                        let s = if ready { r.q.pop_front() } else { None };
                        if let (Some(s), None) = (&s, first) {
                            first = Some(s.1);
                        }
                        let v = s.map_or([0.0; 2], |s| s.0);
                        for (i, o) in f.iter_mut().enumerate() {
                            let x = if ch == 1 { (v[0] + v[1]) * 0.5 } else if i < 2 { v[i] } else { 0.0 };
                            *o = T::from_sample(x.clamp(-1.0, 1.0));
                        }
                    }
                }
                if let Some(p) = first {
                    // try_lock: the audio thread must never wait on the editor.
                    if let Some(mut st) = inner.st.try_lock() {
                        if st.audio {
                            st.pos = p;
                            st.at = Instant::now() + delay;
                        }
                    }
                }
                let _ = rate;
            },
            move |err| {
                let mut st = e.st.lock();
                st.error = Some(format!("audio device: {err}"));
                st.device_changed = true;
                e.cv.notify_all();
            },
            None,
        )?)
    }
    let s = match cfg.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&dev, &conf, ch, rate, inner.clone())?,
        cpal::SampleFormat::I16 => build::<i16>(&dev, &conf, ch, rate, inner.clone())?,
        cpal::SampleFormat::U16 => build::<u16>(&dev, &conf, ch, rate, inner.clone())?,
        cpal::SampleFormat::I32 => build::<i32>(&dev, &conf, ch, rate, inner.clone())?,
        f => return Err(anyhow!("the audio device uses an unsupported format ({f})")),
    };
    s.play()?;
    Ok((s, rate))
}

fn worker(inner: Arc<Inner>) {
    let mut stream: Option<(cpal::Stream, u32)> = None;
    let mut mixer = Mixer::default();
    let mut generation = u64::MAX;
    // Next project sample to mix, its fractional read position, and the tail kept for interpolation.
    let mut next = 0i64;
    let mut frac = 0f64;
    let mut buf: Vec<S> = vec![];
    let mut buf_at = 0i64;
    loop {
        let (project, scope, rate, end, begin, looped, start_pos) = {
            let mut st = inner.st.lock();
            loop {
                if st.quit {
                    return;
                }
                if st.playing && st.rate > 0.0 {
                    break;
                }
                // Release the device after a pause so other programs and sleep are not held up.
                if inner.cv.wait_for(&mut st, Duration::from_secs(20)).timed_out() && !st.playing {
                    stream = None;
                }
            }
            if st.device_changed {
                stream = None;
                generation = u64::MAX;
                // The new device takes over from the position heard last.
                st.pos = st.raw();
                st.at = Instant::now();
                st.device_changed = false;
            }
            // Without a device, look again only when playback starts, not on every pass.
            if stream.is_none() && generation != st.generation {
                let name = st.device.clone();
                drop(st);
                let r = open(&inner, &name);
                st = inner.st.lock();
                match r {
                    Ok(s) => {
                        stream = Some(s);
                        st.error = None;
                    }
                    Err(e) => {
                        st.error = Some(format!("{e:#}"));
                    }
                }
                generation = u64::MAX;
            }
            if generation != st.generation || st.audio != stream.is_some() {
                generation = st.generation;
                st.audio = stream.is_some();
                let now = st.pos;
                st.at = if st.audio { Instant::now() + Duration::from_millis(60) } else { Instant::now() };
                mixer.reset();
                let mut r = inner.ring.lock();
                r.q.clear();
                r.primed = false;
                next = now.floor() as i64;
                frac = 0.0;
                buf.clear();
                buf_at = next;
            }
            (st.project.clone(), st.scope.clone(), st.rate, st.end(), st.begin(), st.looped, st.pos)
        };
        let _ = start_pos;
        let Some((_, dev_rate)) = &stream else {
            // Wall clock: only meters are produced here.
            let sr = project.settings.sample_rate;
            let at = inner.st.lock().raw() as i64;
            let mut b = vec![[0f32; 2]; (sr / 20) as usize];
            mixer.mix(&project, scope.as_deref(), at, &mut b, &inner.store, false);
            let m = b.iter().fold(0f32, |m, s| m.max(s[0].abs()).max(s[1].abs()));
            let mut st = inner.st.lock();
            st.peaks = mixer.peaks.clone();
            st.master = m;
            st.loading = mixer.loading;
            inner.cv.wait_for(&mut st, Duration::from_millis(50));
            continue;
        };
        let have = inner.ring.lock().q.len();
        let target = *dev_rate as usize * 14 / 100;
        if have >= target {
            inner.ring.lock().primed = true;
            let mut st = inner.st.lock();
            inner.cv.wait_for(&mut st, Duration::from_millis(12));
            continue;
        }
        // Mix a block, then read it at the playback rate.
        const N: usize = 1024;
        let step = rate * project.settings.sample_rate as f64 / *dev_rate as f64;
        let mut block = vec![[0f32; 2]; N];
        if next < end {
            let n = ((end - next) as usize).min(N);
            mixer.mix(&project, scope.as_deref(), next, &mut block[..n], &inner.store, false);
        }
        let m = block.iter().fold(0f32, |m, s| m.max(s[0].abs()).max(s[1].abs()));
        {
            let mut st = inner.st.lock();
            for (k, v) in &mixer.peaks {
                st.peaks.insert(k.clone(), *v);
            }
            let keep: Vec<String> = mixer.peaks.keys().cloned().collect();
            st.peaks.retain(|k, _| keep.contains(k));
            st.master = m;
            st.loading = mixer.loading;
            if st.generation != generation {
                continue;
            }
        }
        if mixer.loading {
            // Sound is still being decoded: hold rather than playing a silent gap.
            let mut st = inner.st.lock();
            mixer.reset();
            inner.cv.wait_for(&mut st, Duration::from_millis(40));
            if inner.ring.lock().q.is_empty() {
                st.at = Instant::now() + Duration::from_millis(60);
            }
            continue;
        }
        next += N as i64;
        buf.extend(block);
        let mut out = vec![];
        while (frac as usize) + 1 < buf.len() {
            let i = frac as usize;
            let k = (frac - i as f64) as f32;
            let (a, b) = (buf[i], buf[i + 1]);
            let s = [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k];
            let at = buf_at as f64 + frac;
            if looped && at >= end as f64 {
                break;
            }
            out.push((s, at));
            frac += step;
        }
        let used = (frac as usize).min(buf.len());
        buf.drain(..used);
        buf_at += used as i64;
        frac -= used as f64;
        inner.ring.lock().q.extend(out);
        if looped && buf_at + N as i64 / 2 >= end && next >= end {
            next = begin;
            buf_at = begin;
            buf.clear();
            frac = 0.0;
            mixer.reset();
        }
    }
}

impl Player {
    pub fn new(store: Arc<PcmStore>) -> Self {
        let p = Arc::new(Project::new("", Default::default()));
        let inner = Arc::new(Inner {
            st: Mutex::new(St { project: p, scope: None, playing: false, rate: 1.0, pos: 0.0, at: Instant::now(), audio: false, generation: 0, range: None, looped: false, device: String::new(), device_changed: false, error: None, peaks: Default::default(), master: 0.0, loading: false, quit: false }),
            cv: Condvar::new(),
            ring: Default::default(),
            store,
        });
        let i = inner.clone();
        std::thread::Builder::new().name("audio".into()).spawn(move || worker(i)).expect("audio thread");
        Player(inner)
    }
    /// Swap in an edited project; sound follows at the next block.
    pub fn set_project(&self, p: Arc<Project>, scope: Option<String>) {
        let mut st = self.0.st.lock();
        let (old, new) = (st.sr(), p.settings.sample_rate);
        if old != new {
            st.pos = st.pos * new as f64 / old as f64;
            st.generation += 1;
        }
        if st.scope != scope {
            st.generation += 1;
            st.range = None;
        }
        st.project = p;
        st.scope = scope;
    }
    pub fn play(&self, from: Option<Ticks>, rate: f64, range: Option<(Ticks, Ticks)>, looped: bool) {
        let mut st = self.0.st.lock();
        let sr = st.sr();
        let now = st.raw();
        st.range = range.map(|r| (to_samples(r.0, sr), to_samples(r.1, sr))).filter(|r| r.1 > r.0);
        st.looped = looped;
        let mut pos = from.map_or(now, |t| to_samples(t, sr) as f64);
        let (b, e) = (st.begin() as f64, st.end() as f64);
        if rate > 0.0 && pos >= e - 1.0 || pos < b {
            pos = b;
        }
        st.pos = pos;
        st.rate = if rate == 0.0 { 1.0 } else { rate.clamp(-8.0, 8.0) };
        st.audio = false;
        st.at = Instant::now();
        st.playing = true;
        st.generation += 1;
        self.0.cv.notify_all();
    }
    pub fn pause(&self) -> Ticks {
        let mut st = self.0.st.lock();
        st.pos = st.raw().clamp(0.0, st.end().max(0) as f64);
        st.playing = false;
        st.audio = false;
        st.generation += 1;
        st.peaks.clear();
        st.master = 0.0;
        let mut r = self.0.ring.lock();
        r.q.clear();
        r.primed = false;
        self.0.cv.notify_all();
        from_samples(st.pos.round() as i64, st.sr())
    }
    pub fn seek(&self, t: Ticks) {
        let mut st = self.0.st.lock();
        st.pos = to_samples(t.max(0), st.sr()) as f64;
        st.at = Instant::now();
        st.audio = false;
        st.generation += 1;
        let mut r = self.0.ring.lock();
        r.q.clear();
        r.primed = false;
        self.0.cv.notify_all();
    }
    pub fn set_device(&self, name: &str) {
        let mut st = self.0.st.lock();
        if st.device != name {
            st.device = name.into();
            st.device_changed = true;
            self.0.cv.notify_all();
        }
    }
    pub fn position(&self) -> Ticks {
        self.status().t
    }
    pub fn status(&self) -> Status {
        let mut st = self.0.st.lock();
        let mut p = st.raw();
        let (b, e) = (st.begin() as f64, st.end() as f64);
        if st.playing {
            let done = if st.rate > 0.0 { p >= e } else { p <= b };
            if done && st.looped && e > b {
                if !st.audio {
                    p = if st.rate > 0.0 { b } else { e };
                    st.pos = p;
                    st.at = Instant::now();
                }
            } else if done {
                p = if st.rate > 0.0 { e } else { b };
                st.pos = p;
                st.playing = false;
                st.audio = false;
                st.generation += 1;
                st.peaks.clear();
                st.master = 0.0;
                let mut r = self.0.ring.lock();
                r.q.clear();
                r.primed = false;
            }
        }
        Status { playing: st.playing, t: from_samples(p.clamp(0.0, e.max(0.0)).round() as i64, st.sr()), rate: st.rate, audio: st.audio, error: st.error.clone(), peaks: st.peaks.clone(), master: st.master, loading: st.loading }
    }
    pub fn quit(&self) {
        self.0.st.lock().quit = true;
        self.0.cv.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mfx_core::model::*;
    use mfx_core::time::{from_secs, secs};
    #[test]
    fn clock_runs_stops_at_the_end_and_loops() {
        let pl = Player::new(Arc::new(PcmStore::default()));
        let mut p = Project::new("t", Default::default());
        p.tracks[3].clips.push(Clip::new(Content::Adjustment, "", 0, from_secs(0.6)));
        pl.set_project(Arc::new(p), None);
        pl.play(None, 1.0, None, false);
        std::thread::sleep(Duration::from_millis(300));
        let s = pl.status();
        assert!(s.playing && (0.1..0.45).contains(&secs(s.t)), "{}", secs(s.t));
        std::thread::sleep(Duration::from_millis(600));
        let s = pl.status();
        assert!(!s.playing && s.t == from_secs(0.6));
        pl.play(Some(from_secs(0.5)), 1.0, None, true);
        std::thread::sleep(Duration::from_millis(500));
        assert!(pl.status().playing);
        pl.pause();
        pl.seek(from_secs(0.25));
        assert_eq!(pl.position(), from_secs(0.25));
        pl.play(None, -1.0, None, false);
        std::thread::sleep(Duration::from_millis(500));
        assert!(!pl.status().playing && pl.position() == 0);
        pl.quit();
    }
}
