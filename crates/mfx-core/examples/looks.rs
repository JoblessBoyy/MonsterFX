//! Contact sheets for checking looks by eye.
//!   cargo run -p mfx-core --example looks -- <folder> overlay stock_eye,film_gate
//!   cargo run -p mfx-core --example looks -- <folder> style night_carnival [start step]
//!   cargo run -p mfx-core --example looks -- <folder> template lyrics_color_whip
use mfx_core::commands::apply_all;
use mfx_core::fx::Kind;
use mfx_core::lyrics;
use mfx_core::media::FramePool;
use mfx_core::model::*;
use mfx_core::render::{encode_jpeg, Image, Opts, Renderer};
use mfx_core::time::{from_secs, Fps, TPS};
use std::sync::Arc;

fn sheet(v: &[Image], cols: usize) -> Image {
    let (w, h) = (v[0].w as usize, v[0].h as usize);
    let rows = v.len().div_ceil(cols);
    let mut out = vec![40u8; w * cols * h * rows * 4];
    for (i, im) in v.iter().enumerate() {
        for y in 0..h {
            let at = ((i / cols * h + y) * w * cols + i % cols * w) * 4;
            out[at..at + w * 4].copy_from_slice(&im.rgba[y * w * 4..(y + 1) * w * 4]);
        }
    }
    Image { w: (w * cols) as u32, h: (h * rows) as u32, rgba: out }
}
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut r = Renderer::new(Arc::new(FramePool::default()), "auto")?;
    for id in a[2].split(',') {
        let mut v = vec![];
        if a[1] == "style" {
            let base = Project::new("looks", Settings { width: 1280, height: 720, fps: Fps::new(30, 1), ..Default::default() });
            let mut l = lyrics::parse("WELCOME\nTO THE / CARNIVAL\n\nمن اسوء ل اسوء\nتصور شف ذا راي الشارع");
            lyrics::spread(&mut l, from_secs(0.3), from_secs(7.5), &[])?;
            let plan = lyrics::plan(&base, &lyrics::LyricEdit { style: id.into(), lines: l, ..Default::default() })?;
            let (p, _) = apply_all(&base, None, plan.commands)?;
            // Optional: start and seconds between pictures, to follow a movement.
            let num = |i: usize, d: f64| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
            let (from, step) = (num(3, 0.1), num(4, 0.25));
            for i in 0..30 {
                v.push(r.frame(&p, from_secs(from + i as f64 * step), Opts { w: 400, h: 226, ..Default::default() })?);
            }
        } else if a[1] == "text" {
            // Ten moments of one text animation, in English and Arabic.
            let of = |k: &str, out: bool| -> anyhow::Result<Project> {
                let mut p = Project::new("t", Settings { width: 960, height: 540, background: "#101014".into(), ..Default::default() });
                for (s, y) in [("EXAMPLE", -0.2), ("مثال جميل", 0.22)] {
                    let mut t = TextSpec { text: s.into(), font_latin: "Bebas Neue".into(), size: 300.0, glow: 0.5, ..Default::default() };
                    if mfx_core::text::ANIMS.contains(&k) { let x = TextAnim { kind: k.into(), unit: "char".into(), duration: TPS, ..Default::default() }; if out { t.anim_out = x } else { t.anim_in = x } } else { t.anim_loop = k.into() }
                    let mut c = Clip::new(Content::Text { text: Box::new(t) }, "", 0, TPS * 2);
                    c.transform.y = y;
                    p.tracks.insert(0, Track::new(TrackKind::Text, "T"));
                    p.tracks[0].clips.push(c);
                }
                Ok(p)
            };
            let out = a.get(3).is_some_and(|x| x == "out");
            let p = of(id, out)?;
            for i in 0..10 {
                v.push(r.frame(&p, from_secs(if out { 1.0 } else { 0.0 } + 0.04 + i as f64 * 0.095), Opts { w: 200, h: 112, ..Default::default() })?);
            }
        } else if a[1] == "template" {
            let p = mfx_core::presets::template(id)?;
            let (w, h) = if p.settings.width > p.settings.height { (400, 226) } else { (226, 400) };
            for i in 0..10 {
                v.push(r.frame(&p, from_secs(0.55 + i as f64 * 0.95), Opts { w, h, ..Default::default() })?);
            }
        } else {
            let k = match a[1].as_str() { "effect" => Kind::Effect, "transition" => Kind::Transition, _ => Kind::Overlay };
            for i in 0..5 {
                v.push(r.sample(k, id, &Params::new(), 0.3 + i as f64 * 0.2, 400, 226)?);
            }
        }
        anyhow::ensure!(r.issues.is_empty(), "{:?}", r.issues);
        std::fs::write(format!("{}/{id}.jpg", a[0]), encode_jpeg(&sheet(&v, 5), 88)?)?;
    }
    Ok(())
}
