//! Built-in looks, typography styles, audio chains and editable templates.
use crate::audio::dsp;
use crate::ease::{Ease, Key};
use crate::model::*;
use crate::time::{from_secs, Fps, Ticks};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::OnceLock;

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct StackPreset {
    pub id: String,
    pub name: String,
    /// grade | stack
    pub kind: String,
    pub effects: Vec<Effect>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct TextPreset {
    pub id: String,
    pub name: String,
    pub text: TextSpec,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct ChainPreset {
    pub id: String,
    pub name: String,
    pub chain: Vec<AudioFx>,
}
#[derive(Clone, Serialize, Debug)]
pub struct TemplateInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub width: u32,
    pub height: u32,
    pub slots: usize,
    pub seconds: f64,
}

fn slug(s: &str) -> String {
    s.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect()
}
fn fxv(id: &str, p: &[(&str, serde_json::Value)]) -> Effect {
    Effect { id: new_id(), effect: id.into(), enabled: true, intensity: 1.0, params: p.iter().map(|(k, v)| (k.to_string(), serde_json::from_value(v.clone()).unwrap())).collect(), keyframes: Default::default() }
}
macro_rules! fxs { ($($id:literal { $($k:ident : $v:expr),* }),* $(,)?) => { vec![$(fxv($id, &[$((stringify!($k), json!($v))),*])),*] } }

pub fn stacks() -> &'static [StackPreset] {
    static L: OnceLock<Vec<StackPreset>> = OnceLock::new();
    L.get_or_init(|| {
        let g = |name: &str, kind: &str, effects| StackPreset { id: slug(name), name: name.into(), kind: kind.into(), effects };
        vec![
            g("Teal & Orange", "grade", fxs!["contrast" {amount: 0.15}, "split_toning" {shadow: "#0f5a66", highlight: "#ff9a4d", amount: 0.42}, "vibrance" {amount: 0.25}]),
            g("Violet Night", "grade", fxs!["exposure" {stops: -0.35}, "contrast" {amount: 0.22}, "split_toning" {shadow: "#1d2b8f", highlight: "#a55cf5", amount: 0.55}, "vignette" {amount: 0.5}]),
            g("Desert Heat", "grade", fxs!["temperature" {amount: 0.35}, "curves" {m1: 0.27, m3: 0.8}, "film_emulation" {stock: 0, amount: 0.6}]),
            g("Bleached Steel", "grade", fxs!["film_emulation" {stock: 2, amount: 0.9}, "temperature" {amount: -0.15}, "contrast" {amount: 0.1}]),
            g("Faded Summer", "grade", fxs!["curves" {m0: 0.09, m1: 0.29, m4: 0.94, b1: 0.06}, "film_emulation" {stock: 4, amount: 0.7}, "temperature" {amount: 0.12}]),
            g("Noir", "grade", fxs!["film_emulation" {stock: 3, amount: 1.0}, "contrast" {amount: 0.4}, "film_grain" {amount: 0.25}, "vignette" {amount: 0.65}]),
            g("Clean Commercial", "grade", fxs!["exposure" {stops: 0.18}, "contrast" {amount: 0.1}, "vibrance" {amount: 0.3}, "shadows" {amount: 0.15}]),
            g("Cold Thriller", "grade", fxs!["film_emulation" {stock: 1, amount: 0.8}, "saturation" {amount: 0.75}, "exposure" {stops: -0.2}, "vignette" {amount: 0.4}]),
            g("Cinematic Film", "stack", fxs!["contrast" {amount: 0.12}, "split_toning" {amount: 0.3}, "halation" {amount: 0.5}, "film_grain" {amount: 0.18}, "vignette" {amount: 0.4}]),
            g("1987 Camcorder", "stack", fxs!["vhs" {washed: 0.55, bleed: 26, noise_amt: 0.32}, "tape_tracking" {amount: 0.5, height: 0.08}, "chromatic_aberration" {amount: 10}]),
            g("Arcade CRT", "stack", fxs!["pixel_display" {size: 6, gap: 0.05, levels: 16}, "bloom" {amount: 0.5}, "crt" {}]),
            g("Aggressive Gaming", "stack", fxs!["contrast" {amount: 0.25}, "vibrance" {amount: 0.7}, "rgb_split" {amount: 7}, "camera_shake" {amount: 14, speed: 9}, "vignette" {amount: 0.45}]),
            g("Dream Sequence", "stack", fxs!["bloom" {amount: 0.8, threshold: 0.4}, "gaussian_blur" {radius: 3}, "light_leaks" {amount: 0.45}, "handheld" {amount: 8}]),
            g("Horror Tape", "stack", fxs!["exposure" {stops: -0.6}, "saturation" {amount: 0.35}, "flicker" {amount: 0.35}, "vhs_glitch" {amount: 0.6}, "vignette" {amount: 0.8}]),
            g("Neon City", "stack", fxs!["split_toning" {shadow: "#1b0b6b", highlight: "#ff3d9a", amount: 0.5}, "glow" {amount: 1.3, color: "#e0a8ff"}, "anamorphic_flare" {amount: 0.8}]),
            g("Broken Signal", "stack", fxs!["digital_glitch" {amount: 0.6}, "data_corruption" {amount: 0.25}, "scanline_distortion" {amount: 12}, "rgb_split" {amount: 10}]),
            g("Monster Print", "stack", fxs!["contrast" {amount: 0.2}, "chromatic_aberration" {amount: 12}, "camera_shake" {amount: 5, speed: 5}, "film_grain" {amount: 0.14}, "vignette" {amount: 0.5}]),
            g("Monster Shred", "stack", fxs!["torn_edges" {amount: 46, size: 40, fringe: 10}, "contrast" {amount: 0.3}, "split_toning" {shadow: "#1e0b45", highlight: "#e9d5ff", amount: 0.45}, "vignette" {amount: 0.55}]),
            g("Comic Page", "stack", fxs!["comic_book" {}, "vignette" {amount: 0.2}]),
        ]
    })
}

