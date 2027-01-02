//! End-to-end engine tests against real media made with FFmpeg and a real (or software) GPU.
use mfx_core::audio::Mixer;
use mfx_core::beat::{self, BeatEdit};
use mfx_core::commands::{apply_all, media_clip, Command, Edge, History, Place};
use mfx_core::ease::Ease;
use mfx_core::fx::{self, Kind};
use mfx_core::media::{self, FramePool, PcmStore};
use mfx_core::model::*;
use mfx_core::render::{Image, Opts, Renderer};
use mfx_core::time::*;
use mfx_core::{export, presets, store};
use serde_json::json;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

fn dir() -> &'static PathBuf {
    static D: OnceLock<PathBuf> = OnceLock::new();
    D.get_or_init(|| {
        let d = std::env::temp_dir().join(format!("mfx-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    })
}
/// Every frame encodes its own index as grey level: n * 2, so decoded frames can be identified.
fn counter(name: &str, fps: &str, w: u32, h: u32, secs: f64, extra: &[&str]) -> Media {
    let f = dir().join(name);
    let src = format!("color=black:s={w}x{h}:r={fps}:d={secs},format=gray,geq=lum='mod(N*2,250)'");
    let mut a = vec!["-v", "error", "-y", "-f", "lavfi", "-i", &src];
    a.extend(extra);
    let p = f.to_string_lossy().into_owned();
    a.push(&p);
    media::run("ffmpeg", &a).unwrap();
    media::probe(&p).unwrap()
}
const X264: &[&str] = &["-c:v", "libx264", "-qp", "0", "-pix_fmt", "yuv444p", "-g", "40"];
fn px(i: &Image, x: f64, y: f64) -> [i32; 3] {
    let k = ((y * i.h as f64) as usize * i.w as usize + (x * i.w as f64) as usize) * 4;
    [i.rgba[k] as i32, i.rgba[k + 1] as i32, i.rgba[k + 2] as i32]
}
fn renderer() -> Renderer {
    Renderer::new(Arc::new(FramePool::default()), "auto").unwrap()
}
fn small(w: u32, h: u32, fps: u32) -> Project {
    Project::new("T", Settings { width: w, height: h, fps: Fps::new(fps, 1), ..Default::default() })
}
fn vtrack(p: &Project) -> String {
    p.tracks.iter().rev().find(|t| t.kind == TrackKind::Video).unwrap().id.clone()
}
fn add(p: &Project, c: Clip) -> Project {
    apply_all(p, None, vec![Command::AddClip { track_id: Some(vtrack(p)), clip: c, mode: Place::Overwrite }]).unwrap().0
}
fn solid(c: &str, a: f64, d: f64) -> Clip {
    Clip::new(Content::Solid { color: c.into() }, c, from_secs(a), from_secs(d))
}

#[test]
fn decoding_is_frame_accurate_forward_backward_and_random() {
    for (fps, tag) in [("30", "c30.mp4"), ("24000/1001", "c23.mp4"), ("60", "c60.mp4")] {
        let m = counter(tag, fps, 64, 64, 3.0, X264);
        let f = m.fps.unwrap();
        let pool = FramePool::default();
        let n = f.ticks_to_frame(m.duration - 1);
        let check = |i: i64, rev: bool| {
            let fr = pool.get(&m, f.frame_to_ticks(i) + f.frame_len() / 2, 64, 64, rev).unwrap();
            let want = (i * 2 % 250) as f64;
            assert!((fr.data[0] as f64 - want).abs() <= 1.6, "{tag} frame {i}: {} vs {want}", fr.data[0]);
        };
        (10..60).for_each(|i| check(i, false));
        [65, 12, 40, 41, 11, 0, n - 1].iter().for_each(|i| check(*i, false));
        (15..55).rev().for_each(|i| check(i, true));
    }
}

#[test]
fn compositing_transform_and_blend() {
    let mut r = renderer();
    let p = add(&small(320, 180, 30), solid("#ff0000", 0.0, 2.0));
    let o = Opts { w: 320, h: 180, ..Default::default() };
    assert_eq!(px(&r.frame(&p, 0, o).unwrap(), 0.5, 0.5), [255, 0, 0]);
    assert_eq!(px(&r.frame(&p, from_secs(3.0), o).unwrap(), 0.5, 0.5), [0, 0, 0]);
    // Half-size box moved to the right, over the red.
    let mut c = solid("#00ff00", 0.0, 2.0);
    c.transform.scale_x = 0.5;
    c.transform.scale_y = 0.5;
    c.transform.x = 0.25;
    c.transform.opacity = 0.5;
    let top = p.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().id.clone();
    let (p, _) = apply_all(&p, None, vec![Command::AddClip { track_id: Some(top), clip: c.clone(), mode: Place::Free }]).unwrap();
    let i = r.frame(&p, 0, o).unwrap();
    let mid = px(&i, 0.75, 0.5);
    assert!((mid[0] - 128).abs() < 3 && (mid[1] - 128).abs() < 3, "{mid:?}");
    assert_eq!(px(&i, 0.25, 0.5), [255, 0, 0]);
    let near = |a: [i32; 3], b: [i32; 3]| a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= 2);
    for (b, want) in [("screen", [255, 128, 0]), ("multiply", [128, 0, 0]), ("add", [255, 128, 0]), ("difference", [255, 128, 0])] {
        let q = apply_all(&p, None, vec![Command::PatchClip { id: c.id.clone(), patch: serde_json::json!({"blend": b}) }]).unwrap().0;
        assert!(near(px(&r.frame(&q, 0, o).unwrap(), 0.75, 0.5), want), "{b}: {:?}", px(&r.frame(&q, 0, o).unwrap(), 0.75, 0.5));
    }
    // Keyframed opacity.
    let q = apply_all(&p, None, vec![
        Command::SetKeyframe { clip_id: c.id.clone(), effect_id: None, prop: "opacity".into(), t: 0, v: 0.0, ease: Ease::Linear },
        Command::SetKeyframe { clip_id: c.id.clone(), effect_id: None, prop: "opacity".into(), t: TPS, v: 1.0, ease: Ease::Linear },
    ]).unwrap().0;
    assert_eq!(px(&r.frame(&q, 0, o).unwrap(), 0.75, 0.5), [255, 0, 0]);
    assert_eq!(px(&r.frame(&q, TPS, o).unwrap(), 0.75, 0.5), [0, 255, 0]);
}

fn differs(a: &Image, b: &Image) -> f64 {
    a.rgba.iter().zip(&b.rgba).map(|(x, y)| (*x as f64 - *y as f64).abs()).sum::<f64>() / a.rgba.len() as f64
}

#[test]
fn every_effect_transition_and_overlay_changes_the_picture() {
    let mut r = renderer();
    let none = Params::new();
    let mut plain = std::collections::HashMap::new();
    let mut dull = vec![];
    for d in fx::effects() {
        // Needs a file, or acts only on transparency / motion the sample scene shows elsewhere.
        if ["lut"].contains(&d.id.as_str()) {
            continue;
        }
        let mut best = 0f64;
        for t in [0.1, 0.63, 1.37] {
            let key = (t.to_string(), d.id == "outline" || d.id == "background_blur", d.id == "chroma_key");
            let a = r.sample(Kind::Effect, &d.id, &none, t, 240, 136).unwrap();
            assert!(r.issues.is_empty(), "{:?}", r.issues);
            if !plain.contains_key(&key) {
                // Same scene with a neutral effect.
                let neutral = [("amount".to_string(), Param::Num(1.0))].into();
                let id = if key.1 || key.2 { None } else { Some("saturation") };
                plain.insert(key.clone(), id.map(|i| r.sample(Kind::Effect, i, &neutral, t, 240, 136).unwrap()));
            }
            if let Some(b) = &plain[&key] {
                best = best.max(differs(&a, b));
            } else {
                best = 9.0;
            }
        }
        if best < 0.03 {
            dull.push(format!("{} {best:.3}", d.id));
        }
    }
    let empty = r.sample(Kind::Overlay, "wipe_shapes", &none, 30.0, 240, 136).unwrap();
    for d in fx::overlays() {
        let best = [0.2, 0.7, 1.4].iter().map(|t| { let a = r.sample(Kind::Overlay, &d.id, &none, *t, 240, 136).unwrap(); differs(&a, &empty) }).fold(0.0, f64::max);
        if best < 0.2 {
            dull.push(format!("overlay {} {best:.3}", d.id));
        }
    }
    for d in fx::transitions() {
        let f = |r: &mut Renderer, t: f64| r.sample(Kind::Transition, &d.id, &none, t, 240, 136).unwrap();
        let (a, b, m) = (f(&mut r, 0.2), f(&mut r, 1.6), f(&mut r, 0.75));
        // The first frame must match the outgoing clip and the end the incoming one.
        let (s, e) = (f(&mut r, 0.2501), f(&mut r, 1.249));
        assert!(differs(&a, &s) < 6.0, "{} starts wrong: {:.2}", d.id, differs(&a, &s));
        assert!(differs(&b, &e) < 6.0, "{} ends wrong: {:.2}", d.id, differs(&b, &e));
        if differs(&a, &m) < 1.0 && differs(&b, &m) < 1.0 {
            dull.push(format!("transition {}", d.id));
        }
    }
    assert!(dull.is_empty(), "no visible result: {dull:?}");
}

#[test]
fn text_adjustment_nesting_and_mattes_render() {
    let mut r = renderer();
    let o = Opts { w: 320, h: 180, ..Default::default() };
    let p = add(&small(320, 180, 30), solid("#4060ff", 0.0, 4.0));
    let t = TextSpec { text: "مرحبا MonsterFX".into(), size: 200.0, ..Default::default() };
    let txt = Clip::new(Content::Text { text: Box::new(t) }, "t", 0, TPS * 4);
    let (p, made) = apply_all(&p, None, vec![Command::AddClip { track_id: None, clip: txt, mode: Place::Free }]).unwrap();
    let a = r.frame(&p, TPS, o).unwrap();
    let white = a.rgba.chunks(4).filter(|c| c[0] > 240 && c[1] > 240).count();
    assert!(white > 800, "{white}");
    // Text as a mask: the picture survives only inside the letters.
    let q = apply_all(&p, None, vec![Command::PatchClip { id: made[0].clone(), patch: serde_json::json!({"blend": "stencil_alpha"}) }]).unwrap().0;
    let m = r.frame(&q, TPS, o).unwrap();
    assert_eq!(px(&m, 0.02, 0.05), [0, 0, 0]);
    assert!(m.rgba.chunks(4).filter(|c| c[2] > 240 && c[0] < 80).count() > 800);
    // Adjustment layer inverts what is below it.
    let mut adj = Clip::new(Content::Adjustment, "adj", 0, TPS * 4);
    adj.effects.push(Effect { id: "e".into(), effect: "threshold".into(), enabled: true, intensity: 1.0, params: Default::default(), keyframes: Default::default() });
    let (q, _) = apply_all(&p, None, vec![Command::AddClip { track_id: None, clip: adj, mode: Place::Free }]).unwrap();
    assert_eq!(px(&r.frame(&q, TPS, o).unwrap(), 0.02, 0.05), [0, 0, 0]);
    // Nesting must not change the picture, and unnesting must restore it.
    let ids: Vec<String> = p.tracks.iter().flat_map(|t| &t.clips).map(|c| c.id.clone()).collect();
    let (n, made) = apply_all(&p, None, vec![Command::Nest { ids, name: "Comp".into(), id: None }]).unwrap();
    assert!(differs(&a, &r.frame(&n, TPS, o).unwrap()) < 0.2);
    let sid = n.sequences[0].id.clone();
    let cid = n.sequences[0].tracks[0].clips[0].id.clone();
    let (n2, _) = apply_all(&n, Some(&sid), vec![Command::PatchClip { id: cid, patch: serde_json::json!({"transform": {"opacity": 0.0}}) }]).unwrap();
    assert!(differs(&a, &r.frame(&n2, TPS, o).unwrap()) > 1.0, "editing inside a compound clip shows outside");
    let (u, _) = apply_all(&n, None, vec![Command::Unnest { id: made[0].clone() }]).unwrap();
    assert!(u.sequences.is_empty());
    assert!(differs(&a, &r.frame(&u, TPS, o).unwrap()) < 0.2);
}

#[test]
fn split_trim_ripple_and_undo() {
    let m = Media { id: "m".into(), name: "m".into(), path: "x".into(), rel_path: None, kind: MediaKind::Video, duration: TPS * 10, width: 64, height: 64, fps: Some(Fps::new(30, 1)), has_audio: true, has_alpha: false, sample_rate: 48000, channels: 2, codec: String::new(), size: 0, assume_709: false };
    let mut p = small(320, 180, 30);
    p.media.push(m.clone());
    let c = media_clip(&m, 0);
    let id = c.id.clone();
    let mut h = History::new(add(&p, c));
    let start = h.current.clone();
    let run = |h: &mut History, c: Command| { let (n, made) = apply_all(&h.current, None, vec![c]).unwrap(); h.commit(n, "x", None); made };
    // Source continuity across a split, at normal speed, ramped and reversed.
    for (speed, ramp, rev) in [(1.0, vec![], false), (1.7, vec![], false), (0.5, vec![SpeedPoint { at: 0.0, speed: 0.4 }, SpeedPoint { at: 1.0, speed: 1.6 }], false), (1.0, vec![], true)] {
        let mut p = (*start).clone();
        let k = p.clip_mut(&id).unwrap();
        k.speed = speed;
        k.duration = (k.duration as f64 / speed / if ramp.is_empty() { 1.0 } else { 1.2 }) as Ticks;
        k.speed_ramp = ramp;
        k.reverse = rev;
        let whole = p.clip(&id).unwrap().clone();
        let t = Fps::new(30, 1).frame_to_ticks(47);
        let (n, made) = apply_all(&p, None, vec![Command::SplitClips { ids: vec![id.clone()], t }]).unwrap();
        let (a, b) = (n.clip(&id).unwrap(), n.clip(&made[0]).unwrap());
        assert_eq!((a.end(), b.start, b.end()), (t, t, whole.end()));
        for f in 0..60 {
            let at = Fps::new(30, 1).frame_to_ticks(f);
            let want = whole.source_time(at);
            let got = if at < t { a.source_time(at) } else { b.source_time(at) };
            assert!((got - want).abs() < TPS / 5000, "speed {speed} rev {rev} frame {f}: {} vs {}", secs(got), secs(want));
        }
    }
    let made = run(&mut h, Command::SplitClips { ids: vec![id.clone()], t: TPS * 4 });
    run(&mut h, Command::TrimClip { id: id.clone(), edge: Edge::End, t: TPS * 3, ripple: true });
    assert_eq!(h.current.clip(&made[0]).unwrap().start, TPS * 3);
    assert_eq!(h.current.clip(&made[0]).unwrap().source_in, TPS * 4);
    run(&mut h, Command::TrimClip { id: made[0].clone(), edge: Edge::Start, t: TPS, ripple: false });
    assert_eq!(h.current.clip(&made[0]).unwrap().start, TPS * 3, "cannot trim over a neighbour");
    run(&mut h, Command::DeleteClips { ids: vec![id.clone()], ripple: true });
    assert_eq!(h.current.clip(&made[0]).unwrap().start, 0);
    run(&mut h, Command::TrimClip { id: made[0].clone(), edge: Edge::End, t: TPS * 99, ripple: false });
    assert_eq!(h.current.clip(&made[0]).unwrap().source_len(), TPS * 6, "cannot extend past the source");
    let last = h.current.clone();
    while h.undo().is_some() {}
    assert_eq!(*h.current, *start);
    while h.redo().is_some() {}
    assert_eq!(*h.current, *last);
    // Slider drags merge into one step; sealed runs do not.
    let mut h = History::new((*start).clone());
    for i in 0..5 {
        let (n, _) = apply_all(&h.current, None, vec![Command::PatchClip { id: id.clone(), patch: serde_json::json!({"transform": {"x": i as f64 / 10.0}}) }]).unwrap();
        h.commit(n, "Move", Some("x".into()));
    }
    h.undo();
    assert_eq!(*h.current, *start);
    // Bad edits are refused and change nothing.
    for bad in [
        Command::SetSpeed { id: id.clone(), speed: f64::NAN, ripple: false },
        Command::AddEffect { clip_id: id.clone(), effect: "nope".into(), params: Default::default(), intensity: None, keyframes: Default::default(), id: None },
        Command::PatchClip { id: id.clone(), patch: serde_json::json!({"start": 5}) },
        Command::PatchClip { id: id.clone(), patch: serde_json::json!({"content": {"type": "adjustment"}}) },
        Command::RemoveMedia { id: "m".into() },
    ] {
        assert!(apply_all(&start, None, vec![bad]).is_err());
    }
}

#[test]
fn overwrite_insert_freeze_speed_and_groups() {
    let p = add(&small(320, 180, 30), solid("#111111", 0.0, 10.0));
    let tid = vtrack(&p);
    let (q, _) = apply_all(&p, None, vec![Command::AddClip { track_id: Some(tid.clone()), clip: solid("#222222", 4.0, 2.0), mode: Place::Overwrite }]).unwrap();
    let t = |p: &Project| p.tracks.iter().find(|t| t.id == tid).unwrap().clips.iter().map(|c| (secs(c.start), secs(c.duration))).collect::<Vec<_>>();
    assert_eq!(t(&q), [(0.0, 4.0), (4.0, 2.0), (6.0, 4.0)]);
    let (q, _) = apply_all(&p, None, vec![Command::AddClip { track_id: Some(tid.clone()), clip: solid("#222222", 4.0, 2.0), mode: Place::Insert }]).unwrap();
    assert_eq!(t(&q), [(0.0, 4.0), (4.0, 2.0), (6.0, 6.0)]);
    let (q, _) = apply_all(&p, None, vec![Command::AddClip { track_id: Some(tid.clone()), clip: solid("#222222", 4.0, 2.0), mode: Place::Free }]).unwrap();
    assert_eq!(t(&q), [(0.0, 10.0), (10.0, 2.0)]);
    let id = p.tracks.iter().find(|t| t.id == tid).unwrap().clips[0].id.clone();
    let (q, _) = apply_all(&p, None, vec![Command::FreezeFrame { id: id.clone(), t: TPS * 3, duration: TPS }]).unwrap();
    assert_eq!(t(&q), [(0.0, 3.0), (3.0, 1.0), (4.0, 7.0)]);
    let (q, _) = apply_all(&q, None, vec![Command::SetSpeed { id: id.clone(), speed: 0.5, ripple: true }]).unwrap();
    assert_eq!(t(&q), [(0.0, 6.0), (6.0, 1.0), (7.0, 7.0)]);
    let (q, made) = apply_all(&q, None, vec![Command::DuplicateClips { ids: vec![id] }]).unwrap();
    assert_eq!(made.len(), 1);
    assert_eq!(t(&q).len(), 4);
}

#[test]
fn save_reopen_backup_relink_and_collect() {
    let m = counter("a file.mp4", "30", 64, 64, 1.0, X264);
    let d = dir().join("proj");
    let mut p = add(&{ let mut p = presets::template("arabic_rap").unwrap(); p.media.push(m.clone()); p }, media_clip(&m, from_secs(30.0)));
    let f = d.join("My project.mfx");
    let b = d.join("backups");
    store::save(&mut p, &f, Some(&b)).unwrap();
    assert_eq!(store::load(&f).unwrap(), p, "projects reopen exactly as saved");
    p.name = "v2".into();
    store::save(&mut p, &f, Some(&b)).unwrap();
    let old = std::fs::read_dir(b.join(&p.id)).unwrap().next().unwrap().unwrap().path();
    assert_ne!(store::load(&old).unwrap().name, "v2");
    std::fs::write(d.join("bad.mfx"), &std::fs::read(&f).unwrap()[..200]).unwrap();
    assert!(store::load(&d.join("bad.mfx")).is_err());
    let c = store::collect(&p, &d, &|_| {}).unwrap();
    // Move the collected folder: relative paths must still resolve.
    let moved = dir().join("moved");
    std::fs::rename(c.parent().unwrap(), &moved).unwrap();
    std::fs::rename(&m.path, format!("{}.gone", m.path)).unwrap();
    let q = store::load(&moved.join(c.file_name().unwrap())).unwrap();
    assert!(store::missing(&q).is_empty(), "{:?}", q.media);
    let lost = store::load(&f).unwrap();
    assert_eq!(store::missing(&lost).len(), 1);
    assert_eq!(store::find_missing(&lost, &moved).len(), 1);
}

#[test]
fn lut_is_applied() {
    let f = dir().join("swap.cube");
    let mut s = String::from("TITLE \"swap\"\nLUT_3D_SIZE 5\n");
    for b in 0..5 { for g in 0..5 { for r in 0..5 { s += &format!("{} {} {}\n", b as f32 / 4.0, g as f32 / 4.0, r as f32 / 4.0); } } }
    std::fs::write(&f, s).unwrap();
    let c = solid("#ff8000", 0.0, 1.0);
    let id = c.id.clone();
    let p = add(&small(64, 64, 30), c);
    let (p, _) = apply_all(&p, None, vec![Command::AddEffect { clip_id: id, effect: "lut".into(), params: [("asset".to_string(), Param::Str(f.to_string_lossy().into()))].into(), intensity: None, keyframes: Default::default(), id: None }]).unwrap();
    let mut r = renderer();
    let c = px(&r.frame(&p, 0, Opts { w: 64, h: 64, ..Default::default() }).unwrap(), 0.5, 0.5);
    assert!(r.issues.is_empty(), "{:?}", r.issues);
    assert!(c[0] < 3 && (c[1] - 128).abs() < 4 && c[2] > 252, "{c:?}");
}

/// Picture flashes and clicks placed at the same instants must still coincide after export.
#[test]
fn export_is_synchronised_and_matches_preview() {
    let d = dir().join("sync");
    std::fs::create_dir_all(&d).unwrap();
    let src = d.join("flash.mp4");
    media::run("ffmpeg", &["-v", "error", "-y", "-f", "lavfi", "-i", "color=black:s=160x90:r=30:d=4,geq=lum='if(between(mod(N,30),15,16),235,16)':cb=128:cr=128", "-f", "lavfi", "-i", "aevalsrc='if(between(mod(t,1),0.5,0.52),0.8*sin(2*PI*1000*t),0)':s=48000:d=4", "-c:v", "libx264", "-qp", "4", "-c:a", "pcm_s16le", "-f", "mov", &src.to_string_lossy()]).unwrap();
    let m = media::probe(&src.to_string_lossy()).unwrap();
    assert!(m.has_audio);
    let mut p = small(320, 180, 30);
    p.media.push(m.clone());
    let c = media_clip(&m, TPS);
    let id = c.id.clone();
    let p = add(&p, c);
    let (p, _) = apply_all(&p, None, vec![Command::SetSpeed { id, speed: 2.0, ripple: false }]).unwrap();
    let pcm = Arc::new(PcmStore::new(d.join("pcm")));
    let stop = AtomicBool::new(false);
    for (cont, codec) in [("mp4", "h264"), ("mov", "prores"), ("webm", "vp9"), ("mp4", "h265")] {
        let s = ExportSettings { container: cont.into(), codec: codec.into(), width: 320, height: 180, quality: 90, preset: "ultrafast".into(), ..Default::default() };
        let out = d.join(format!("out_{codec}.{cont}"));
        let rep = export::export(&p, &s, &out, &pcm, &d.join("tmp"), "auto", false, &stop, &|_| {}).unwrap_or_else(|e| panic!("{codec}: {e:#}"));
        assert_eq!(rep.frames, 90, "{codec}");
        assert!((rep.duration - 3.0).abs() < 0.05, "{codec}: {}", rep.duration);
        let x = media::probe(&out.to_string_lossy()).unwrap();
        assert!(x.has_audio && (x.width, x.height) == (320, 180));
        // Flashes at 1.25, 1.75, 2.25, 2.75 s (source half-seconds at double speed).
        let pool = FramePool::default();
        let a = pcm.load(&x).unwrap();
        for k in 0..4 {
            let t = 1.25 + k as f64 * 0.5;
            let bright: Vec<f64> = (0..90).filter(|i| { let f = pool.get(&x, Fps::new(30, 1).frame_to_ticks(*i) + 1000, 64, 36, false).unwrap(); f.data[64 * 18 * 4 + 128] > 128 }).map(|i| i as f64 / 30.0).collect();
            let v = bright.iter().map(|b| (b - t).abs()).fold(9.0, f64::min);
            assert!(v < 0.035, "{codec}: flash {t} missing, have {bright:?}");
            let (s0, s1) = (((t - 0.2) * 48000.0) as usize, ((t + 0.2) * 48000.0) as usize);
            let on = (s0..s1).find(|i| a.samples()[*i][0].abs() > 0.2).expect("click missing") as f64 / 48000.0;
            assert!((on - t).abs() < 0.03, "{codec}: click at {on:.3}, flash at {t}");
        }
        // Same picture as the preview, within codec loss.
        let mut r = renderer();
        let prev = r.frame(&p, Fps::new(30, 1).frame_to_ticks(20), Opts { w: 320, h: 180, ..Default::default() }).unwrap();
        let f = pool.get(&x, Fps::new(30, 1).frame_to_ticks(20) + 1000, 320, 180, false).unwrap();
        assert!(differs(&prev, &Image { w: 320, h: 180, rgba: f.data.clone() }) < 4.0);
    }
    // Sound-only, cancel and bad settings.
    let s = ExportSettings { container: "wav".into(), ..Default::default() };
    assert!(export::export(&p, &s, &d.join("o.wav"), &pcm, &d.join("tmp"), "auto", false, &stop, &|_| {}).is_ok());
    let bad = ExportSettings { container: "mp4".into(), codec: "prores".into(), ..Default::default() };
    assert!(export::check(&bad).is_err());
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let e = export::export(&p, &ExportSettings { width: 320, height: 180, ..Default::default() }, &d.join("c.mp4"), &pcm, &d.join("tmp"), "auto", false, &stop, &|_| {});
    assert!(e.is_err() && !d.join("c.mp4").exists());
    assert!(std::fs::read_dir(&d).unwrap().flatten().all(|f| !f.file_name().to_string_lossy().contains(".part.")), "partial files are removed");
}

#[test]
fn colours_survive_export() {
    let d = dir().join("col");
    std::fs::create_dir_all(&d).unwrap();
    let p = add(&small(1280, 720, 30), solid("#c03060", 0.0, 0.3));
    let pcm = Arc::new(PcmStore::new(d.join("pcm")));
    let s = ExportSettings { width: 1280, height: 720, quality: 95, preset: "ultrafast".into(), ..Default::default() };
    let out = d.join("c.mp4");
    export::export(&p, &s, &out, &pcm, &d, "auto", false, &AtomicBool::new(false), &|_| {}).unwrap();
    let m = media::probe(&out.to_string_lossy()).unwrap();
    let f = FramePool::default().get(&m, 0, 1280, 720, false).unwrap();
    let c = &f.data[(720 / 2 * 1280 + 640) * 4..][..3];
    assert!((c[0] as i32 - 0xc0).abs() < 4 && (c[1] as i32 - 0x30).abs() < 4 && (c[2] as i32 - 0x60).abs() < 4, "{c:?}");
}

fn wav(name: &str, s: &[[f32; 2]]) -> Media {
    let raw = dir().join(format!("{name}.raw"));
    let f = dir().join(name);
    std::fs::write(&raw, bytemuck::cast_slice::<_, u8>(s)).unwrap();
    media::run("ffmpeg", &["-v", "error", "-y", "-f", "f32le", "-ar", "48000", "-ac", "2", "-i", &raw.to_string_lossy(), &f.to_string_lossy()]).unwrap();
    media::probe(&f.to_string_lossy()).unwrap()
}

#[test]
fn mixer_is_seamless_and_respects_tracks() {
    let m = wav("tone.wav", &(0..48000 * 3).map(|i| [(i as f32 * 0.05).sin() * 0.25; 2]).collect::<Vec<_>>());
    let store = Arc::new(PcmStore::new(dir().join("pcm2")));
    let mut p = small(320, 180, 30);
    p.media.push(m.clone());
    let (p, made) = apply_all(&p, None, vec![Command::AddClip { track_id: None, clip: media_clip(&m, 0), mode: Place::Free }]).unwrap();
    let mix = |p: &Project, a: i64, n: usize, block: usize| { let mut mx = Mixer::default(); let mut o = vec![[0f32; 2]; n]; for (i, b) in o.chunks_mut(block).enumerate() { mx.mix(p, None, a + (i * block) as i64, b, &store, true); } o };
    let whole = mix(&p, 0, 96000, 96000);
    assert!((whole[1000][0] - (1000f32 * 0.05).sin() * 0.25).abs() < 1e-3);
    // Splitting a clip must not change the sound at all.
    let (q, _) = apply_all(&p, None, vec![Command::SplitClips { ids: vec![made[0].clone()], t: from_secs(1.0) }]).unwrap();
    assert!(mix(&q, 0, 96000, 1024).iter().zip(&whole).all(|(a, b)| (a[0] - b[0]).abs() < 1e-4));
    let tr = p.tracks.iter().find(|t| !t.clips.is_empty()).unwrap().id.clone();
    let (q, _) = apply_all(&p, None, vec![Command::UpdateTrack { id: tr.clone(), patch: serde_json::json!({"volume": -6.0206}) }]).unwrap();
    assert!((mix(&q, 0, 4000, 512)[1000][0] - whole[1000][0] / 2.0).abs() < 1e-3);
    let (q, _) = apply_all(&p, None, vec![Command::UpdateTrack { id: tr, patch: serde_json::json!({"muted": true}) }]).unwrap();
    assert!(mix(&q, 0, 4000, 512).iter().all(|s| s[0] == 0.0));
}

#[test]
fn beat_edit_builds_real_editable_clips() {
    let music = wav("song.wav", &beat::demo_track(120.0, 16.0, 0.0, Some(8.0)));
    let clips: Vec<Media> = (0..3).map(|i| counter(&format!("b{i}.mp4"), "30", 64, 64, 6.0, X264)).collect();
    let store_ = Arc::new(PcmStore::new(dir().join("pcm3")));
    let mut p = small(320, 180, 30);
    p.media.push(music.clone());
    p.media.extend(clips.clone());
    let (p, made) = apply_all(&p, None, vec![Command::AddClip { track_id: None, clip: media_clip(&music, TPS * 2), mode: Place::Free }]).unwrap();
    let a = beat::analyze(store_.load(&music).unwrap().samples()).unwrap();
    assert!((a.bpm - 120.0).abs() < 0.3);
    let (p, _) = apply_all(&p, None, vec![Command::SetBeats { media_id: music.id.clone(), analysis: Some(a) }]).unwrap();
    let all = ["zoom_punch", "camera_shake", "flash", "glitch", "transitions", "text", "overlay", "color", "speed_ramp"].map(String::from).to_vec();
    for pat in ["every_beat", "every_2", "every_4", "strong", "drops", "custom", "random", "cinematic", "aggressive", "music_video"] {
        let o = BeatEdit { music_clip: made[0].clone(), media_ids: clips.iter().map(|c| c.id.clone()).collect(), pattern: pat.into(), actions: all.clone(), ..Default::default() };
        let pl = beat::plan(&p, &o).unwrap_or_else(|e| panic!("{pat}: {e:#}"));
        let (q, _) = apply_all(&p, None, pl.commands).unwrap_or_else(|e| panic!("{pat}: {e:#}"));
        let t = q.tracks.iter().find(|t| t.name == "Beat Edit").unwrap();
        assert!(t.clips.len() > if pat == "drops" { 1 } else { 3 }, "{pat}: {}", t.clips.len());
        assert_eq!((t.clips[0].start, t.clips.last().unwrap().end()), (TPS * 2, TPS * 18), "{pat}");
        for c in &t.clips[1..] {
            let b = (secs(c.start) - 2.0) / 0.5;
            assert!((b - b.round()).abs() * 0.5 < 0.05, "{pat}: cut at {} is off the beat", secs(c.start));
        }
        assert!(q.markers.iter().any(|m| m.kind == "downbeat"));
    }
    // Cutting an existing clip in place.
    let (q, ids) = apply_all(&p, None, vec![Command::AddClip { track_id: Some(vtrack(&p)), clip: { let mut c = media_clip(&clips[0], TPS * 2); c.duration = TPS * 5; c }, mode: Place::Free }]).unwrap();
    let o = BeatEdit { music_clip: made[0].clone(), clip_ids: ids, pattern: "every_2".into(), ..Default::default() };
    let (q, _) = apply_all(&q, None, beat::plan(&q, &o).unwrap().commands).unwrap();
    let t = &q.tracks.iter().find(|t| t.id == vtrack(&q)).unwrap().clips;
    assert_eq!(t.len(), 5, "{:?}", t.iter().map(|c| secs(c.start)).collect::<Vec<_>>());
    assert!(t.windows(2).all(|w| w[0].end() == w[1].start && (w[1].source_in - w[0].source_in - w[0].duration).abs() < 100));
}

#[test]
fn templates_render_and_accept_media() {
    let m = counter("slot.mp4", "30", 64, 64, 4.0, X264);
    let mut r = renderer();
    for t in presets::templates() {
        let mut p = presets::template(t.id).unwrap();
        for f in [0.1, 0.5, 0.9] {
            r.frame(&p, from_secs(t.seconds * f), Opts { w: 192, h: 108, ..Default::default() }).unwrap();
            assert!(r.issues.is_empty(), "{}: {:?}", t.id, r.issues);
        }
        p.media.push(m.clone());
        let slots: Vec<(String, Ticks, Ticks)> = p.tracks.iter().flat_map(|t| &t.clips).filter(|c| matches!(c.content, Content::Placeholder { .. })).map(|c| (c.id.clone(), c.start, c.effects.len() as i64)).collect();
        assert_eq!(slots.len(), t.slots);
        for (id, start, fx) in slots {
            p = apply_all(&p, None, vec![Command::ReplaceMedia { id: id.clone(), media_id: m.id.clone() }]).unwrap().0;
            let c = p.clip(&id).unwrap();
            assert_eq!((c.start, c.effects.len() as i64), (start, fx), "{}: structure is kept", t.id);
        }
    }
}

#[test]
fn layers_follow_their_parent() {
    let mut r = renderer();
    let o = Opts { w: 320, h: 180, ..Default::default() };
    let boxed = |color: &str, x: f64, y: f64| { let mut c = solid(color, 0.0, 2.0); c.transform.scale_x = 0.2; c.transform.scale_y = 0.2; c.transform.x = x; c.transform.y = y; c };
    let (a, b) = (boxed("#ff0000", 0.0, 0.0), boxed("#00ff00", 0.25, 0.0));
    let p = small(320, 180, 30);
    let v: Vec<String> = p.tracks.iter().filter(|t| t.kind == TrackKind::Video).map(|t| t.id.clone()).collect();
    let p = apply_all(&p, None, vec![Command::AddClip { track_id: Some(v[1].clone()), clip: a.clone(), mode: Place::Free }, Command::AddClip { track_id: Some(v[0].clone()), clip: b.clone(), mode: Place::Free }]).unwrap().0;
    let before = r.frame(&p, 0, o).unwrap();
    let p = apply_all(&p, None, vec![Command::SetParent { clip_id: b.id.clone(), parent_id: Some(a.id.clone()), t: 0 }]).unwrap().0;
    assert!(differs(&before, &r.frame(&p, 0, o).unwrap()) < 0.05, "choosing a parent must not move anything");
    let turn = |patch| apply_all(&p, None, vec![Command::PatchClip { id: a.id.clone(), patch }]).unwrap().0;
    // Quarter turn clockwise: the child swings from the right to below. 0.25 of the width is 80 px.
    let i = r.frame(&turn(serde_json::json!({"transform": {"rotation": 90.0}})), 0, o).unwrap();
    assert_eq!(px(&i, 0.5, (90.0 + 80.0) / 180.0), [0, 255, 0]);
    assert_eq!(px(&i, 0.75, 0.5), [0, 0, 0]);
    let i = r.frame(&turn(serde_json::json!({"transform": {"x": -0.25}})), 0, o).unwrap();
    assert_eq!((px(&i, 0.25, 0.5), px(&i, 0.5, 0.5)), ([255, 0, 0], [0, 255, 0]));
    // No loops, and a deleted parent lets go.
    assert!(apply_all(&p, None, vec![Command::SetParent { clip_id: a.id.clone(), parent_id: Some(b.id.clone()), t: 0 }]).is_err());
    let q = apply_all(&p, None, vec![Command::DeleteClips { ids: vec![a.id.clone()], ripple: false }]).unwrap().0;
    assert!(q.clip(&b.id).unwrap().parent.is_none());
    // Letting go leaves the child where it was seen.
    let turned = turn(serde_json::json!({"transform": {"rotation": 90.0}}));
    for cmd in [Command::DeleteClips { ids: vec![a.id.clone()], ripple: false }, Command::SetParent { clip_id: b.id.clone(), parent_id: None, t: 0 }] {
        let q = apply_all(&turned, None, vec![cmd]).unwrap().0;
        assert!(q.clip(&b.id).unwrap().parent.is_none());
        assert_eq!(px(&r.frame(&q, 0, o).unwrap(), 0.5, (90.0 + 80.0) / 180.0), [0, 255, 0]);
    }
    // Solo shows only that layer.
    let q = apply_all(&p, None, vec![Command::UpdateTrack { id: v[0].clone(), patch: serde_json::json!({"solo": true}) }]).unwrap().0;
    let i = r.frame(&q, 0, o).unwrap();
    assert_eq!((px(&i, 0.5, 0.5), px(&i, 0.75, 0.5)), ([0, 0, 0], [0, 255, 0]));
    let back: Project = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(back, p);
}

#[test]
fn folders_keep_their_tracks_together() {
    let mut p = small(320, 180, 30);
    for _ in 0..3 { p = apply_all(&p, None, vec![Command::AddTrack { kind: TrackKind::Video, name: None, index: Some(0), id: None }]).unwrap().0; }
    let id: Vec<String> = p.tracks.iter().map(|t| t.id.clone()).collect();
    let f = serde_json::json!({"folder": {"id": "f", "name": "Titles"}});
    let p = apply_all(&p, None, vec![Command::UpdateTrack { id: id[0].clone(), patch: f.clone() }, Command::UpdateTrack { id: id[1].clone(), patch: f }]).unwrap().0;
    let of = |p: &Project, i: usize| p.tracks.iter().find(|t| t.id == id[i]).unwrap().folder.is_some();
    let into = apply_all(&p, None, vec![Command::MoveTrack { id: id[2].clone(), index: 1 }]).unwrap().0;
    assert!(of(&into, 0) && of(&into, 1) && of(&into, 2));
    let out = apply_all(&p, None, vec![Command::MoveTrack { id: id[0].clone(), index: 3 }]).unwrap().0;
    assert!(!of(&out, 0) && of(&out, 1));
}

fn lyric_lines() -> Vec<mfx_core::lyrics::LyricLine> {
    let mut l = mfx_core::lyrics::parse("WELCOME TO / THE NIGHT\nمن اسوء ل اسوء\n\nذا راي الشارع\nلا تحور");
    mfx_core::lyrics::spread(&mut l, TPS, TPS * 7, &[]).unwrap();
    l
}
fn ink(i: &Image) -> usize {
    i.rgba.chunks(4).filter(|p| p[0] > 120).count()
}

#[test]
fn words_appear_at_their_own_time() {
    let mut r = renderer();
    for t in ["ONE TWO THREE", "من اسوء الايام"] {
        for kind in ["none", "fade", "write", "zoom", "blur", "pop", "wipe"] {
            let mut s = TextSpec { text: t.into(), size: 150.0, shadow_opacity: 0.0, word_times: vec![TPS / 2, TPS, TPS * 3 / 2], word_mode: "appear".into(), ..Default::default() };
            s.anim_in = TextAnim { kind: kind.into(), unit: "char".into(), duration: TPS / 5, stagger: 0.5, amount: 1.0 };
            s.highlight_color = s.color.clone();
            let mut c = Clip::new(Content::Text { text: Box::new(s) }, "t", 0, TPS * 3);
            c.transform.y = 0.0;
            let (p, _) = apply_all(&small(640, 360, 30), None, vec![Command::AddClip { track_id: None, clip: c, mode: Place::Free }]).unwrap();
            let mut n = |s: f64| ink(&r.frame(&p, from_secs(s), Opts { w: 640, h: 360, ..Default::default() }).unwrap());
            let v = [n(0.4), n(0.9), n(1.4), n(2.5)];
            assert_eq!(v[0], 0, "{t} {kind}");
            assert!(v[1] > 50 && v[2] > v[1] + 50 && v[3] > v[2] + 50, "{t} {kind} {v:?}");
        }
    }
}

#[test]
fn motion_blur_follows_movement_only() {
    let mut r = renderer();
    let o = Opts { w: 320, h: 180, ..Default::default() };
    let mut c = solid("#ffffff", 0.0, 2.0);
    (c.transform.scale_x, c.transform.scale_y) = (0.2, 0.2);
    let still = r.frame(&add(&small(320, 180, 30), c.clone()), TPS, o).unwrap();
    c.motion_blur = 1.0;
    assert_eq!(still.rgba, r.frame(&add(&small(320, 180, 30), c.clone()), TPS, o).unwrap().rgba);
    // One frame width per second: about 11 pixels in one frame.
    c.keyframes.insert("x".into(), vec![mfx_core::ease::Key { t: 0, v: -0.5, ease: Ease::Linear }, mfx_core::ease::Key { t: TPS, v: 0.5, ease: Ease::Linear }]);
    let half = |p: &Project, r: &mut Renderer| { let i = r.frame(p, TPS / 2, o).unwrap(); (0..320).filter(|x| { let v = px(&i, *x as f64 / 320.0 + 0.001, 0.5)[0]; (20..235).contains(&v) }).count() };
    let blurred = half(&add(&small(320, 180, 30), c.clone()), &mut r);
    c.motion_blur = 0.0;
    let sharp = half(&add(&small(320, 180, 30), c), &mut r);
    assert!(sharp <= 4 && (14..=26).contains(&blurred), "{sharp} {blurred}");
}

#[test]
fn low_frame_rate_holds_pictures() {
    let mut r = renderer();
    let mut c = Clip::new(Content::Overlay { overlay_id: "bg_gradient".into(), params: [("speed".to_string(), Param::Num(3.0))].into() }, "g", 0, TPS * 2);
    c.effects.push(Effect { id: "e".into(), effect: "low_frame_rate".into(), enabled: true, intensity: 1.0, params: [("fps".to_string(), Param::Num(10.0))].into(), keyframes: Default::default() });
    let p = add(&small(160, 90, 30), c);
    let f: Vec<_> = (0..9).map(|i| r.frame(&p, p.settings.fps.frame_to_ticks(i), Opts { w: 160, h: 90, ..Default::default() }).unwrap().rgba).collect();
    assert!(f[0] == f[1] && f[1] == f[2] && f[2] != f[3] && f[3] == f[5] && f[5] != f[6]);
}

#[test]
fn lyric_styles_build_and_rebuild() {
    use mfx_core::lyrics::{plan, LyricEdit, STYLES};
    let mut r = renderer();
    let base = small(320, 180, 30);
    let before = base.tracks.len();
    let mut p = base.clone();
    for s in STYLES {
        // Each build replaces the one before it, so the style changes everywhere at once.
        let o = LyricEdit { style: s.id.into(), lines: lyric_lines(), folder: p.lyrics.as_ref().map(|l| l.folder.clone()).unwrap_or_default(), ..Default::default() };
        let plan = plan(&p, &o).unwrap();
        let (n, _) = apply_all(&p, None, plan.commands).unwrap();
        let id = n.lyrics.as_ref().unwrap().folder.clone();
        let mine: Vec<&Track> = n.tracks.iter().filter(|t| t.folder.as_ref().is_some_and(|f| f.id == id)).collect();
        assert_eq!(mine.len() + before, n.tracks.len(), "{}", s.id);
        let words: Vec<&Clip> = mine.iter().filter(|t| t.kind == TrackKind::Text).flat_map(|t| &t.clips).collect();
        assert_eq!(words.len(), 4);
        // One font, size rule and colour for every line.
        let look = |c: &Clip| { let Content::Text { text } = &c.content else { panic!() }; (text.font_arabic.clone(), text.font_latin.clone(), text.color.clone(), text.size as i64, text.word_mode.clone()) };
        assert!(words.iter().all(|c| look(c) == look(words[0])), "{}", s.id);
        let a = r.frame(&n, from_secs(2.0), Opts { w: 320, h: 180, ..Default::default() }).unwrap();
        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert!(a.rgba.chunks(4).any(|p| p[0] > 90), "{}", s.id);
        assert!(n.validate().is_empty());
        p = n;
    }
    let none = LyricEdit { lines: mfx_core::lyrics::parse("no times"), ..Default::default() };
    assert!(plan(&base, &none).is_err());
    assert!(mfx_core::lyrics::with_times(&mut mfx_core::lyrics::parse("two words"), &[0], TPS).is_err());
}

#[test]
fn colour_delay_shows_red_first() {
    let mut r = renderer();
    let mut base = small(160, 90, 30);
    let mut c = solid("#ffffff", 0.0, 2.0);
    c.keyframes.insert("opacity".into(), vec![mfx_core::ease::Key { t: 0, v: 0.0, ease: Ease::Hold }, mfx_core::ease::Key { t: TPS, v: 1.0, ease: Ease::Linear }]);
    base = add(&base, c);
    let mut a = Clip::new(Content::Adjustment, "a", 0, TPS * 2);
    a.effects.push(Effect { id: "e".into(), effect: "color_delay".into(), enabled: true, intensity: 1.0, params: [("delay".to_string(), Param::Num(0.1))].into(), keyframes: Default::default() });
    let mut p = base;
    let mut tr = Track::new(TrackKind::Adjustment, "A");
    tr.clips.push(a);
    p.tracks.insert(0, tr);
    let mut at = |s: f64| { let v = px(&r.frame(&p, from_secs(s), Opts { w: 160, h: 90, ..Default::default() }).unwrap(), 0.5, 0.5); [v[0] > 128, v[1] > 128, v[2] > 128] };
    assert_eq!([at(0.9), at(1.05), at(1.15), at(1.3)], [[false; 3], [true, false, false], [true, true, false], [true; 3]]);
}

#[test]
fn classical_arabic_rows_do_not_touch() {
    use mfx_core::lyrics::{plan, LyricEdit};
    let base = small(320, 180, 30);
    let spacing = |font: &str| -> Vec<(bool, f64)> {
        let o = LyricEdit { lines: lyric_lines(), font_arabic: font.into(), ..Default::default() };
        let (n, _) = apply_all(&base, None, plan(&base, &o).unwrap().commands).unwrap();
        n.tracks.iter().flat_map(|t| &t.clips).filter_map(|c| match &c.content {
            Content::Text { text } => Some((text.text.chars().any(mfx_core::text::is_arabic), text.line_spacing)),
            _ => None,
        }).collect()
    };
    let (amiri, lalezar) = (spacing("Amiri"), spacing("Lalezar"));
    assert!(amiri.iter().any(|x| x.0) && amiri.iter().any(|x| !x.0));
    for (a, l) in amiri.iter().zip(&lalezar) {
        assert!(if a.0 { a.1 >= 1.3 } else { a.1 == l.1 }, "{a:?} {l:?}");
        assert!(l.1 < 1.0);
    }
}

#[test]
fn lyric_templates_keep_their_lyrics() {
    let l: Vec<_> = mfx_core::presets::templates().into_iter().filter(|t| t.category == "Lyric videos").collect();
    assert_eq!(l.len(), 2 * mfx_core::lyrics::STYLES.len());
    for t in l {
        let p = mfx_core::presets::template(t.id).unwrap();
        let ly = p.lyrics.as_ref().unwrap();
        assert!(t.id.contains(&ly.style));
        // Updating the template's words replaces its layers and adds nothing twice.
        let plan = mfx_core::lyrics::plan(&p, ly).unwrap();
        assert_eq!(apply_all(&p, None, plan.commands).unwrap().0.tracks.len(), p.tracks.len());
    }
}

#[test]
fn every_animation_takes_keyframes() {
    let text = TextSpec { text: "HELLO".into(), size: 200.0, anim_in: TextAnim { kind: "swoop".into(), unit: "char".into(), duration: TPS, ..Default::default() }, anim_out: TextAnim { kind: "fade".into(), unit: "all".into(), duration: TPS / 2, ..Default::default() }, ..Default::default() };
    let mut c = Clip::new(Content::Text { text: Box::new(text) }, "t", 0, TPS * 4);
    c.transition_in = Some(Transition { kind: "claw_rip".into(), duration: TPS / 2, params: Default::default() });
    let id = c.id.clone();
    let p = Project::new("k", Settings { width: 320, height: 180, ..Default::default() });
    let run = |p: &Project, v: Vec<serde_json::Value>| apply_all(p, None, v.into_iter().map(|x| serde_json::from_value(x).unwrap()).collect()).map(|x| x.0);
    let p = run(&p, vec![json!({"op": "add_clip", "clip": c}), json!({"op": "animation_keys", "clip_id": id, "on": true})]).unwrap();
    let get = |p: &Project| p.tracks[0].clips[0].clone();
    let at = |p: &Project, k: &str| get(p).keyframes.get(k).map(|l| l.iter().map(|k| k.t).collect::<Vec<_>>()).unwrap_or_default();
    assert_eq!((at(&p, "text.in"), at(&p, "text.out"), at(&p, "in.progress")), (vec![0, TPS], vec![TPS * 7 / 2, TPS * 4], vec![0, TPS / 2]));
    // Keyframes look exactly like the automatic animation they replace.
    let auto = run(&p, vec![json!({"op": "animation_keys", "clip_id": id, "on": false})]).unwrap();
    assert!(get(&auto).keyframes.is_empty());
    let mut r = Renderer::new(Arc::new(FramePool::default()), "auto").unwrap();
    for t in [TPS / 5, TPS / 2, TPS * 15 / 4] {
        let o = || Opts { w: 160, h: 90, ..Default::default() };
        assert_eq!(r.frame(&p, t, o()).unwrap().rgba, r.frame(&auto, t, o()).unwrap().rgba);
    }
    // Moving the last keyframe makes the entrance longer; the length slider moves the keyframe.
    let q = run(&p, vec![json!({"op": "remove_keyframe", "clip_id": id, "prop": "text.in", "t": TPS}), json!({"op": "set_keyframe", "clip_id": id, "prop": "text.in", "t": TPS * 2, "v": 1.0, "ease": "bounce"})]).unwrap();
    assert!(matches!(&get(&q).content, Content::Text { text } if text.anim_in.duration == TPS * 2));
    let q = run(&q, vec![json!({"op": "patch_clip", "id": id, "patch": {"content": {"text": {"anim_in": {"duration": TPS}}}}})]).unwrap();
    assert_eq!(at(&q, "text.in"), vec![0, TPS]);
    // Trimming keeps the exit at the end and the entrance at the start.
    let q = run(&q, vec![json!({"op": "trim_clip", "id": id, "edge": "end", "t": TPS * 3})]).unwrap();
    assert_eq!((at(&q, "text.in"), at(&q, "text.out")), (vec![0, TPS], vec![TPS * 5 / 2, TPS * 3]));
    // Numbers of the title and the transition too; anything else is refused.
    let q = run(&q, vec![json!({"op": "set_keyframe", "clip_id": id, "prop": "text.size", "t": 0, "v": 9999.0}), json!({"op": "set_keyframe", "clip_id": id, "prop": "in.angle", "t": 0, "v": 10.0})]).unwrap();
    assert_eq!(get(&q).keyframes["text.size"][0].v, 2000.0);
    for bad in ["text.nope", "overlay.size", "out.progress", "in.nope"] {
        assert!(run(&q, vec![json!({"op": "set_keyframe", "clip_id": id, "prop": bad, "t": 0, "v": 1.0})]).is_err(), "{bad}");
    }
    // Keyframes go with what they move.
    let q = run(&q, vec![json!({"op": "set_transition", "clip_id": id, "edge": "start", "transition": null}), json!({"op": "patch_clip", "id": id, "patch": {"content": {"text": {"anim_out": {"kind": "none"}}}}})]).unwrap();
    assert_eq!(get(&q).keyframes.keys().collect::<Vec<_>>(), ["text.in", "text.size"]);
    // Timed words: one pair each, following new times.
    let w = json!({"content": {"text": {"text": "ONE TWO", "word_mode": "appear", "word_times": [0, TPS]}}});
    let q = run(&q, vec![json!({"op": "patch_clip", "id": id, "patch": w})]).unwrap();
    assert_eq!(get(&q).keyframes["text.in"].last().unwrap().t, TPS * 2);
    assert!(run(&q, vec![json!({"op": "patch_clip", "id": id, "patch": {"content": {"text": {"anim_in": {"kind": "nope"}}}}})]).is_err());
}

#[test]
fn many_renderers_can_start_at_once() {
    let mut p = small(64, 36, 30);
    p.settings.background = "#ff0000".into();
    for _ in 0..3 {
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| assert!(px(&renderer().frame(&p, 0, Opts { w: 64, h: 36, ..Default::default() }).unwrap(), 0.5, 0.5)[0] > 250));
            }
        });
    }
}
