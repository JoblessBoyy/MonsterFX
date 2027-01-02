//! Arabic / English typography. Text is normalised, split into bidi runs (UAX #9), itemised by
//! font, shaped with rustybuzz (a port of HarfBuzz) and drawn as vector outlines. Animation works
//! on shaped units: for Arabic a "character" is a group of joined letters, never a lone codepoint.
use crate::ease::Ease;
use crate::fonts::{Font, Fonts};
use crate::fx::parse_color;
use crate::model::{TextAnim, TextSpec};
use crate::time::{secs, Ticks, TPS};
use rustybuzz::{Direction, UnicodeBuffer};
use std::ops::Range;
use std::sync::Arc;
use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point, Rect, Shader, SpreadMode, Stroke, Transform};
use unicode_bidi::{BidiInfo, Level};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

pub fn is_arabic(c: char) -> bool {
    matches!(c as u32, 0x600..=0x6FF | 0x750..=0x77F | 0x870..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFC)
}
fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x300..=0x36F | 0x610..=0x61A | 0x64B..=0x65F | 0x670 | 0x6D6..=0x6DC | 0x6DF..=0x6E4 | 0x6E7..=0x6E8 | 0x6EA..=0x6ED | 0x8D3..=0x8FF)
}
fn is_arabic_letter(c: char) -> bool {
    matches!(c as u32, 0x620..=0x64A | 0x66E..=0x66F | 0x671..=0x6D3 | 0x6D5 | 0x6EE..=0x6EF | 0x6FA..=0x6FF | 0x750..=0x77F | 0x8A0..=0x8C7)
}
/// Letters that connect to the one after them.
fn joins_forward(c: char) -> bool {
    is_arabic_letter(c)
        && !matches!(c as u32, 0x621..=0x625 | 0x627 | 0x629 | 0x62F..=0x632 | 0x648 | 0x671..=0x677 | 0x688..=0x699 | 0x6C0 | 0x6C3..=0x6CB | 0x6CD | 0x6CF | 0x6D2 | 0x6D3 | 0x6D5 | 0x6EE | 0x6EF | 0x759..=0x75B | 0x76B..=0x76C | 0x771 | 0x773..=0x774 | 0x778..=0x779)
        || c == '\u{640}'
}
fn joins_back(c: char) -> bool {
    (is_arabic_letter(c) && c != '\u{621}') || c == '\u{640}'
}

/// NFC, digit style and kashida.
pub fn prepare(s: &TextSpec) -> String {
    let t: String = s.text.replace("\r\n", "\n").nfc().collect();
    let t: String = match s.digits.as_str() {
        "persian" => t.chars().map(|c| if c.is_ascii_digit() { char::from_u32(0x6f0 + (c as u32 - 48)).unwrap() } else { c }).collect(),
        "arabic" => t.chars().map(|c| if c.is_ascii_digit() { char::from_u32(0x660 + (c as u32 - 48)).unwrap() } else { c }).collect(),
        "western" => t.chars().map(|c| match c as u32 {
            x @ 0x660..=0x669 => (48 + (x - 0x660) as u8) as char,
            x @ 0x6F0..=0x6F9 => (48 + (x - 0x6F0) as u8) as char,
            _ => c,
        }).collect(),
        _ => t,
    };
    if s.kashida == 0 { t } else { t.split_inclusive(char::is_whitespace).map(|w| kashida(w, s.kashida)).collect() }
}
/// Stretch a word at its last joining point, where a calligrapher would normally extend it.
fn kashida(w: &str, n: u32) -> String {
    let c: Vec<char> = w.chars().collect();
    let mut at = None;
    for i in 0..c.len() {
        if !joins_forward(c[i]) {
            continue;
        }
        let j = (i + 1..c.len()).find(|&j| !is_mark(c[j]));
        // Never split the lam-alef ligature.
        if let Some(j) = j.filter(|&j| joins_back(c[j]) && !(c[i] == 'ل' && matches!(c[j], 'ا' | 'أ' | 'إ' | 'آ'))) {
            at = Some(j);
        }
    }
    let Some(at) = at else { return w.into() };
    c[..at].iter().copied().chain(std::iter::repeat_n('\u{640}', n as usize)).chain(c[at..].iter().copied()).collect()
}

pub struct Glyph {
    pub font: usize,
    pub id: u16,
    pub x: f32,
    pub y: f32,
    /// Byte offset of the source cluster in the prepared text.
    pub cluster: usize,
    pub advance: f32,
}
pub struct Line {
    pub range: Range<usize>,
    pub rtl: bool,
    pub width: f32,
    pub baseline: f32,
    pub x: f32,
    pub glyphs: Vec<Glyph>,
}
pub struct Layout {
    pub text: String,
    pub fonts: Vec<Arc<Font>>,
    pub lines: Vec<Line>,
    pub size: f32,
    /// Block bounds in reference pixels, centred on the origin.
    pub bounds: Rect,
    pub words: Vec<Range<usize>>,
    /// Smallest separately movable pieces: graphemes, or joined Arabic letter groups.
    pub chars: Vec<Range<usize>>,
    pub rtl: bool,
}

/// Movable units of `t` in reading order; joined Arabic letters stay together.
pub fn char_units(t: &str) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = vec![];
    let mut prev: Option<char> = None;
    for (i, g) in t.grapheme_indices(true) {
        let base = g.chars().next().unwrap();
        let r = i..i + g.len();
        if g.trim().is_empty() {
            prev = None;
            continue;
        }
        match (out.last_mut(), prev) {
            (Some(l), Some(p)) if l.end == i && joins_forward(p) && joins_back(base) => l.end = r.end,
            _ => out.push(r),
        }
        prev = g.chars().filter(|c| !is_mark(*c)).last();
    }
    out
}
fn words(t: &str) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut s = None;
    for (i, c) in t.char_indices().chain([(t.len(), ' ')]) {
        match (c.is_whitespace(), s) {
            (false, None) => s = Some(i),
            (true, Some(a)) => {
                out.push(a..i);
                s = None;
            }
            _ => {}
        }
    }
    out
}