pub fn text_presets() -> &'static [TextPreset] {
    static L: OnceLock<Vec<TextPreset>> = OnceLock::new();
    L.get_or_init(|| {
        let mk = |name: &str, v: serde_json::Value| TextPreset { id: slug(name), name: name.into(), text: serde_json::from_value(v).unwrap() };
        let an = |kind: &str, unit: &str, d: f64, st: f64| json!({"kind": kind, "unit": unit, "duration": from_secs(d), "stagger": st, "amount": 1.0});
        vec![
            mk("Cinematic Arabic", json!({"text": "حكاية من ضوء", "font_arabic": "Amiri", "font_latin": "Playfair Display", "weight": 700, "size": 150, "kashida": 2, "gradient": [{"at": 0.0, "color": "#fff7e0"}, {"at": 1.0, "color": "#d9a441"}], "shadow_opacity": 0.7, "shadow_blur": 24, "anim_in": an("evaporate", "char", 1.5, 0.55), "anim_out": an("evaporate", "char", 1.0, 0.4), "anim_loop": "drift", "loop_amount": 0.25})),
            mk("Dark Rap Lyrics", json!({"text": "الليل يعرف اسمي", "font_arabic": "Cairo", "font_latin": "Oswald", "weight": 900, "size": 150, "color": "#f4f4f5", "stroke_width": 3, "stroke_color": "#000000", "shadow_opacity": 0.9, "shadow_y": 10, "shadow_blur": 14, "shadow_scale": 1.12, "shadow_color": "#3b0a6b", "highlight_color": "#a855f7", "anim_in": an("slam", "word", 0.9, 0.6), "anim_out": an("glitch", "word", 0.35, 0.4)})),
            mk("Neon Arabic", json!({"text": "ليالي النيون", "font_arabic": "Tajawal", "font_latin": "Montserrat", "weight": 700, "size": 150, "color": "#ffe9ff", "glow": 2.2, "glow_radius": 34, "glow_color": "#d946ef", "stroke_width": 1.5, "stroke_color": "#f0abfc", "anim_in": an("exposure", "char", 1.1, 0.4), "anim_out": an("exposure", "char", 0.5, 0.3), "anim_loop": "exposure", "loop_amount": 0.55})),
            mk("Metallic Titles", json!({"text": "STEEL", "font_latin": "Montserrat", "weight": 900, "size": 220, "letter_spacing": 8, "gradient": [{"at": 0.0, "color": "#f8fafc"}, {"at": 0.45, "color": "#94a3b8"}, {"at": 0.5, "color": "#475569"}, {"at": 0.62, "color": "#cbd5e1"}, {"at": 1.0, "color": "#64748b"}], "stroke_width": 2, "stroke_color": "#1e293b", "extrude": 10, "extrude_color": "#334155", "anim_in": an("turn", "char", 1.2, 0.6), "anim_out": an("turn", "char", 0.7, 0.5)})),
            mk("Chrome Text", json!({"text": "CHROME", "font_latin": "Bebas Neue", "weight": 400, "size": 300, "gradient": [{"at": 0.0, "color": "#e0f2fe"}, {"at": 0.48, "color": "#38bdf8"}, {"at": 0.5, "color": "#1e1b4b"}, {"at": 0.7, "color": "#a855f7"}, {"at": 1.0, "color": "#fdf4ff"}], "stroke_width": 3, "stroke_color": "#ffffff", "shadow_opacity": 0.6, "anim_in": an("slam", "char", 0.9, 0.5), "lens": 0.25})),
            mk("Liquid Text", json!({"text": "Liquid موج", "font_latin": "Montserrat", "font_arabic": "Cairo", "weight": 900, "size": 200, "gradient": [{"at": 0.0, "color": "#22d3ee"}, {"at": 0.5, "color": "#6366f1"}, {"at": 1.0, "color": "#ec4899"}], "gradient_angle": 20, "anim_in": an("swoop", "char", 1.1, 0.6), "anim_out": an("swoop", "char", 0.7, 0.5), "anim_loop": "wave", "loop_amount": 0.8, "loop_speed": 0.6})),
            mk("Glitch Typography", json!({"text": "ERROR خطأ", "font_latin": "Oswald", "font_arabic": "Cairo", "weight": 700, "size": 200, "anim_in": an("glitch", "char", 0.8, 0.5), "anim_out": an("tear", "char", 0.5, 0.5), "anim_loop": "torn", "loop_amount": 0.5})),
            mk("Minimal Captions", json!({"text": "Caption goes here\nالترجمة تظهر هنا", "font_latin": "Inter", "font_arabic": "IBM Plex Sans Arabic", "weight": 700, "size": 52, "box_opacity": 0.55, "box_padding": 18, "box_radius": 14, "anim_in": an("slide_up", "line", 0.4, 0.3), "anim_out": an("fade", "line", 0.25, 0.2)})),
            mk("Kinetic Lyrics", json!({"text": "MOVE WITH THE BEAT", "font_latin": "Bebas Neue", "font_arabic": "Cairo", "weight": 900, "size": 210, "wrap": 0.7, "line_spacing": 0.95, "highlight_color": "#facc15", "anim_in": an("grow", "char", 1.0, 0.8), "anim_out": an("explode", "char", 0.9, 0.0), "lens": 0.2})),
            mk("3D Titles", json!({"text": "3D عمق", "font_latin": "Montserrat", "font_arabic": "Cairo", "weight": 900, "size": 240, "color": "#f5f3ff", "extrude": 34, "extrude_angle": 60, "extrude_color": "#7c3aed", "shadow_opacity": 0.5, "shadow_y": 40, "shadow_blur": 40, "anim_in": an("drop", "char", 1.3, 0.55), "anim_out": an("turn", "char", 0.6, 0.4)})),
            mk("Word Pop", json!({"text": "كل كلمة لها وقتها", "font_arabic": "Cairo", "weight": 900, "size": 130, "color": "#ffffff", "stroke_width": 8, "stroke_color": "#111114", "anim_in": an("pop", "word", 1.2, 0.8), "anim_out": an("grow", "word", 0.5, 0.5), "anim_loop": "sway", "loop_amount": 0.3})),
            mk("Typewriter", json!({"text": "It was a quiet night...", "font_latin": "Roboto", "font_arabic": "Noto Naskh Arabic", "weight": 400, "size": 72, "align": "start", "anim_in": an("typewriter", "char", 2.0, 0.95), "anim_out": an("isolate", "char", 0.9, 0.0)})),
            mk("Text Explosion", json!({"text": "BOOM انفجار", "font_latin": "Bebas Neue", "font_arabic": "Cairo", "weight": 900, "size": 260, "gradient": [{"at": 0.0, "color": "#fde047"}, {"at": 1.0, "color": "#ef4444"}], "stroke_width": 6, "stroke_color": "#1c0a00", "anim_in": an("explode", "char", 0.8, 0.2), "anim_out": an("explode", "char", 1.4, 0.0)})),
            mk("Animated Subtitles", json!({"text": "Every word lights up\nكل كلمة تضيء", "font_latin": "Montserrat", "font_arabic": "Tajawal", "weight": 900, "size": 78, "stroke_width": 6, "stroke_color": "#000000", "highlight_color": "#22d3ee", "word_times": (0..7).map(|i| from_secs(i as f64 * 0.45)).collect::<Vec<_>>(), "anim_in": an("rise", "line", 0.45, 0.2), "anim_out": an("fade", "all", 0.2, 0.0)})),
            mk("Monster Torn", json!({"text": "SOMETIMES أحيانًا", "font_latin": "Bebas Neue", "font_arabic": "Lalezar", "weight": 400, "size": 230, "color": "#fff6ee", "stroke_width": 11, "stroke_color": "#120d0c", "lens": 0.4, "shadow_opacity": 0.5, "shadow_color": "#c2482e", "shadow_blur": 14, "shadow_scale": 1.3, "shadow_x": 90, "shadow_y": -70, "anim_in": an("tear", "all", 0.7, 0.0), "anim_out": an("tear", "char", 0.4, 0.3), "anim_loop": "torn", "loop_amount": 0.75})),
            mk("Monster Slam", json!({"text": "WAIT انتظر", "font_latin": "Bebas Neue", "font_arabic": "Lalezar", "weight": 400, "size": 280, "stroke_width": 12, "stroke_color": "#0d0b12", "extrude": 16, "extrude_angle": 65, "extrude_color": "#7c3aed", "lens": 0.2, "anim_in": an("slam", "word", 0.8, 0.5), "anim_out": an("isolate", "char", 0.8, 0.0)})),
            mk("Growing Letters", json!({"text": "LITTLE BY LITTLE\nشيئًا فشيئًا", "font_latin": "Bebas Neue", "font_arabic": "Lalezar", "weight": 400, "size": 180, "line_spacing": 0.9, "color": "#dfe7c0", "stroke_width": 8, "stroke_color": "#14170f", "anim_in": an("grow", "char", 1.5, 0.85), "anim_out": an("grow", "char", 0.6, 0.6)})),
            mk("Flip Board", json!({"text": "WHILE بينما", "font_latin": "Oswald", "font_arabic": "Cairo", "weight": 700, "size": 210, "stroke_width": 6, "stroke_color": "#18181b", "shadow_opacity": 0.6, "shadow_y": 26, "shadow_blur": 24, "anim_in": an("turn", "char", 1.3, 0.6), "anim_out": an("turn", "char", 0.7, 0.5)})),
            mk("Letter Swoop", json!({"text": "letters on a curve\nحروف على منحنى", "font_latin": "Montserrat", "font_arabic": "Cairo", "weight": 900, "size": 120, "line_spacing": 1.0, "color": "#fff34d", "glow": 0.9, "glow_radius": 26, "glow_color": "#d9c400", "scatter": 0.3, "anim_in": an("swoop", "char", 1.8, 0.85), "anim_out": an("fade", "char", 0.4, 0.3)})),
            mk("Decoder", json!({"text": "DECODED فك الشفرة", "font_latin": "Montserrat", "font_arabic": "Cairo", "weight": 900, "size": 170, "glow": 0.8, "glow_radius": 28, "glow_color": "#ffffff", "anim_in": an("decode", "char", 1.5, 0.75), "anim_out": an("decode", "char", 0.7, 0.5)})),
            mk("Flicker Exposure", json!({"text": "FLICKER وميض", "font_latin": "Montserrat", "font_arabic": "Cairo", "weight": 900, "size": 180, "glow": 0.9, "glow_radius": 30, "glow_color": "#ffffff", "anim_in": an("exposure", "char", 1.0, 0.3), "anim_out": an("exposure", "char", 0.6, 0.3), "anim_loop": "exposure", "loop_amount": 1.0})),
            mk("Evaporate", json!({"text": "EVAPORATE تبخّر", "font_latin": "Montserrat", "font_arabic": "Cairo", "weight": 900, "size": 170, "glow": 0.7, "glow_radius": 30, "glow_color": "#ffffff", "anim_in": an("evaporate", "char", 1.5, 0.5), "anim_out": an("evaporate", "char", 1.2, 0.5)})),
            mk("Foggy", json!({"text": "FOGGY ضباب", "font_latin": "Montserrat", "font_arabic": "Cairo", "weight": 900, "size": 180, "glow": 0.6, "glow_radius": 30, "glow_color": "#ffffff", "anim_in": an("foggy", "char", 1.6, 0.6), "anim_out": an("foggy", "char", 1.0, 0.5)})),
            mk("Drifting Letters", json!({"text": "MAKES ME WANT", "font_latin": "Caveat Brush", "font_arabic": "Lalezar", "weight": 400, "size": 150, "letter_spacing": 14, "glow": 0.8, "glow_radius": 34, "glow_color": "#8fc7ff", "anim_in": an("tracking", "char", 0.9, 0.0), "anim_out": an("fade", "all", 0.3, 0.0), "anim_loop": "drift", "loop_amount": 1.2})),
            mk("One Letter Stays", json!({"text": "ALONE وحيد", "font_latin": "Oswald", "font_arabic": "Cairo", "weight": 700, "size": 220, "stroke_width": 5, "stroke_color": "#111114", "anim_in": an("isolate", "char", 1.4, 0.0), "anim_out": an("isolate", "char", 1.4, 0.0)})),
            mk("Fast Rise", json!({"text": "rise up اصعد", "font_latin": "Montserrat", "font_arabic": "Cairo", "weight": 900, "size": 150, "anim_in": an("rise", "char", 1.0, 0.35), "anim_out": an("rise", "char", 0.6, 0.35)})),
        ]
    })
}

