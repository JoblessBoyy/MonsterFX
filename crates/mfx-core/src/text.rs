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
    for g in l.lines.iter().flat_map(|l| &l.glyphs) {
        let i = ranges.partition_point(|r| r.end <= g.cluster);
        if i >= ranges.len() || g.cluster < ranges[i].start {
            continue;
        }
        if let Some(f) = &faces[g.font] {
            let mut p = Pen(std::mem::take(&mut pens[i]), g.x, g.y, l.size / f.units_per_em() as f32);
            f.outline_glyph(ttf_parser::GlyphId(g.id), &mut p);
            pens[i] = p.0;
        }
    }
    pens.into_iter()
        .zip(ranges)
        .filter_map(|(p, r)| {
            let path = p.finish()?;
            let b = path.bounds();
            Some(Unit { center: ((b.left() + b.right()) / 2.0, (b.top() + b.bottom()) / 2.0), word: l.words.partition_point(|w| w.end <= r.start), rtl: l.text[r].chars().find(|c| c.is_alphabetic()).map_or(l.rtl, is_arabic), path })
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
struct Pose {
    dx: f32,
    dy: f32,
    scale: f32,
    rot: f32,
    alpha: f32,
    split: f32,
    /// How much of the shape is written, in reading direction.
    drawn: f32,
}
const REST: Pose = Pose { dx: 0.0, dy: 0.0, scale: 1.0, rot: 0.0, alpha: 1.0, split: 0.0, drawn: 1.0 };

fn rnd(i: usize, s: u32) -> f32 {
    let x = crate::media::fnv(&[(i as u32).to_le_bytes(), s.to_le_bytes()].concat());
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// `x`: 0 = hidden, 1 = at rest.
fn pose(a: &TextAnim, x: f32, i: usize, u: &Unit, size: f32, rtl: bool, t: f64) -> Pose {
    let amt = a.amount as f32;
    let out = |e: Ease| e.apply(x as f64) as f32;
    let e = out(Ease::EaseOut);
    let far = 1.0 - e;
    let fade = (x * 2.0).min(1.0);
    match a.kind.as_str() {
        "fade" | "blur" | "wipe" => Pose { alpha: if a.kind == "wipe" { 1.0 } else { x }, ..REST },
        "write" => Pose { drawn: x, alpha: if x > 0.0 { 1.0 } else { 0.0 }, ..REST },
        "slide_up" => Pose { dy: far * size * amt, alpha: fade, ..REST },
        "slide_down" => Pose { dy: -far * size * amt, alpha: fade, ..REST },
        // Enters from the side reading starts on.
        "slide_side" => Pose { dx: far * size * 1.5 * amt * if rtl { 1.0 } else { -1.0 }, alpha: fade, ..REST },
        "pop" => Pose { scale: out(Ease::Back).max(0.0), alpha: (x * 4.0).min(1.0), ..REST },
        "zoom" => Pose { scale: 1.0 + far * 2.0 * amt, alpha: x, ..REST },
        "typewriter" => Pose { alpha: if x > 0.0 { 1.0 } else { 0.0 }, ..REST },
        "spin" => Pose { rot: far * -120.0 * amt, scale: e.max(0.01), alpha: fade, ..REST },
        "drop" => Pose { dy: -(1.0 - out(Ease::Bounce)) * size * 2.5 * amt, alpha: (x * 5.0).min(1.0), ..REST },
        "explode" => {
            let (cx, cy) = u.center;
            let k = far * 2.6 * amt;
            Pose { dx: cx * k + (rnd(i, 1) - 0.5) * size * 4.0 * k, dy: cy * k + (rnd(i, 2) - 0.5) * size * 5.0 * k, rot: (rnd(i, 3) - 0.5) * 400.0 * far * amt, alpha: fade, ..REST }
        }
        "glitch" => {
            let f = (t * 24.0) as u32;
            let on = if x < 1.0 { 1.0 } else { 0.0 };
            Pose { dx: (rnd(i, f) - 0.5) * size * 0.8 * far * amt, dy: 0.0, split: on * (rnd(i, f + 77) * 0.12 + 0.03) * size * amt, alpha: if rnd(i, f + 9) < x + 0.15 { 1.0 } else { 0.0 }, ..REST }
        }
        _ => REST,
    }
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

/// Key that only changes when the drawn result does, so still titles are drawn once.
pub fn state_key(s: &TextSpec, local: Ticks, dur: Ticks) -> u64 {
    let moving = (s.anim_in.kind != "none" && local < s.anim_in.duration) || (s.anim_out.kind != "none" && local > dur - s.anim_out.duration) || s.anim_loop != "none" || !s.word_times.is_empty();
    if moving { local as u64 } else { u64::MAX }
}

/// Draw text centred in a `w`x`h` transparent premultiplied pixmap.
pub fn render(spec: &TextSpec, l: &Layout, local: Ticks, dur: Ticks, w: u32, h: u32) -> Pixmap {
    let mut pm = Pixmap::new(w.max(1), h.max(1)).unwrap();
    let k = w.min(h) as f32 / 1080.0;
    let base = Transform::from_translate(w as f32 / 2.0, h as f32 / 2.0).pre_scale(k, k);
    let t = secs(local);
    let (ai, ao) = (&spec.anim_in, &spec.anim_out);
    let pin = if ai.kind == "none" { 1.0 } else { local as f64 / ai.duration.max(1) as f64 };
    let pout = if ao.kind == "none" { 1.0 } else { (dur - local) as f64 / ao.duration.max(1) as f64 };
    let rank = |u: &str| ["all", "line", "word", "char"].iter().position(|x| *x == u).unwrap_or(0);
    let whole = |a: &TextAnim| ["none", "blur", "wipe"].contains(&a.kind.as_str());
    let mut unit = ["all", "line", "word", "char"][rank(if whole(ai) { "all" } else { &ai.unit }).max(rank(if whole(ao) { "all" } else { &ao.unit }))];
    if (!spec.word_times.is_empty() || spec.anim_loop == "wave") && rank(unit) < 2 {
        unit = "word";
    }
    let us = units(l, unit);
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
            let mut p = match word_at.filter(|_| appear) {
                Some(wt) if local < wt => Pose { alpha: 0.0, ..REST },
                Some(wt) if ai.kind != "none" && local - wt < ai.duration => {
                    let (k, m) = in_word[i];
                    let x = stagger(ai, (local - wt) as f64 / ai.duration.max(1) as f64, k, m);
                    match ai.kind.as_str() {
                        // These act on the whole block otherwise; here the word does it by itself.
                        "wipe" => Pose { drawn: x, ..REST },
                        "blur" => Pose { alpha: x, scale: 1.0 + 0.2 * (1.0 - x) * ai.amount as f32, ..REST },
                        _ => pose(ai, x, i, u, size, l.rtl, t),
                    }
                }
                None if pin < 1.0 => pose(ai, stagger(ai, pin, i, n), i, u, size, l.rtl, t),
                _ => REST,
            };
            if pout < 1.0 {
                let q = pose(ao, stagger(ao, pout, n - 1 - i, n), i, u, size, l.rtl, t);
                p = Pose { dx: p.dx + q.dx, dy: p.dy + q.dy, scale: p.scale * q.scale, rot: p.rot + q.rot, alpha: p.alpha * q.alpha, split: p.split.max(q.split), drawn: p.drawn.min(q.drawn) };
            }
            let (amt, sp) = (spec.loop_amount as f32, spec.loop_speed);
            let ph = (t * sp * std::f64::consts::TAU) as f32;
            match spec.anim_loop.as_str() {
                "pulse" => p.scale *= 1.0 + 0.06 * amt * ph.sin(),
                "wave" => p.dy += size * 0.16 * amt * (ph + i as f32 * 0.7).sin(),
                "float" => p.dy += size * 0.1 * amt * (ph * 0.5).sin(),
                "shake" => {
                    let f = (t * 24.0 * sp) as u32;
                    p.dx += (rnd(i, f) - 0.5) * size * 0.08 * amt;
                    p.dy += (rnd(i, f + 5) - 0.5) * size * 0.08 * amt;
                }
                "flicker" => p.alpha *= 1.0 - 0.6 * amt.min(1.6) * if rnd(0, (t * 18.0 * sp) as u32) > 0.72 { 1.0 } else { 0.0 },
                _ => {}
            }
            if let Some(wt) = word_at.filter(|_| !appear) {
                let d = secs(local - wt);
                if d < 0.0 {
                    p.alpha *= 0.45;
                } else {
                    p.scale *= 1.0 + 0.12 * (-d * 9.0).exp() as f32;
                }
            }
            p
        })
        .collect();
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
        base.pre_translate(c.0 + p.dx, c.1 + p.dy).pre_rotate(p.rot).pre_scale(p.scale, p.scale).pre_translate(-c.0, -c.1)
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
    let mut soft = |col: &str, op: f32, blur: f32, dx: f32, dy: f32, times: u32| {
        let (sw, sh) = ((w / 2).max(1), (h / 2).max(1));
        let mut s = Pixmap::new(sw, sh).unwrap();
        for i in 0..n {
            if poses[i].alpha > 0.0 {
                let tr = place(i).post_translate(dx * k, dy * k).post_scale(0.5, 0.5);
                let c = solid(color(col, poses[i].alpha));
                let m = pen(i, place(i).post_scale(0.5, 0.5), sw, sh);
                s.fill_path(&us[i].path, &c, FillRule::Winding, tr, m.as_ref());
                if spec.stroke_width > 0.0 {
                    s.stroke_path(&us[i].path, &c, &stroke, tr, m.as_ref());
                }
            }
        }
        box_blur(&mut s, (blur * k / 2.0 * 0.6).round() as usize);
        for j in 0..times {
            let paint = PixmapPaint { opacity: (op - j as f32).clamp(0.0, 1.0), quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
            pm.draw_pixmap(0, 0, s.as_ref(), &paint, Transform::from_scale(w as f32 / sw as f32, h as f32 / sh as f32), None);
        }
    };
    if spec.shadow_opacity > 0.0 {
        soft(&spec.shadow_color, spec.shadow_opacity as f32, spec.shadow_blur as f32, spec.shadow_x as f32, spec.shadow_y as f32, 1);
    }
    if spec.glow > 0.0 {
        let g = spec.glow as f32;
        soft(&spec.glow_color, g, spec.glow_radius as f32 * 2.0, 0.0, 0.0, (g.ceil() as u32).clamp(1, 4));
        soft(&spec.glow_color, g, spec.glow_radius as f32 * 0.6, 0.0, 0.0, 1);
    }
    if spec.extrude > 0.0 {
        let d = spec.extrude as f32;
        let (sx, sy) = ((spec.extrude_angle as f32).to_radians().cos(), (spec.extrude_angle as f32).to_radians().sin());
        let steps = ((d * k).ceil() as i32).clamp(1, 200);
        let c = parse_color(&spec.extrude_color).unwrap_or([0.2; 3]);
        for s in (1..=steps).rev() {
            let f = s as f32 / steps as f32;
            let sh = 1.0 - 0.55 * f; // darker towards the back
            for i in 0..n {
                let col = Color::from_rgba(c[0] * sh, c[1] * sh, c[2] * sh, poses[i].alpha.clamp(0.0, 1.0)).unwrap();
                let tr = place(i).post_translate(sx * d * f * k, sy * d * f * k);
                let m = pen(i, tr, w, h);
                if spec.stroke_width > 0.0 {
                    pm.stroke_path(&us[i].path, &solid(col), &stroke, tr, m.as_ref());
                }
                pm.fill_path(&us[i].path, &solid(col), FillRule::Winding, tr, m.as_ref());
            }
        }
    }
    if spec.stroke_width > 0.0 {
        for i in 0..n {
            if poses[i].alpha > 0.0 {
                pm.stroke_path(&us[i].path, &solid(color(&spec.stroke_color, poses[i].alpha)), &stroke, place(i), pen(i, place(i), w, h).as_ref());
            }
        }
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
    for i in 0..n {
        let p = poses[i];
        if p.alpha <= 0.0 {
            continue;
        }
        if p.split > 0.0 {
            for (c, s) in [("#ff0044", -1.0), ("#00e5ff", 1.0)] {
                pm.fill_path(&us[i].path, &solid(color(c, p.alpha * 0.7)), FillRule::Winding, place(i).post_translate(p.split * s * k, 0.0), None);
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
        pm.fill_path(&us[i].path, &paint, FillRule::Winding, place(i), pen(i, place(i), w, h).as_ref());
    }
    for (a, p) in [(ai, if appear { 1.0 } else { pin }), (ao, pout)] {
        if p >= 1.0 {
            continue;
        }
        let p = p.clamp(0.0, 1.0) as f32;
        if a.kind == "blur" {
            box_blur(&mut pm, ((1.0 - p) * 30.0 * a.amount as f32 * k) as usize);
        } else if a.kind == "wipe" {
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
            px.iter_mut().for_each(|v| *v = (*v as f32 * c) as u8);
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
fn box_blur(pm: &mut Pixmap, r: usize) {
    if r == 0 {
        return;
    }
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let mut a = pm.data().to_vec();
    let mut b = vec![0u8; a.len()];
    let pass = |src: &[u8], dst: &mut [u8], n: usize, m: usize, step: usize, line: usize| {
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
                    dst[at(i) + c] = (sum[c] / win) as u8;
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
        pass(&a, &mut b, w, h, 1, w);
        pass(&b, &mut a, h, w, w, 1);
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
        let still = { let s = spec("مرحبا Hi"); render(&s, &layout(&s, 1920.0), TPS, TPS * 3, 480, 270) };
        assert!(ink(&still) > 500);
        for k in ["fade", "slide_up", "slide_down", "slide_side", "pop", "zoom", "typewriter", "blur", "spin", "drop", "wipe", "explode", "glitch", "write"] {
            for u in ["all", "word", "char"] {
                let mut s = spec("مرحبا Hi");
                s.anim_in = TextAnim { kind: k.into(), unit: u.into(), duration: TPS, ..Default::default() };
                let l = layout(&s, 1920.0);
                let a = ink(&render(&s, &l, 0, TPS * 3, 480, 270));
                assert!(a < ink(&still) / 2 || k == "glitch", "{k}/{u} shows {a} at start");
                assert_eq!(render(&s, &l, TPS * 2, TPS * 3, 480, 270).data(), still.data(), "{k}/{u}");
            }
        }
    }
}