struct Shaper<'a> {
    spec: &'a TextSpec,
    text: &'a str,
    fonts: Vec<Arc<Font>>,
    /// Font index for each byte of the text.
    pick: Vec<u8>,
}
impl Shaper<'_> {
    fn new<'a>(spec: &'a TextSpec, text: &'a str) -> Shaper<'a> {
        let reg = Fonts::global();
        let latin = reg.find(&spec.font_latin, spec.weight).or_else(|| reg.find("Inter", spec.weight)).expect("bundled font");
        let arabic = reg.find(&spec.font_arabic, spec.weight).or_else(|| reg.find("Cairo", spec.weight)).expect("bundled font");
        let mut fonts = vec![latin, arabic];
        let mut pick = vec![0u8; text.len()];
        let has = |f: &Arc<Font>, c: char| f.face().is_some_and(|x| x.glyph_index(c).is_some());
        let neutral = |c: char| !c.is_alphabetic();
        let first = text.chars().find(|c| !neutral(*c)).map_or(0, |c| is_arabic(c) as u8);
        let mut cur = first;
        for (i, c) in text.char_indices() {
            let want = if is_arabic(c) { 1 } else if neutral(c) { cur } else { 0 };
            if !neutral(c) || is_arabic(c) {
                cur = want;
            }
            let mut f = want;
            if !c.is_whitespace() && !c.is_control() && !has(&fonts[f as usize], c) {
                f = match fonts.iter().position(|x| has(x, c)) {
                    Some(p) => p as u8,
                    None => match reg.fallback(c, spec.weight) {
                        Some(x) if fonts.len() < 250 => {
                            fonts.push(x);
                            fonts.len() as u8 - 1
                        }
                        _ => f,
                    },
                };
            }
            pick[i..i + c.len_utf8()].fill(f);
        }
        Shaper { spec, text, fonts, pick }
    }
    /// Shape a range that has one bidi level. Glyphs come back in visual order from x = 0.
    fn run(&self, r: Range<usize>, rtl: bool, out: &mut Vec<Glyph>, x0: f32) -> f32 {
        let mut parts: Vec<Range<usize>> = vec![];
        for (i, _) in self.text[r.clone()].char_indices() {
            let i = r.start + i;
            match parts.last_mut() {
                Some(p) if self.pick[p.start] == self.pick[i] => p.end = i,
                _ => parts.push(i..i),
            }
        }
        let n = parts.len();
        for k in 0..n {
            parts[k].end = if k + 1 < n { parts[k + 1].start } else { r.end };
        }
        if rtl {
            parts.reverse();
        }
        let mut x = x0;
        for p in parts {
            let fi = self.pick[p.start] as usize;
            let Some(face) = self.fonts[fi].face() else { continue };
            let k = self.spec.size as f32 / face.units_per_em() as f32;
            let mut b = UnicodeBuffer::new();
            // Context keeps joining correct when a word is split between fonts.
            b.set_pre_context(&self.text[..p.start]);
            b.push_str(&self.text[p.clone()]);
            b.set_post_context(&self.text[p.end..]);
            b.guess_segment_properties();
            b.set_direction(if rtl { Direction::RightToLeft } else { Direction::LeftToRight });
            let g = rustybuzz::shape(&face, &[], b);
            let (inf, pos) = (g.glyph_infos(), g.glyph_positions());
            for j in 0..inf.len() {
                let c = p.start + inf[j].cluster as usize;
                let mut adv = pos[j].x_advance as f32 * k;
                let last_of_cluster = j + 1 == inf.len() || inf[j + 1].cluster != inf[j].cluster;
                if last_of_cluster {
                    let ch = self.text[c..].chars().next().unwrap_or(' ');
                    if ch == ' ' {
                        adv += self.spec.word_spacing as f32;
                    }
                    // Tracking would tear joined letters apart, so it only applies between units.
                    let rest = self.text[c + ch.len_utf8()..].chars().find(|c| !is_mark(*c));
                    if !(joins_forward(ch) && rest.is_some_and(joins_back)) {
                        adv += self.spec.letter_spacing as f32;
                    }
                }
                out.push(Glyph { font: fi, id: inf[j].glyph_id as u16, x: x + pos[j].x_offset as f32 * k, y: -pos[j].y_offset as f32 * k, cluster: c, advance: adv });
                x += adv;
            }
        }
        x - x0
    }
}

/// `aspect_w` is the frame width in reference pixels.
pub fn layout(spec: &TextSpec, frame_w: f32) -> Layout {
    let text = prepare(spec);
    let sh = Shaper::new(spec, &text);
    let base = match spec.direction.as_str() {
        "rtl" => Some(Level::rtl()),
        "ltr" => Some(Level::ltr()),
        _ => None,
    };
    let bidi = BidiInfo::new(&text, base);
    let max_w = if spec.wrap > 0.0 { frame_w * spec.wrap as f32 } else { f32::MAX };
    let mut lines: Vec<Line> = vec![];
    let line_h = (spec.size * spec.line_spacing) as f32;
    let mut first_rtl = None;
    for para in &bidi.paragraphs {
        let r = para.range.clone();
        let end = r.start + text[r.clone()].trim_end_matches(['\n', '\r', '\u{2029}']).len();
        let rtl = para.level.is_rtl();
        first_rtl.get_or_insert(rtl);
        // Greedy wrapping at UAX #14 opportunities. Pieces never split a joined word.
        let mut ranges = vec![];
        let (mut s, mut last, mut w) = (r.start, r.start, 0.0);
        for (b, _) in unicode_linebreak::linebreaks(&text[r.start..end]) {
            let b = (r.start + b).min(end);
            let piece = last..b;
            let vis = piece.start..piece.start + text[piece.clone()].trim_end().len();
            let mut tmp = vec![];
            let vw = if vis.is_empty() { 0.0 } else { sh.run(vis.clone(), rtl, &mut tmp, 0.0) };
            let sp = if vis.end < piece.end { sh.run(vis.end..piece.end, rtl, &mut tmp, 0.0) } else { 0.0 };
            if w + vw > max_w && last > s {
                ranges.push(s..last);
                s = last;
                w = 0.0;
            }
            w += vw + sp;
            last = b;
        }
        ranges.push(s..end);
        let count = ranges.len();
        for (li, lr) in ranges.into_iter().enumerate() {
            let vis = lr.start..lr.start + text[lr.clone()].trim_end().len();
            let mut glyphs = vec![];
            let mut width = 0.0;
            if !vis.is_empty() {
                let (levels, runs) = bidi.visual_runs(para, vis.clone());
                for run in runs {
                    let run = run.start.max(vis.start)..run.end.min(vis.end);
                    if !run.is_empty() {
                        width += sh.run(run.clone(), levels[run.start].is_rtl(), &mut glyphs, width);
                    }
                }
            }
            if spec.align == "justify" && li + 1 < count && max_w < f32::MAX {
                let gaps = glyphs.iter().filter(|g| text[g.cluster..].starts_with(' ')).count();
                if gaps > 0 {
                    let add = (max_w - width).max(0.0) / gaps as f32;
                    let mut dx = 0.0;
                    for g in &mut glyphs {
                        g.x += dx;
                        if text[g.cluster..].starts_with(' ') {
                            dx += add;
                        }
                    }
                    width += dx;
                }
            }
            let baseline = lines.len() as f32 * line_h;
            lines.push(Line { range: vis, rtl, width, baseline, x: 0.0, glyphs });
        }
    }
    let bw = lines.iter().map(|l| l.width).fold(1.0, f32::max);
    let (asc, desc) = (0.80 * spec.size as f32, 0.28 * spec.size as f32);
    let h = asc + desc + line_h * (lines.len().max(1) - 1) as f32;
    for l in &mut lines {
        let side = match spec.align.as_str() {
            "left" => 0,
            "right" => 2,
            "center" => 1,
            "end" => if l.rtl { 0 } else { 2 },
            _ => if l.rtl { 2 } else { 0 },
        };
        l.x = -bw / 2.0 + (bw - l.width) * side as f32 / 2.0;
        l.baseline += asc - h / 2.0;
        for g in &mut l.glyphs {
            g.x += l.x;
            g.y += l.baseline;
        }
    }
    let fonts = sh.fonts.clone();
    Layout { bounds: Rect::from_ltrb(-bw / 2.0, -h / 2.0, bw / 2.0, h / 2.0).unwrap(), words: words(&text), chars: char_units(&text), rtl: first_rtl.unwrap_or(false), fonts, lines, size: spec.size as f32, text }
}

struct Pen(PathBuilder, f32, f32, f32);
impl ttf_parser::OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(self.1 + x * self.3, self.2 - y * self.3)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(self.1 + x * self.3, self.2 - y * self.3)
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(self.1 + a * self.3, self.2 - b * self.3, self.1 + x * self.3, self.2 - y * self.3)
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(self.1 + a * self.3, self.2 - b * self.3, self.1 + c * self.3, self.2 - d * self.3, self.1 + x * self.3, self.2 - y * self.3)
    }
    fn close(&mut self) {
        self.0.close()
    }
}