pub fn chains() -> &'static [ChainPreset] {
    static L: OnceLock<Vec<ChainPreset>> = OnceLock::new();
    L.get_or_init(|| {
        let c = |name: &str, v: &[(&str, &[(&str, f64)])]| ChainPreset {
            id: slug(name),
            name: name.into(),
            chain: v.iter().map(|(k, p)| { let mut a = AudioFx { id: new_id(), kind: k.to_string(), enabled: true, params: p.iter().map(|(k, v)| (k.to_string(), *v)).collect() }; dsp::check(&mut a).unwrap(); a }).collect(),
        };
        vec![
            c("Clean Voice", &[("noise_reduction", &[("amount", 14.0)]), ("eq", &[("low_cut", 85.0), ("mid", 2.0), ("mid_freq", 3000.0), ("high", 1.5)]), ("compressor", &[("threshold", -22.0), ("ratio", 3.5), ("makeup", 5.0)]), ("limiter", &[])]),
            c("Rap Vocal", &[("eq", &[("low_cut", 100.0), ("mid", 3.0), ("mid_freq", 3500.0), ("high", 3.0)]), ("compressor", &[("threshold", -24.0), ("ratio", 5.0), ("attack", 3.0), ("makeup", 7.0)]), ("distortion", &[("drive", 5.0), ("mix", 0.2)]), ("echo", &[("time", 330.0), ("feedback", 0.2), ("mix", 0.12)])]),
            c("Loud Master", &[("compressor", &[("threshold", -14.0), ("ratio", 2.0), ("attack", 30.0), ("release", 250.0), ("makeup", 2.0)]), ("limiter", &[("drive", 4.0), ("ceiling", -1.0)])]),
            c("Deep Bass", &[("bass_boost", &[("amount", 8.0), ("freq", 75.0)]), ("limiter", &[])]),
            c("Dream Space", &[("reverb", &[("size", 0.9), ("mix", 0.4)]), ("width", &[("width", 1.6)])]),
            c("Old Radio", &[("voice", &[("kind", 1.0)]), ("compressor", &[])]),
            c("Lo-fi Tape", &[("eq", &[("high_cut", 5200.0), ("low_cut", 60.0)]), ("distortion", &[("bits", 9.0), ("drive", 5.0), ("mix", 0.7)])]),
        ]
    })
}

