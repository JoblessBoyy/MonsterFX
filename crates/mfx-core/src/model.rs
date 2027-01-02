//! The project document. Everything here is plain data: the renderer, mixer and exporter only read
//! it, and only `commands` changes it.
use crate::ease::{eval_keys, Key};
use crate::time::{from_secs, secs, Fps, Ticks};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const PROJECT_VERSION: u32 = 1;

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_string()
}
fn yes() -> bool {
    true
}
fn one() -> f64 {
    1.0
}

/// A value in an effect/overlay/transition parameter map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Param {
    Num(f64),
    Str(String),
}
impl Param {
    pub fn num(&self) -> Option<f64> {
        match self {
            Param::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Param::Str(s) => Some(s),
            _ => None,
        }
    }
}
pub type Params = BTreeMap<String, Param>;
pub type Keyframes = BTreeMap<String, Vec<Key>>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub width: u32,
    pub height: u32,
    pub fps: Fps,
    pub sample_rate: u32,
    #[serde(default = "black")]
    pub background: String,
}
fn black() -> String {
    "#000000".into()
}
impl Default for Settings {
    fn default() -> Self {
        Settings { width: 1920, height: 1080, fps: Fps::new(30, 1), sample_rate: 48000, background: black() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Video,
    Audio,
    Image,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Media {
    pub id: String,
    pub name: String,
    pub path: String,
    /// Path relative to the project file, filled in on save; used when the folder is moved.
    #[serde(default)]
    pub rel_path: Option<String>,
    pub kind: MediaKind,
    /// 0 for still images.
    pub duration: Ticks,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub fps: Option<Fps>,
    #[serde(default)]
    pub has_audio: bool,
    #[serde(default)]
    pub has_alpha: bool,
    #[serde(default)]
    pub sample_rate: u32,
    #[serde(default)]
    pub channels: u32,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub size: u64,
    /// True when the stream carries no colour matrix and should be read as BT.709.
    #[serde(default)]
    pub assume_709: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackKind {
    Video,
    Overlay,
    Text,
    Adjustment,
    Audio,
}
impl TrackKind {
    pub fn is_audio(self) -> bool {
        self == TrackKind::Audio
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub kind: TrackKind,
    pub name: String,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub solo: bool,
    /// Track gain in dB.
    #[serde(default)]
    pub volume: f64,
    /// Label colour as #rrggbb; empty means the colour of the kind.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
    /// Neighbouring tracks with the same folder id are shown as one group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<Folder>,
    /// Always sorted by start and never overlapping.
    #[serde(default)]
    pub clips: Vec<Clip>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
}

/// 2D affine map, column by column: [a b c d x y] sends (u, v) to (a*u + c*v + x, b*u + d*v + y).
pub type Affine = [f64; 6];
pub const IDENTITY: Affine = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
pub fn mul(m: &Affine, n: &Affine) -> Affine {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}
pub fn invert(m: &Affine) -> Affine {
    let d = m[0] * m[3] - m[1] * m[2];
    let d = if d.abs() < 1e-12 { 1e-12 } else { d };
    let (a, b, c, e) = (m[3] / d, -m[1] / d, -m[2] / d, m[0] / d);
    [a, b, c, e, -(a * m[4] + c * m[5]), -(b * m[4] + e * m[5])]
}

/// A clip follows its parent's position, scale and rotation (not its opacity).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parent {
    pub id: String,
    /// Inverse of the parent's placement when it was chosen, so choosing a parent moves nothing.
    pub bind: Affine,
}

impl Track {
    pub fn new(kind: TrackKind, name: &str) -> Self {
        Track { id: new_id(), kind, name: name.into(), locked: false, hidden: false, muted: false, solo: false, volume: 0.0, color: String::new(), folder: None, clips: vec![] }
    }
    pub fn clip_at(&self, t: Ticks) -> Option<usize> {
        let i = self.clips.partition_point(|c| c.start <= t);
        (i > 0 && t < self.clips[i - 1].end()).then(|| i - 1)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Content {
    Media { media_id: String },
    Text { text: Box<TextSpec> },
    Overlay { overlay_id: String, #[serde(default)] params: Params },
    Solid { color: String },
    Adjustment,
    Sequence { sequence_id: String },
    /// Template slot waiting for the user's media.
    Placeholder { label: String, #[serde(default)] hue: f64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transform {
    /// Offset from the frame centre as a fraction of frame width / height.
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    /// Degrees, clockwise.
    pub rotation: f64,
    pub opacity: f64,
    /// Crop fractions of the source, 0..1.
    pub crop_l: f64,
    pub crop_t: f64,
    pub crop_r: f64,
    pub crop_b: f64,
    pub flip_h: bool,
    pub flip_v: bool,
    /// fit | fill | stretch
    pub fit: String,
}
impl Default for Transform {
    fn default() -> Self {
        Transform { x: 0.0, y: 0.0, scale_x: 1.0, scale_y: 1.0, rotation: 0.0, opacity: 1.0, crop_l: 0.0, crop_t: 0.0, crop_r: 0.0, crop_b: 0.0, flip_h: false, flip_v: false, fit: "fit".into() }
    }
}
/// Clip properties that accept keyframes.
pub const CLIP_PROPS: &[(&str, f64, f64)] = &[
    ("x", -5.0, 5.0),
    ("y", -5.0, 5.0),
    ("scale_x", 0.0, 50.0),
    ("scale_y", 0.0, 50.0),
    ("rotation", -36000.0, 36000.0),
    ("opacity", 0.0, 1.0),
    ("crop_l", 0.0, 1.0),
    ("crop_t", 0.0, 1.0),
    ("crop_r", 0.0, 1.0),
    ("crop_b", 0.0, 1.0),
    ("volume", -60.0, 24.0),
    ("pan", -1.0, 1.0),
];
/// Numbers of a title that accept keyframes, as `text.<name>`. `in` and `out` are how far the
/// entrance and exit have come.
pub const TEXT_PROPS: &[(&str, f64, f64)] = &[
    ("in", 0.0, 1.0),
    ("out", 0.0, 1.0),
    ("in_amount", 0.0, 3.0),
    ("out_amount", 0.0, 3.0),
    ("loop_amount", 0.0, 3.0),
    ("size", 4.0, 2000.0),
    ("letter_spacing", -50.0, 500.0),
    ("word_spacing", -100.0, 500.0),
    ("line_spacing", 0.3, 5.0),
    ("lens", -1.0, 1.0),
    ("scatter", 0.0, 1.0),
    ("gradient_angle", -3600.0, 3600.0),
    ("stroke_width", 0.0, 60.0),
    ("shadow_opacity", 0.0, 1.0),
    ("shadow_blur", 0.0, 200.0),
    ("shadow_x", -1000.0, 1000.0),
    ("shadow_y", -1000.0, 1000.0),
    ("shadow_scale", 0.2, 4.0),
    ("glow", 0.0, 5.0),
    ("glow_radius", 1.0, 200.0),
    ("extrude", 0.0, 200.0),
    ("extrude_angle", -3600.0, 3600.0),
    ("box_opacity", 0.0, 1.0),
    ("box_padding", 0.0, 200.0),
    ("box_radius", 0.0, 200.0),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub id: String,
    pub effect: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default = "one")]
    pub intensity: f64,
    #[serde(default)]
    pub params: Params,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keyframes: Keyframes,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: String,
    pub duration: Ticks,
    #[serde(default)]
    pub params: Params,
}

/// One processor in an audio chain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioFx {
    pub id: String,
    pub kind: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub params: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipAudio {
    /// dB
    pub volume: f64,
    pub pan: f64,
    pub muted: bool,
    pub fade_in: Ticks,
    pub fade_out: Ticks,
    /// Lower this clip while clips on other, non-ducked audio tracks are playing (dB, 0 = off).
    pub duck: f64,
    /// Keep pitch constant when speed changes.
    pub keep_pitch: bool,
    pub chain: Vec<AudioFx>,
}
impl Default for ClipAudio {
    fn default() -> Self {
        ClipAudio { volume: 0.0, pan: 0.0, muted: false, fade_in: 0, fade_out: 0, duck: 0.0, keep_pitch: true, chain: vec![] }
    }
}

/// Speed at a position (0..1 of the clip); linear in between.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpeedPoint {
    pub at: f64,
    pub speed: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub start: Ticks,
    pub duration: Ticks,
    /// First source tick shown (last one, when reversed plays towards this).
    #[serde(default)]
    pub source_in: Ticks,
    #[serde(default = "one")]
    pub speed: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub speed_ramp: Vec<SpeedPoint>,
    #[serde(default)]
    pub reverse: bool,
    /// Hold a single source frame for the whole clip.
    #[serde(default)]
    pub freeze: bool,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Parent>,
    pub content: Content,
    #[serde(default)]
    pub transform: Transform,
    #[serde(default = "normal")]
    pub blend: String,
    /// How long the shutter is open, in frames. 0 is off and 0.5 is the usual film look.
    #[serde(default, skip_serializing_if = "zero")]
    pub motion_blur: f64,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub transition_in: Option<Transition>,
    #[serde(default)]
    pub transition_out: Option<Transition>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keyframes: Keyframes,
    #[serde(default)]
    pub audio: ClipAudio,
}
fn zero(v: &f64) -> bool {
    *v == 0.0
}
fn normal() -> String {
    "normal".into()
}

impl Clip {
    pub fn new(content: Content, name: &str, start: Ticks, duration: Ticks) -> Self {
        Clip {
            id: new_id(),
            name: name.into(),
            start,
            duration,
            source_in: 0,
            speed: 1.0,
            speed_ramp: vec![],
            reverse: false,
            freeze: false,
            group: None,
            parent: None,
            content,
            transform: Default::default(),
            blend: normal(),
            motion_blur: 0.0,
            effects: vec![],
            transition_in: None,
            transition_out: None,
            keyframes: Default::default(),
            audio: Default::default(),
        }
    }
    pub fn end(&self) -> Ticks {
        self.start + self.duration
    }
    pub fn media_id(&self) -> Option<&str> {
        match &self.content {
            Content::Media { media_id } => Some(media_id),
            _ => None,
        }
    }
    /// Source ticks consumed after `local` timeline ticks. Integrates the speed curve in closed
    /// form each call, so nothing accumulates.
    pub fn source_offset(&self, local: Ticks) -> f64 {
        if self.speed_ramp.len() < 2 || self.duration <= 0 {
            return local as f64 * self.speed;
        }
        let pts = &self.speed_ramp;
        let x = local as f64 / self.duration as f64;
        let mut area = 0.0;
        if x <= pts[0].at {
            area = x * pts[0].speed;
        } else {
            area += pts[0].at * pts[0].speed;
            for w in pts.windows(2) {
                let (a, b) = (w[0], w[1]);
                let span = b.at - a.at;
                if span <= 0.0 {
                    continue;
                }
                let e = x.min(b.at);
                if e > a.at {
                    let k = (e - a.at) / span;
                    let se = a.speed + (b.speed - a.speed) * k;
                    area += (e - a.at) * (a.speed + se) / 2.0;
                }
            }
            let l = pts[pts.len() - 1];
            if x > l.at {
                area += (x - l.at) * l.speed;
            }
        }
        area * self.duration as f64 * self.speed
    }
    pub fn source_len(&self) -> Ticks {
        if self.freeze {
            0
        } else {
            self.source_offset(self.duration).round() as Ticks
        }
    }
    /// Source position for a timeline position. May run past the media at transition handles.
    pub fn source_time(&self, t: Ticks) -> Ticks {
        if self.freeze {
            return self.source_in;
        }
        let off = self.source_offset(t - self.start);
        if self.reverse {
            self.source_in + (self.source_offset(self.duration) - off).round() as Ticks - 1
        } else {
            self.source_in + off.round() as Ticks
        }
    }
    pub fn base_prop(&self, p: &str) -> f64 {
        let t = &self.transform;
        match p {
            "x" => t.x,
            "y" => t.y,
            "scale_x" => t.scale_x,
            "scale_y" => t.scale_y,
            "rotation" => t.rotation,
            "opacity" => t.opacity,
            "crop_l" => t.crop_l,
            "crop_t" => t.crop_t,
            "crop_r" => t.crop_r,
            "crop_b" => t.crop_b,
            "volume" => self.audio.volume,
            "pan" => self.audio.pan,
            _ => match (p.split_once('.'), &self.content) {
                (Some(("text", "in")), _) | (Some(("in", "progress")), _) => 1.0,
                (Some(("text", n)), Content::Text { text }) => text.num(n).unwrap_or(0.0),
                (Some(("overlay", n)), Content::Overlay { overlay_id, params }) => number(crate::fx::overlay(overlay_id), params, n),
                (Some((e, n)), _) => self.edge(e).map_or(0.0, |t| number(crate::fx::transition(&t.kind), &t.params, n)),
                _ => 0.0,
            },
        }
    }
    fn edge(&self, e: &str) -> Option<&Transition> {
        match e {
            "in" => self.transition_in.as_ref(),
            "out" => self.transition_out.as_ref(),
            _ => None,
        }
    }
    /// Smallest and largest value of anything on this clip that accepts keyframes:
    /// a clip property, `text.<number>`, `overlay.<parameter>`, or `in.`/`out.` with a transition
    /// parameter or `progress`.
    pub fn key_range(&self, p: &str) -> Option<(f64, f64)> {
        if let Some(x) = CLIP_PROPS.iter().find(|x| x.0 == p) {
            return Some((x.1, x.2));
        }
        let of = |d: Option<&crate::fx::FxDef>, n: &str| d?.params.iter().find(|x| x.id == n && x.kind == "num").map(|x| (x.min, x.max));
        match (p.split_once('.')?, &self.content) {
            (("text", n), Content::Text { .. }) => TEXT_PROPS.iter().find(|x| x.0 == n).map(|x| (x.1, x.2)),
            (("overlay", n), Content::Overlay { overlay_id, .. }) => of(crate::fx::overlay(overlay_id), n),
            ((e, "progress"), _) => self.edge(e).map(|_| (0.0, 1.0)),
            ((e, n), _) => of(crate::fx::transition(&self.edge(e)?.kind), n),
        }
    }
    /// Keyframed value at a clip-local time, if the property has keyframes.
    pub fn keyed(&self, p: &str, local: Ticks) -> Option<f64> {
        self.keyframes.get(p).filter(|k| !k.is_empty()).map(|k| eval_keys(k, local))
    }
    pub fn set_base_prop(&mut self, p: &str, v: f64) -> bool {
        match (p.split_once('.'), &mut self.content) {
            (Some(("text", n)), Content::Text { text }) => return text.num_mut(n).map(|x| *x = v).is_some(),
            (Some(("overlay", n)), Content::Overlay { params, .. }) => { params.insert(n.into(), Param::Num(v)); return true }
            _ => {}
        }
        let t = &mut self.transform;
        *match p {
            "x" => &mut t.x,
            "y" => &mut t.y,
            "scale_x" => &mut t.scale_x,
            "scale_y" => &mut t.scale_y,
            "rotation" => &mut t.rotation,
            "opacity" => &mut t.opacity,
            "crop_l" => &mut t.crop_l,
            "crop_t" => &mut t.crop_t,
            "crop_r" => &mut t.crop_r,
            "crop_b" => &mut t.crop_b,
            "volume" => &mut self.audio.volume,
            "pan" => &mut self.audio.pan,
            _ => return false,
        } = v;
        true
    }
    /// Property value at timeline time `t`, with keyframes applied (key times are clip-local).
    pub fn prop(&self, p: &str, t: Ticks) -> f64 {
        match self.keyframes.get(p) {
            Some(k) if !k.is_empty() => eval_keys(k, t - self.start),
            _ => self.base_prop(p),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub id: String,
    pub t: Ticks,
    /// user | beat | downbeat | drop | section
    pub kind: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub color: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub id: String,
    pub name: String,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    /// mp4 | mov | webm | wav | mp3 | m4a | flac
    pub container: String,
    /// h264 | h265 | av1 | vp9 | prores
    pub codec: String,
    /// software | nvenc | qsv | amf
    pub encoder: String,
    pub width: u32,
    pub height: u32,
    pub fps: Fps,
    /// "quality" uses `quality` (0-100); "bitrate" uses `bitrate_kbps`.
    pub rate_mode: String,
    pub quality: u32,
    pub bitrate_kbps: u32,
    pub preset: String,
    pub audio_kbps: u32,
    pub sample_rate: u32,
    pub range: Option<(Ticks, Ticks)>,
}
impl Default for ExportSettings {
    fn default() -> Self {
        ExportSettings { container: "mp4".into(), codec: "h264".into(), encoder: "software".into(), width: 1920, height: 1080, fps: Fps::new(30, 1), rate_mode: "quality".into(), quality: 75, bitrate_kbps: 16000, preset: "medium".into(), audio_kbps: 256, sample_rate: 48000, range: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub settings: Settings,
    #[serde(default)]
    pub media: Vec<Media>,
    /// Index 0 is the top layer. Audio tracks sit after the visual ones.
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub sequences: Vec<Sequence>,
    #[serde(default)]
    pub markers: Vec<Marker>,
    /// Beat analysis per media id.
    #[serde(default)]
    pub beats: BTreeMap<String, crate::beat::BeatAnalysis>,
    #[serde(default)]
    pub master_volume: f64,
    #[serde(default)]
    pub master_chain: Vec<AudioFx>,
    #[serde(default)]
    pub export: ExportSettings,
    /// Human-readable log of applied AI operations.
    #[serde(default)]
    pub ai_operations: Vec<AiOperation>,
    /// The lyric video request behind the "Lyrics" layers, so it can be changed and built again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lyrics: Option<Box<crate::lyrics::LyricEdit>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiOperation {
    pub at: u64,
    pub model: String,
    pub request: String,
    pub changes: Vec<String>,
}

impl Project {
    pub fn new(name: &str, settings: Settings) -> Self {
        let export = ExportSettings { width: settings.width, height: settings.height, fps: settings.fps, sample_rate: settings.sample_rate, ..Default::default() };
        Project {
            version: PROJECT_VERSION,
            id: new_id(),
            name: name.into(),
            settings,
            media: vec![],
            tracks: vec![
                Track::new(TrackKind::Text, "Text 1"),
                Track::new(TrackKind::Overlay, "Overlay 1"),
                Track::new(TrackKind::Video, "Video 2"),
                Track::new(TrackKind::Video, "Video 1"),
                Track::new(TrackKind::Audio, "Audio 1"),
                Track::new(TrackKind::Audio, "Audio 2"),
            ],
            sequences: vec![],
            markers: vec![],
            beats: Default::default(),
            master_volume: 0.0,
            master_chain: vec![],
            export,
            ai_operations: vec![],
            lyrics: None,
        }
    }
    pub fn duration(&self) -> Ticks {
        tracks_duration(&self.tracks)
    }
    pub fn media(&self, id: &str) -> Option<&Media> {
        self.media.iter().find(|m| m.id == id)
    }
    pub fn sequence(&self, id: &str) -> Option<&Sequence> {
        self.sequences.iter().find(|s| s.id == id)
    }
    pub fn find_clip(&self, id: &str) -> Option<(usize, usize)> {
        self.tracks.iter().enumerate().find_map(|(ti, t)| t.clips.iter().position(|c| c.id == id).map(|ci| (ti, ci)))
    }
    pub fn clip(&self, id: &str) -> Option<&Clip> {
        self.find_clip(id).map(|(t, c)| &self.tracks[t].clips[c])
    }
    /// A clip anywhere in the project, compound clips included.
    pub fn any_clip(&self, id: &str) -> Option<&Clip> {
        self.clip(id).or_else(|| self.sequences.iter().flat_map(|s| &s.tracks).flat_map(|t| &t.clips).find(|c| c.id == id))
    }
    /// A clip's own position, rotation and scale. Distances are in frame heights from the centre.
    fn own_placement(&self, c: &Clip, t: Ticks) -> Affine {
        let aspect = self.settings.width as f64 / self.settings.height as f64;
        let (sx, sy) = (c.prop("scale_x", t).max(1e-4), c.prop("scale_y", t).max(1e-4));
        let (s, k) = c.prop("rotation", t).to_radians().sin_cos();
        [k * sx, s * sx, -s * sy, k * sy, c.prop("x", t) * aspect, c.prop("y", t)]
    }
    /// What a clip's parents do to it at `t`.
    pub fn parent_placement(&self, c: &Clip, t: Ticks) -> Affine {
        let mut m = IDENTITY;
        let mut up = c.parent.as_ref();
        for _ in 0..64 {
            let Some(p) = up else { break };
            let Some(pc) = self.any_clip(&p.id) else { break };
            m = mul(&self.own_placement(pc, t), &mul(&p.bind, &m));
            up = pc.parent.as_ref();
        }
        m
    }
    /// Where a clip is drawn at `t`, parents included.
    pub fn placement(&self, c: &Clip, t: Ticks) -> Affine {
        mul(&self.parent_placement(c, t), &self.own_placement(c, t))
    }
    /// Let go of the parent. A clip without its own movement stays where it is seen at `t`.
    pub fn release(&self, c: &mut Clip, t: Ticks) {
        let m = self.parent_placement(c, t);
        if m != IDENTITY && !["x", "y", "scale_x", "scale_y", "rotation"].iter().any(|k| c.keyframes.get(*k).is_some_and(|l| !l.is_empty())) {
            let f = self.placement(c, t);
            let sx = f[0].hypot(f[1]);
            c.transform.x = (f[4] * self.settings.height as f64 / self.settings.width as f64).clamp(-5.0, 5.0);
            c.transform.y = f[5].clamp(-5.0, 5.0);
            c.transform.scale_x = sx.min(50.0);
            c.transform.scale_y = ((f[0] * f[3] - f[1] * f[2]) / sx.max(1e-9)).abs().min(50.0);
            c.transform.rotation = f[1].atan2(f[0]).to_degrees();
        }
        c.parent = None;
    }
    pub fn clip_mut(&mut self, id: &str) -> Option<&mut Clip> {
        self.find_clip(id).map(|(t, c)| &mut self.tracks[t].clips[c])
    }
    /// How much source material a clip's content has, or None when unlimited.
    pub fn source_duration(&self, c: &Content) -> Option<Ticks> {
        match c {
            Content::Media { media_id } => self.media(media_id).and_then(|m| (m.duration > 0).then_some(m.duration)),
            Content::Sequence { sequence_id } => self.sequence(sequence_id).map(|s| tracks_duration(&s.tracks)),
            _ => None,
        }
    }

    /// Structural check used after load and before commit. Returns every problem found.
    pub fn validate(&self) -> Vec<String> {
        let mut e = vec![];
        let s = &self.settings;
        if !(16..=8192).contains(&s.width) || !(16..=8192).contains(&s.height) {
            e.push(format!("invalid project size {}x{}", s.width, s.height));
        }
        if !(1.0..=240.0).contains(&s.fps.as_f64()) || s.fps.den == 0 {
            e.push("invalid frame rate".into());
        }
        if !(8000..=192000).contains(&s.sample_rate) {
            e.push("invalid sample rate".into());
        }
        let mut ids = std::collections::HashSet::new();
        let seqs = self.sequences.iter().map(|s| &s.tracks);
        for tr in std::iter::once(&self.tracks).chain(seqs).flatten() {
            let mut prev = 0;
            for c in &tr.clips {
                if !ids.insert(c.id.clone()) {
                    e.push(format!("duplicate clip id {}", c.id));
                }
                if c.duration <= 0 || c.start < 0 {
                    e.push(format!("clip '{}' has an invalid range", c.name));
                }
                if c.start < prev {
                    e.push(format!("clips overlap on '{}' at {:.3}s", tr.name, secs(c.start)));
                }
                prev = c.end();
                if c.parent.as_ref().is_some_and(|p| p.id == c.id || p.bind.iter().any(|v| !v.is_finite())) {
                    e.push(format!("clip '{}' has an invalid parent", c.name));
                }
                if !(c.speed.is_finite() && c.speed > 0.0) {
                    e.push(format!("clip '{}' has an invalid speed", c.name));
                }
                match &c.content {
                    Content::Media { media_id } if self.media(media_id).is_none() => e.push(format!("clip '{}' refers to unknown media", c.name)),
                    Content::Sequence { sequence_id } if self.sequence(sequence_id).is_none() => e.push(format!("clip '{}' refers to an unknown sequence", c.name)),
                    _ => {}
                }
            }
        }
        for s in &self.sequences {
            if self.sequence_contains(&s.id, &s.id, 0) {
                e.push(format!("sequence '{}' contains itself", s.name));
            }
        }
        e
    }
    fn sequence_contains(&self, seq: &str, needle: &str, depth: u32) -> bool {
        if depth > 16 {
            return true;
        }
        let Some(s) = self.sequence(seq) else { return false };
        s.tracks.iter().flat_map(|t| &t.clips).any(|c| match &c.content {
            Content::Sequence { sequence_id } => sequence_id == needle || self.sequence_contains(sequence_id, needle, depth + 1),
            _ => false,
        })
    }
}

pub fn tracks_duration(tracks: &[Track]) -> Ticks {
    tracks.iter().filter_map(|t| t.clips.last()).map(|c| c.end()).max().unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    pub at: f64,
    pub color: String,
}

/// One phase of text animation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextAnim {
    /// One of `text::ANIMS`, or none.
    pub kind: String,
    /// all | line | word | char
    pub unit: String,
    pub duration: Ticks,
    /// Share of the phase spent staggering units, 0..1.
    pub stagger: f64,
    pub amount: f64,
}
impl Default for TextAnim {
    fn default() -> Self {
        TextAnim { kind: "none".into(), unit: "all".into(), duration: from_secs(0.6), stagger: 0.6, amount: 1.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextSpec {
    pub text: String,
    pub font_latin: String,
    pub font_arabic: String,
    pub weight: u32,
    /// Pixels at a 1080-line frame.
    pub size: f64,
    /// start | center | end | left | right | justify
    pub align: String,
    /// auto | rtl | ltr
    pub direction: String,
    pub line_spacing: f64,
    pub letter_spacing: f64,
    pub word_spacing: f64,
    /// Extra tatweel inserted at joining points, per word.
    pub kashida: u32,
    /// Wrap width as a fraction of the frame width; 0 disables wrapping.
    pub wrap: f64,
    /// as_typed | arabic | western
    pub digits: String,
    pub color: String,
    /// Two or more stops replace the solid fill.
    pub gradient: Vec<Stop>,
    pub gradient_angle: f64,
    pub stroke_width: f64,
    pub stroke_color: String,
    pub shadow_x: f64,
    pub shadow_y: f64,
    pub shadow_blur: f64,
    pub shadow_color: String,
    pub shadow_opacity: f64,
    /// Above 1 the shadow falls larger, as on a wall behind the words.
    pub shadow_scale: f64,
    pub glow: f64,
    pub glow_radius: f64,
    pub glow_color: String,
    pub extrude: f64,
    pub extrude_angle: f64,
    pub extrude_color: String,
    pub box_color: String,
    pub box_opacity: f64,
    pub box_padding: f64,
    pub box_radius: f64,
    pub anim_in: TextAnim,
    pub anim_out: TextAnim,
    /// One of `text::LOOPS`, or none.
    pub anim_loop: String,
    pub loop_amount: f64,
    pub loop_speed: f64,
    /// Clip-local start time of each word; when present words light up in sync (lyrics).
    pub word_times: Vec<Ticks>,
    pub highlight_color: String,
    /// What `word_times` do: light (words wait dimmed) | appear (each word enters by itself).
    pub word_mode: String,
    /// Hand-placed look: a small fixed tilt, shift and size for each word, 0..1.
    pub scatter: f64,
    /// Letters grow towards the sides (above 0) or towards the middle (below 0), -1..1.
    pub lens: f64,
}
impl TextSpec {
    /// Words enter one by one at their own times.
    pub fn by_word(&self) -> bool {
        self.word_mode == "appear" && !self.word_times.is_empty()
    }
    pub fn num(&self, n: &str) -> Option<f64> {
        self.clone().num_mut(n).map(|x| *x)
    }
    pub fn num_mut(&mut self, n: &str) -> Option<&mut f64> {
        Some(match n {
            "in_amount" => &mut self.anim_in.amount,
            "out_amount" => &mut self.anim_out.amount,
            "loop_amount" => &mut self.loop_amount,
            "size" => &mut self.size,
            "letter_spacing" => &mut self.letter_spacing,
            "word_spacing" => &mut self.word_spacing,
            "line_spacing" => &mut self.line_spacing,
            "lens" => &mut self.lens,
            "scatter" => &mut self.scatter,
            "gradient_angle" => &mut self.gradient_angle,
            "stroke_width" => &mut self.stroke_width,
            "shadow_opacity" => &mut self.shadow_opacity,
            "shadow_blur" => &mut self.shadow_blur,
            "shadow_x" => &mut self.shadow_x,
            "shadow_y" => &mut self.shadow_y,
            "shadow_scale" => &mut self.shadow_scale,
            "glow" => &mut self.glow,
            "glow_radius" => &mut self.glow_radius,
            "extrude" => &mut self.extrude,
            "extrude_angle" => &mut self.extrude_angle,
            "box_opacity" => &mut self.box_opacity,
            "box_padding" => &mut self.box_padding,
            "box_radius" => &mut self.box_radius,
            _ => return None,
        })
    }
}
fn number(d: Option<&crate::fx::FxDef>, p: &Params, n: &str) -> f64 {
    p.get(n).and_then(Param::num).or_else(|| d?.params.iter().find(|x| x.id == n)?.default.num()).unwrap_or(0.0)
}
impl Default for TextSpec {
    fn default() -> Self {
        TextSpec {
            text: "Text".into(),
            font_latin: "Inter".into(),
            font_arabic: "Cairo".into(),
            weight: 700,
            size: 96.0,
            align: "center".into(),
            direction: "auto".into(),
            line_spacing: 1.2,
            letter_spacing: 0.0,
            word_spacing: 0.0,
            kashida: 0,
            wrap: 0.9,
            digits: "as_typed".into(),
            color: "#ffffff".into(),
            gradient: vec![],
            gradient_angle: 90.0,
            stroke_width: 0.0,
            stroke_color: "#000000".into(),
            shadow_x: 0.0,
            shadow_y: 4.0,
            shadow_blur: 12.0,
            shadow_color: "#000000".into(),
            shadow_opacity: 0.0,
            shadow_scale: 1.0,
            glow: 0.0,
            glow_radius: 24.0,
            glow_color: "#8b5cf6".into(),
            extrude: 0.0,
            extrude_angle: 45.0,
            extrude_color: "#3b1d7a".into(),
            box_color: "#000000".into(),
            box_opacity: 0.0,
            box_padding: 20.0,
            box_radius: 12.0,
            anim_in: Default::default(),
            anim_out: Default::default(),
            anim_loop: "none".into(),
            loop_amount: 1.0,
            loop_speed: 1.0,
            word_times: vec![],
            highlight_color: "#a78bfa".into(),
            word_mode: "light".into(),
            scatter: 0.0,
            lens: 0.0,
        }
    }
}
