//! Lyric videos: words and their times become ordinary layers in one consistent style.
//! The request is kept with the project, so the whole video can be restyled in one step.
use crate::commands::{Command, Place};
use crate::ease::{Ease, Key};
use crate::model::*;
use crate::time::{from_secs, secs, Ticks};
use anyhow::{anyhow, ensure, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LyricLine {
    /// Shown together. A "/" starts a new row.
    pub text: String,
    pub start: Ticks,
    pub end: Ticks,
    /// Timeline time of each word.
    pub words: Vec<Ticks>,
    /// First line of a verse: the picture changes here.
    pub section: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LyricEdit {
    /// Id from `styles`.
    pub style: String,
    pub lines: Vec<LyricLine>,
    /// Empty means the font of the style.
    pub font_arabic: String,
    pub font_latin: String,
    /// Text colour; empty means the colour of the style.
    pub color: String,
    pub size: f64,
    /// Strength of the hits on words and sections, 0..1.
    pub intensity: f64,
    /// stock | media | none (keeps whatever is under the lyrics)
    pub background: String,
    pub media_ids: Vec<String>,
    /// Folder that holds the built layers.
    pub folder: String,
}
impl Default for LyricEdit {
    fn default() -> Self {
        LyricEdit { style: "night_carnival".into(), lines: vec![], font_arabic: String::new(), font_latin: String::new(), color: String::new(), size: 1.0, intensity: 0.7, background: "stock".into(), media_ids: vec![], folder: String::new() }
    }
}

#[derive(Serialize)]
pub struct StyleInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}
pub const STYLES: &[StyleInfo] = &[
    StyleInfo { id: "night_carnival", name: "Night Carnival", description: "Dark old film with a slow zoom. Latin words are drawn on, Arabic words dissolve in, and a vertical smear hides each new verse." },
    StyleInfo { id: "dark_streaks", name: "Dark Streaks", description: "Bold words stack up one by one on black, each arriving in a burst of light with dust and halftone texture." },
    StyleInfo { id: "red_flash", name: "Red Flash", description: "Small glowing words over red shapes, with negative flashes, focus hits, shake and a choppy 18 frames per second." },
    StyleInfo { id: "collage_monitor", name: "Collage Monitor", description: "Outlined words slam onto bright storybook scenes inside an old computer screen." },
    StyleInfo { id: "color_whip", name: "Color Whip", description: "Words light up red, then yellow, then white as their colors arrive one after another. Tilted lines whip up and down with a bounce, bursts of light and faded echoes of the line before." },
    StyleInfo { id: "torn_type", name: "Torn Type", description: "Heavy outlined letters grow from the line on lit paper, throw a large shadow on the wall and rip along their edges. Some lines are slammed at the screen." },
];

fn words(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}
/// Rows typed with "/" become line breaks; otherwise words are stacked `per` to a row.
fn rows(s: &str, per: usize) -> String {
    let typed: Vec<String> = s.split('/').map(|r| words(r).join(" ")).filter(|r| !r.is_empty()).collect();
    if typed.len() != 1 {
        return typed.join("\n");
    }
    let w = words(s);
    let n = w.len().div_ceil(per.max(1)).max(1);
    // Later rows take the extra words, so the block widens downwards.
    let (base, extra) = (w.len() / n, w.len() % n);
    let mut out = vec![];
    let mut i = 0;
    for r in 0..n {
        let k = base + (r >= n - extra) as usize;
        out.push(w[i..i + k].join(" "));
        i += k;
    }
    out.join("\n")
}
/// Lines of pasted lyrics with the verse breaks marked. Times are still zero.
pub fn parse(text: &str) -> Vec<LyricLine> {
    let mut out: Vec<LyricLine> = vec![];
    let mut gap = true;
    for l in text.lines() {
        let l = l.trim();
        if words(&l.replace('/', " ")).is_empty() {
            gap = true;
            continue;
        }
        out.push(LyricLine { text: l.into(), section: gap, ..Default::default() });
        gap = false;
    }
    out
}
pub fn word_count(l: &LyricLine) -> usize {
    words(&l.text.replace('/', " ")).len()
}
/// Give every word a time from one list (tapped along with the song).
pub fn with_times(lines: &mut [LyricLine], times: &[Ticks], end: Ticks) -> Result<()> {
    let n: usize = lines.iter().map(word_count).sum();
    ensure!(times.len() == n, "there are {n} words but {} times", times.len());
    ensure!(times.windows(2).all(|w| w[0] <= w[1]), "word times must go forward");
    let mut i = 0;
    for k in 0..lines.len() {
        let c = word_count(&lines[k]);
        lines[k].words = times[i..i + c].to_vec();
        lines[k].start = times[i];
        i += c;
        let next = times.get(i).copied().unwrap_or(end.max(times[i - 1] + from_secs(0.5)));
        // Words do not hang around through a long instrumental break.
        lines[k].end = next.min(times[i - 1] + from_secs(4.0));
    }
    Ok(())
}
/// Pull times onto beats that are close, keeping their order.
pub fn snap(times: &mut [Ticks], beats: &[Ticks]) {
    let mut last = Ticks::MIN;
    for t in times {
        let near = beats.iter().copied().filter(|b| *b > last && (*b - *t).abs() < from_secs(0.18)).min_by_key(|b| (*b - *t).abs());
        *t = near.unwrap_or(*t).max(last);
        last = *t;
    }
}
/// Spread the words over a range by their length, optionally pulled onto beats.
pub fn spread(lines: &mut [LyricLine], from: Ticks, to: Ticks, beats: &[Ticks]) -> Result<()> {
    ensure!(to > from, "the end must be after the start");
    let w: Vec<f64> = lines.iter().flat_map(|l| { let t = l.text.replace('/', " "); let v: Vec<f64> = words(&t).iter().map(|w| 2.0 + w.chars().filter(|c| c.is_alphanumeric()).count() as f64).collect(); let n = v.len(); v.into_iter().enumerate().map(move |(i, x)| if i + 1 == n { x + 3.0 } else { x }) }).collect();
    let sum: f64 = w.iter().sum();
    ensure!(sum > 0.0, "type the lyrics first");
    let mut at = 0.0;
    let mut times: Vec<Ticks> = w.iter().map(|x| { let t = from + ((to - from) as f64 * at / sum) as Ticks; at += x; t }).collect();
    snap(&mut times, beats);
    with_times(lines, &times, to)
}

fn fx(id: &str, p: Value) -> Effect {
    Effect { id: new_id(), effect: id.into(), enabled: true, intensity: 1.0, params: serde_json::from_value(p).unwrap(), keyframes: Default::default() }
}
fn params(p: Value) -> Params {
    serde_json::from_value(p).unwrap()
}
fn key(t: Ticks, v: f64, ease: Ease) -> Key {
    Key { t, v, ease }
}
/// A value that jumps to `peak` at each time and settles back to `rest`.
fn pulses(at: &[Ticks], rest: f64, peak: f64, rise: f64, fall: f64) -> Vec<Key> {
    let (rise, fall) = (from_secs(rise), from_secs(fall));
    let mut out: Vec<Key> = vec![];
    for (i, &t) in at.iter().enumerate() {
        let a = t - rise;
        if out.last().is_none_or(|k| k.t < a) {
            if rise > 0 && a > 0 {
                out.push(key(a, rest, Ease::EaseIn));
            } else if out.is_empty() && t > 0 {
                out.push(key(0, rest, Ease::Hold));
            }
        }
        if out.last().is_none_or(|k| k.t < t) {
            out.push(key(t, peak, if fall > 0 { Ease::EaseOut } else { Ease::Hold }));
        }
        let end = t + fall;
        if at.get(i + 1).is_none_or(|n| *n - rise > end) {
            out.push(key(end, rest, Ease::Hold));
        }
    }
    out
}
/// On for two frames or so at each time.
fn flashes(at: &[Ticks], on: bool) -> Vec<Key> {
    let mut out: Vec<Key> = vec![];
    for &t in at.iter().filter(|_| on) {
        if out.last().is_none_or(|k| k.t < t) {
            out.extend([key(t, 1.0, Ease::Hold), key(t + from_secs(0.07), 0.0, Ease::Hold)]);
        }
    }
    if out.first().is_some_and(|k| k.t > 0) {
        out.insert(0, key(0, 0.0, Ease::Hold));
    }
    out
}
/// The frame is thrown away before each time and lands from the other side with a bounce.
/// Returns the position and the blur that belongs to it.
fn whips(at: &[Ticks], k: f64) -> (Vec<Key>, Vec<Key>) {
    let (mut pos, mut blur): (Vec<Key>, Vec<Key>) = (vec![], vec![]);
    let push = |v: &mut Vec<Key>, q: Key| if q.t >= 0 && v.last().is_none_or(|l| l.t < q.t) { v.push(q) };
    for (i, &t) in at.iter().enumerate() {
        let way = if i % 2 == 0 { -1.0 } else { 1.0 };
        let s = from_secs;
        let end = at.get(i + 1).map_or(Ticks::MAX, |n| n - s(0.17));
        if t > s(0.17) {
            push(&mut pos, key(t - s(0.17), 0.0, Ease::EaseIn));
            push(&mut pos, key(t - s(0.002), way, Ease::Hold));
            push(&mut blur, key(t - s(0.17), 0.0, Ease::EaseIn));
        }
        push(&mut pos, key(t, -way * 0.5 * k, Ease::EaseOut));
        push(&mut blur, key(t, 0.9 * k, Ease::EaseOut));
        for (d, y, b) in [(0.1, 0.07, 0.03), (0.15, 0.05, 0.16), (0.24, 0.0, 0.0)] {
            if t + s(d) < end || y == 0.0 {
                let at = (t + s(d)).min(end.max(t + s(0.05)));
                push(&mut pos, key(at, way * y * k, if y == 0.0 { Ease::Hold } else { Ease::EaseInOut }));
                push(&mut blur, key(at, b * k, if y == 0.0 { Ease::Hold } else { Ease::Linear }));
            }
        }
    }
    (pos, blur)
}
/// On around each time and off in between, so that costly effects rest while nothing happens.
fn windows(at: &[Ticks], before: f64, after: f64) -> Vec<Key> {
    let mut out: Vec<Key> = vec![key(0, 0.0, Ease::Hold)];
    for &t in at {
        let (a, b) = ((t - from_secs(before)).max(0), t + from_secs(after));
        if out.last().is_some_and(|k| k.v == 0.0 && k.t >= a) {
            out.pop();
            if out.is_empty() { out.push(key(a, 1.0, Ease::Hold)) }
        } else if out.last().is_some_and(|k| k.v == 0.0) {
            out.push(key(a, 1.0, Ease::Hold));
        }
        out.push(key(b, 0.0, Ease::Hold));
    }
    out
}
fn keyed(mut e: Effect, p: &str, k: Vec<Key>) -> Option<Effect> {
    if k.is_empty() {
        return None;
    }
    e.keyframes.insert(p.into(), k);
    Some(e)
}

/// Beats of every analysed song on the timeline, in timeline time.
pub fn beats(p: &Project) -> Vec<Ticks> {
    let mut v: Vec<Ticks> = p.tracks.iter().flat_map(|t| &t.clips).filter_map(|c| match &c.content { Content::Media { media_id } => p.beats.get(media_id).map(|b| crate::beat::timeline_beats(c, b)), _ => None }).flatten().map(|b| b.t).collect();
    v.sort();
    v.dedup();
    v
}

struct Look {
    text: Value,
    /// Words in a row when no rows were typed.
    per: usize,
    /// (kind, unit, seconds, stagger)
    latin: (&'static str, &'static str, f64, f64),
    arabic: (&'static str, &'static str, f64, f64),
    /// Generated scenes, used in turn.
    scenes: Vec<(&'static str, Value)>,
    /// Slow zoom per second.
    push: f64,
    /// Applied to your own footage so that it fits the style.
    treat: Vec<Effect>,
    /// Lines lean by up to this many degrees.
    tilt: f64,
    /// Some lines leave a faded copy behind the next.
    ghosts: bool,
    /// Every third line is thrown at the screen.
    slams: bool,
    /// How one scene becomes the next.
    change: Option<(&'static str, f64)>,
    front: Vec<(&'static str, &'static str, Value, f64)>,
    top: Vec<(&'static str, &'static str, Value, f64)>,
    hits: Vec<Effect>,
    finish: Vec<Effect>,
}
struct Times {
    words: Vec<Ticks>,
    lines: Vec<Ticks>,
    /// Scene changes, without the first.
    cuts: Vec<Ticks>,
}

fn look(id: &str, k: f64, t: &Times) -> Result<Look> {
    let some = |v: Vec<Option<Effect>>| -> Vec<Effect> { v.into_iter().flatten().collect() };
    Ok(match id {
        "night_carnival" => {
            let smear = || keyed(fx("directional_blur", json!({"angle": 90, "length_": 0})), "length_", pulses(&t.cuts, 0.0, 300.0, 0.16, 0.2));
            Look {
                text: json!({"font_arabic": "Lalezar", "font_latin": "Caveat Brush", "weight": 400, "size": 132, "line_spacing": 0.95, "kashida": 1, "color": "#f2f5f4", "shadow_opacity": 0.85, "shadow_blur": 5, "shadow_x": 3, "shadow_y": 4, "glow": 0.5, "glow_radius": 26, "glow_color": "#3aa4c4"}),
                per: 3,
                latin: ("write", "char", 0.75, 0.85),
                arabic: ("fade", "word", 0.14, 0.0),
                scenes: vec![("stock_carnival", json!({})), ("stock_carnival", json!({"x": -0.14, "light": 0.7}))],
                push: 0.014,
                treat: vec![fx("saturation", json!({"amount": 0.4})), fx("exposure", json!({"stops": -1.4})), fx("split_toning", json!({"shadow": "#0d2a36", "highlight": "#a9c6cc", "amount": 0.55}))],
                tilt: 0.0,
                ghosts: false,
                slams: false,
                change: None,
                front: vec![("stock_branches", "normal", json!({}), 0.95)],
                top: vec![("film_hairlines", "screen", json!({}), 0.9), ("film_gate", "normal", json!({}), 1.0)],
                hits: some(vec![smear(), smear()]),
                finish: vec![fx("chromatic_aberration", json!({"amount": 9})), fx("film_grain", json!({"amount": 0.16})), fx("scan_lines", json!({"amount": 0.14})), fx("gate_weave", json!({"amount": 2, "speed": 8})), fx("vignette", json!({"amount": 0.5}))],
            }
        }
        "dark_streaks" => Look {
            text: json!({"font_arabic": "Cairo", "font_latin": "Montserrat", "weight": 900, "size": 128, "line_spacing": 0.82, "color": "#f4f4f2", "glow": 0.7, "glow_radius": 22, "glow_color": "#7fa8e8", "scatter": 0.55}),
            per: 2,
            latin: ("zoom", "word", 0.16, 0.0),
            arabic: ("zoom", "word", 0.16, 0.0),
            scenes: vec![("stock_halftone", json!({"amount": 0.42})), ("stock_halftone", json!({"amount": 0.5, "size": 14, "color": "#6f7780"}))],
            push: 0.05,
            treat: vec![fx("saturation", json!({"amount": 0.25})), fx("exposure", json!({"stops": -1.8})), fx("contrast", json!({"amount": 0.25}))],
            tilt: 0.0,
            ghosts: false,
            slams: false,
            change: Some(("spiral", 0.3)),
            front: vec![("dust_motes", "screen", json!({}), 0.7)],
            top: vec![("film_hairlines", "screen", json!({"amount": 0.25, "specks": 0.8}), 0.7)],
            hits: some(vec![
                keyed(fx("twirl", json!({"angle": 0, "size": 1.1})), "angle", pulses(&t.lines, 0.0, 150.0 * k, 0.05, 0.28)),
                keyed(fx("light_streak", json!({"amount": 0, "length_": 0.85, "threshold": 0.4})), "amount", pulses(&t.words, 0.0, 1.8 * k, 0.03, 0.24)),
                keyed(fx("zoom_blur", json!({"amount": 0})), "amount", pulses(&t.words, 0.0, 0.3 * k, 0.03, 0.2)),
            ]),
            finish: vec![fx("chromatic_aberration", json!({"amount": 16})), fx("film_grain", json!({"amount": 0.2})), fx("vignette", json!({"amount": 0.6}))],
        },
        "red_flash" => Look {
            text: json!({"font_arabic": "Cairo", "font_latin": "Permanent Marker", "weight": 900, "size": 96, "line_spacing": 0.85, "kashida": 1, "color": "#ffffff", "glow": 0.7, "glow_radius": 18, "glow_color": "#ffffff", "shadow_opacity": 0.9, "shadow_blur": 26, "shadow_x": 0, "shadow_y": 0, "scatter": 0.35}),
            per: 2,
            latin: ("blur", "word", 0.12, 0.0),
            arabic: ("blur", "word", 0.12, 0.0),
            scenes: vec![("stock_red_shapes", json!({})), ("stock_eye", json!({"color": "#8e8a84"})), ("stock_red_shapes", json!({"speed": 2.0, "lines": 0.9}))],
            push: 0.04,
            treat: vec![fx("duotone", json!({})), fx("contrast", json!({"amount": 0.4}))],
            tilt: 0.0,
            ghosts: false,
            slams: false,
            change: Some(("negative_flash", 0.22)),
            front: vec![("film_hairlines", "screen", json!({"amount": 0.3, "specks": 0.9}), 0.8)],
            top: vec![],
            hits: some(vec![
                keyed(fx("gaussian_blur", json!({"radius": 0})), "radius", pulses(&t.lines, 0.0, 46.0 * k, 0.05, 0.26)),
                keyed(fx("camera_shake", json!({"amount": 0, "speed": 14, "rotation": 1})), "amount", pulses(&t.words, 5.0, 60.0 * k, 0.0, 0.3)),
                keyed(Effect { intensity: 0.0, ..fx("invert", json!({"tint": "#d9f4f7"})) }, "intensity", flashes(&t.lines, k > 0.15)),
            ]),
            finish: vec![fx("low_frame_rate", json!({"fps": 18})), fx("film_grain", json!({"amount": 0.3})), fx("vignette", json!({"amount": 0.5}))],
        },
        "collage_monitor" => Look {
            text: json!({"font_arabic": "Lalezar", "font_latin": "Bebas Neue", "weight": 400, "size": 170, "line_spacing": 0.8, "color": "#ffffff", "highlight_color": "#ff7a3c", "stroke_width": 9, "stroke_color": "#201a1c", "extrude": 14, "extrude_angle": 70, "extrude_color": "#3b2c33", "scatter": 0.7}),
            per: 3,
            latin: ("pop", "word", 0.22, 0.0),
            arabic: ("pop", "word", 0.22, 0.0),
            scenes: vec![("stock_meadow", json!({})), ("stock_speed_lines", json!({})), ("stock_halftone", json!({"color": "#ff5fa2", "color2": "#3b1d8f", "size": 18}))],
            push: 0.06,
            treat: vec![fx("vibrance", json!({"amount": 0.7})), fx("contrast", json!({"amount": 0.15}))],
            tilt: 0.0,
            ghosts: false,
            slams: false,
            change: Some(("zoom_through", 0.25)),
            front: vec![],
            top: vec![("stock_monitor", "normal", json!({}), 1.0)],
            hits: some(vec![
                keyed(fx("zoom_blur", json!({"amount": 0})), "amount", pulses(&t.lines, 0.0, 0.35 * k, 0.04, 0.2)),
                keyed(fx("camera_shake", json!({"amount": 0, "speed": 12, "rotation": 2})), "amount", pulses(&t.words, 0.0, 70.0 * k, 0.0, 0.25)),
                keyed(fx("rgb_split", json!({"amount": 0})), "amount", pulses(&t.lines, 0.0, 30.0 * k, 0.0, 0.3)),
                Some(fx("bulge", json!({"amount": 0.16, "size": 1.1}))),
            ]),
            finish: vec![fx("scan_lines", json!({"amount": 0.16})), fx("film_grain", json!({"amount": 0.1}))],
        },
        "color_whip" => {
            let (y, blur) = whips(&t.lines, 0.55 + 0.45 * k);
            let mut whip = fx("camera_whip", json!({"y": 0, "blur_y": 0}));
            whip.keyframes = [("y".to_string(), y), ("blur_y".to_string(), blur)].into();
            let bursts: Vec<Ticks> = t.lines.iter().skip(2).step_by(3).copied().collect();
            let mut all: Vec<Ticks> = t.words.iter().chain(&t.lines).copied().collect();
            all.sort();
            all.dedup();
            Look {
                text: json!({"font_arabic": "Lalezar", "font_latin": "Bebas Neue", "weight": 400, "size": 150, "line_spacing": 0.78, "kashida": 1, "color": "#ffffff", "glow": 0.9, "glow_radius": 24, "glow_color": "#dfe9ee", "scatter": 0.3}),
                per: 2,
                latin: ("fade", "char", 0.13, 0.75),
                arabic: ("fade", "char", 0.13, 0.75),
                scenes: vec![("stock_storm", json!({})), ("stock_red_marks", json!({})), ("stock_curtain", json!({"speed": 0.7})), ("stock_storm", json!({"x": 0.3, "color2": "#bcd6dc"}))],
                push: 0.035,
                treat: vec![fx("saturation", json!({"amount": 0.35})), fx("exposure", json!({"stops": -1.6})), fx("contrast", json!({"amount": 0.3}))],
                tilt: 5.0,
                ghosts: true,
                slams: false,
                change: None,
                front: vec![],
                top: vec![("film_gate", "normal", json!({}), 1.0)],
                hits: some(vec![
                    keyed(fx("light_streak", json!({"amount": 0, "length_": 1.0, "threshold": 0.35})), "amount", pulses(&bursts, 0.0, 2.2 * k, 0.12, 0.1)),
                    Some(whip),
                    keyed(fx("camera_whip", json!({"y": 0, "blur_y": 0})), "y", pulses(&t.words, 0.0, 0.03 * k, 0.03, 0.14)),
                ]),
                finish: some(vec![
                    keyed(fx("color_delay", json!({"delay": 0.034})), "intensity", windows(&all, 0.25, 0.45)),
                    Some(fx("chromatic_aberration", json!({"amount": 7}))),
                    Some(fx("film_grain", json!({"amount": 0.15}))),
                    Some(fx("vignette", json!({"amount": 0.45}))),
                ]),
            }
        }
        "torn_type" => {
            let thrown: Vec<Ticks> = t.lines.iter().skip(2).step_by(3).copied().collect();
            Look {
                text: json!({"font_arabic": "Lalezar", "font_latin": "Bebas Neue", "weight": 400, "size": 190, "line_spacing": 0.84, "kashida": 1, "color": "#fffaf2", "stroke_width": 9, "stroke_color": "#15110f", "lens": 0.35, "shadow_opacity": 0.42, "shadow_color": "#a8452f", "shadow_blur": 16, "shadow_scale": 1.3, "shadow_x": 90, "shadow_y": -60, "scatter": 0.25}),
                per: 2,
                latin: ("grow", "char", 0.3, 0.7),
                arabic: ("grow", "char", 0.3, 0.7),
                scenes: vec![("stock_paper_wall", json!({})), ("stock_paper_wall", json!({"color": "#eef2ea", "color2": "#4b4f52"})), ("stock_paper_wall", json!({"color": "#f3e3ef", "color2": "#5a2f4d"}))],
                push: 0.05,
                treat: vec![fx("exposure", json!({"stops": 0.5})), fx("saturation", json!({"amount": 0.55})), fx("contrast", json!({"amount": 0.3}))],
                tilt: 4.0,
                ghosts: false,
                slams: true,
                change: Some(("claw_rip", 0.45)),
                front: vec![],
                top: vec![],
                hits: some(vec![
                    keyed(fx("torn_edges", json!({"amount": 0, "size": 40, "fringe": 7})), "amount", pulses(&t.lines, 8.0, 70.0 * k, 0.05, 0.4)),
                    keyed(fx("directional_blur", json!({"angle": 78, "length_": 0})), "length_", pulses(&t.lines, 0.0, 150.0 * k, 0.07, 0.12)),
                    keyed(fx("light_burst", json!({"amount": 0, "color": "#fff3df"})), "amount", pulses(&thrown, 0.0, 0.9 * k, 0.06, 0.25)),
                ]),
                finish: some(vec![
                    Some(fx("camera_shake", json!({"amount": 5.0 * k, "speed": 5}))),
                    Some(fx("chromatic_aberration", json!({"amount": 12}))),
                    Some(fx("film_grain", json!({"amount": 0.12}))),
                    Some(fx("vignette", json!({"amount": 0.5}))),
                ]),
            }
        }
        x => return Err(anyhow!("there is no lyric style '{x}'; available: {}", STYLES.iter().map(|s| s.id).collect::<Vec<_>>().join(", "))),
    })
}

pub struct Plan {
    pub commands: Vec<Command>,
    pub notes: Vec<String>,
}

/// Turn the request into layers. An earlier build of the same lyrics is replaced.
pub fn plan(p: &Project, o: &LyricEdit) -> Result<Plan> {
    let fps = p.settings.fps;
    let frame = fps.frame_len();
    let mut o = o.clone();
    ensure!(!o.lines.is_empty(), "type the lyrics first");
    ensure!(o.lines.len() <= 1000, "too many lines");
    ensure!(["stock", "media", "none"].contains(&o.background.as_str()), "background must be stock, media or none");
    ensure!(o.size.is_finite() && o.intensity.is_finite(), "size and intensity must be numbers");
    o.size = o.size.clamp(0.2, 4.0);
    o.intensity = o.intensity.clamp(0.0, 1.0);
    o.lines.sort_by_key(|l| l.start);
    for l in &mut o.lines {
        let n = word_count(l);
        ensure!(n > 0, "a line has no words");
        ensure!(l.start >= 0 && l.end > l.start, "'{}' has no length; set the timing first", l.text);
        if l.words.len() != n {
            l.words = (0..n as i64).map(|i| l.start + (l.end - l.start) * 4 / 5 * i / n as i64).collect();
        }
        l.start = fps.snap(l.start);
        l.end = fps.snap(l.end).max(l.start + frame);
    }
    for i in 1..o.lines.len() {
        let s = o.lines[i].start;
        ensure!(s > o.lines[i - 1].start, "two lines start at the same time");
        let e = &mut o.lines[i - 1].end;
        *e = (*e).min(s);
    }
    for f in [&o.font_arabic, &o.font_latin].into_iter().filter(|f| !f.is_empty()) {
        ensure!(crate::fonts::Fonts::global().find(f, 400).is_some(), "the font '{f}' is not installed");
    }
    ensure!(o.color.is_empty() || crate::fx::parse_color(&o.color).is_some(), "the colour must be #rrggbb");
    let media: Vec<&Media> = if o.background == "media" {
        ensure!(!o.media_ids.is_empty(), "choose pictures or videos for the background");
        o.media_ids.iter().map(|i| p.media(i).filter(|m| m.kind != MediaKind::Audio).ok_or_else(|| anyhow!("media {i} is not a picture or video"))).collect::<Result<_>>()?
    } else { vec![] };

    // Nothing else may start before the first word appears if there is an intro; otherwise cover it.
    let first = o.lines[0].start;
    let t0 = if first < from_secs(4.0) { 0 } else { fps.snap(first - from_secs(1.0)) };
    let t1 = o.lines.last().unwrap().end;
    let mut cuts: Vec<Ticks> = vec![];
    for (i, l) in o.lines.iter().enumerate().skip(1) {
        let gap = l.start - o.lines[i - 1].end > from_secs(1.5);
        if (l.section || gap) && l.start - cuts.last().copied().unwrap_or(t0) > from_secs(1.0) {
            cuts.push(l.start);
        }
    }
    let local = |t: Ticks| fps.snap(t) - t0;
    let uniq = |mut v: Vec<Ticks>| { v.dedup(); v };
    let times = Times { words: uniq(o.lines.iter().flat_map(|l| &l.words).map(|t| local(*t)).collect()), lines: uniq(o.lines.iter().map(|l| local(l.start)).collect()), cuts: cuts.iter().map(|t| local(*t)).collect() };
    let lk = look(&o.style, o.intensity, &times)?;
    let name = STYLES.iter().find(|s| s.id == o.style).unwrap().name;

    let mut cmds = vec![];
    let mut notes = vec![];
    let old: Vec<&Track> = p.tracks.iter().filter(|t| !o.folder.is_empty() && t.folder.as_ref().is_some_and(|f| f.id == o.folder)).collect();
    if !old.is_empty() {
        notes.push("The earlier lyric layers are replaced, including changes made to them by hand.".to_string());
        cmds.extend(old.iter().map(|t| Command::RemoveTrack { id: t.id.clone() }));
    }
    o.folder = new_id();
    let folder = json!({"id": o.folder, "name": "Lyrics"});
    let mut n = 0;
    let mut track = |cmds: &mut Vec<Command>, kind: TrackKind, name: &str| {
        let id = new_id();
        cmds.push(Command::AddTrack { kind, name: Some(name.into()), index: Some(n), id: Some(id.clone()) });
        cmds.push(Command::UpdateTrack { id: id.clone(), patch: json!({"folder": folder}) });
        n += 1;
        id
    };
    let put = |t: &str, mut clip: Clip| {
        crate::commands::key_animations(&mut clip, Some("in"), true);
        Command::AddClip { track_id: Some(t.into()), clip, mode: Place::Free }
    };
    let len = t1 - t0;
    let whole = |c: Content, name: &str| Clip::new(c, name, t0, len);
    let over = |(id, blend, v, op): &(&'static str, &'static str, Value, f64)| {
        let mut c = whole(Content::Overlay { overlay_id: id.to_string(), params: params(v.clone()) }, &crate::fx::overlay(id).unwrap().name);
        c.blend = blend.to_string();
        c.transform.opacity = *op;
        c
    };

    let tr = track(&mut cmds, TrackKind::Adjustment, "Finish");
    let mut c = whole(Content::Adjustment, "Finish");
    c.effects = lk.finish;
    cmds.push(put(&tr, c));
    for x in lk.top.iter().rev() {
        let tr = track(&mut cmds, TrackKind::Overlay, &crate::fx::overlay(x.0).unwrap().name);
        cmds.push(put(&tr, over(x)));
    }
    if !lk.hits.is_empty() {
        let tr = track(&mut cmds, TrackKind::Adjustment, "Hits");
        let mut c = whole(Content::Adjustment, "Hits");
        c.effects = lk.hits;
        cmds.push(put(&tr, c));
    }

    let mut echoes: Vec<Clip> = vec![];
    let tr = track(&mut cmds, TrackKind::Text, "Words");
    for (i, l) in o.lines.iter().enumerate() {
        let arabic = l.text.chars().any(crate::text::is_arabic);
        let mut v = serde_json::to_value(TextSpec::default())?;
        crate::commands::merge(&mut v, &lk.text);
        let (kind, unit, d, st) = if lk.slams && i % 3 == 2 { ("slam", "word", 0.38, 0.0) } else if arabic { lk.arabic } else { lk.latin };
        let d = d.min(secs(l.end - l.start) * 0.6).max(0.04);
        let dur = l.end - l.start;
        let text = rows(&l.text, lk.per);
        // Long rows shrink instead of leaving the frame.
        let wide = text.lines().map(|r| r.chars().count()).max().unwrap_or(1) as f64;
        let size = lk.text["size"].as_f64().unwrap() * o.size * (26.0 * (p.settings.width as f64 / p.settings.height as f64 * 9.0 / 16.0).min(1.0) / wide).min(1.0);
        crate::commands::merge(&mut v, &json!({
            "text": text, "size": size, "word_mode": "appear", "word_times": l.words.iter().map(|w| (fps.snap(*w) - l.start).clamp(0, dur - frame)).collect::<Vec<_>>(),
            "anim_in": {"kind": kind, "unit": unit, "duration": from_secs(d), "stagger": st, "amount": 1.0},
        }));
        if v["highlight_color"] == json!(TextSpec::default().highlight_color) {
            // Only styles that colour the current word do so.
            v["highlight_color"] = v["color"].clone();
        }
        if !o.color.is_empty() {
            if v["highlight_color"] == v["color"] { v["highlight_color"] = o.color.clone().into(); }
            v["color"] = o.color.clone().into();
        }
        for (k, f) in [("font_arabic", &o.font_arabic), ("font_latin", &o.font_latin)] {
            if !f.is_empty() { v[k] = f.clone().into(); }
        }
        if arabic && ["Amiri", "Noto Naskh Arabic"].contains(&v["font_arabic"].as_str().unwrap_or("")) {
            // Classical letters reach far above and below the line; tight rows would run into each other.
            v["line_spacing"] = v["line_spacing"].as_f64().unwrap_or(1.0).max(1.3).into();
        }
        let spec: TextSpec = serde_json::from_value(v)?;
        let mut c = Clip::new(Content::Text { text: Box::new(spec) }, &l.text.chars().take(24).collect::<String>(), l.start, dur);
        // Words drift with the picture, a little slower than it.
        let z = 1.0 + lk.push * 0.7 * secs(dur);
        for k in ["scale_x", "scale_y"] {
            c.keyframes.insert(k.into(), vec![key(0, 1.0, Ease::Linear), key(dur, z.min(1.4), Ease::Linear)]);
        }
        c.motion_blur = 0.5;
        if lk.tilt > 0.0 {
            // Neighbouring lines lean to different sides.
            c.transform.rotation = [-0.6, 0.9, -1.0, 0.35, 0.7][i % 5] * lk.tilt;
        }
        let joined = i > 0 && o.lines[i - 1].end == l.start && !cuts.contains(&l.start);
        if o.style == "night_carnival" && joined {
            c.transition_in = Some(Transition { kind: "cross_dissolve".into(), duration: from_secs(0.14).min(dur), params: Default::default() });
        }
        if lk.ghosts && i % 3 == 1 && i + 1 < o.lines.len() && o.lines[i + 1].start == l.end && !cuts.contains(&l.end) {
            let mut g = c.clone();
            g.id = new_id();
            g.name = format!("{} (echo)", c.name);
            (g.start, g.duration) = (l.end, o.lines[i + 1].end - l.end);
            g.keyframes.clear();
            g.transition_in = None;
            (g.transform.scale_x, g.transform.scale_y) = (z.min(1.4), z.min(1.4));
            g.transform.opacity = 0.42;
            if let Content::Text { text } = &mut g.content {
                text.color = "#b7938a".into();
                text.glow = 0.0;
                text.word_times.clear();
                text.anim_in.kind = "none".into();
            }
            echoes.push(g);
        }
        cmds.push(put(&tr, c));
    }
    if !echoes.is_empty() {
        let tr = track(&mut cmds, TrackKind::Text, "Echoes");
        cmds.extend(echoes.into_iter().map(|c| put(&tr, c)));
    }

    // The picture behind, one shot per verse, and its foreground moving a little faster.
    let mut edges = vec![t0];
    edges.extend(&cuts);
    edges.push(t1);
    if o.background != "none" {
        let grow = |c: &mut Clip, from: f64, rate: f64| {
            let d = c.duration;
            let to = (from + rate * secs(d)).min(from * 1.6);
            for k in ["scale_x", "scale_y"] {
                c.keyframes.insert(k.into(), vec![key(0, from, Ease::Linear), key(d, to, Ease::Linear)]);
            }
        };
        for x in &lk.front {
            let tr = track(&mut cmds, TrackKind::Overlay, &crate::fx::overlay(x.0).unwrap().name);
            for w in edges.windows(2) {
                let mut c = over(x);
                c.start = w[0];
                c.duration = w[1] - w[0];
                grow(&mut c, 1.05, lk.push * 2.0);
                cmds.push(put(&tr, c));
            }
        }
        let tr = track(&mut cmds, TrackKind::Video, "Scenes");
        let mut used = vec![0 as Ticks; media.len()];
        for (i, w) in edges.windows(2).enumerate() {
            let d = w[1] - w[0];
            let mut c = if media.is_empty() {
                let (id, v) = &lk.scenes[i % lk.scenes.len()];
                let mut c = Clip::new(Content::Overlay { overlay_id: id.to_string(), params: params(v.clone()) }, &crate::fx::overlay(id).unwrap().name, w[0], d);
                c.source_in = from_secs(i as f64 * 7.0);
                c
            } else {
                let j = i % media.len();
                let m = media[j];
                let mut c = crate::commands::media_clip(m, w[0]);
                c.duration = d;
                c.audio.muted = true;
                c.transform.fit = "fill".into();
                if m.duration > 0 {
                    if d > m.duration {
                        c.speed = (m.duration as f64 / d as f64).max(0.05);
                    } else {
                        // Carry on where this footage was left, from the start again when it runs out.
                        if used[j] + d > m.duration { used[j] = 0 }
                        c.source_in = used[j];
                        used[j] += d;
                    }
                }
                c.effects = lk.treat.iter().cloned().map(|mut e| { e.id = new_id(); e }).collect();
                c
            };
            grow(&mut c, 1.03, lk.push);
            if let Some((kind, s)) = lk.change.filter(|_| i > 0) {
                c.transition_in = Some(Transition { kind: kind.into(), duration: from_secs(s).min(d), params: Default::default() });
            }
            cmds.push(put(&tr, c));
        }
    }
    notes.insert(0, format!("{}: {} lines, {} words, {} scenes", name, o.lines.len(), o.lines.iter().map(word_count).sum::<usize>(), edges.len() - 1));
    cmds.push(Command::SetLyrics { edit: Some(Box::new(o)) });
    Ok(Plan { commands: cmds, notes })
}
