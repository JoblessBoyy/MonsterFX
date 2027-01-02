//! The only way a project changes. The timeline UI, the inspector, templates, AI Beat Edit and
//! Monster AI all emit these commands, so every change is validated the same way and undoable.
use crate::ease::{Ease, Key};
use crate::fx;
use crate::model::*;
use crate::time::{from_secs, secs, Ticks};
use anyhow::{anyhow, bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Next gap large enough at or after the requested position.
    #[default]
    Free,
    /// Trim or remove whatever is underneath.
    Overwrite,
    /// Push later clips to the right.
    Insert,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Start,
    End,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClipMove {
    pub id: String,
    pub track_id: String,
    pub start: Ticks,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Command {
    AddMedia { media: Media },
    RemoveMedia { id: String },
    RelinkMedia { id: String, media: Media },
    Rename { name: String },
    SetSettings { patch: Value },
    SetExport { patch: Value },
    SetMaster { #[serde(default)] volume: Option<f64>, #[serde(default)] chain: Option<Vec<AudioFx>> },
    AddTrack { kind: TrackKind, #[serde(default)] name: Option<String>, #[serde(default)] index: Option<usize>, #[serde(default)] id: Option<String> },
    RemoveTrack { id: String },
    MoveTrack { id: String, index: usize },
    UpdateTrack { id: String, patch: Value },
    AddClip { #[serde(default)] track_id: Option<String>, clip: Clip, #[serde(default)] mode: Place },
    DeleteClips { ids: Vec<String>, #[serde(default)] ripple: bool },
    MoveClips { moves: Vec<ClipMove>, #[serde(default)] mode: Place },
    SplitClips { ids: Vec<String>, t: Ticks },
    TrimClip { id: String, edge: Edge, t: Ticks, #[serde(default)] ripple: bool },
    DuplicateClips { ids: Vec<String> },
    ReplaceMedia { id: String, media_id: String },
    SetSpeed { id: String, speed: f64, #[serde(default)] ripple: bool },
    SetSpeedRamp { id: String, points: Vec<SpeedPoint> },
    SetReverse { id: String, reverse: bool },
    FreezeFrame { id: String, t: Ticks, duration: Ticks },
    ExtractAudio { id: String },
    /// Merge patch over name, transform, blend, audio, content, keyframes and transitions.
    PatchClip { id: String, patch: Value },
    AddEffect { clip_id: String, effect: String, #[serde(default)] params: Params, #[serde(default)] intensity: Option<f64>, #[serde(default)] keyframes: Keyframes, #[serde(default)] id: Option<String> },
    RemoveEffect { clip_id: String, effect_id: String },
    UpdateEffect { clip_id: String, effect_id: String, #[serde(default)] enabled: Option<bool>, #[serde(default)] intensity: Option<f64>, #[serde(default)] params: Params },
    MoveEffect { clip_id: String, effect_id: String, index: usize },
    SetEffects { clip_id: String, effects: Vec<Effect> },
    SetKeyframe { clip_id: String, #[serde(default)] effect_id: Option<String>, prop: String, t: Ticks, v: f64, #[serde(default)] ease: Ease },
    RemoveKeyframe { clip_id: String, #[serde(default)] effect_id: Option<String>, prop: String, t: Ticks },
    /// Turn the entrance, exit and transitions of a clip into keyframes that can be moved, or back
    /// into automatic ones. `part`: text.in | text.out | in | out; all of them when left out.
    AnimationKeys { clip_id: String, #[serde(default)] part: Option<String>, on: bool },
    ClearKeyframes { clip_id: String, #[serde(default)] effect_id: Option<String>, prop: String },
    SetTransition { clip_id: String, edge: Edge, transition: Option<Transition> },
    Group { ids: Vec<String> },
    Ungroup { ids: Vec<String> },
    /// Follow another clip's position, scale and rotation. `t` is the moment at which nothing moves.
    SetParent { clip_id: String, #[serde(default)] parent_id: Option<String>, #[serde(default)] t: Ticks },
    PasteProperties { from: Box<Clip>, to: Vec<String>, what: Vec<String> },
    AddMarker { t: Ticks, #[serde(default = "user")] kind: String, #[serde(default)] label: String, #[serde(default)] color: String },
    UpdateMarker { id: String, #[serde(default)] t: Option<Ticks>, #[serde(default)] label: Option<String>, #[serde(default)] color: Option<String> },
    RemoveMarker { id: String },
    ClearMarkers { #[serde(default)] kinds: Vec<String> },
    SetBeats { media_id: String, analysis: Option<crate::beat::BeatAnalysis> },
    Nest { ids: Vec<String>, name: String, #[serde(default)] id: Option<String> },
    Unnest { id: String },
    LogAi { entry: AiOperation },
    SetLyrics { edit: Option<Box<crate::lyrics::LyricEdit>> },
}
fn user() -> String {
    "user".into()
}

/// RFC 7386 merge patch, except that `null` leaves optional fields as null instead of removing them.
pub fn merge(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(t), Value::Object(p)) => {
            for (k, v) in p {
                merge(t.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (t, p) => *t = p.clone(),
    }
}
fn patched<T: Serialize + serde::de::DeserializeOwned>(v: &T, patch: &Value) -> Result<T> {
    let mut j = serde_json::to_value(v)?;
    merge(&mut j, patch);
    serde_json::from_value(j).context("invalid value in patch")
}

fn track_accepts(k: TrackKind, c: &Content, media: Option<&Media>) -> bool {
    let audio = matches!(media, Some(m) if m.kind == MediaKind::Audio);
    match c {
        Content::Media { .. } if audio => k == TrackKind::Audio,
        Content::Media { .. } => true, // video on an audio track plays its sound only
        _ => k != TrackKind::Audio,
    }
}

fn clip_mut<'a>(p: &'a mut Project, id: &str) -> Result<&'a mut Clip> {
    let (t, c) = p.find_clip(id).ok_or_else(|| anyhow!("clip {id} does not exist"))?;
    ensure!(!p.tracks[t].locked, "track '{}' is locked", p.tracks[t].name);
    Ok(&mut p.tracks[t].clips[c])
}
fn find(p: &Project, id: &str) -> Result<(usize, usize)> {
    let (t, c) = p.find_clip(id).ok_or_else(|| anyhow!("clip {id} does not exist"))?;
    ensure!(!p.tracks[t].locked, "track '{}' is locked", p.tracks[t].name);
    Ok((t, c))
}
fn track_ix(p: &Project, id: &str) -> Result<usize> {
    p.tracks.iter().position(|t| t.id == id).ok_or_else(|| anyhow!("track {id} does not exist"))
}
fn finite(v: f64, what: &str) -> Result<f64> {
    ensure!(v.is_finite(), "{what} must be a finite number");
    Ok(v)
}

/// Drop `n` ticks from the front of a clip, keeping what it shows aligned with the timeline.
fn cut_front(c: &mut Clip, n: Ticks) {
    let used = c.source_offset(n).round() as Ticks;
    if !c.reverse && !c.freeze {
        c.source_in += used;
    }
    slice_ramp(c, n, c.duration);
    shift_keys(c, n);
    if let Content::Text { text } = &mut c.content {
        text.word_times.iter_mut().for_each(|t| *t -= n);
    }
    c.start += n;
    c.duration -= n;
    c.audio.fade_in = (c.audio.fade_in - n).max(0);
}
fn cut_back(c: &mut Clip, n: Ticks) {
    let keep = c.duration - n;
    let used = c.source_offset(c.duration) - c.source_offset(keep);
    if c.reverse && !c.freeze {
        c.source_in += used.round() as Ticks;
    }
    slice_ramp(c, 0, keep);
    resize(c, keep);
    c.audio.fade_out = (c.audio.fade_out - n).max(0);
}
fn slice_ramp(c: &mut Clip, from: Ticks, to: Ticks) {
    if c.speed_ramp.len() < 2 || c.duration <= 0 {
        return;
    }
    let (a, b) = (from as f64 / c.duration as f64, to as f64 / c.duration as f64);
    let pts = c.speed_ramp.clone();
    let at = |x: f64| -> f64 {
        let i = pts.partition_point(|p| p.at <= x);
        if i == 0 { return pts[0].speed }
        if i == pts.len() { return pts[i - 1].speed }
        let (p, q) = (pts[i - 1], pts[i]);
        p.speed + (q.speed - p.speed) * (x - p.at) / (q.at - p.at).max(1e-9)
    };
    let mut out = vec![SpeedPoint { at: 0.0, speed: at(a) }];
    out.extend(pts.iter().filter(|p| p.at > a + 1e-9 && p.at < b - 1e-9).map(|p| SpeedPoint { at: (p.at - a) / (b - a), speed: p.speed }));
    out.push(SpeedPoint { at: 1.0, speed: at(b) });
    c.speed_ramp = out;
}
fn shift_keys(c: &mut Clip, n: Ticks) {
    for k in c.keyframes.values_mut().chain(c.effects.iter_mut().flat_map(|e| e.keyframes.values_mut())) {
        k.iter_mut().for_each(|k| k.t -= n);
    }
    // An entrance stays at the start of its clip.
    c.keyframes.iter_mut().filter(|(k, _)| k.as_str() == "text.in" || k.starts_with("in.")).for_each(|(_, l)| l.iter_mut().for_each(|k| k.t += n));
}
/// An exit stays at the end of its clip when the length changes.
fn resize(c: &mut Clip, to: Ticks) {
    let by = to - c.duration;
    c.keyframes.iter_mut().filter(|(k, _)| k.as_str() == "text.out" || k.starts_with("out.")).for_each(|(_, l)| l.iter_mut().for_each(|k| k.t += by));
    c.duration = to;
}
/// Turn automatic animations into keyframes, or back.
pub fn key_animations(c: &mut Clip, part: Option<&str>, on: bool) {
    let d = c.duration;
    let words = word_keys(c).filter(|_| on && part.is_none_or(|p| p == "text.in"));
    let mut set = |id: &str, prop: &str, len: Option<Ticks>, end: bool| {
        if part.is_some_and(|p| p != id) {
            return;
        }
        let Some(len) = len.filter(|_| on) else { c.keyframes.remove(prop); return };
        let len = len.clamp(1, d);
        let (a, b) = if end { (d - len, d) } else { (0, len) };
        c.keyframes.insert(prop.into(), vec![Key { t: a, v: 0.0, ease: Ease::Linear }, Key { t: b, v: 1.0, ease: Ease::Linear }]);
    };
    let (i, o) = match &c.content {
        Content::Text { text } => (Some(&text.anim_in).filter(|a| a.kind != "none" && !text.by_word()).map(|a| a.duration), Some(&text.anim_out).filter(|a| a.kind != "none").map(|a| a.duration)),
        _ => (None, None),
    };
    let (ti, to) = (c.transition_in.as_ref().map(|t| t.duration), c.transition_out.as_ref().map(|t| t.duration));
    set("text.in", "text.in", i, false);
    set("text.out", "text.out", o, true);
    set("in", "in.progress", ti, false);
    set("out", "out.progress", to, true);
    // Words with their own times: a pair of keyframes for each word, when asked for by name.
    if let Some(l) = words.filter(|_| part.is_some()) {
        c.keyframes.insert("text.in".into(), l);
    }
}
fn word_keys(c: &Clip) -> Option<Vec<Key>> {
    let Content::Text { text } = &c.content else { return None };
    if !text.by_word() || text.anim_in.kind == "none" {
        return None;
    }
    let n = text.word_times.len();
    let mut l: Vec<Key> = vec![];
    for (i, &a) in text.word_times.iter().enumerate() {
        let b = (a + text.anim_in.duration).min(text.word_times.get(i + 1).copied().unwrap_or(c.duration)).max(a + 1);
        for (t, v) in [(a, i), (b, i + 1)] {
            if l.last().is_none_or(|k| k.t < t) { l.push(Key { t, v: v as f64 / n as f64, ease: Ease::Linear }) } else if let Some(k) = l.last_mut() { k.v = v as f64 / n as f64 }
        }
    }
    Some(l)
}
/// A new length for an entrance, exit or transition stretches its keyframes.
fn stretch(old: &Clip, c: &mut Clip) {
    let len = |c: &Clip, k: &str| match (k, &c.content) {
        ("text.in", Content::Text { text }) => text.anim_in.duration,
        ("text.out", Content::Text { text }) => text.anim_out.duration,
        ("in.progress", _) => c.transition_in.as_ref().map_or(0, |t| t.duration),
        ("out.progress", _) => c.transition_out.as_ref().map_or(0, |t| t.duration),
        _ => 0,
    };
    if c.keyframes.contains_key("text.in") && old.keyframes.get("text.in") == c.keyframes.get("text.in") {
        if let (Content::Text { text: a }, Content::Text { text: b }) = (&old.content, &c.content) {
            if (&a.word_times, a.by_word(), a.anim_in.duration) != (&b.word_times, b.by_word(), b.anim_in.duration) && (a.by_word() || b.by_word()) {
                return key_animations(c, Some("text.in"), true);
            }
        }
    }
    for k in ["text.in", "text.out", "in.progress", "out.progress"] {
        let (a, b, d) = (len(old, k), len(c, k).min(c.duration), c.duration);
        if a == b || a <= 0 || b <= 0 || old.keyframes.get(k) != c.keyframes.get(k) {
            continue;
        }
        if let Some(l) = c.keyframes.get_mut(k) {
            let from = if k.contains("out") { d } else { 0 };
            l.iter_mut().for_each(|x| x.t = from + ((x.t - from) as f64 * b as f64 / a as f64).round() as Ticks);
            l.dedup_by_key(|x| x.t);
        }
    }
}
/// Keyframes go with the animation, transition or parameter that they move.
fn drop_orphans(c: &mut Clip) {
    let none = |a: &TextAnim| a.kind == "none";
    let gone: Vec<String> = c.keyframes.keys().filter(|k| c.key_range(k).is_none() || matches!((k.as_str(), &c.content), ("text.in", Content::Text { text }) if none(&text.anim_in)) || matches!((k.as_str(), &c.content), ("text.out", Content::Text { text }) if none(&text.anim_out))).cloned().collect();
    gone.iter().for_each(|k| { c.keyframes.remove(k); });
}
/// Keyframes decide how long their animation lasts.
fn follow_keys(c: &mut Clip) {
    if !c.keyframes.keys().any(|k| k.contains('.')) {
        return;
    }
    drop_orphans(c);
    let d = c.duration;
    let first = |c: &Clip, k: &str| c.keyframes.get(k).and_then(|l| l.first()).map(|k| (d - k.t).clamp(1, d));
    let last = |c: &Clip, k: &str| c.keyframes.get(k).and_then(|l| l.last()).map(|k| k.t.clamp(1, d));
    let (ti, to, i, o) = (last(c, "text.in"), first(c, "text.out"), last(c, "in.progress"), first(c, "out.progress"));
    if let Content::Text { text } = &mut c.content {
        if let Some(x) = ti.filter(|_| !text.by_word()) { text.anim_in.duration = x }
        if let Some(x) = to { text.anim_out.duration = x }
    }
    if let (Some(x), Some(t)) = (i, &mut c.transition_in) { t.duration = x }
    if let (Some(x), Some(t)) = (o, &mut c.transition_out) { t.duration = x }
}
fn split(c: &Clip, t: Ticks) -> (Clip, Clip) {
    let (mut a, mut b) = (c.clone(), c.clone());
    b.id = new_id();
    b.effects.iter_mut().for_each(|e| e.id = new_id());
    cut_back(&mut a, c.end() - t);
    cut_front(&mut b, t - c.start);
    a.transition_out = None;
    b.transition_in = None;
    a.audio.fade_out = 0;
    b.audio.fade_in = 0;
    if let Content::Text { text } = &mut a.content {
        text.anim_out.kind = "none".into();
    }
    if let Content::Text { text } = &mut b.content {
        text.anim_in.kind = "none".into();
    }
    (a, b)
}

fn place(tr: &mut Track, mut clip: Clip, mode: Place) -> Ticks {
    clip.start = clip.start.max(0);
    match mode {
        Place::Free => {
            for c in &tr.clips {
                if c.end() <= clip.start {
                    continue;
                }
                if c.start >= clip.end() {
                    break;
                }
                clip.start = c.end();
            }
        }
        Place::Overwrite => {
            let (s, e) = (clip.start, clip.end());
            let mut out = vec![];
            for mut c in tr.clips.drain(..) {
                if c.end() <= s || c.start >= e {
                    out.push(c);
                } else if c.start < s && c.end() > e {
                    let (a, b) = split(&c, s);
                    let (_, b) = split(&b, e);
                    out.push(a);
                    out.push(b);
                } else if c.start < s {
                    let n = c.end() - s;
                    cut_back(&mut c, n);
                    out.push(c);
                } else if c.end() > e {
                    let n = e - c.start;
                    cut_front(&mut c, n);
                    out.push(c);
                }
            }
            tr.clips = out;
        }
        Place::Insert => {
            let (s, d) = (clip.start, clip.duration);
            if let Some(i) = tr.clip_at(s) {
                if tr.clips[i].start < s {
                    let (a, b) = split(&tr.clips[i], s);
                    tr.clips[i] = a;
                    tr.clips.insert(i + 1, b);
                }
            }
            let first = tr.clips.iter().filter(|c| c.start >= s).map(|c| c.start).min();
            let push = first.map_or(0, |f| (s + d - f).max(0));
            tr.clips.iter_mut().filter(|c| c.start >= s).for_each(|c| c.start += push);
        }
    }
    let start = clip.start;
    let i = tr.clips.partition_point(|c| c.start < clip.start);
    tr.clips.insert(i, clip);
    start
}

fn check_effect(e: &mut Effect) -> Result<()> {
    let def = fx::effect(&e.effect).ok_or_else(|| anyhow!("effect '{}' does not exist", e.effect))?;
    finite(e.intensity, "intensity")?;
    e.intensity = e.intensity.clamp(0.0, 1.0);
    fx::check_params(&def.params, &mut e.params).with_context(|| format!("effect '{}'", def.name))?;
    for (k, keys) in &e.keyframes {
        ensure!(k == "intensity" || def.params.iter().any(|p| &p.id == k && p.kind == "num"), "'{k}' cannot be keyframed on {}", def.name);
        ensure!(keys.windows(2).all(|w| w[0].t < w[1].t) && keys.iter().all(|k| k.v.is_finite()), "keyframes for '{k}' are not in order");
    }
    Ok(())
}
fn check_transition(t: &mut Transition, clip_len: Ticks) -> Result<()> {
    let def = fx::transition(&t.kind).ok_or_else(|| anyhow!("transition '{}' does not exist", t.kind))?;
    fx::check_params(&def.params, &mut t.params)?;
    ensure!(t.duration > 0, "transition duration must be positive");
    t.duration = t.duration.min(clip_len);
    Ok(())
}
fn check_clip(p: &Project, c: &mut Clip) -> Result<()> {
    ensure!(c.duration > 0, "clip duration must be positive");
    ensure!(c.speed.is_finite() && (0.01..=100.0).contains(&c.speed), "speed must be between 0.01x and 100x");
    ensure!(fx::BLEND_MODES.contains(&c.blend.as_str()), "blend mode '{}' does not exist", c.blend);
    c.motion_blur = finite(c.motion_blur, "motion blur")?.clamp(0.0, 4.0);
    for (prop, lo, hi) in CLIP_PROPS {
        let v = finite(c.base_prop(prop), prop)?;
        c.set_base_prop(prop, v.clamp(*lo, *hi));
    }
    for (k, keys) in &c.keyframes {
        ensure!(c.key_range(k).is_some(), "'{k}' cannot be keyframed on this clip");
        ensure!(keys.windows(2).all(|w| w[0].t < w[1].t) && keys.iter().all(|k| k.v.is_finite()), "keyframes for '{k}' are not in order");
    }
    for e in &mut c.effects {
        check_effect(e)?;
    }
    for a in &mut c.audio.chain {
        crate::audio::dsp::check(a)?;
    }
    c.audio.fade_in = c.audio.fade_in.clamp(0, c.duration);
    c.audio.fade_out = c.audio.fade_out.clamp(0, c.duration);
    let d = c.duration;
    for t in [&mut c.transition_in, &mut c.transition_out].into_iter().flatten() {
        check_transition(t, d)?;
    }
    match &mut c.content {
        Content::Media { media_id } => ensure!(p.media(media_id).is_some(), "media {media_id} does not exist"),
        Content::Sequence { sequence_id } => ensure!(p.sequence(sequence_id).is_some(), "sequence {sequence_id} does not exist"),
        Content::Overlay { overlay_id, params } => {
            let def = fx::overlay(overlay_id).ok_or_else(|| anyhow!("overlay '{overlay_id}' does not exist"))?;
            fx::check_params(&def.params, params)?;
        }
        Content::Text { text } => {
            ensure!(text.text.chars().count() <= 20_000, "text is too long");
            text.size = finite(text.size, "size")?.clamp(4.0, 2000.0);
            text.extrude = finite(text.extrude, "extrude")?.clamp(0.0, 200.0);
            text.kashida = text.kashida.min(20);
            text.scatter = finite(text.scatter, "scatter")?.clamp(0.0, 1.0);
            text.lens = finite(text.lens, "lens")?.clamp(-1.0, 1.0);
            text.shadow_scale = finite(text.shadow_scale, "shadow size")?.clamp(0.2, 4.0);
            for a in [&text.anim_in, &text.anim_out] {
                ensure!(a.kind == "none" || crate::text::ANIMS.contains(&a.kind.as_str()), "text animation '{}' does not exist", a.kind);
            }
            ensure!(["light", "appear"].contains(&text.word_mode.as_str()), "word_mode must be light or appear");
        }
        _ => {}
    }
    Ok(())
}

/// Pick a track that accepts `c` and has room, or make one.
fn auto_track(p: &mut Project, c: &Clip) -> usize {
    let media = c.media_id().and_then(|m| p.media(m)).cloned();
    let want = match &c.content {
        Content::Text { .. } => TrackKind::Text,
        Content::Overlay { .. } => TrackKind::Overlay,
        Content::Adjustment => TrackKind::Adjustment,
        Content::Media { .. } if media.as_ref().is_some_and(|m| m.kind == MediaKind::Audio) => TrackKind::Audio,
        _ => TrackKind::Video,
    };
    let free = |t: &Track| !t.locked && t.kind == want && !t.clips.iter().any(|x| x.start < c.end() && x.end() > c.start);
    let found = if want == TrackKind::Video { p.tracks.iter().rposition(free) } else { p.tracks.iter().position(free) };
    found.unwrap_or_else(|| insert_track(p, want, None, None, None))
}
fn insert_track(p: &mut Project, kind: TrackKind, name: Option<String>, index: Option<usize>, id: Option<String>) -> usize {
    let n = p.tracks.iter().filter(|t| t.kind == kind).count() + 1;
    let label = match kind {
        TrackKind::Video => "Video",
        TrackKind::Overlay => "Overlay",
        TrackKind::Text => "Text",
        TrackKind::Adjustment => "Adjustment",
        TrackKind::Audio => "Audio",
    };
    let first_audio = p.tracks.iter().position(|t| t.kind.is_audio()).unwrap_or(p.tracks.len());
    let ix = if kind.is_audio() {
        index.unwrap_or(p.tracks.len()).clamp(first_audio, p.tracks.len())
    } else {
        let same = p.tracks.iter().position(|t| t.kind == kind);
        let default = if kind == TrackKind::Video { same.unwrap_or(first_audio) } else { same.unwrap_or(0) };
        index.unwrap_or(default).min(first_audio)
    };
    let mut t = Track::new(kind, &name.unwrap_or_else(|| format!("{label} {n}")));
    if let Some(id) = id {
        t.id = id;
    }
    p.tracks.insert(ix, t);
    ix
}

fn keys_of<'a>(c: &'a mut Clip, effect_id: &Option<String>, prop: &str) -> Result<&'a mut Keyframes> {
    match effect_id {
        None => {
            ensure!(c.key_range(prop).is_some(), "'{prop}' cannot be keyframed on this clip");
            Ok(&mut c.keyframes)
        }
        Some(id) => {
            let e = c.effects.iter_mut().find(|e| &e.id == id).ok_or_else(|| anyhow!("effect {id} is not on this clip"))?;
            let def = fx::effect(&e.effect).ok_or_else(|| anyhow!("unknown effect"))?;
            ensure!(prop == "intensity" || def.params.iter().any(|p| p.id == prop && p.kind == "num"), "'{prop}' cannot be keyframed on {}", def.name);
            Ok(&mut e.keyframes)
        }
    }
}

/// Apply one command. Returns ids of clips/tracks/effects it created.
pub fn apply(p: &mut Project, cmd: Command) -> Result<Vec<String>> {
    let mut made = vec![];
    match cmd {
        Command::AddMedia { media } => {
            ensure!(p.media(&media.id).is_none(), "media already added");
            p.media.push(media);
        }
        Command::RemoveMedia { id } => {
            ensure!(p.media(&id).is_some(), "media {id} does not exist");
            let used = |t: &Track| t.clips.iter().any(|c| c.media_id() == Some(&id));
            ensure!(!p.tracks.iter().chain(p.sequences.iter().flat_map(|s| &s.tracks)).any(|t| used(t)), "this media is used on the timeline; delete its clips first");
            p.media.retain(|m| m.id != id);
            p.beats.remove(&id);
        }
        Command::RelinkMedia { id, mut media } => {
            let m = p.media.iter_mut().find(|m| m.id == id).ok_or_else(|| anyhow!("media {id} does not exist"))?;
            ensure!(m.kind == media.kind, "the replacement file is a different kind of media");
            media.id = id;
            *m = media;
        }
        Command::Rename { name } => {
            ensure!(!name.trim().is_empty(), "name cannot be empty");
            p.name = name.trim().into();
        }
        Command::SetSettings { patch } => p.settings = patched(&p.settings, &patch)?,
        Command::SetExport { patch } => p.export = patched(&p.export, &patch)?,
        Command::SetMaster { volume, chain } => {
            if let Some(v) = volume {
                p.master_volume = finite(v, "volume")?.clamp(-60.0, 24.0);
            }
            if let Some(mut c) = chain {
                c.iter_mut().try_for_each(crate::audio::dsp::check)?;
                p.master_chain = c;
            }
        }
        Command::AddTrack { kind, name, index, id } => {
            ensure!(p.tracks.len() < 200, "too many tracks");
            let i = insert_track(p, kind, name, index, id);
            made.push(p.tracks[i].id.clone());
        }
        Command::RemoveTrack { id } => {
            let i = track_ix(p, &id)?;
            ensure!(!p.tracks[i].locked, "track '{}' is locked", p.tracks[i].name);
            p.tracks.remove(i);
        }
        Command::MoveTrack { id, index } => {
            let i = track_ix(p, &id)?;
            let t = p.tracks.remove(i);
            let fa = p.tracks.iter().position(|t| t.kind.is_audio()).unwrap_or(p.tracks.len());
            let ix = if t.kind.is_audio() { index.clamp(fa, p.tracks.len()) } else { index.min(fa) };
            p.tracks.insert(ix, t);
            // Dropped inside a folder: join it. Taken away from its folder: leave it.
            let near = |i: Option<usize>| i.and_then(|i| p.tracks.get(i)).and_then(|t| t.folder.clone());
            let (a, b) = (near(ix.checked_sub(1)), near(Some(ix + 1)));
            let own = p.tracks[ix].folder.clone();
            let id = |f: &Option<Folder>| f.as_ref().map(|f| f.id.clone());
            let alone = !p.tracks.iter().enumerate().any(|(i, t)| i != ix && t.folder.is_some() && id(&t.folder) == id(&own));
            if a.is_some() && id(&a) == id(&b) {
                p.tracks[ix].folder = a;
            } else if !alone && id(&own) != id(&a) && id(&own) != id(&b) {
                p.tracks[ix].folder = None;
            }
        }
        Command::UpdateTrack { id, patch } => {
            let allowed = ["name", "locked", "hidden", "muted", "solo", "volume", "color", "folder"];
            let o = patch.as_object().ok_or_else(|| anyhow!("patch must be an object"))?;
            if let Some(k) = o.keys().find(|k| !allowed.contains(&k.as_str())) {
                bail!("track field '{k}' cannot be changed");
            }
            let i = track_ix(p, &id)?;
            let mut t: Track = patched(&Track { clips: vec![], ..p.tracks[i].clone() }, &patch)?;
            ensure!(t.color.is_empty() || fx::parse_color(&t.color).is_some(), "'{}' is not a colour", t.color);
            t.volume = finite(t.volume, "volume")?.clamp(-60.0, 24.0);
            t.clips = std::mem::take(&mut p.tracks[i].clips);
            p.tracks[i] = t;
        }
        Command::AddClip { track_id, mut clip, mode } => {
            if clip.id.is_empty() || p.find_clip(&clip.id).is_some() {
                clip.id = new_id();
            }
            check_clip(p, &mut clip)?;
            let i = match track_id {
                Some(t) => track_ix(p, &t)?,
                None => auto_track(p, &clip),
            };
            let media = clip.media_id().and_then(|m| p.media(m));
            ensure!(!p.tracks[i].locked, "track '{}' is locked", p.tracks[i].name);
            ensure!(track_accepts(p.tracks[i].kind, &clip.content, media), "'{}' cannot hold this kind of clip", p.tracks[i].name);
            made.push(clip.id.clone());
            place(&mut p.tracks[i], clip, mode);
        }
        Command::DeleteClips { ids, ripple } => {
            for id in &ids {
                let (t, c) = find(p, id)?;
                let clip = p.tracks[t].clips.remove(c);
                if ripple {
                    p.tracks[t].clips.iter_mut().filter(|c| c.start >= clip.end()).for_each(|c| c.start -= clip.duration);
                }
            }
        }
        Command::MoveClips { moves, mode } => {
            let mut taken = vec![];
            for m in &moves {
                let (t, c) = find(p, &m.id)?;
                let mut clip = p.tracks[t].clips.remove(c);
                clip.start = m.start.max(0);
                taken.push((m.track_id.clone(), clip));
            }
            for (tid, clip) in taken {
                let i = track_ix(p, &tid)?;
                ensure!(!p.tracks[i].locked, "track '{}' is locked", p.tracks[i].name);
                let media = clip.media_id().and_then(|m| p.media(m));
                ensure!(track_accepts(p.tracks[i].kind, &clip.content, media), "'{}' cannot hold '{}'", p.tracks[i].name, clip.name);
                place(&mut p.tracks[i], clip, mode);
            }
        }
        Command::SplitClips { ids, t } => {
            let mut any = false;
            let mut regroup: BTreeMap<String, String> = BTreeMap::new();
            for id in &ids {
                let (ti, ci) = find(p, id)?;
                let c = &p.tracks[ti].clips[ci];
                if t <= c.start || t >= c.end() {
                    continue;
                }
                let (a, mut b) = split(c, t);
                if let Some(g) = &b.group {
                    b.group = Some(regroup.entry(g.clone()).or_insert_with(new_id).clone());
                }
                made.push(b.id.clone());
                p.tracks[ti].clips[ci] = a;
                p.tracks[ti].clips.insert(ci + 1, b);
                any = true;
            }
            ensure!(any, "the playhead is not inside the clip");
        }
        Command::TrimClip { id, edge, t, ripple } => {
            let (ti, ci) = find(p, &id)?;
            let min = p.settings.fps.frame_len();
            let src = p.source_duration(&p.tracks[ti].clips[ci].content);
            let clips = &mut p.tracks[ti].clips;
            let c = &clips[ci];
            let (start, end) = (c.start, c.end());
            // Handle available beyond the current in/out points, in timeline ticks.
            let (head, tail) = match src {
                Some(d) if !c.freeze => {
                    let before = c.source_in as f64 / c.speed;
                    let after = (d - c.source_in - c.source_len()).max(0) as f64 / c.speed;
                    let (h, t) = if c.reverse { (after, before) } else { (before, after) };
                    (h as Ticks, t as Ticks)
                }
                _ => (Ticks::MAX / 4, Ticks::MAX / 4),
            };
            match edge {
                Edge::Start => {
                    let floor = if ripple || ci == 0 { 0 } else { clips[ci - 1].end() };
                    let t = t.clamp((start - head).max(if ripple { Ticks::MIN / 4 } else { floor }), end - min);
                    let n = t - start;
                    let c = &mut clips[ci];
                    if n >= 0 {
                        cut_front(c, n);
                    } else {
                        ensure!(c.speed_ramp.len() < 2, "remove the speed ramp before extending this clip");
                        if !c.reverse && !c.freeze && src.is_some() {
                            c.source_in = (c.source_in - (-n as f64 * c.speed).round() as Ticks).max(0);
                        }
                        shift_keys(c, n);
                        c.start += n;
                        c.duration -= n;
                    }
                    if ripple {
                        c.start = start;
                        clips[ci + 1..].iter_mut().for_each(|c| c.start -= n);
                    }
                }
                Edge::End => {
                    let ceil = if ripple { Ticks::MAX / 4 } else { clips.get(ci + 1).map_or(Ticks::MAX / 4, |n| n.start) };
                    let t = t.clamp(start + min, ceil.min(end.saturating_add(tail)).max(start + min));
                    let c = &mut clips[ci];
                    if t <= end {
                        cut_back(c, end - t);
                    } else {
                        ensure!(c.speed_ramp.len() < 2, "remove the speed ramp before extending this clip");
                        if c.reverse && src.is_some() {
                            c.source_in = (c.source_in - ((t - end) as f64 * c.speed).round() as Ticks).max(0);
                        }
                        resize(c, t - start);
                    }
                    if ripple {
                        clips[ci + 1..].iter_mut().for_each(|c| c.start += t - end);
                    }
                }
            }
        }
        Command::DuplicateClips { ids } => {
            let mut groups: BTreeMap<String, String> = BTreeMap::new();
            let clips: Vec<(usize, Clip)> = ids.iter().map(|id| find(p, id).map(|(t, c)| (t, p.tracks[t].clips[c].clone()))).collect::<Result<_>>()?;
            let lo = clips.iter().map(|c| c.1.start).min().unwrap_or(0);
            let hi = clips.iter().map(|c| c.1.end()).max().unwrap_or(0);
            for (t, mut c) in clips {
                c.id = new_id();
                c.start += hi - lo;
                c.effects.iter_mut().for_each(|e| e.id = new_id());
                if let Some(g) = &c.group {
                    c.group = Some(groups.entry(g.clone()).or_insert_with(new_id).clone());
                }
                made.push(c.id.clone());
                place(&mut p.tracks[t], c, Place::Insert);
            }
        }
        Command::ReplaceMedia { id, media_id } => {
            let m = p.media(&media_id).cloned().ok_or_else(|| anyhow!("media {media_id} does not exist"))?;
            let (ti, ci) = find(p, &id)?;
            ensure!(track_accepts(p.tracks[ti].kind, &Content::Media { media_id: media_id.clone() }, Some(&m)), "this track cannot hold that media");
            let c = &mut p.tracks[ti].clips[ci];
            ensure!(matches!(c.content, Content::Media { .. } | Content::Placeholder { .. } | Content::Solid { .. }), "only media clips and placeholders can be replaced");
            let was_slot = matches!(c.content, Content::Placeholder { .. });
            c.content = Content::Media { media_id };
            c.name = m.name.clone();
            if m.duration > 0 && c.source_in + c.source_len() > m.duration {
                c.source_in = 0;
                if c.source_len() > m.duration {
                    // Keep the slot length (the edit's rhythm); slow the clip to fill it when mild.
                    let k = m.duration as f64 / c.source_len() as f64;
                    if k > 0.4 {
                        c.speed *= k;
                    } else {
                        c.duration = ((c.duration as f64 * k) as Ticks).max(1);
                    }
                }
            }
            if was_slot {
                c.transform.fit = "fill".into();
            }
        }
        Command::SetSpeed { id, speed, ripple } => {
            ensure!(speed.is_finite() && (0.05..=50.0).contains(&speed), "speed must be between 0.05x and 50x");
            let (ti, ci) = find(p, &id)?;
            let min = p.settings.fps.frame_len();
            let clips = &mut p.tracks[ti].clips;
            let c = &mut clips[ci];
            let old_end = c.end();
            // Overlays are generated and endless: their speed changes the motion, not the length.
            let k = if matches!(c.content, Content::Overlay { .. }) { 1.0 } else { c.speed / speed };
            c.duration = ((c.duration as f64 * k).round() as Ticks).max(min);
            c.speed = speed;
            for keys in c.keyframes.values_mut().chain(c.effects.iter_mut().flat_map(|e| e.keyframes.values_mut())) {
                keys.iter_mut().for_each(|x| x.t = (x.t as f64 * k).round() as Ticks);
            }
            let delta = c.end() - old_end;
            let end = c.end();
            if ripple || clips.get(ci + 1).is_some_and(|n| n.start < end) {
                let d = if ripple { delta } else { end - clips[ci + 1].start };
                clips[ci + 1..].iter_mut().for_each(|c| c.start += d);
            }
        }
        Command::SetSpeedRamp { id, mut points } => {
            ensure!(points.iter().all(|x| x.at.is_finite() && x.speed.is_finite() && (0.05..=20.0).contains(&x.speed)), "ramp speeds must be between 0.05x and 20x");
            points.sort_by(|a, b| a.at.total_cmp(&b.at));
            points.iter_mut().for_each(|x| x.at = x.at.clamp(0.0, 1.0));
            let (ti, ci) = find(p, &id)?;
            let src = p.source_duration(&p.tracks[ti].clips[ci].content);
            let c = &mut p.tracks[ti].clips[ci];
            c.speed_ramp = points;
            if let Some(d) = src {
                // Shorten rather than run past the end of the source.
                let need = c.source_len();
                if c.source_in + need > d {
                    c.duration = ((c.duration as f64 * (d - c.source_in).max(1) as f64 / need.max(1) as f64) as Ticks).max(1);
                }
            }
        }
        Command::SetReverse { id, reverse } => clip_mut(p, &id)?.reverse = reverse,
        Command::FreezeFrame { id, t, duration } => {
            ensure!(duration > 0, "freeze duration must be positive");
            let (ti, ci) = find(p, &id)?;
            let c = p.tracks[ti].clips[ci].clone();
            ensure!(t >= c.start && t < c.end(), "the playhead is not inside the clip");
            let mut f = c.clone();
            f.id = new_id();
            f.source_in = c.source_time(t);
            f.freeze = true;
            f.reverse = false;
            f.speed_ramp.clear();
            f.start = t;
            f.duration = duration;
            f.name = format!("{} (freeze)", c.name);
            f.audio.muted = true;
            f.transition_in = None;
            f.transition_out = None;
            f.keyframes.clear();
            for (prop, _, _) in CLIP_PROPS {
                f.set_base_prop(prop, c.prop(prop, t));
            }
            for prop in c.keyframes.keys().filter(|k| k.starts_with("text.") || k.starts_with("overlay.")) {
                f.set_base_prop(prop, c.prop(prop, t));
            }
            made.push(f.id.clone());
            place(&mut p.tracks[ti], f, Place::Insert);
        }
        Command::ExtractAudio { id } => {
            let (ti, ci) = find(p, &id)?;
            let c = p.tracks[ti].clips[ci].clone();
            let m = c.media_id().and_then(|m| p.media(m)).ok_or_else(|| anyhow!("only media clips have audio"))?;
            ensure!(m.kind == MediaKind::Video && m.has_audio, "this clip has no audio");
            let mut a = c.clone();
            a.id = new_id();
            a.name = format!("{} (audio)", c.name);
            a.effects.clear();
            a.transition_in = None;
            a.transition_out = None;
            a.keyframes.retain(|k, _| k == "volume" || k == "pan");
            let g = c.group.clone().unwrap_or_else(new_id);
            a.group = Some(g.clone());
            let slot = p.tracks.iter().position(|t| t.kind.is_audio() && !t.locked && !t.clips.iter().any(|x| x.start < a.end() && x.end() > a.start));
            let slot = slot.unwrap_or_else(|| insert_track(p, TrackKind::Audio, None, None, None));
            made.push(a.id.clone());
            place(&mut p.tracks[slot], a, Place::Free);
            let c = clip_mut(p, &id)?;
            c.audio.muted = true;
            c.group = Some(g);
        }
        Command::PatchClip { id, patch } => {
            let allowed = ["name", "transform", "blend", "motion_blur", "audio", "content", "keyframes", "transition_in", "transition_out", "group"];
            let o = patch.as_object().ok_or_else(|| anyhow!("patch must be an object"))?;
            if let Some(k) = o.keys().find(|k| !allowed.contains(&k.as_str())) {
                bail!("clip field '{k}' cannot be changed this way");
            }
            let (ti, ci) = find(p, &id)?;
            let mut c: Clip = patched(&p.tracks[ti].clips[ci], &patch)?;
            ensure!(std::mem::discriminant(&c.content) == std::mem::discriminant(&p.tracks[ti].clips[ci].content), "a clip's type cannot be changed");
            if let Content::Text { text } = &c.content {
                ensure!(["none"].iter().chain(crate::text::LOOPS).any(|x| *x == text.anim_loop), "animation '{}' does not exist", text.anim_loop);
            }
            drop_orphans(&mut c);
            check_clip(p, &mut c)?;
            stretch(&p.tracks[ti].clips[ci], &mut c);
            p.tracks[ti].clips[ci] = c;
        }
        Command::AddEffect { clip_id, effect, params, intensity, keyframes, id } => {
            let mut e = Effect { id: id.unwrap_or_else(new_id), effect, enabled: true, intensity: intensity.unwrap_or(1.0), params, keyframes };
            check_effect(&mut e)?;
            let c = clip_mut(p, &clip_id)?;
            ensure!(c.effects.len() < 32, "a clip can hold at most 32 effects");
            made.push(e.id.clone());
            c.effects.push(e);
        }
        Command::RemoveEffect { clip_id, effect_id } => {
            let c = clip_mut(p, &clip_id)?;
            let n = c.effects.len();
            c.effects.retain(|e| e.id != effect_id);
            ensure!(c.effects.len() < n, "effect {effect_id} is not on this clip");
        }
        Command::UpdateEffect { clip_id, effect_id, enabled, intensity, params } => {
            let c = clip_mut(p, &clip_id)?;
            let e = c.effects.iter_mut().find(|e| e.id == effect_id).ok_or_else(|| anyhow!("effect {effect_id} is not on this clip"))?;
            let mut n = e.clone();
            n.enabled = enabled.unwrap_or(n.enabled);
            n.intensity = intensity.unwrap_or(n.intensity);
            n.params.extend(params);
            check_effect(&mut n)?;
            *e = n;
        }
        Command::MoveEffect { clip_id, effect_id, index } => {
            let c = clip_mut(p, &clip_id)?;
            let i = c.effects.iter().position(|e| e.id == effect_id).ok_or_else(|| anyhow!("effect {effect_id} is not on this clip"))?;
            let e = c.effects.remove(i);
            c.effects.insert(index.min(c.effects.len()), e);
        }
        Command::SetEffects { clip_id, mut effects } => {
            effects.iter_mut().try_for_each(check_effect)?;
            clip_mut(p, &clip_id)?.effects = effects;
        }
        Command::SetKeyframe { clip_id, effect_id, prop, t, v, ease } => {
            finite(v, "keyframe value")?;
            let c = clip_mut(p, &clip_id)?;
            let v = match (&effect_id, c.key_range(&prop)) {
                (None, Some((lo, hi))) => v.clamp(lo, hi),
                _ => v,
            };
            let keys = keys_of(c, &effect_id, &prop)?.entry(prop).or_default();
            match keys.binary_search_by_key(&t, |k| k.t) {
                Ok(i) => keys[i] = Key { t, v, ease },
                Err(i) => keys.insert(i, Key { t, v, ease }),
            }
        }
        Command::RemoveKeyframe { clip_id, effect_id, prop, t } => {
            let c = clip_mut(p, &clip_id)?;
            let m = keys_of(c, &effect_id, &prop)?;
            let keys = m.get_mut(&prop).ok_or_else(|| anyhow!("no keyframes on '{prop}'"))?;
            keys.retain(|k| k.t != t);
            if keys.is_empty() {
                m.remove(&prop);
            }
        }
        Command::AnimationKeys { clip_id, part, on } => key_animations(clip_mut(p, &clip_id)?, part.as_deref(), on),
        Command::ClearKeyframes { clip_id, effect_id, prop } => {
            let c = clip_mut(p, &clip_id)?;
            keys_of(c, &effect_id, &prop)?.remove(&prop);
        }
        Command::SetTransition { clip_id, edge, mut transition } => {
            let (ti, _) = find(p, &clip_id)?;
            ensure!(!p.tracks[ti].kind.is_audio(), "use fades on audio clips");
            let c = clip_mut(p, &clip_id)?;
            if let Some(t) = &mut transition {
                check_transition(t, c.duration)?;
            }
            let old = c.clone();
            match edge {
                Edge::Start => c.transition_in = transition,
                Edge::End => c.transition_out = transition,
            }
            drop_orphans(c);
            stretch(&old, c);
        }
        Command::Group { ids } => {
            ensure!(ids.len() > 1, "select at least two clips to group");
            let g = new_id();
            for id in &ids {
                clip_mut(p, id)?.group = Some(g.clone());
            }
        }
        Command::Ungroup { ids } => {
            for id in &ids {
                clip_mut(p, id)?.group = None;
            }
        }
        Command::SetParent { clip_id, parent_id, t } => {
            let (ti, ci) = find(p, &clip_id)?;
            let mut c = p.tracks[ti].clips[ci].clone();
            match parent_id {
                None => p.release(&mut c, t),
                Some(id) => {
                    ensure!(!p.tracks[ti].kind.is_audio(), "sound has no position to follow");
                    let (pt, _) = p.find_clip(&id).ok_or_else(|| anyhow!("clip {id} does not exist"))?;
                    ensure!(!p.tracks[pt].kind.is_audio(), "sound has no position to follow");
                    let mut up = Some(id.clone());
                    while let Some(u) = up {
                        ensure!(u != clip_id, "a layer cannot follow itself or a layer that follows it");
                        up = p.clip(&u).and_then(|c| c.parent.as_ref()).map(|x| x.id.clone());
                    }
                    let bind = mul(&invert(&p.placement(p.clip(&id).unwrap(), t)), &p.parent_placement(&c, t));
                    c.parent = Some(Parent { id, bind });
                }
            }
            p.tracks[ti].clips[ci] = c;
        }
        Command::PasteProperties { from, to, what } => {
            for id in &to {
                let mut c = clip_mut(p, id)?.clone();
                for w in &what {
                    match w.as_str() {
                        "transform" => {
                            c.transform = from.transform.clone();
                            c.blend = from.blend.clone();
                            for (k, _, _) in CLIP_PROPS.iter().filter(|x| x.0 != "volume" && x.0 != "pan") {
                                match from.keyframes.get(*k) {
                                    Some(v) => c.keyframes.insert(k.to_string(), v.clone()),
                                    None => c.keyframes.remove(*k),
                                };
                            }
                        }
                        "effects" => c.effects = from.effects.iter().cloned().map(|mut e| { e.id = new_id(); e }).collect(),
                        "audio" => c.audio = from.audio.clone(),
                        "speed" => {}
                        "transitions" => {
                            c.transition_in = from.transition_in.clone();
                            c.transition_out = from.transition_out.clone();
                        }
                        "text_style" => {
                            if let (Content::Text { text: a }, Content::Text { text: b }) = (&from.content, &mut c.content) {
                                let (t, w) = (b.text.clone(), b.word_times.clone());
                                *b = a.clone();
                                b.text = t;
                                b.word_times = w;
                            }
                        }
                        x => bail!("cannot paste '{x}'"),
                    }
                }
                check_clip(p, &mut c)?;
                *clip_mut(p, id)? = c;
            }
        }
        Command::AddMarker { t, kind, label, color } => {
            ensure!(t >= 0, "marker time cannot be negative");
            ensure!(["user", "beat", "downbeat", "drop", "section"].contains(&kind.as_str()), "unknown marker kind '{kind}'");
            let m = Marker { id: new_id(), t, kind, label, color };
            made.push(m.id.clone());
            let i = p.markers.partition_point(|x| x.t <= t);
            p.markers.insert(i, m);
        }
        Command::UpdateMarker { id, t, label, color } => {
            let m = p.markers.iter_mut().find(|m| m.id == id).ok_or_else(|| anyhow!("marker {id} does not exist"))?;
            m.t = t.unwrap_or(m.t).max(0);
            m.label = label.unwrap_or(std::mem::take(&mut m.label));
            m.color = color.unwrap_or(std::mem::take(&mut m.color));
            p.markers.sort_by_key(|m| m.t);
        }
        Command::RemoveMarker { id } => p.markers.retain(|m| m.id != id),
        Command::ClearMarkers { kinds } => p.markers.retain(|m| !kinds.is_empty() && !kinds.contains(&m.kind)),
        Command::SetBeats { media_id, analysis } => {
            ensure!(p.media(&media_id).is_some(), "media {media_id} does not exist");
            match analysis {
                Some(a) => p.beats.insert(media_id, a),
                None => p.beats.remove(&media_id),
            };
        }
        Command::Nest { ids, name, id } => {
            ensure!(!ids.is_empty(), "select clips to nest");
            let at: Vec<(usize, usize)> = ids.iter().map(|i| find(p, i)).collect::<Result<_>>()?;
            let lo = at.iter().map(|&(t, c)| p.tracks[t].clips[c].start).min().unwrap();
            let hi = at.iter().map(|&(t, c)| p.tracks[t].clips[c].end()).max().unwrap();
            let host = at.iter().map(|x| x.0).filter(|&t| !p.tracks[t].kind.is_audio()).max();
            let host = p.tracks[host.ok_or_else(|| anyhow!("select at least one visual clip"))?].id.clone();
            let mut tracks = vec![];
            for t in &mut p.tracks {
                let (take, keep): (Vec<Clip>, Vec<Clip>) = std::mem::take(&mut t.clips).into_iter().partition(|c| ids.contains(&c.id));
                t.clips = keep;
                if !take.is_empty() {
                    let mut nt = Track { clips: take, id: new_id(), ..t.clone() };
                    nt.clips.iter_mut().for_each(|c| c.start -= lo);
                    tracks.push(nt);
                }
            }
            let seq = Sequence { id: new_id(), name: name.clone(), tracks };
            let mut clip = Clip::new(Content::Sequence { sequence_id: seq.id.clone() }, &name, lo, hi - lo);
            if let Some(id) = id {
                clip.id = id;
            }
            made.push(clip.id.clone());
            p.sequences.push(seq);
            let mut hi_ix = track_ix(p, &host)?;
            if p.tracks[hi_ix].clips.iter().any(|x| x.start < clip.end() && x.end() > clip.start) {
                hi_ix = insert_track(p, TrackKind::Video, None, Some(hi_ix), None);
            }
            place(&mut p.tracks[hi_ix], clip, Place::Free);
        }
        Command::Unnest { id } => {
            let (ti, ci) = find(p, &id)?;
            let c = p.tracks[ti].clips[ci].clone();
            let Content::Sequence { sequence_id } = &c.content else { bail!("this clip is not a compound clip") };
            ensure!((c.speed - 1.0).abs() < 1e-9 && c.speed_ramp.is_empty() && !c.reverse, "reset the compound clip's speed first");
            let seq = p.sequence(sequence_id).cloned().ok_or_else(|| anyhow!("sequence is missing"))?;
            p.tracks[ti].clips.remove(ci);
            for t in seq.tracks.iter().rev() {
                let at = if t.kind.is_audio() { None } else { Some(ti) };
                let ix = insert_track(p, t.kind, Some(t.name.clone()), at, None);
                for mut x in t.clips.iter().cloned() {
                    x.start += c.start - c.source_in;
                    if x.end() <= c.start || x.start >= c.end() {
                        continue;
                    }
                    if x.start < c.start {
                        let n = c.start - x.start;
                        cut_front(&mut x, n);
                    }
                    if x.end() > c.end() {
                        let n = x.end() - c.end();
                        cut_back(&mut x, n);
                    }
                    if p.find_clip(&x.id).is_some() {
                        x.id = new_id();
                    }
                    made.push(x.id.clone());
                    p.tracks[ix].clips.push(x);
                }
            }
            let sid = sequence_id.clone();
            let used = p.tracks.iter().chain(p.sequences.iter().flat_map(|s| &s.tracks)).flat_map(|t| &t.clips).any(|c| matches!(&c.content, Content::Sequence { sequence_id } if *sequence_id == sid));
            if !used {
                p.sequences.retain(|s| s.id != sid);
            }
        }
        Command::SetLyrics { edit } => p.lyrics = edit,
        Command::LogAi { entry } => {
            p.ai_operations.push(entry);
            let n = p.ai_operations.len();
            if n > 200 {
                p.ai_operations.drain(..n - 200);
            }
        }
    }
    Ok(made)
}

/// Links that an edit left without a target, and tracks added in the middle of a folder.
fn tidy(old: &Project, tracks: &mut [Track]) {
    let ids: std::collections::HashSet<String> = tracks.iter().flat_map(|t| &t.clips).map(|c| c.id.clone()).collect();
    for c in tracks.iter_mut().flat_map(|t| &mut t.clips) {
        if c.parent.as_ref().is_some_and(|p| !ids.contains(&p.id)) {
            let t = c.start;
            old.release(c, t);
        }
    }
    for i in 1..tracks.len().saturating_sub(1) {
        if tracks[i].folder.is_none() && tracks[i - 1].folder.is_some() && tracks[i - 1].folder.as_ref().map(|f| &f.id) == tracks[i + 1].folder.as_ref().map(|f| &f.id) {
            tracks[i].folder = tracks[i - 1].folder.clone();
        }
    }
}

/// Apply a batch to a copy, optionally inside a compound clip's sequence. All or nothing.
pub fn apply_all(p: &Project, scope: Option<&str>, cmds: Vec<Command>) -> Result<(Project, Vec<String>)> {
    let mut n = p.clone();
    let ix = match scope {
        Some(s) => Some(n.sequences.iter().position(|q| q.id == s).ok_or_else(|| anyhow!("sequence {s} does not exist"))?),
        None => None,
    };
    // Editing a sequence is editing `tracks` with the two lists swapped.
    let sid = ix.map(|i| {
        let mut t = std::mem::take(&mut n.sequences[i].tracks);
        std::mem::swap(&mut n.tracks, &mut t);
        n.sequences[i].tracks = t;
        n.sequences[i].id.clone()
    });
    let mut made = vec![];
    for c in cmds {
        made.extend(apply(&mut n, c)?);
    }
    if let Some(id) = sid {
        let i = n.sequences.iter().position(|q| q.id == id).ok_or_else(|| anyhow!("the open sequence was removed"))?;
        let mut t = std::mem::take(&mut n.sequences[i].tracks);
        std::mem::swap(&mut n.tracks, &mut t);
        n.sequences[i].tracks = t;
    }
    n.tracks.iter_mut().chain(n.sequences.iter_mut().flat_map(|s| s.tracks.iter_mut())).flat_map(|t| t.clips.iter_mut()).for_each(follow_keys);
    tidy(p, &mut n.tracks);
    n.sequences.iter_mut().for_each(|s| tidy(p, &mut s.tracks));
    let bad = n.validate();
    ensure!(bad.is_empty(), "the edit would damage the project: {}", bad.join("; "));
    Ok((n, made))
}

struct Step {
    label: String,
    key: Option<String>,
    before: Arc<Project>,
}
/// Snapshot-based undo. Projects are small documents (media stays on disk), so whole snapshots are
/// cheap and undo is exact by construction.
pub struct History {
    pub current: Arc<Project>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    pub revision: u64,
}
impl History {
    pub fn new(p: Project) -> Self {
        History { current: Arc::new(p), undo: vec![], redo: vec![], revision: 0 }
    }
    /// `key` merges consecutive edits (a slider drag) into one undo step.
    pub fn commit(&mut self, p: Project, label: &str, key: Option<String>) {
        let merge = key.is_some() && self.redo.is_empty() && self.undo.last().is_some_and(|s| s.key == key);
        let before = std::mem::replace(&mut self.current, Arc::new(p));
        if !merge {
            self.undo.push(Step { label: label.into(), key, before });
            if self.undo.len() > 300 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.revision += 1;
    }
    /// End a merge run so the next edit starts a new undo step.
    pub fn seal(&mut self) {
        if let Some(s) = self.undo.last_mut() {
            s.key = None;
        }
    }
    pub fn undo(&mut self) -> Option<String> {
        let s = self.undo.pop()?;
        let now = std::mem::replace(&mut self.current, s.before);
        self.redo.push(Step { label: s.label.clone(), key: None, before: now });
        self.revision += 1;
        Some(s.label)
    }
    pub fn redo(&mut self) -> Option<String> {
        let s = self.redo.pop()?;
        let now = std::mem::replace(&mut self.current, s.before);
        self.undo.push(Step { label: s.label.clone(), key: None, before: now });
        self.revision += 1;
        Some(s.label)
    }
    pub fn labels(&self) -> (Vec<String>, Vec<String>) {
        (self.undo.iter().map(|s| s.label.clone()).collect(), self.redo.iter().rev().map(|s| s.label.clone()).collect())
    }
}

/// Short past-tense description of a command, for history and AI proposals.
pub fn describe(c: &Command, p: &Project) -> String {
    let n = |id: &str| p.clip(id).map_or_else(|| "new clip".to_string(), |c| format!("'{}' at {:.2}s", c.name, secs(c.start)));
    let fxn = |e: &str| fx::effect(e).map_or(e.to_string(), |d| d.name.clone());
    match c {
        Command::AddMedia { media } => format!("Import {}", media.name),
        Command::RemoveMedia { .. } => "Remove media".into(),
        Command::RelinkMedia { .. } => "Relink media".into(),
        Command::Rename { name } => format!("Rename project to {name}"),
        Command::SetSettings { .. } => "Change project settings".into(),
        Command::SetExport { .. } => "Change export settings".into(),
        Command::SetMaster { .. } => "Change master audio".into(),
        Command::AddTrack { kind, .. } => format!("Add {kind:?} track").to_lowercase().replacen('a', "A", 1),
        Command::RemoveTrack { .. } => "Remove track".into(),
        Command::MoveTrack { .. } => "Reorder tracks".into(),
        Command::UpdateTrack { .. } => "Change track".into(),
        Command::AddClip { clip, .. } => format!("Add '{}' at {:.2}s for {:.2}s", clip.name, secs(clip.start), secs(clip.duration)),
        Command::DeleteClips { ids, ripple } => format!("{} {} clip(s)", if *ripple { "Ripple delete" } else { "Delete" }, ids.len()),
        Command::MoveClips { moves, .. } => format!("Move {} clip(s)", moves.len()),
        Command::SplitClips { ids, t } => format!("Split {} at {:.2}s", if ids.len() == 1 { n(&ids[0]) } else { format!("{} clips", ids.len()) }, secs(*t)),
        Command::TrimClip { id, .. } => format!("Trim {}", n(id)),
        Command::DuplicateClips { .. } => "Duplicate clips".into(),
        Command::ReplaceMedia { id, .. } => format!("Replace media in {}", n(id)),
        Command::SetSpeed { id, speed, .. } => format!("Set speed of {} to {speed:.2}x", n(id)),
        Command::SetSpeedRamp { id, .. } => format!("Speed ramp on {}", n(id)),
        Command::SetReverse { id, reverse } => format!("{} {}", if *reverse { "Reverse" } else { "Un-reverse" }, n(id)),
        Command::FreezeFrame { id, .. } => format!("Freeze frame in {}", n(id)),
        Command::ExtractAudio { id } => format!("Extract audio from {}", n(id)),
        Command::PatchClip { id, patch } => format!("Change {} of {}", patch.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>().join(", ")).unwrap_or_default(), n(id)),
        Command::AddEffect { clip_id, effect, .. } => format!("Add {} to {}", fxn(effect), n(clip_id)),
        Command::RemoveEffect { clip_id, .. } => format!("Remove an effect from {}", n(clip_id)),
        Command::UpdateEffect { clip_id, .. } => format!("Adjust an effect on {}", n(clip_id)),
        Command::MoveEffect { .. } => "Reorder effects".into(),
        Command::SetEffects { clip_id, .. } => format!("Set the effect stack of {}", n(clip_id)),
        Command::SetKeyframe { clip_id, prop, t, v, .. } => format!("Keyframe {prop} = {v:.2} at {:.2}s in {}", secs(*t), n(clip_id)),
        Command::RemoveKeyframe { .. } => "Remove keyframe".into(),
        Command::AnimationKeys { on, .. } => if *on { "Animate with keyframes" } else { "Automatic animation" }.into(),
        Command::ClearKeyframes { prop, .. } => format!("Clear {prop} keyframes"),
        Command::SetTransition { clip_id, transition, .. } => match transition {
            Some(t) => format!("{} transition on {}", fx::transition(&t.kind).map_or(t.kind.clone(), |d| d.name.clone()), n(clip_id)),
            None => format!("Remove transition from {}", n(clip_id)),
        },
        Command::Group { .. } => "Group clips".into(),
        Command::Ungroup { .. } => "Ungroup clips".into(),
        Command::SetParent { clip_id, parent_id: Some(x), .. } => format!("Make {} follow {}", n(clip_id), n(x)),
        Command::SetParent { clip_id, .. } => format!("Remove the parent of {}", n(clip_id)),
        Command::PasteProperties { to, .. } => format!("Paste properties to {} clip(s)", to.len()),
        Command::AddMarker { t, .. } => format!("Add marker at {:.2}s", secs(*t)),
        Command::UpdateMarker { .. } => "Change marker".into(),
        Command::RemoveMarker { .. } => "Remove marker".into(),
        Command::ClearMarkers { .. } => "Clear markers".into(),
        Command::SetBeats { analysis, .. } => analysis.as_ref().map_or("Clear beat analysis".into(), |a| format!("Beat analysis: {:.1} BPM", a.bpm)),
        Command::Nest { ids, .. } => format!("Make a compound clip from {} clips", ids.len()),
        Command::Unnest { .. } => "Break apart compound clip".into(),
        Command::LogAi { .. } => "Monster AI edit".into(),
        Command::SetLyrics { .. } => "Change lyrics".into(),
    }
}

/// Build a clip for a media item with a sensible default length.
pub fn media_clip(m: &Media, start: Ticks) -> Clip {
    let d = if m.duration > 0 { m.duration } else { from_secs(5.0) };
    Clip::new(Content::Media { media_id: m.id.clone() }, &m.name, start, d)
}