struct Tpl {
    info: TemplateInfo,
    make: fn(&mut Build),
}
struct Build {
    p: Project,
    at: Ticks,
    n: usize,
    hue: f64,
}
impl Build {
    fn track(&mut self, k: TrackKind) -> &mut Track {
        let audio = |t: TrackKind| t.is_audio();
        if !self.p.tracks.iter().any(|t| t.kind == k) {
            let i = if audio(k) { self.p.tracks.len() } else { 0 };
            self.p.tracks.insert(i, Track::new(k, match k { TrackKind::Text => "Titles", TrackKind::Overlay => "Overlays", TrackKind::Adjustment => "Grade", TrackKind::Video => "Shots", TrackKind::Audio => "Music" }));
        }
        self.p.tracks.iter_mut().find(|t| t.kind == k).unwrap()
    }
    fn put(&mut self, k: TrackKind, c: Clip) {
        self.track(k);
        // Something is there already: use a layer above it.
        let free = |t: &Track| t.kind == k && t.name != "Hits" && t.clips.iter().all(|x| x.end() <= c.start || c.end() <= x.start);
        let at = self.p.tracks.iter().rposition(free).unwrap_or_else(|| {
            self.p.tracks.insert(0, Track::new(k, ""));
            0
        });
        let t = &mut self.p.tracks[at];
        let i = t.clips.partition_point(|x| x.start < c.start);
        t.clips.insert(i, c);
    }
    /// Add a media slot after the previous one.
    fn shot(&mut self, d: f64, tr: Option<&str>, fx: Vec<Effect>) {
        self.n += 1;
        let mut c = Clip::new(Content::Placeholder { label: format!("Drop shot {}", self.n), hue: (self.hue + self.n as f64 * 0.06).fract() }, &format!("Shot {}", self.n), self.at, from_secs(d));
        c.transition_in = tr.map(|k| Transition { kind: k.into(), duration: from_secs((d * 0.4).min(0.5)), params: Default::default() });
        crate::commands::key_animations(&mut c, None, true);
        c.effects = fx;
        self.at += c.duration;
        self.put(TrackKind::Video, c);
    }
    fn text(&mut self, preset: &str, s: &str, a: f64, d: f64, y: f64, size: Option<f64>) {
        let mut t = text_presets().iter().find(|p| p.id == preset).expect("text preset").text.clone();
        t.text = s.into();
        if let Some(z) = size {
            t.size = z;
        }
        if !t.word_times.is_empty() {
            t.word_times = crate::text::even_word_times(s, from_secs(d * 0.85));
        }
        let mut c = Clip::new(Content::Text { text: Box::new(t) }, s.lines().next().unwrap_or("Text"), from_secs(a), from_secs(d));
        c.transform.y = y;
        crate::commands::key_animations(&mut c, None, true);
        self.put(TrackKind::Text, c);
    }
    /// An adjustment layer whose effect rises to `peak` at each time and falls back.
    fn hits(&mut self, id: &str, param: &str, at: &[f64], peak: f64, tail: f64) {
        use crate::ease::{Ease, Key};
        let mut c = Clip::new(Content::Adjustment, "Hits", 0, self.at);
        let mut e = fxv(id, &[(param, json!(0.0))]);
        let mut l: Vec<Key> = vec![Key { t: 0, v: 0.0, ease: Ease::EaseIn }];
        for s in at {
            for (t, v, ease) in [(s - 0.08, 0.0, Ease::EaseIn), (*s, peak, Ease::EaseOut), (s + tail, 0.0, Ease::EaseIn)] {
                if l.last().is_some_and(|k| k.t < from_secs(t)) { l.push(Key { t: from_secs(t), v, ease }) }
            }
        }
        e.keyframes.insert(param.into(), l);
        c.effects = vec![e];
        let mut t = Track::new(TrackKind::Adjustment, "Hits");
        t.clips.push(c);
        self.p.tracks.insert(0, t);
    }
    fn over(&mut self, id: &str, a: f64, d: f64, op: f64) {
        let def = crate::fx::overlay(id).expect("overlay");
        let mut c = Clip::new(Content::Overlay { overlay_id: id.into(), params: Default::default() }, &def.name, from_secs(a), from_secs(d));
        c.blend = def.blend.clone().unwrap_or("normal".into());
        c.transform.opacity = op;
        self.put(TrackKind::Overlay, c);
    }
    /// A finished lyric video with sample words; its text, timing and style can be changed in Typography.
    fn lyrics(&mut self, style: &str) {
        use crate::lyrics as ly;
        let mut l = ly::parse("SAY IT\nLOUD AND / CLEAR\n\nهذا الليل / طويل\nوالكلمة / أقوى\n\nكل سطر / له وقته\nWRITE YOUR / OWN SONG");
        ly::spread(&mut l, from_secs(0.3), from_secs(9.0), &[]).expect("sample lyrics");
        let plan = ly::plan(&self.p, &ly::LyricEdit { style: style.into(), lines: l, size: 1.15, ..Default::default() }).expect("lyric style");
        self.p = crate::commands::apply_all(&self.p, None, plan.commands).expect("lyric style").0;
    }
    /// Adjustment layer over the whole edit using a built-in stack.
    fn grade(&mut self, id: &str) {
        let mut c = Clip::new(Content::Adjustment, "Look", 0, self.at);
        c.effects = stacks().iter().find(|s| s.id == id).expect("stack").effects.clone();
        self.put(TrackKind::Adjustment, c);
    }
}
fn push_in(d: f64) -> Vec<Effect> {
    fxs!["smooth_zoom" {from_: 1.0, to: 1.12, duration: d}]
}
fn punch() -> Vec<Effect> {
    fxs!["zoom_punch" {amount: 0.28, decay: 0.3}]
}

