//! Contact sheets of the whole library: `cargo run -p mfx-core --example sheet -- <folder>`
use mfx_core::{fx::{self, Kind}, media::FramePool, model::Params, presets, render::{encode_png, Image, Opts, Renderer}, time::from_secs};
use std::sync::Arc;
fn main() {
    let dir = std::env::args().nth(1).expect("folder");
    let mut r = Renderer::new(Arc::new(FramePool::default()), "auto").unwrap();
    let (w, h, cols) = (192u32, 108u32, 10u32);
    let sheet = |name: &str, tiles: Vec<Image>| {
        let rows = (tiles.len() as u32).div_ceil(cols);
        let mut o = Image { w: w * cols, h: h * rows, rgba: vec![40; (w * cols * h * rows * 4) as usize] };
        for (i, t) in tiles.iter().enumerate() {
            let (x, y) = (i as u32 % cols * w, i as u32 / cols * h);
            for r in 0..h { let d = (((y + r) * o.w + x) * 4) as usize; o.rgba[d..d + (w * 4) as usize].copy_from_slice(&t.rgba[(r * w * 4) as usize..][..(w * 4) as usize]); }
        }
        std::fs::write(format!("{dir}/{name}.png"), encode_png(&o).unwrap()).unwrap();
    };
    for (n, k, l) in [("effects", Kind::Effect, fx::effects()), ("overlays", Kind::Overlay, fx::overlays()), ("transitions", Kind::Transition, fx::transitions())] {
        let t = l.iter().map(|d| r.sample(k, &d.id, &Params::new(), 0.7, w, h).unwrap()).collect();
        println!("{n}: {}", l.iter().map(|d| d.id.as_str()).collect::<Vec<_>>().join(" "));
        sheet(n, t);
    }
    let t = presets::templates().iter().flat_map(|t| { let p = presets::template(t.id).unwrap(); [0.12, 0.6].map(|f| r.frame(&p, from_secs(t.seconds * f), Opts { w, h, ..Default::default() }).unwrap()) }).collect();
    sheet("templates", t);
}
