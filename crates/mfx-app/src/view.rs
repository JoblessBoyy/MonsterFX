//! Preview frames: picks a size that keeps up with playback and remembers recent results.
use crate::App;
use anyhow::Result;
use mfx_core::render::{Image, Opts};
use mfx_core::time::Ticks;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Instant;

type Key = (u64, bool, Option<String>, Option<String>, Ticks, u32, u32);
#[derive(Default)]
struct Stats {
    ms: f64,
    /// Steps below the chosen quality while playing.
    drop: u32,
    calm: u32,
    shown: u64,
    skipped: u64,
    last: Option<Ticks>,
    issues: Vec<String>,
}
#[derive(Default)]
pub struct View {
    pub scope: Mutex<Option<String>>,
    /// Show the pending draft instead of the project.
    pub draft: AtomicBool,
    cache: Mutex<VecDeque<(Key, Arc<Image>)>>,
    stats: Mutex<Stats>,
}
const LEVELS: [f64; 5] = [1.0, 0.75, 0.5, 0.375, 0.25];

impl View {
    pub fn clear(&self) {
        self.cache.lock().clear();
        *self.stats.lock() = Stats::default();
        *self.scope.lock() = None;
        self.draft.store(false, Relaxed);
    }
    pub fn show_draft(&self, app: &App, on: bool) {
        let d = app.draft.lock().as_ref().map(|d| (d.project.clone(), d.scope.clone()));
        let on = on && d.is_some();
        self.draft.store(on, Relaxed);
        self.cache.lock().clear();
        match d {
            Some((p, s)) if on => app.player.set_project(p, s),
            _ => {
                if let Ok(p) = app.project() {
                    let s = self.scope.lock().clone().filter(|s| p.sequence(s).is_some());
                    app.player.set_project(p, s);
                }
            }
        }
    }
    pub fn report(&self) -> Value {
        let s = self.stats.lock();
        let c = self.cache.lock();
        json!({"frame_ms": (s.ms * 10.0).round() / 10.0, "scale": LEVELS[s.drop as usize], "shown": s.shown, "skipped": s.skipped, "issues": s.issues, "cached_frames": c.len(), "cached_mb": c.iter().map(|x| x.1.rgba.len()).sum::<usize>() >> 20})
    }
}

impl App {
    /// The picture at `t` (or at the playback clock), as a 32-byte header followed by RGBA.
    /// Header: width, height (u32), time in ticks (i64), render ms (f32), flags (u32: 1 playing,
    /// 2 reduced size, 4 problems), project revision (u64).
    pub fn preview_frame(&self, t: Option<Ticks>, max_w: u32, max_h: u32, bypass: Option<String>) -> Result<Vec<u8>> {
        let t0 = Instant::now();
        let playing = self.player.status().playing;
        let draft = self.view.draft.load(Relaxed);
        let (p, scope, rev) = {
            let d = if draft { self.draft.lock().as_ref().map(|d| (d.project.clone(), d.scope.clone())) } else { None };
            let (cur, rev) = self.with_doc(|d| Ok((d.hist.current.clone(), d.hist.revision)))?;
            match d {
                Some((p, s)) => (p, s, rev),
                None => (cur, self.view.scope.lock().clone(), rev),
            }
        };
        let fps = p.settings.fps;
        let t = fps.frame_to_ticks(fps.ticks_to_frame(t.unwrap_or_else(|| self.player.position()).max(0)));
        let s = self.settings();
        let (pw, ph) = (p.settings.width as f64, p.settings.height as f64);
        let short = pw.min(ph);
        let cap = match s["preview"]["quality"].as_str().unwrap_or("balanced") { "performance" => 360.0, "balanced" => 720.0, "high" => 1080.0, _ => short };
        let level = if playing && s["preview"]["adaptive"] != false { self.view.stats.lock().drop } else { 0 };
        let k = (cap / short).min(max_w.max(64) as f64 / pw).min(max_h.max(64) as f64 / ph).min(1.0) * LEVELS[level as usize];
        let (w, h) = (((pw * k / 2.0).round() as u32 * 2).max(2), ((ph * k / 2.0).round() as u32 * 2).max(2));
        let key: Key = (rev, draft, scope.clone(), bypass.clone(), t, w, h);
        let hit = self.view.cache.lock().iter().find(|x| x.0 == key).map(|x| x.1.clone());
        let mut issues = false;
        let (img, ms) = match hit {
            Some(i) => (i, 0.0),
            None => {
                let i = self.preview_gpu(|g| {
                    let i = g.frame(&p, t, Opts { w, h, scope: scope.as_deref(), bypass: bypass.as_deref() })?;
                    issues = !g.issues.is_empty();
                    if issues || !self.view.stats.lock().issues.is_empty() {
                        self.view.stats.lock().issues = g.issues.clone();
                    }
                    Ok(i)
                })?;
                let i = Arc::new(i);
                let mut c = self.view.cache.lock();
                c.push_back((key, i.clone()));
                let mut size: usize = c.iter().map(|x| x.1.rgba.len()).sum();
                while size > 320 << 20 {
                    size -= c.pop_front().map_or(0, |x| x.1.rgba.len());
                }
                (i, t0.elapsed().as_secs_f64() * 1000.0)
            }
        };
        {
            let mut st = self.view.stats.lock();
            if ms > 0.0 {
                st.ms = if st.ms == 0.0 { ms } else { st.ms * 0.8 + ms * 0.2 };
            }
            if playing {
                let len = fps.frame_len();
                st.shown += 1;
                if let Some(l) = st.last.filter(|l| t > *l && t - l < len * 40) {
                    st.skipped += ((t - l) / len - 1).max(0) as u64;
                }
                st.last = Some(t);
                // Drop a level when frames take longer than they last; climb back after a calm second.
                let budget = 1000.0 / fps.as_f64();
                if ms > 0.0 && st.ms > budget * 0.85 && st.drop < 4 {
                    st.drop += 1;
                    st.ms *= 0.6;
                    st.calm = 0;
                } else if st.ms < budget * 0.35 && st.drop > 0 {
                    st.calm += 1;
                    if st.calm > 60 {
                        st.drop -= 1;
                        st.calm = 0;
                    }
                }
            } else {
                st.last = None;
            }
        }
        let mut out = Vec::with_capacity(32 + img.rgba.len());
        out.extend(img.w.to_le_bytes());
        out.extend(img.h.to_le_bytes());
        out.extend(t.to_le_bytes());
        out.extend((ms as f32).to_le_bytes());
        out.extend((playing as u32 | ((level > 0) as u32) << 1 | (issues as u32) << 2).to_le_bytes());
        out.extend(rev.to_le_bytes());
        out.extend_from_slice(&img.rgba);
        Ok(out)
    }
}