/// An animatable piece of a layout with its outline in reference pixels.
pub struct Unit {
    pub path: Path,
    pub center: (f32, f32),
    pub word: usize,
    /// Read from right to left.
    pub rtl: bool,
    /// Font and baseline of the first letter, for drawing another in its place.
    first: (usize, f32),
    upper: bool,
}
pub fn units(l: &Layout, unit: &str) -> Vec<Unit> {
    let ranges: Vec<Range<usize>> = match unit {
        "char" => l.chars.clone(),
        "word" => l.words.clone(),
        "line" => l.lines.iter().map(|x| x.range.clone()).filter(|r| !r.is_empty()).collect(),
        _ => vec![0..l.text.len()],
    };
    let faces: Vec<_> = l.fonts.iter().map(|f| f.face()).collect();
    let mut pens: Vec<PathBuilder> = ranges.iter().map(|_| PathBuilder::new()).collect();
    let mut first: Vec<Option<(usize, f32)>> = vec![None; ranges.len()];
    for g in l.lines.iter().flat_map(|l| &l.glyphs) {
        let i = ranges.partition_point(|r| r.end <= g.cluster);
        if i >= ranges.len() || g.cluster < ranges[i].start {
            continue;
        }
        if let Some(f) = &faces[g.font] {
            first[i].get_or_insert((g.font, g.y));
            let mut p = Pen(std::mem::take(&mut pens[i]), g.x, g.y, l.size / f.units_per_em() as f32);
            f.outline_glyph(ttf_parser::GlyphId(g.id), &mut p);
            pens[i] = p.0;
        }
    }
    pens.into_iter()
        .zip(ranges)
        .zip(first)
        .filter_map(|((p, r), first)| {
            let path = p.finish()?;
            let b = path.bounds();
            Some(Unit { center: ((b.left() + b.right()) / 2.0, (b.top() + b.bottom()) / 2.0), word: l.words.partition_point(|w| w.end <= r.start), first: first?, upper: !l.text[r.clone()].chars().any(char::is_lowercase), rtl: l.text[r].chars().find(|c| c.is_alphabetic()).map_or(l.rtl, is_arabic), path })
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
struct Pose {
    dx: f32,
    dy: f32,
    sx: f32,
    sy: f32,
    rot: f32,
    /// Lean, as the sideways shift for one unit of height.
    skew: f32,
    alpha: f32,
    /// Red and cyan copies to the sides.
    split: f32,
    /// How much of the shape is written, in reading direction.
    drawn: f32,
    /// Softness along x and y.
    bx: f32,
    by: f32,
    /// Size of the rips along the edges.
    tear: f32,
    /// Grow from the foot of the letter, not from its middle.
    foot: bool,
    /// Show another letter.
    swap: u32,
}
const REST: Pose = Pose { dx: 0.0, dy: 0.0, sx: 1.0, sy: 1.0, rot: 0.0, skew: 0.0, alpha: 1.0, split: 0.0, drawn: 1.0, bx: 0.0, by: 0.0, tear: 0.0, foot: false, swap: 0 };
impl Pose {
    fn and(self, q: Pose) -> Pose {
        Pose { dx: self.dx + q.dx, dy: self.dy + q.dy, sx: self.sx * q.sx, sy: self.sy * q.sy, rot: self.rot + q.rot, skew: self.skew + q.skew, alpha: self.alpha * q.alpha, split: self.split.max(q.split), drawn: self.drawn.min(q.drawn), bx: self.bx.max(q.bx), by: self.by.max(q.by), tear: self.tear.max(q.tear), foot: self.foot || q.foot, swap: self.swap.max(q.swap) }
    }
}

/// Entrances; played backwards they are exits.
pub const ANIMS: &[&str] = &["fade", "blur", "evaporate", "foggy", "rise", "slide_up", "slide_down", "slide_side", "swoop", "grow", "pop", "drop", "zoom", "slam", "turn", "spin", "tracking", "isolate", "write", "wipe", "typewriter", "decode", "exposure", "glitch", "tear", "explode"];
/// Movements that go on while the title is on screen.
pub const LOOPS: &[&str] = &["pulse", "wave", "float", "sway", "drift", "shake", "flicker", "exposure", "torn"];

fn rnd(i: usize, s: u32) -> f32 {
    let x = crate::media::fnv(&[(i as u32).to_le_bytes(), s.to_le_bytes()].concat());
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// Comes to rest with one small swing past the end.
fn settle(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(4) * (x * 7.5).cos()
}
/// Where one letter, word or line is on its way in. `x`: 0 = hidden, 1 = at rest. `mid`: centre of the block.
#[allow(clippy::too_many_arguments)]
fn pose(a: &TextAnim, x: f32, i: usize, n: usize, u: &Unit, mid: f32, size: f32, rtl: bool, t: f64) -> Pose {
    if x >= 1.0 {
        return REST;
    }
    let amt = a.amount as f32;
    let left = 1.0 - x;
    let e = Ease::EaseOut.apply(x as f64) as f32;
    let far = 1.0 - e;
    let snap = left.powi(4);
    let fade = (x * 2.0).min(1.0);
    let soft = x * x * (3.0 - 2.0 * x);
    let lead = if rtl { 1.0 } else { -1.0 };
    let on = if x > 0.0 { 1.0 } else { 0.0 };
    let clock = |fps: f64| (t * fps) as u32;
    match a.kind.as_str() {
        "fade" => Pose { alpha: soft, bx: size * 0.06 * left * amt, by: size * 0.06 * left * amt, ..REST },
        "blur" => Pose { alpha: x, bx: size * 0.4 * left * amt, by: size * 0.4 * left * amt, sx: 1.0 + 0.08 * far, sy: 1.0 + 0.08 * far, ..REST },
        // Letters condense out of the air, each at its own moment.
        "evaporate" => Pose { alpha: soft, bx: size * 0.5 * left * amt, by: size * 0.5 * left * amt, dy: -size * 0.28 * left * left * amt, sx: 1.0 + 0.2 * left, sy: 1.0 + 0.2 * left, ..REST },
        "foggy" => Pose { alpha: (x * 1.6).min(1.0), bx: size * 3.0 * left * left * amt, dx: lead * size * 0.9 * left * left * amt, ..REST },
        "rise" => Pose { dy: size * 3.2 * snap * amt, by: size * 1.3 * snap * amt, alpha: (x * 5.0).min(1.0), ..REST },
        "slide_up" => Pose { dy: (1.0 - settle(x)) * size * amt, by: size * 0.5 * snap * amt, alpha: fade, ..REST },
        "slide_down" => Pose { dy: -(1.0 - settle(x)) * size * amt, by: size * 0.5 * snap * amt, alpha: fade, ..REST },
        // Enters from the side reading starts on.
        "slide_side" => Pose { dx: (1.0 - settle(x)) * size * 1.5 * amt * lead, bx: size * 0.8 * snap * amt, skew: 0.35 * snap * lead * amt, alpha: fade, ..REST },
        // Small letters climb a curve onto the line.
        "swoop" => { let s = 0.18 + 0.82 * e; Pose { dy: size * 0.8 * far * amt, dx: -lead * size * 0.25 * far * amt, sx: s, sy: s, rot: -lead * 38.0 * far * amt, alpha: (x * 5.0).min(1.0), ..REST } }
        "grow" => { let s = (1.0 - (1.0 - x).powi(3) * (x * 6.0).cos()).max(0.02); Pose { sx: s, sy: s, alpha: on, foot: true, ..REST } }
        "pop" => {
            let (s, w) = (Ease::Back.apply(x as f64).max(0.01) as f32, (x * 9.4).sin() * left * left * amt);
            Pose { sx: s * (1.0 + 0.3 * w), sy: s * (1.0 - 0.3 * w), rot: 9.0 * w * if i % 2 == 0 { 1.0 } else { -1.0 }, alpha: (x * 4.0).min(1.0), ..REST }
        }
        "drop" => {
            let y = (1.0 - Ease::Bounce.apply(x as f64)) as f32;
            // Flattened for a moment where it hits the line.
            let hit = (1.0 - (x - 0.37).abs() * 9.0).max(0.0) * 0.28 * amt;
            Pose { dy: -y * size * 2.5 * amt, by: if x < 0.36 { size * 0.5 * x * 2.7 } else { 0.0 }, sx: 1.0 + hit, sy: 1.0 - hit, foot: hit > 0.0, alpha: (x * 5.0).min(1.0), ..REST }
        }
        "zoom" => { let s = 1.0 + far * 2.0 * amt; Pose { sx: s, sy: s, bx: size * 0.16 * far * amt, by: size * 0.16 * far * amt, alpha: x, ..REST } }
        // Thrown at the screen from close by; shakes where it lands.
        "slam" => {
            let (s, land) = (1.0 + left.powi(5) * 6.0 * amt, if x > 0.3 { left * left } else { 0.0 });
            let j = |k: u32| (rnd(i, clock(30.0) + k) - 0.5) * size * 0.3 * land * amt;
            Pose { sx: s, sy: s, rot: -16.0 * snap * amt + (rnd(i, clock(30.0) + 9) - 0.5) * 10.0 * land * amt, dx: j(1), dy: j(2), bx: size * 0.5 * snap, by: size * 0.5 * snap, split: size * 0.12 * land * amt, tear: size * 0.25 * land * amt, alpha: (x * 6.0).min(1.0), ..REST }
        }
        // Turns over like a sign, showing its back once.
        "turn" => {
            let r = (200.0 * (1.0 - settle(x)) * amt).to_radians();
            let c = r.cos();
            Pose { sy: if c.abs() < 0.03 { 0.03 } else { c }, sx: 1.0 - 0.12 * r.sin().abs(), skew: 0.3 * r.sin(), by: size * 0.1 * snap, alpha: (x * 5.0).min(1.0), ..REST }
        }
        "spin" => { let s = settle(x).max(0.01); Pose { rot: (1.0 - settle(x)) * -160.0 * amt, sx: s, sy: s, bx: size * 0.2 * snap, by: size * 0.2 * snap, alpha: fade, ..REST } }
        // Spread letters draw together.
        "tracking" => Pose { dx: (u.center.0 - mid) * 0.8 * far * amt, bx: size * 0.18 * far * amt, alpha: soft, ..REST },
        // One letter is there before all others, and stays after them.
        "isolate" => if i == n / 2 { Pose { alpha: (x * 8.0).min(1.0), ..REST } } else { let y = ((x - 0.45) / 0.55).max(0.0); Pose { alpha: y, bx: size * 0.1 * (1.0 - y) * amt, ..REST } },
        "wipe" => REST,
        "write" => Pose { drawn: x, alpha: on, ..REST },
        "typewriter" => { let s = 1.0 + 0.22 * left * amt; Pose { sx: s, sy: s, alpha: on, foot: true, ..REST } }
        "decode" => Pose { swap: if x < 0.85 { clock(14.0) * 2 + 1 } else { 0 }, alpha: on * (0.2 + 0.8 * x), ..REST },
        "exposure" => { let f = rnd(i, clock(15.0)); Pose { alpha: on * (x * x + (1.0 - x * x) * if f > 0.45 { f } else { 0.06 }), bx: size * 0.05 * left, by: size * 0.05 * left, ..REST } }
        "explode" => {
            // A burst, then a slow drift.
            let k = left.powf(0.4) * amt;
            let s = |q: u32| (rnd(i, q) - 0.5) * 2.0;
            Pose { dx: (u.center.0 - mid) * 0.5 * k + s(1) * size * 1.5 * k, dy: u.center.1 * 0.5 * k + s(2) * size * 2.0 * k, rot: s(3) * 260.0 * k, sx: 1.0 - 0.25 * k.min(1.0), sy: 1.0 - 0.25 * k.min(1.0), bx: size * 0.6 * (-left * 16.0).exp(), by: size * 0.6 * (-left * 16.0).exp(), alpha: (x * 1.5).min(1.0), ..REST }
        }
        "glitch" => {
            let f = clock(24.0);
            let jump = if rnd(i, f + 31) > 0.5 { 1.0 } else { 0.25 };
            Pose { dx: (rnd(i, f) - 0.5) * size * 0.8 * far * amt * jump, split: (rnd(i, f + 77) * 0.12 + 0.03) * size * amt, tear: size * 0.5 * left * jump * amt, sy: 1.0 + (rnd(i, f + 5) - 0.5) * 0.7 * far * amt, alpha: if rnd(i, f + 9) < x + 0.15 { 1.0 } else { 0.0 }, ..REST }
        }
        // Smeared, then ripped along the edges until it holds.
        "tear" => Pose { by: size * 1.6 * snap * amt, tear: size * 0.6 * left * amt, split: size * 0.1 * left * amt, sy: 1.0 + 0.5 * snap * amt, rot: -5.0 * snap * amt, alpha: (x * 7.0).min(1.0), ..REST },
        _ => REST,
    }
}
/// Place in the queue: some animations take the letters in no order.
fn turn_of(kind: &str, i: usize, n: usize) -> usize {
    if !["evaporate", "exposure", "explode"].contains(&kind) || n < 3 {
        return i;
    }
    let me = rnd(i, 500);
    (0..n).filter(|&j| rnd(j, 500) < me).count()
}
fn stagger(a: &TextAnim, p: f64, i: usize, n: usize) -> f32 {
    let s = a.stagger.clamp(0.0, 0.95) * if n > 1 { i as f64 / (n - 1) as f64 } else { 0.0 };
    let w = 1.0 - a.stagger.clamp(0.0, 0.95) * if n > 1 { 1.0 } else { 0.0 };
    ((p - s) / w).clamp(0.0, 1.0) as f32
}

fn color(s: &str, a: f32) -> Color {
    let c = parse_color(s).unwrap_or([1.0; 3]);
    Color::from_rgba(c[0], c[1], c[2], a.clamp(0.0, 1.0)).unwrap_or(Color::WHITE)
}
fn solid<'a>(c: Color) -> Paint<'a> {
    Paint { shader: Shader::SolidColor(c), anti_alias: true, ..Default::default() }
}

/// A random letter of the same script where `u` stands.
fn other(l: &Layout, u: &Unit, seed: u32) -> Option<Path> {
    let set: Vec<char> = if u.rtl { "ابتجدرسصطعفقكلمنهوي" } else if u.upper { "ABCDEFGHKLMNOPRSTUVXYZ0123456789#%&" } else { "abcdefghknopqrstuvxyz0123456789" }.chars().collect();
    let f = l.fonts.get(u.first.0)?.face()?;
    let g = f.glyph_index(set[(rnd(u.center.0 as i32 as usize, seed) * set.len() as f32) as usize % set.len()])?;
    let mut p = Pen(PathBuilder::new(), 0.0, u.first.1, l.size / f.units_per_em() as f32);
    f.outline_glyph(g, &mut p);
    let p = p.0.finish()?;
    let b = p.bounds();
    p.transform(Transform::from_translate(u.center.0 - (b.left() + b.right()) / 2.0, 0.0))
}
/// Letters grow with their distance from the middle (or shrink, below 0).
fn lens(p: &Path, half: f32, k: f32) -> Option<Path> {
    use tiny_skia::PathSegment as S;
    let m = |q: Point| { let x = (q.x / half).clamp(-1.5, 1.5); let z = if k >= 0.0 { 1.0 + k * x * x } else { 1.0 - k * (1.0 - x * x).max(0.0) }; Point::from_xy(q.x * (1.0 + 0.12 * k * x * x), q.y * z) };
    let mut b = PathBuilder::new();
    for s in p.segments() {
        match s {
            S::MoveTo(a) => { let a = m(a); b.move_to(a.x, a.y) }
            S::LineTo(a) => { let a = m(a); b.line_to(a.x, a.y) }
            S::QuadTo(a, c) => { let (a, c) = (m(a), m(c)); b.quad_to(a.x, a.y, c.x, c.y) }
            S::CubicTo(a, c, d) => { let (a, c, d) = (m(a), m(c), m(d)); b.cubic_to(a.x, a.y, c.x, c.y, d.x, d.y) }
            S::Close => b.close(),
        }
    }
    b.finish()
}
/// Rip the picture of a letter: rows and columns jump sideways by uneven steps.
fn rip(pm: &mut Pixmap, amount: f32, px: f32, seed: u32) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let src = pm.data().to_vec();
    // Coarse steps with fine teeth on top, like torn paper.
    let line = |n: usize, s: u32| -> Vec<f32> {
        (0..n).map(|i| {
            let at = |q: f32, k: u32| { let v = i as f32 / (q * px).max(1.0); let (a, f) = (v.floor(), v.fract()); let (r, z) = (rnd(a as usize, s + k), rnd(a as usize + 1, s + k)); r + (z - r) * f * f };
            let c = at(34.0, 0) - 0.5;
            (c * c.abs() * 2.2 + (at(9.0, 50) - 0.5) * 0.45 + (at(3.0, 90) - 0.5) * 0.2) * amount
        }).collect()
    };
    let (dx, dy) = (line(h, seed), line(w, seed + 400));
    for (y, row) in pm.data_mut().chunks_mut(w * 4).enumerate() {
        for (x, p) in row.chunks_mut(4).enumerate() {
            let (sx, sy) = (x as f32 + dx[y], y as f32 + dy[x] * 0.7);
            if sx < 0.0 || sy < 0.0 || sx >= w as f32 || sy >= h as f32 { p.fill(0) } else { let o = (sy as usize * w + sx as usize) * 4; p.copy_from_slice(&src[o..o + 4]) }
        }
    }
}

/// Key that only changes when the drawn result does, so still titles are drawn once.
/// `prog`: keyframed progress of the entrance and the exit.
pub fn state_key(s: &TextSpec, local: Ticks, dur: Ticks, prog: (Option<f64>, Option<f64>)) -> u64 {
    let moving = (s.anim_in.kind != "none" && prog.0.map_or(local < s.anim_in.duration, |p| p < 1.0)) || (s.anim_out.kind != "none" && prog.1.map_or(local > dur - s.anim_out.duration, |p| p > 0.0)) || s.anim_loop != "none" || !s.word_times.is_empty();
    if moving { local as u64 } else { u64::MAX }
}

/// Draw text centred in a `w`x`h` transparent premultiplied pixmap.
pub fn render(spec: &TextSpec, l: &Layout, local: Ticks, dur: Ticks, prog: (Option<f64>, Option<f64>), w: u32, h: u32) -> Pixmap {
    let mut pm = Pixmap::new(w.max(1), h.max(1)).unwrap();
    let k = w.min(h) as f32 / 1080.0;
    let base = Transform::from_translate(w as f32 / 2.0, h as f32 / 2.0).pre_scale(k, k);
    let t = secs(local);
    let (ai, ao) = (&spec.anim_in, &spec.anim_out);
    let pin = if ai.kind == "none" { 1.0 } else { prog.0.unwrap_or(local as f64 / ai.duration.max(1) as f64) };
    let pout = if ao.kind == "none" { 1.0 } else { prog.1.map_or((dur - local) as f64 / ao.duration.max(1) as f64, |p| 1.0 - p) };
    let rank = |u: &str| ["all", "line", "word", "char"].iter().position(|x| *x == u).unwrap_or(0);
    fn whole(a: &TextAnim) -> &str {
        match a.kind.as_str() {
            "none" | "wipe" => "all",
            // These are about single letters, whatever was chosen.
            "decode" | "isolate" => "char",
            _ => &a.unit,
        }
    }
    let mut unit = ["all", "line", "word", "char"][rank(whole(ai)).max(rank(whole(ao)))];
    if (!spec.word_times.is_empty() || spec.anim_loop == "wave") && rank(unit) < 2 {
        unit = "word";
    }
    if ["drift", "exposure"].contains(&spec.anim_loop.as_str()) {
        unit = "char";
    }
    let mut us = units(l, unit);
    let mid = (l.bounds.left() + l.bounds.right()) / 2.0;
    let n = us.len();
    let size = spec.size as f32;
    let appear = spec.word_mode == "appear" && !spec.word_times.is_empty();
    // Position of each unit inside its word, so letters of an arriving word follow each other.
    let in_word: Vec<(usize, usize)> = us.iter().enumerate().map(|(i, u)| (us[..i].iter().rev().take_while(|v| v.word == u.word).count(), us.iter().filter(|v| v.word == u.word).count())).collect();
    let poses: Vec<Pose> = us
        .iter()
        .enumerate()
        .map(|(i, u)| {
            let word_at = spec.word_times.get(u.word).copied();
            // Keyframed: the whole way from 0 to 1 is shared out between the words.
            let word_x = word_at.filter(|_| appear).map(|wt| prog.0.filter(|_| ai.kind != "none").map_or((local - wt) as f64 / ai.duration.max(1) as f64, |p| p * spec.word_times.len() as f64 - u.word as f64 - 1e-9));
            let mut p = match word_x {
                Some(x) if x < 0.0 => Pose { alpha: 0.0, ..REST },
                Some(x) if ai.kind != "none" && x < 1.0 - 1e-6 => {
                    let (k, m) = in_word[i];
                    let x = stagger(ai, x, turn_of(&ai.kind, k, m), m);
                    match ai.kind.as_str() {
                        // These act on the whole block otherwise; here the word does it by itself.
                        "wipe" => Pose { drawn: x, ..REST },
                        "isolate" => pose(ai, x, k, m, u, u.center.0, size, l.rtl, t),
                        _ => pose(ai, x, i, n, u, mid, size, l.rtl, t),
                    }
                }
                None if pin < 1.0 => pose(ai, stagger(ai, pin, turn_of(&ai.kind, i, n), n), i, n, u, mid, size, l.rtl, t),
                _ => REST,
            };
            if pout < 1.0 {
                p = p.and(pose(ao, stagger(ao, pout, turn_of(&ao.kind, n - 1 - i, n), n), i, n, u, mid, size, l.rtl, t));
            }
            let (amt, sp) = (spec.loop_amount as f32, spec.loop_speed);
            let ph = (t * sp * std::f64::consts::TAU) as f32;
            match spec.anim_loop.as_str() {
                "pulse" => { let s = 1.0 + 0.06 * amt * ph.sin(); p.sx *= s; p.sy *= s }
                "wave" => p.dy += size * 0.16 * amt * (ph + i as f32 * 0.7).sin(),
                "float" => p.dy += size * 0.1 * amt * (ph * 0.5).sin(),
                "shake" => {
                    let f = (t * 24.0 * sp) as u32;
                    p.dx += (rnd(i, f) - 0.5) * size * 0.08 * amt;
                    p.dy += (rnd(i, f + 5) - 0.5) * size * 0.08 * amt;
                }
                "sway" => p.rot += 4.0 * amt * (ph * 0.5 + i as f32 * 0.6).sin(),
                // Letters slowly part for as long as the title is there.
                "drift" => p.dx += (u.center.0 - mid) * 0.07 * amt * (t * sp) as f32,
                // Single letters dim and recover, as if the light were failing.
                "exposure" => {
                    let v = t * 7.0 * sp;
                    let (a, b, f) = (rnd(i, v as u32 + 800), rnd(i, v as u32 + 801), v.fract() as f32);
                    p.alpha *= 1.0 - (0.75 * amt).min(1.0) * ((a + (b - a) * f - 0.45) * 1.8).clamp(0.0, 1.0);
                }
                "torn" => {
                    p.tear = p.tear.max(size * 0.14 * amt);
                    p.split = p.split.max(size * 0.03 * amt);
                }
                "flicker" => p.alpha *= 1.0 - 0.6 * amt.min(1.6) * if rnd(0, (t * 18.0 * sp) as u32) > 0.72 { 1.0 } else { 0.0 },
                _ => {}
            }
            if let Some(wt) = word_at.filter(|_| !appear) {
                let d = secs(local - wt);
                if d < 0.0 {
                    p.alpha *= 0.45;
                } else {
                    let s = 1.0 + 0.12 * (-d * 9.0).exp() as f32;
                    p.sx *= s;
                    p.sy *= s;
                }
            }
            p
        })
        .collect();
    for (u, p) in us.iter_mut().zip(&poses).filter(|(_, p)| p.swap > 0 && p.alpha > 0.0) {
        if let Some(q) = other(l, u, p.swap) { u.path = q }
    }
    if spec.lens != 0.0 {
        for u in &mut us {
            if let Some(q) = lens(&u.path, l.bounds.width() / 2.0 + 1.0, spec.lens as f32) { u.path = q }
        }
    }
    let us = us;
    let loose: Vec<Transform> = if spec.scatter <= 0.0 { vec![] } else {
        let k = spec.scatter.min(1.0) as f32;
        units(l, "word").iter().map(|u| {
            let r = |s: u32| (rnd(u.word, s + 40) - 0.5) * 2.0 * k;
            let (c, z) = (u.center, 1.0 + r(3) * 0.14);
            Transform::from_translate(c.0 + r(1) * size * 0.07, c.1 + r(2) * size * 0.09).pre_rotate(r(0) * 7.0).pre_scale(z, z).pre_translate(-c.0, -c.1)
        }).collect()
    };
    let place = |i: usize| {
        let (p, c) = (poses[i], us[i].center);
        let base = loose.get(us[i].word).map_or(base, |t| base.pre_concat(*t));
        let c = if p.foot { (if us[i].rtl { us[i].path.bounds().right() } else { us[i].path.bounds().left() }, us[i].path.bounds().bottom()) } else { c };
        base.pre_translate(c.0 + p.dx, c.1 + p.dy).pre_rotate(p.rot).pre_concat(Transform::from_row(p.sx, 0.0, p.skew * p.sx, p.sy, 0.0, 0.0)).pre_translate(-c.0, -c.1)
    };
    let stroke = Stroke { width: spec.stroke_width as f32 * 2.0, line_join: tiny_skia::LineJoin::Round, line_cap: tiny_skia::LineCap::Round, ..Default::default() };
    let b = l.bounds;
    // Shows only the part already written. The edge leans like a pen stroke.
    let pen = |i: usize, tr: Transform, w: u32, h: u32| -> Option<Mask> {
        let d = poses[i].drawn;
        if d >= 1.0 || poses[i].alpha <= 0.0 {
            return None;
        }
        let (b, pad) = (us[i].path.bounds(), spec.stroke_width as f32 + spec.glow_radius as f32 * spec.glow.min(1.0) as f32 + 2.0);
        let (lo, hi) = (b.left() - pad, b.right() + pad);
        let lean = b.height() * 0.25;
        let e = (hi - lo + lean * 2.0) * d - lean;
        let mut p = PathBuilder::new();
        let (t, u) = (b.top() - pad, b.bottom() + pad);
        let at = |x: f32| if us[i].rtl { hi - x } else { lo + x };
        p.move_to(at(-pad), t);
        p.line_to(at(e + lean), t);
        p.line_to(at(e - lean), u);
        p.line_to(at(-pad), u);
        p.close();
        let mut m = Mask::new(w, h)?;
        m.fill_path(&p.finish()?, FillRule::Winding, true, tr);
        Some(m)
    };

    if spec.box_opacity > 0.0 {
        let p = spec.box_padding as f32;
        let a = poses.iter().map(|p| p.alpha).fold(0.0, f32::max);
        if let Some(path) = round_rect(b.left() - p, b.top() - p, b.right() + p, b.bottom() + p, spec.box_radius as f32) {
            pm.fill_path(&path, &solid(color(&spec.box_color, spec.box_opacity as f32 * a)), FillRule::Winding, base, None);
        }
    }
    // Soft passes are drawn at half size: they are blurred anyway.
    let mut soft = |col: &str, op: f32, blur: f32, dx: f32, dy: f32, z: f32, times: u32| {
        let (sw, sh) = ((w / 2).max(1), (h / 2).max(1));
        let mut s = Pixmap::new(sw, sh).unwrap();
        for i in 0..n {
            if poses[i].alpha > 0.0 {
                let (hx, hy) = (w as f32 / 2.0, h as f32 / 2.0);
                let tr = place(i).post_translate(-hx, -hy).post_scale(z, z).post_translate(hx + dx * k, hy + dy * k).post_scale(0.5, 0.5);
                // A letter that is still soft throws less light.
                let haze = 1.0 / (1.0 + (poses[i].bx + poses[i].by) / size * 3.0);
                let c = solid(color(col, poses[i].alpha * haze));
                let m = pen(i, tr, sw, sh);
                s.fill_path(&us[i].path, &c, FillRule::Winding, tr, m.as_ref());
                if spec.stroke_width > 0.0 {
                    s.stroke_path(&us[i].path, &c, &stroke, tr, m.as_ref());
                }
            }
        }
        let r = (blur * k / 2.0 * 0.6).round() as usize;
        box_blur(&mut s, r, r);
        for j in 0..times {
            let paint = PixmapPaint { opacity: (op - j as f32).clamp(0.0, 1.0), quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
            pm.draw_pixmap(0, 0, s.as_ref(), &paint, Transform::from_scale(w as f32 / sw as f32, h as f32 / sh as f32), None);
        }
    };
    if spec.shadow_opacity > 0.0 {
        soft(&spec.shadow_color, spec.shadow_opacity as f32, spec.shadow_blur as f32, spec.shadow_x as f32, spec.shadow_y as f32, spec.shadow_scale as f32, 1);
    }
    if spec.glow > 0.0 {
        let g = spec.glow as f32;
        soft(&spec.glow_color, g, spec.glow_radius as f32 * 2.0, 0.0, 0.0, 1.0, (g.ceil() as u32).clamp(1, 4));
        soft(&spec.glow_color, g, spec.glow_radius as f32 * 0.6, 0.0, 0.0, 1.0, 1);
    }
    let grad = |alpha: f32| -> Option<Shader> {
        if spec.gradient.len() < 2 {
            return None;
        }
        let a = (spec.gradient_angle as f32).to_radians();
        let (dx, dy) = (a.cos(), a.sin());
        let r = (b.width() / 2.0 * dx).abs() + (b.height() / 2.0 * dy).abs();
        let mut st: Vec<_> = spec.gradient.iter().collect();
        st.sort_by(|a, b| a.at.total_cmp(&b.at));
        let stops = st.iter().map(|s| GradientStop::new(s.at as f32, color(&s.color, alpha))).collect();
        LinearGradient::new(Point::from_xy(-dx * r, -dy * r), Point::from_xy(dx * r, dy * r), stops, SpreadMode::Pad, Transform::identity())
    };
    // Depth, outline and fill of some letters. `last` moves them onto a smaller picture.
    let body = |pm: &mut Pixmap, which: &[usize], last: Transform, whole_picture: bool| {
        // A letter on its own picture is drawn solid and faded as a whole, so nothing shows through.
        let alpha = |i: usize| if whole_picture { 1.0 } else { poses[i].alpha };
        let (w, h) = (pm.width(), pm.height());
    if spec.extrude > 0.0 {
        let d = spec.extrude as f32;
        let (sx, sy) = ((spec.extrude_angle as f32).to_radians().cos(), (spec.extrude_angle as f32).to_radians().sin());
        let steps = ((d * k).ceil() as i32).clamp(1, 200);
        let c = parse_color(&spec.extrude_color).unwrap_or([0.2; 3]);
        for s in (1..=steps).rev() {
            let f = s as f32 / steps as f32;
            let sh = 1.0 - 0.55 * f; // darker towards the back
            for &i in which {
                let col = Color::from_rgba(c[0] * sh, c[1] * sh, c[2] * sh, alpha(i).clamp(0.0, 1.0)).unwrap();
                let tr = place(i).post_translate(sx * d * f * k, sy * d * f * k).post_concat(last);
                let m = pen(i, tr, w, h);
                if spec.stroke_width > 0.0 {
                    pm.stroke_path(&us[i].path, &solid(col), &stroke, tr, m.as_ref());
                }
                pm.fill_path(&us[i].path, &solid(col), FillRule::Winding, tr, m.as_ref());
            }
        }
    }
    if spec.stroke_width > 0.0 {
        for &i in which {
            if alpha(i) > 0.0 {
                pm.stroke_path(&us[i].path, &solid(color(&spec.stroke_color, alpha(i))), &stroke, place(i).post_concat(last), pen(i, place(i).post_concat(last), w, h).as_ref());
            }
        }
    }
    for &i in which {
        let p = Pose { alpha: alpha(i), ..poses[i] };
        if p.alpha <= 0.0 {
            continue;
        }
        if p.split > 0.0 {
            for (c, s) in [("#ff0044", -1.0), ("#00e5ff", 1.0)] {
                pm.fill_path(&us[i].path, &solid(color(c, p.alpha * 0.7)), FillRule::Winding, place(i).post_translate(p.split * s * k, 0.0).post_concat(last), None);
            }
        }
        let lit = spec.word_times.get(us[i].word).is_some_and(|&wt| local >= wt && spec.word_times.get(us[i].word + 1).is_none_or(|&nx| local < nx));
        let paint = if lit {
            solid(color(&spec.highlight_color, p.alpha))
        } else {
            match grad(p.alpha) {
                Some(shader) => Paint { shader, anti_alias: true, ..Default::default() },
                None => solid(color(&spec.color, p.alpha)),
            }
        };
        pm.fill_path(&us[i].path, &paint, FillRule::Winding, place(i).post_concat(last), pen(i, place(i).post_concat(last), w, h).as_ref());
    }
    };
    let special = |i: &usize| poses[*i].bx.max(poses[*i].by) * k >= 0.6 || poses[*i].tear * k >= 0.6 || (poses[*i].alpha < 1.0 && (spec.extrude > 0.0 || spec.stroke_width > 0.0));
    let (odd, plain): (Vec<usize>, Vec<usize>) = (0..n).filter(|&i| poses[i].alpha > 0.0).partition(special);
    body(&mut pm, &plain, Transform::identity(), false);
    for i in odd {
        let p = poses[i];
        let (rx, ry) = (p.bx * k * 0.5, p.by * k * 0.5);
        // Very soft letters are drawn small: nobody can see the difference, and it is much faster.
        let (qx, qy) = ((rx / 4.0).max(1.0), (ry / 4.0).max(1.0));
        let z = p.sx.abs().max(p.sy.abs()).max(1.0);
        let pad = (spec.stroke_width as f32 + spec.extrude as f32 + p.split + p.tear) * k * z + 3.0;
        let Some(b) = us[i].path.bounds().transform(place(i)) else { continue };
        let (ex, ey) = (pad + rx * 3.0, pad + ry * 3.0);
        let (x0, y0) = ((b.left() - ex).max(-ex).floor(), (b.top() - ey).max(-ey).floor());
        let (x1, y1) = ((b.right() + ex).min(w as f32 + ex).ceil(), (b.bottom() + ey).min(h as f32 + ey).ceil());
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let Some(mut s) = Pixmap::new(((x1 - x0) / qx).ceil() as u32, ((y1 - y0) / qy).ceil() as u32) else { continue };
        body(&mut s, &[i], Transform::from_translate(-x0, -y0).post_scale(1.0 / qx, 1.0 / qy), true);
        if p.tear > 0.0 {
            rip(&mut s, p.tear * k, k, (i as u32) * 7 + (t * 10.0) as u32 * 1000);
        }
        box_blur(&mut s, (rx / qx).round() as usize, (ry / qy).round() as usize);
        pm.draw_pixmap(0, 0, s.as_ref(), &PixmapPaint { opacity: p.alpha.clamp(0.0, 1.0), quality: if qx * qy > 1.0 { tiny_skia::FilterQuality::Bilinear } else { tiny_skia::FilterQuality::Nearest }, ..Default::default() }, Transform::from_row(qx, 0.0, 0.0, qy, x0, y0), None);
    }
    for (a, p) in [(ai, if appear { 1.0 } else { pin }), (ao, pout)] {
        if p >= 1.0 {
            continue;
        }
        let p = p.clamp(0.0, 1.0) as f32;
        if a.kind == "wipe" {
            wipe(&mut pm, base, b, p, l.rtl);
        }
    }
    pm
}

/// Reveal in reading direction with a soft edge.
fn wipe(pm: &mut Pixmap, base: Transform, b: Rect, p: f32, rtl: bool) {
    let (x0, x1) = (base.tx + (b.left() - 20.0) * base.sx, base.tx + (b.right() + 20.0) * base.sx);
    let soft = (x1 - x0) * 0.06 + 1.0;
    let edge = (x1 - x0 + soft) * p;
    let w = pm.width() as usize;
    let cover: Vec<f32> = (0..w).map(|x| { let d = if rtl { x1 - x as f32 } else { x as f32 - x0 }; ((edge - d) / soft).clamp(0.0, 1.0) }).collect();
    for row in pm.data_mut().chunks_mut(w * 4) {
        for (px, c) in row.chunks_mut(4).zip(&cover) {
            // The edge is lit while it travels.
            let lit = c * (1.0 - c) * 3.0;
            let a = px[3] as f32 * c;
            px.iter_mut().for_each(|v| *v = (*v as f32 * c * (1.0 + lit)).min(a) as u8);
        }
    }
}

fn round_rect(l: f32, t: f32, r: f32, b: f32, rad: f32) -> Option<Path> {
    let q = rad.clamp(0.0, ((r - l) / 2.0).min((b - t) / 2.0));
    let mut p = PathBuilder::new();
    p.move_to(l + q, t);
    p.line_to(r - q, t);
    p.quad_to(r, t, r, t + q);
    p.line_to(r, b - q);
    p.quad_to(r, b, r - q, b);
    p.line_to(l + q, b);
    p.quad_to(l, b, l, b - q);
    p.line_to(l, t + q);
    p.quad_to(l, t, l + q, t);
    p.close();
    p.finish()
}

/// Three box passes approximate a gaussian.
fn box_blur(pm: &mut Pixmap, rx: usize, ry: usize) {
    if rx + ry == 0 {
        return;
    }
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let mut a = pm.data().to_vec();
    let mut b = vec![0u8; a.len()];
    let pass = |src: &[u8], dst: &mut [u8], r: usize, n: usize, m: usize, step: usize, line: usize| {
        let win = (2 * r + 1) as u32;
        for j in 0..m {
            let at = |i: usize| (j * line + i * step) * 4;
            let mut sum = [0u32; 4];
            for i in 0..=r.min(n - 1) {
                for c in 0..4 {
                    sum[c] += src[at(i) + c] as u32;
                }
            }
            for i in 0..n {
                for c in 0..4 {
                    dst[at(i) + c] = ((sum[c] + win / 2) / win) as u8;
                    if i + r + 1 < n {
                        sum[c] += src[at(i + r + 1) + c] as u32;
                    }
                    if i >= r {
                        sum[c] -= src[at(i - r) + c] as u32;
                    }
                }
            }
        }
    };
    for _ in 0..3 {
        pass(&a, &mut b, rx, w, h, 1, w);
        pass(&b, &mut a, ry, h, w, w, 1);
    }
    pm.data_mut().copy_from_slice(&a);
}

/// Evenly spaced word start times for quick lyric syncing.
pub fn even_word_times(text: &str, dur: Ticks) -> Vec<Ticks> {
    let n = words(text).len().max(1) as i64;
    (0..n).map(|i| dur * i / n).collect()
}
pub fn word_count(text: &str) -> usize {
    words(text).len()
}
pub const DEFAULT_LEN: Ticks = TPS * 4;

#[cfg(test)]
mod tests {
    use super::*;
    fn spec(t: &str) -> TextSpec {
        TextSpec { text: t.into(), wrap: 0.0, ..Default::default() }
    }
    fn ink(p: &Pixmap) -> usize {
        p.pixels().iter().filter(|p| p.alpha() > 8).count()
    }
    fn glyph_ids(t: &str) -> Vec<u16> {
        layout(&spec(t), 1920.0).lines[0].glyphs.iter().map(|g| g.id).collect()
    }
    #[test]
    fn arabic_letters_take_contextual_forms() {
        // The same letter must map to different glyphs when isolated and when joined.
        let iso = glyph_ids("ع");
        let word = glyph_ids("ععع");
        assert_eq!(word.len(), 3);
        assert!(word.iter().all(|g| *g != iso[0]), "{word:?} vs {iso:?}");
        assert!(word[0] != word[1] && word[1] != word[2]);
    }
    #[test]
    fn lam_alef_is_one_unit_and_ligates() {
        for f in ["Amiri", "Noto Naskh Arabic", "Cairo", "Tajawal", "Noto Sans Arabic", "IBM Plex Sans Arabic"] {
            let mut s = spec("لا");
            s.font_arabic = f.into();
            let l = layout(&s, 1920.0);
            let sep = { let mut a = spec("ل ا"); a.font_arabic = f.into(); layout(&a, 1920.0).lines[0].width };
            assert!(l.lines[0].width < sep, "{f}");
            assert_eq!(l.chars.len(), 1);
            assert!(l.fonts[1].family.eq_ignore_ascii_case(f), "{} is missing", f);
        }
    }
    #[test]
    fn rtl_runs_are_visually_reversed() {
        let l = layout(&spec("مرحبا"), 1920.0);
        assert!(l.rtl);
        let c: Vec<usize> = l.lines[0].glyphs.iter().map(|g| g.cluster).collect();
        assert!(c.windows(2).all(|w| w[0] >= w[1]), "{c:?}");
    }
    #[test]
    fn mixed_direction_order() {
        // In an RTL paragraph the Latin word keeps its own order and sits left of the first word.
        let t = "أهلا MonsterFX بكم";
        let l = layout(&spec(t), 1920.0);
        let x = |b: usize| l.lines[0].glyphs.iter().find(|g| g.cluster == b).unwrap().x;
        let m = t.find('M').unwrap();
        assert!(x(m) < x(m + 1), "Latin stays left-to-right");
        assert!(x(0) > x(m), "first Arabic word is on the right");
        assert!(x(t.find('ب').unwrap()) < x(m), "last Arabic word is on the left");
        // Forced LTR flips the order of the words.
        let mut s = spec(t);
        s.direction = "ltr".into();
        let l = layout(&s, 1920.0);
        assert!(l.lines[0].glyphs.iter().find(|g| g.cluster == m).unwrap().x > l.lines[0].glyphs.iter().find(|g| g.cluster == 0).unwrap().x);
    }
    #[test]
    fn punctuation_and_numbers_in_rtl() {
        let t = "السعر 250!";
        let l = layout(&spec(t), 1920.0);
        let x = |b: usize| l.lines[0].glyphs.iter().find(|g| g.cluster == b).unwrap().x;
        let d = t.find('2').unwrap();
        assert!(x(d) < x(d + 1) && x(d + 1) < x(d + 2), "digits read left to right");
        assert!(x(t.len() - 1) < x(d), "the exclamation mark ends the sentence on the left");
    }
    #[test]
    fn diacritics_do_not_add_width() {
        let (a, b) = (layout(&spec("محمد"), 1920.0), layout(&spec("مُحَمَّد"), 1920.0));
        assert!((a.lines[0].width - b.lines[0].width).abs() < 2.0);
        assert_eq!(a.chars.len(), b.chars.len());
    }
    #[test]
    fn connected_letters_never_separate() {
        // م-ح-م-د join into one shape; د ends it. "دار" is three separate letters.
        assert_eq!(char_units("محمد").len(), 1);
        assert_eq!(char_units("دار").len(), 3);
        assert_eq!(char_units("مدرسة").len(), 3); // مد ر سة
        assert_eq!(char_units("abc").len(), 3);
        assert_eq!(char_units("e\u{301}a").len(), 2);
    }
    #[test]
    fn digits_and_kashida() {
        let mut s = spec("سنة 2026");
        s.digits = "arabic".into();
        assert_eq!(prepare(&s), "سنة ٢٠٢٦");
        let mut s = spec("محمد");
        s.kashida = 3;
        assert_eq!(prepare(&s).matches('\u{640}').count(), 3);
        assert!(layout(&s, 1920.0).lines[0].width > layout(&spec("محمد"), 1920.0).lines[0].width);
        let mut s = spec("لا");
        s.kashida = 3;
        assert_eq!(prepare(&s), "لا");
    }
    #[test]
    fn wraps_and_aligns() {
        let mut s = spec("one two three four five six seven eight nine ten");
        s.wrap = 0.3;
        s.align = "start".into();
        let l = layout(&s, 1920.0);
        assert!(l.lines.len() > 2);
        assert!(l.lines.iter().all(|x| x.width <= 1920.0 * 0.3 + 1.0));
        assert!(l.lines.iter().all(|x| (x.x - l.lines[0].x).abs() < 0.01));
        s.text = "واحد اثنان ثلاثة أربعة خمسة ستة سبعة ثمانية تسعة عشرة".into();
        let l = layout(&s, 1920.0);
        let right = |x: &Line| x.x + x.width;
        assert!(l.lines.len() > 1 && l.lines.iter().all(|x| (right(x) - right(&l.lines[0])).abs() < 0.01), "start means right in Arabic");
    }
    #[test]
    fn every_animation_starts_hidden_and_ends_at_rest() {
        let still = { let s = spec("مرحبا Hi"); render(&s, &layout(&s, 1920.0), TPS, TPS * 3, (None, None), 480, 270) };
        assert!(ink(&still) > 500);
        for k in ANIMS {
            for u in ["all", "word", "char"] {
                let mut s = spec("مرحبا Hi");
                s.anim_in = TextAnim { kind: k.to_string(), unit: u.into(), duration: TPS, ..Default::default() };
                let l = layout(&s, 1920.0);
                let a = ink(&render(&s, &l, 0, TPS * 3, (None, None), 480, 270));
                assert!(a < ink(&still) / 2 || *k == "glitch", "{k}/{u} shows {a} at start");
                assert_eq!(render(&s, &l, TPS * 2, TPS * 3, (None, None), 480, 270).data(), still.data(), "{k}/{u}");
                // Keyframes drive the same movement: half way is half way, whenever it comes.
                let auto = render(&s, &l, TPS / 2, TPS * 3, (None, None), 480, 270);
                assert_eq!(render(&s, &l, TPS / 2, TPS * 3, (Some(0.5), None), 480, 270).data(), auto.data(), "{k}/{u}");
                assert!(ink(&auto) > 0, "{k}/{u} is empty half way");
            }
        }
    }
}