fn all() -> &'static [Tpl] {
    static L: OnceLock<Vec<Tpl>> = OnceLock::new();
    L.get_or_init(|| {
        let t = |id, name, category, description, width, height, make: fn(&mut Build)| {
            let mut b = Build { p: Project::new(name, Settings { width, height, fps: Fps::new(30, 1), ..Default::default() }), at: 0, n: 0, hue: 0.7 };
            b.p.tracks.clear();
            make(&mut b);
            Tpl { info: TemplateInfo { id, name, category, description, width, height, slots: b.n, seconds: crate::time::secs(b.p.duration()) }, make }
        };
        vec![
            t("cinematic_opener", "Cinematic Opener", "Cinematic", "Slow push-ins, film grade, elegant title", 1920, 1080, |b| {
                b.shot(3.0, None, push_in(3.0));
                b.shot(3.0, Some("cross_dissolve"), push_in(3.0));
                b.shot(4.0, Some("dip_to_color"), push_in(4.0));
                b.text("drifting_letters", "a story", 0.5, 2.3, 0.0, None);
                b.text("cinematic_arabic", "حكاية من ضوء\nA STORY OF LIGHT", 6.4, 3.4, 0.0, Some(120.0));
                b.over("letterbox", 0.0, 10.0, 1.0);
                b.hits("light_burst", "amount", &[6.3], 1.0, 0.9);
                b.grade("cinematic_film");
            }),
            t("music_video_cuts", "Music Video Cuts", "Music Videos", "Fast rhythmic shots at 120 BPM with punches", 1920, 1080, |b| {
                for i in 0..12 {
                    b.shot([1.0, 0.5, 0.5, 1.0][i % 4], [None, Some("claw_rip"), None, Some("whip_pan")][i % 4], punch());
                }
                b.text("kinetic_lyrics", "FEEL THE RHYTHM", 1.0, 3.0, 0.0, None);
                b.text("monster_slam", "NOW الآن", 5.0, 1.8, 0.0, None);
                b.over("monster_claws", 4.9, 2.5, 0.8);
                b.hits("torn_edges", "amount", &[1.0, 2.0, 3.0, 5.0, 6.0], 70.0, 0.3);
                b.grade("neon_city");
            }),
            t("arabic_rap", "Arabic Rap Lyrics", "Arabic Rap", "Dark grade with word-synced Arabic lyrics", 1920, 1080, |b| {
                for i in 0..6 {
                    b.shot(2.0, [None, Some("claw_rip"), Some("shake_cut")][i % 3], punch());
                }
                for (i, l) in ["الليل يعرف اسمي", "والشارع يحفظ خطوتي", "ما أرجع لو طال الطريق", "صوتي أعلى من الضجيج"].iter().enumerate() {
                    b.text("dark_rap_lyrics", l, 0.5 + i as f64 * 2.9, 2.6, 0.18, None);
                }
                b.over("smoke_drift", 0.0, 12.0, 0.35);
                b.over("monster_static", 0.0, 12.0, 0.4);
                b.hits("torn_edges", "amount", &[0.5, 3.4, 6.3, 9.2], 60.0, 0.35);
                b.grade("violet_night");
            }),
            t("gaming_montage", "Gaming Montage", "Gaming", "Impact cuts, glitches and saturated color", 1920, 1080, |b| {
                b.shot(1.6, None, push_in(1.6));
                for i in 0..10 {
                    b.shot(0.8, [Some("claw_rip"), None, Some("rgb_burst"), None][i % 4], if i % 2 == 0 { fxs!["impact_shake" {amount: 80}] } else { punch() });
                }
                b.text("monster_torn", "GG WP", 0.1, 1.5, 0.0, Some(320.0));
                b.text("monster_slam", "VICTORY", 7.6, 1.9, 0.0, None);
                b.over("monster_static", 0.0, 9.6, 0.55);
                b.over("monster_claws", 1.5, 8.0, 0.7);
                b.grade("aggressive_gaming");
            }),
            t("sports_highlight", "Sports Highlight", "Sports", "Speed-ramped plays and bold titles", 1920, 1080, |b| {
                for i in 0..6 {
                    b.shot(1.8, [None, Some("whip_pan"), Some("zoom_through")][i % 3], punch());
                }
                // Slow in the middle of each play, average speed 1.
                for c in b.track(TrackKind::Video).clips.iter_mut() {
                    c.speed_ramp = vec![SpeedPoint { at: 0.0, speed: 1.6 }, SpeedPoint { at: 0.4, speed: 0.55 }, SpeedPoint { at: 0.6, speed: 0.55 }, SpeedPoint { at: 1.0, speed: 1.4625 }];
                }
                b.text("metallic_titles", "GAME DAY", 0.2, 2.2, 0.0, None);
                b.text("monster_slam", "NEXT PLAY", 7.3, 1.7, 0.0, Some(230.0));
                b.hits("light_burst", "amount", &[7.3], 0.8, 0.3);
                b.grade("clean_commercial");
            }),
            t("social_vertical", "Vertical Hook", "Social Media", "9:16 post with hook text and captions", 1080, 1920, |b| {
                b.shot(2.0, None, punch());
                for _ in 0..4 {
                    b.shot(1.5, Some("push"), push_in(1.5));
                }
                b.text("monster_slam", "WAIT FOR IT\nانتظر النهاية", 0.1, 1.9, -0.22, Some(170.0));
                b.hits("light_burst", "amount", &[2.0], 0.9, 0.3);
                b.text("minimal_captions", "Add your caption\nأضف تعليقك", 2.0, 6.0, 0.3, None);
                b.grade("clean_commercial");
            }),
            t("travel_diary", "Travel Diary", "Travel", "Warm light leaks and gentle movement", 1920, 1080, |b| {
                for i in 0..6 {
                    b.shot(2.4, if i == 0 { None } else { Some("light_leak_cut") }, push_in(2.4));
                }
                b.text("evaporate", "Somewhere far away\nفي مكان بعيد", 0.4, 4.2, 0.28, Some(96.0));
                b.text("drifting_letters", "wish you were here", 10.0, 3.6, 0.0, Some(120.0));
                b.over("leak_warm", 0.0, 14.4, 0.45);
                b.grade("faded_summer");
            }),
            t("documentary", "Documentary Lower Third", "Documentary", "Long takes with name captions", 1920, 1080, |b| {
                for i in 0..3 {
                    b.shot(5.0, if i == 0 { None } else { Some("cross_dissolve") }, fxs!["handheld" {amount: 6, speed: 0.7}]);
                }
                b.text("minimal_captions", "Name Surname\nاسم الضيف", 1.0, 3.5, 0.34, Some(56.0));
                b.text("foggy", "Chapter two الفصل الثاني", 5.4, 3.6, 0.0, Some(90.0));
                b.grade("bleached_steel");
            }),
            t("horror_tape", "Found Footage", "Horror", "Damaged tape, flicker and dread", 1440, 1080, |b| {
                b.shot(4.0, None, fxs!["handheld" {amount: 22, speed: 1.4}]);
                b.shot(3.0, Some("glitch_cut"), fxs!["handheld" {amount: 30, speed: 1.8}]);
                b.shot(3.0, Some("dip_to_color"), vec![]);
                b.text("one_letter_stays", "THEY FOUND THE TAPE", 7.2, 2.6, 0.0, Some(110.0));
                b.text("flicker_exposure", "DO NOT WATCH", 4.4, 2.0, 0.0, Some(120.0));
                b.hits("torn_edges", "amount", &[4.0, 4.9, 6.6], 90.0, 0.3);
                b.over("frame_camcorder", 0.0, 7.0, 0.8);
                b.grade("horror_tape");
            }),
            t("product_ad", "Product Spotlight", "Commercial", "Clean product shots with offer card", 1920, 1080, |b| {
                b.shot(2.5, None, push_in(2.5));
                b.shot(2.0, Some("slide_over"), fxs!["light_sweep" {speed: 0.5}]);
                b.shot(2.0, Some("slide_over"), push_in(2.0));
                b.shot(3.0, Some("blur_dissolve"), push_in(3.0));
                b.text("flip_board", "NEW الجديد", 0.3, 2.0, -0.25, Some(180.0));
                b.hits("light_burst", "amount", &[6.5], 0.7, 0.5);
                b.text("minimal_captions", "Available now\nمتوفر الآن", 6.8, 2.6, 0.3, Some(72.0));
                b.grade("clean_commercial");
            }),
            t("kinetic_type", "Kinetic Typography", "Typography", "Text-only piece on moving color", 1920, 1080, |b| {
                b.over("bg_gradient", 0.0, 16.2, 1.0);
                b.over("monster_static", 0.0, 16.2, 0.35);
                b.at = from_secs(16.2);
                for (i, (p, s)) in [("kinetic_lyrics", "WORDS THAT MOVE"), ("word_pop", "كلمات تتحرك"), ("text_explosion", "BOOM"), ("letter_swoop", "on a curve\nعلى منحنى"), ("decoder", "DECODED"), ("monster_torn", "TORN ممزق"), ("flip_board", "TURN دوران"), ("foggy", "FOGGY ضباب"), ("chrome_text", "THE END")].iter().enumerate() {
                    b.text(p, s, i as f64 * 1.8, 1.8, 0.0, None);
                }
            }),
            t("short_fast", "15 Second Short", "Short-form videos", "Quick vertical cuts that loop", 1080, 1920, |b| {
                for i in 0..15 {
                    b.shot(1.0, [None, Some("whip_pan"), None, Some("zoom_through"), Some("claw_rip")][i % 5], if i % 3 == 0 { punch() } else { push_in(1.0) });
                }
                b.text("growing_letters", "PART TWO\nالجزء الثاني", 6.0, 3.0, 0.0, None);
                b.text("monster_torn", "THE END", 12.0, 2.8, 0.0, Some(220.0));
                b.text("animated_subtitles", "Tell the story\nfast احكِ القصة", 0.3, 5.0, 0.22, None);
                b.grade("teal___orange");
            }),
            t("monster_opener", "Monster Opener", "Typography", "Light flares, torn letters and claw cuts on lit paper", 1920, 1080, |b| {
                for (i, (c, c2)) in [("#dfe9f5", "#0c1420"), ("#fff6ea", "#8a4f38"), ("#f3e3ef", "#5a2f4d")].iter().enumerate() {
                    let d = [3.6, 3.8, 3.6][i];
                    let mut c = Clip::new(Content::Overlay { overlay_id: "stock_paper_wall".into(), params: [("color".to_string(), Param::Str(c.to_string())), ("color2".to_string(), Param::Str(c2.to_string())), ("light".to_string(), Param::Num(if i == 0 { 0.3 } else { 1.0 }))].into() }, "Paper wall", b.at, from_secs(d));
                    if i == 2 { c.transition_in = Some(Transition { kind: "claw_rip".into(), duration: from_secs(0.6), params: Default::default() }) }
                    crate::commands::key_animations(&mut c, None, true);
                    b.at += c.duration;
                    b.put(TrackKind::Overlay, c);
                }
                b.text("drifting_letters", "this is", 0.3, 1.6, 0.0, None);
                b.text("drifting_letters", "your story", 1.9, 1.7, 0.0, None);
                b.text("monster_torn", "SOMETIMES أحيانًا", 3.7, 1.9, -0.08, None);
                b.text("monster_slam", "WAIT انتظر", 5.6, 1.7, 0.0, None);
                b.text("growing_letters", "A LITTLE WHILE\nقليلًا", 7.6, 1.7, 0.0, None);
                b.text("flip_board", "THEN GO انطلق", 9.3, 1.6, 0.0, None);
                b.hits("light_burst", "amount", &[3.6, 5.65], 1.0, 0.5);
                b.hits("torn_edges", "amount", &[3.9, 4.6, 5.7, 7.4, 9.3], 80.0, 0.35);
                b.grade("monster_print");
            }),
            t("lyrics_torn_type", "Torn Type Lyrics", "Lyric videos", "Outlined letters grow, rip and slam on lit paper", 1920, 1080, |b| b.lyrics("torn_type")),
            t("lyrics_torn_type_tall", "Torn Type Lyrics, vertical", "Lyric videos", "Outlined letters grow, rip and slam on lit paper", 1080, 1920, |b| b.lyrics("torn_type")),
            t("lyrics_night_carnival", "Night Carnival Lyrics", "Lyric videos", "Hand-drawn words over a dark carnival, with old film and a slow zoom", 1920, 1080, |b| b.lyrics("night_carnival")),
            t("lyrics_night_carnival_tall", "Night Carnival Lyrics, vertical", "Lyric videos", "Hand-drawn words over a dark carnival, with old film and a slow zoom", 1080, 1920, |b| b.lyrics("night_carnival")),
            t("lyrics_dark_streaks", "Dark Streaks Lyrics", "Lyric videos", "Words stack up in bursts of light on black", 1920, 1080, |b| b.lyrics("dark_streaks")),
            t("lyrics_dark_streaks_tall", "Dark Streaks Lyrics, vertical", "Lyric videos", "Words stack up in bursts of light on black", 1080, 1920, |b| b.lyrics("dark_streaks")),
            t("lyrics_red_flash", "Red Flash Lyrics", "Lyric videos", "Glowing words, red shapes and negative flashes", 1920, 1080, |b| b.lyrics("red_flash")),
            t("lyrics_red_flash_tall", "Red Flash Lyrics, vertical", "Lyric videos", "Glowing words, red shapes and negative flashes", 1080, 1920, |b| b.lyrics("red_flash")),
            t("lyrics_collage_monitor", "Collage Monitor Lyrics", "Lyric videos", "Outlined words on storybook scenes in an old screen", 1920, 1080, |b| b.lyrics("collage_monitor")),
            t("lyrics_collage_monitor_tall", "Collage Monitor Lyrics, vertical", "Lyric videos", "Outlined words on storybook scenes in an old screen", 1080, 1920, |b| b.lyrics("collage_monitor")),
            t("lyrics_color_whip", "Color Whip Lyrics", "Lyric videos", "Colors arrive one after another while lines whip up and down", 1920, 1080, |b| b.lyrics("color_whip")),
            t("lyrics_color_whip_tall", "Color Whip Lyrics, vertical", "Lyric videos", "Colors arrive one after another while lines whip up and down", 1080, 1920, |b| b.lyrics("color_whip")),
        ]
    })
}
pub fn templates() -> Vec<TemplateInfo> {
    all().iter().map(|t| t.info.clone()).collect()
}
pub fn template(id: &str) -> Result<Project> {
    let t = all().iter().find(|t| t.info.id == id).ok_or_else(|| anyhow!("template '{id}' does not exist"))?;
    let mut b = Build { p: Project::new(t.info.name, Settings { width: t.info.width, height: t.info.height, ..Default::default() }), at: 0, n: 0, hue: 0.7 };
    b.p.tracks.clear();
    (t.make)(&mut b);
    if b.p.lyrics.is_some() {
        // The layer order is part of the style.
        b.track(TrackKind::Audio);
        return Ok(b.p);
    }
    if !b.p.tracks.iter().any(|t| t.kind == TrackKind::Video) {
        b.track(TrackKind::Video);
        let v = b.p.tracks.remove(0);
        b.p.tracks.push(v);
    }
    // Adjustment layers grade everything below them except titles.
    // Hits act on the titles too.
    b.p.tracks.sort_by_key(|t| match t.kind { _ if t.name == "Hits" => -1, TrackKind::Text => 0, TrackKind::Adjustment => 1, TrackKind::Overlay => 2, TrackKind::Video => 3, TrackKind::Audio => 4 });
    b.track(TrackKind::Audio);
    Ok(b.p)
}

