//! Local checks that work without any AI service: used by Optimize, diagnostics and the AI tools.
use crate::App;
use mfx_core::fx;
use mfx_core::media::PCM_RATE;
use mfx_core::model::*;
use mfx_core::render::Image;
use mfx_core::time::secs;
use serde_json::{json, Value};

fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
fn to_db(v: f32) -> f64 {
    r2(20.0 * v.max(1e-6).log10() as f64)
}

pub fn audio(pcm: &[[f32; 2]]) -> Value {
    let peak = pcm.iter().fold(0f32, |m, s| m.max(s[0].abs()).max(s[1].abs()));
    let rms = (pcm.iter().map(|s| (s[0] * s[0] + s[1] * s[1]) as f64 * 0.5).sum::<f64>() / pcm.len().max(1) as f64).sqrt() as f32;
    let clipped = pcm.iter().filter(|s| s[0].abs() >= 0.999 || s[1].abs() >= 0.999).count();
    let n = (PCM_RATE / 2) as usize;
    let levels: Vec<f64> = pcm.chunks(n * ((pcm.len() / n / 60).max(1))).map(|c| to_db((c.iter().map(|s| s[0] * s[0] + s[1] * s[1]).sum::<f32>() / 2.0 / c.len() as f32).sqrt())).collect();
    let mut silences = vec![];
    let mut from = None;
    let step = (PCM_RATE / 50) as usize;
    for (i, c) in pcm.chunks(step).map(|c| c.iter().all(|s| s[0].abs() < 0.004 && s[1].abs() < 0.004)).chain([false]).enumerate() {
        match (c, from) {
            (true, None) => from = Some(i),
            (false, Some(a)) => {
                if i - a >= 25 {
                    silences.push(json!([r2(a as f64 / 50.0), r2(i as f64 / 50.0)]));
                }
                from = None;
            }
            _ => {}
        }
    }
    silences.truncate(60);
    json!({"seconds": r2(pcm.len() as f64 / PCM_RATE as f64), "peak_db": to_db(peak), "average_db": to_db(rms), "clipped_samples": clipped, "level_curve_db": levels, "silences": silences})
}