/// Speed curves for the Speed Ramp action, each averaging normal speed.
pub fn speed_ramps() -> Vec<(&'static str, Vec<SpeedPoint>)> {
    let v = |x: &[(f64, f64)]| x.iter().map(|(at, speed)| SpeedPoint { at: *at, speed: *speed }).collect();
    vec![("Hero (fast, slow, fast)", v(&[(0.0, 2.0), (0.35, 0.4), (0.65, 0.4), (1.0, 2.0)])), ("Bullet time", v(&[(0.0, 1.8), (0.3, 1.8), (0.4, 0.3), (1.0, 0.5)])), ("Ease in", v(&[(0.0, 0.4), (1.0, 1.6)])), ("Ease out", v(&[(0.0, 1.6), (1.0, 0.4)])), ("Jump", v(&[(0.0, 0.6), (0.45, 0.6), (0.5, 3.0), (0.6, 0.8), (1.0, 0.8)]))]
}
pub fn key(t: f64, v: f64, ease: Ease) -> Key {
    Key { t: from_secs(t), v, ease }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn templates_and_presets_are_valid() {
        for t in templates() {
            let p = template(t.id).unwrap();
            assert!(p.validate().is_empty(), "{}: {:?}", t.id, p.validate());
            // Every clip must also pass the command validator.
            for tr in &p.tracks {
                for c in &tr.clips {
                    let cmd = crate::commands::Command::AddClip { track_id: Some(tr.id.clone()), clip: c.clone(), mode: Default::default() };
                    let mut q = p.clone();
                    q.tracks.iter_mut().for_each(|t| t.clips.clear());
                    crate::commands::apply(&mut q, cmd).unwrap_or_else(|e| panic!("{} {}: {e:#}", t.id, c.name));
                }
            }
        }
        for s in stacks() {
            for e in &s.effects {
                let d = crate::fx::effect(&e.effect).unwrap();
                let mut p = e.params.clone();
                crate::fx::check_params(&d.params, &mut p).unwrap();
                assert_eq!(p, e.params, "{} {}", s.name, e.effect);
            }
        }
        let need = ["Cinematic", "Music Videos", "Arabic Rap", "Gaming", "Sports", "Social Media", "Travel", "Documentary", "Horror", "Commercial", "Typography", "Short-form videos", "Lyric videos"];
        let have = templates();
        assert!(need.iter().all(|n| have.iter().any(|t| &t.category == n)));
        for f in text_presets() {
            for fam in [&f.text.font_latin, &f.text.font_arabic] {
                assert!(crate::fonts::Fonts::global().find(fam, 400).is_some(), "{fam}");
            }
        }
        for (n, r) in speed_ramps() {
            let mut c = Clip::new(Content::Adjustment, "", 0, from_secs(1.0));
            c.speed_ramp = r;
            assert!(c.source_offset(c.duration) / from_secs(1.0) as f64 <= 1.35, "{n}");
        }
    }
}