/// Measurements a model without vision can still reason about.
pub fn picture(i: &Image) -> Value {
    let n = (i.rgba.len() / 4).max(1) as f64;
    let mut sum = [0f64; 3];
    let (mut dark, mut bright, mut sat) = (0usize, 0usize, 0f64);
    for p in i.rgba.chunks_exact(4) {
        (0..3).for_each(|k| sum[k] += p[k] as f64);
        let (hi, lo) = (p[..3].iter().max().unwrap(), p[..3].iter().min().unwrap());
        dark += (*hi < 16) as usize;
        bright += (*lo > 245) as usize;
        sat += if *hi > 0 { (hi - lo) as f64 / *hi as f64 } else { 0.0 };
    }
    json!({"average_color": format!("#{:02x}{:02x}{:02x}", (sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8), "brightness": r2((0.2126 * sum[0] + 0.7152 * sum[1] + 0.0722 * sum[2]) / n / 255.0), "saturation": r2(sat / n), "near_black": r2(dark as f64 / n), "near_white": r2(bright as f64 / n)})
}

/// Problems and suggestions, each with what to do about it.
pub fn project(app: &App, p: &Project) -> Value {
    let mut out: Vec<Value> = vec![];
    let mut add = |level: &str, area: &str, text: String, fix: &str, clip: Option<&Clip>, action: Option<Value>| {
        out.push(json!({"level": level, "area": area, "text": text, "fix": fix, "clip_id": clip.map(|c| &c.id), "time": clip.map(|c| secs(c.start)), "action": action}));
    };
    for id in mfx_core::store::missing(p) {
        let m = p.media(&id).unwrap();
        add("error", "media", format!("{} cannot be found at {}", m.name, m.path), "Relink it from the media library.", None, Some(json!({"kind": "relink", "media_id": id})));
    }
    let fps = p.settings.fps.as_f64();
    for m in &p.media {
        let used = p.tracks.iter().chain(p.sequences.iter().flat_map(|s| &s.tracks)).flat_map(|t| &t.clips).any(|c| c.media_id() == Some(&m.id));
        if m.kind == MediaKind::Video && used && (m.height > 1200 || m.width > 2100 || matches!(m.codec.as_str(), "hevc" | "av1" | "vp9") && m.height >= 1080) && !app.frames.has_proxy(&m.id) {
            add("tip", "performance", format!("{} is {}x{} {} and may be slow to scrub", m.name, m.width, m.height, m.codec), "Create a proxy. Exports still use the original.", None, Some(json!({"kind": "proxy", "media_id": m.id})));
        }
        if let Some(f) = m.fps.filter(|f| used && m.kind == MediaKind::Video && (f.as_f64() - fps).abs() > 0.02) {
            let k = f.as_f64() / fps;
            if (k - k.round()).abs() > 0.02 || k < 1.0 {
                add("info", "timing", format!("{} runs at {:.2} fps in a {:.2} fps project", m.name, f.as_f64(), fps), "Motion may look uneven. Match the project frame rate to your main footage if you can.", None, None);
            }
        }
    }
    // Heaviest stack of effects on screen at once.
    let weight = |c: &Clip| -> u32 { c.effects.iter().filter(|e| e.enabled).filter_map(|e| fx::effect(&e.effect)).map(|d| match d.cost.as_str() { "heavy" => 6, "medium" => 2, _ => 1 }).sum() };
    for t in p.tracks.iter().filter(|t| !t.hidden) {
        for c in &t.clips {
            let w = weight(c);
            if w >= 14 {
                add("tip", "performance", format!("'{}' has a heavy effect stack", c.name), "Preview may drop frames. Lower the preview quality or turn off some effects while editing.", Some(c), None);
            }
            if matches!(c.content, Content::Placeholder { .. }) {
                add("warning", "timeline", format!("'{}' is still an empty template slot", c.name), "Drop your own media on it.", Some(c), None);
            }
            if !t.kind.is_audio() && c.transform.opacity == 0.0 && c.keyframes.is_empty() {
                add("info", "timeline", format!("'{}' is fully transparent", c.name), "Raise its opacity or delete it.", Some(c), None);
            }
            if let (Some(d), false) = (p.source_duration(&c.content), c.freeze) {
                if c.source_in + c.source_len() > d + p.settings.fps.frame_len() * 2 {
                    add("warning", "timeline", format!("'{}' runs past the end of its media", c.name), "The last frame is held. Trim the clip.", Some(c), None);
                }
            }
        }
    }
    // Black gaps in the picture.
    let mut spans: Vec<(i64, i64)> = p.tracks.iter().filter(|t| !t.kind.is_audio() && !t.hidden && matches!(t.kind, TrackKind::Video | TrackKind::Overlay)).flat_map(|t| &t.clips).map(|c| (c.start, c.end())).collect();
    spans.sort();
    let mut end = 0;
    for (a, b) in spans {
        if a - end >= p.settings.fps.frame_len() {
            out_gap(&mut add, end, a);
        }
        end = end.max(b);
    }
    if p.duration() > end && end > 0 {
        add("info", "timeline", format!("The picture ends at {:.2}s but the project lasts {:.2}s", secs(end), secs(p.duration())), "Extend the picture or trim the sound.", None, None);
    }
    // Sound levels, only where the audio is already decoded.
    for c in p.tracks.iter().filter(|t| !t.muted).flat_map(|t| &t.clips).filter(|c| !c.audio.muted) {
        let Some(m) = c.media_id().and_then(|m| p.media(m)).filter(|m| m.has_audio) else { continue };
        let Some(pcm) = app.pcm.ready(m) else { continue };
        let s = pcm.samples();
        let r = |t: i64| ((secs(t) * PCM_RATE as f64) as usize).min(s.len());
        let part = &s[r(c.source_in)..r(c.source_in + c.source_len())];
        let peak = part.iter().step_by(4).fold(0f32, |m, s| m.max(s[0].abs()).max(s[1].abs()));
        let db = to_db(peak) + c.audio.volume;
        if peak > 0.0 && db > 0.5 {
            add("warning", "audio", format!("'{}' peaks at {db:+.1} dB and will distort", c.name), "Lower its volume or add a limiter.", Some(c), Some(json!({"kind": "volume", "clip_id": c.id, "value": r2(c.audio.volume - db - 1.0)})));
        }
    }
    if let Err(e) = mfx_core::export::check(&p.export) {
        add("error", "export", e.to_string(), "Change the export settings.", None, None);
    }
    if p.export.height > p.settings.height {
        add("info", "export", format!("Export is set to {}p but the project is {}p", p.export.height, p.settings.height), "Titles and effects are drawn at the larger size, footage is enlarged.", None, None);
    }
    let order = |v: &Value| ["error", "warning", "tip", "info"].iter().position(|x| v["level"] == *x);
    out.sort_by_key(order);
    out.into()
}
type Add<'a> = dyn FnMut(&str, &str, String, &str, Option<&Clip>, Option<Value>) + 'a;
fn out_gap(add: &mut Add, a: i64, b: i64) {
    add("info", "timeline", format!("There is no picture from {:.2}s to {:.2}s", secs(a), secs(b)), "Close the gap if it is not wanted.", None, Some(json!({"kind": "seek", "t": a})));
}
