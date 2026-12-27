//! Start to finish through the same calls the window makes: create, import, edit, save, reopen,
//! play, recover, export.
use mfx_app::secrets::Memory;
use mfx_app::{App, Reply};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn dir(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mfx-app-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn start(d: &std::path::Path) -> Arc<App> { App::new(d.join("data"), Box::new(Memory::default())).unwrap() }
fn raw(a: &Arc<App>, c: &str, v: Value) -> Result<Reply, String> { a.call(c, v) }
fn call(a: &Arc<App>, c: &str, v: Value) -> Value {
    match raw(a, c, v) { Ok(Reply::Json(v)) => v, Ok(Reply::Bytes(b, _)) => json!(b), Err(e) => panic!("{c}: {e}") }
}
fn bytes(a: &Arc<App>, c: &str, v: Value) -> Vec<u8> {
    match raw(a, c, v) { Ok(Reply::Bytes(b, _)) => b, Ok(_) => panic!("{c}: no bytes"), Err(e) => panic!("{c}: {e}") }
}
fn job(a: &Arc<App>, id: &Value) -> Value {
    let t = Instant::now();
    loop {
        let l = call(a, "jobs", json!({}));
        let j = l.as_array().unwrap().iter().find(|j| j["id"] == *id).unwrap().clone();
        if j["state"] != "running" { return j }
        assert!(t.elapsed().as_secs() < 100, "job hangs: {j}");
        std::thread::sleep(Duration::from_millis(30));
    }
}
const S: i64 = mfx_core::time::TPS;

#[test]
fn whole_workflow() {
    let d = dir("flow");
    let v = d.join("clip one.mp4").to_string_lossy().into_owned();
    mfx_core::media::run("ffmpeg", &["-v", "error", "-f", "lavfi", "-i", "testsrc2=s=640x360:r=25:d=4", "-f", "lavfi", "-i", "sine=440:d=4", "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", &v]).unwrap();
    let song = d.join("song.wav").to_string_lossy().into_owned();
    let pcm = mfx_core::beat::demo_track(120.0, 12.0, 0.0, Some(6.0));
    std::fs::write(d.join("s.raw"), pcm.iter().flat_map(|s| s.iter().flat_map(|x| x.to_le_bytes())).collect::<Vec<u8>>()).unwrap();
    mfx_core::media::run("ffmpeg", &["-v", "error", "-f", "f32le", "-ar", "48000", "-ac", "2", "-i", &d.join("s.raw").to_string_lossy(), &song]).unwrap();

    let a = start(&d);
    let b = call(&a, "boot", json!({}));
    assert!(b["effects"].as_array().unwrap().len() > 100 && b["recents"].as_array().unwrap().is_empty());
    call(&a, "project_new", json!({"name": "فيلم", "settings": {"width": 1280, "height": 720, "fps": {"num": 30, "den": 1}, "sample_rate": 48000}}));
    std::fs::write(d.join("note.txt"), "x").unwrap();
    let r = call(&a, "import", json!({"paths": [v, song, d.join("note.txt")]}));
    assert_eq!((r["ids"].as_array().unwrap().len(), r["errors"].as_array().unwrap().len()), (2, 1), "{r}");
    assert_eq!(r["suggest"]["width"], 640, "offers to match the first video");
    let p = call(&a, "project", json!({}));
    assert_eq!(p["project"]["settings"]["width"], 1280, "but does not change settings by itself");
    let (mid, sid) = (r["ids"][0].clone(), r["ids"][1].clone());
    assert_eq!(call(&a, "import", json!({"paths": [d.join("clip one.mp4")]}))["ids"][0], mid, "importing twice reuses the item");

    let clip = |id: &str, m: &Value, s: i64, n: i64| json!({"id": id, "name": "c", "start": s, "duration": n, "content": {"type": "media", "media_id": m}});
    call(&a, "edit", json!({"cmds": [{"op": "add_clip", "clip": clip("v1", &mid, 0, 4 * S)}, {"op": "add_clip", "clip": clip("a1", &sid, 0, 12 * S)}], "label": "Add clips"}));
    call(&a, "edit", json!({"cmds": [{"op": "split_clips", "ids": ["v1"], "t": 2 * S}, {"op": "add_effect", "clip_id": "v1", "effect": "glow"}]}));
    let p = call(&a, "project", json!({}));
    assert_eq!(p["undo"].as_array().unwrap().len(), 3);
    assert!(raw(&a, "edit", json!({"cmds": [{"op": "set_speed", "id": "nope", "speed": 2}]})).is_err());

    // Pictures, waveforms and library previews.
    let f = bytes(&a, "frame", json!({"t": S, "w": 640, "h": 360}));
    let (w, h) = (u32::from_le_bytes(f[0..4].try_into().unwrap()), u32::from_le_bytes(f[4..8].try_into().unwrap()));
    assert_eq!((w, h, f.len()), (640, 360, 32 + 640 * 360 * 4));
    assert!(f[32..].chunks(4).any(|p| p[0] > 200 && p[2] < 60));
    let by = bytes(&a, "frame", json!({"t": S, "w": 640, "h": 360, "bypass": "*"}));
    assert_ne!(f[32..], by[32..], "before/after differ");
    for (c, v) in [("strip", json!({"id": mid, "n": 5})), ("sample", json!({"kind": "transition", "id": "spin", "n": 3, "w": 96})), ("sample_project", json!({"kind": "text", "data": b["text_presets"][0]["text"], "w": 160})), ("sample_project", json!({"kind": "look", "data": b["stacks"][0]["effects"], "w": 160})), ("sample_project", json!({"kind": "template", "id": b["templates"][0]["id"], "w": 160}))] {
        let j = bytes(&a, c, v);
        assert_eq!(&j[..3], b"\xff\xd8\xff", "{c}");
    }
    assert_eq!(bytes(&a, "peaks", json!({"id": sid})).len(), 2400);

    // Beats: analyse, correct, plan as a draft, apply.
    let j = job(&a, &call(&a, "beat_analyze", json!({"media_id": sid})));
    assert!((j["detail"]["bpm"].as_f64().unwrap() - 120.0).abs() < 0.5, "{j}");
    call(&a, "beat_correct", json!({"media_id": sid, "bpm": 120.0, "first": 0}));
    call(&a, "beat_markers", json!({"clip_id": "a1"}));
    let r = call(&a, "beat_plan", json!({"options": {"music_clip": "a1", "media_ids": [mid], "pattern": "every_4", "actions": ["zoom_punch", "flash"]}}));
    assert!(r["notes"][0].as_str().unwrap().contains("new clips"));
    let n = |p: &Value| p["project"]["tracks"].as_array().unwrap().iter().map(|t| t["clips"].as_array().unwrap().len()).sum::<usize>();
    let before = n(&call(&a, "project", json!({})));
    assert!(n(&call(&a, "draft_apply", json!({}))) >= before + 5);
    call(&a, "undo", json!({}));

    // Save, change, crash, recover.
    let f = d.join("film.mfx").to_string_lossy().into_owned();
    call(&a, "project_save", json!({"path": f}));
    let saved = call(&a, "project", json!({}));
    assert_eq!(saved["dirty"], false);
    call(&a, "edit", json!({"cmds": [{"op": "add_marker", "t": 77, "label": "unsaved"}]}));
    assert_eq!(call(&a, "project", json!({}))["dirty"], true);
    a.autosave().unwrap();
    drop(a);
    let a = start(&d);
    let b = call(&a, "boot", json!({}));
    assert_eq!(b["recents"][0]["name"], "فيلم");
    let rec = b["recovery"].as_array().unwrap().clone();
    assert_eq!(rec.len(), 1, "{rec:?}");
    let p = call(&a, "recovery_open", json!({"id": rec[0]["id"]}));
    assert!(p["project"]["markers"].as_array().unwrap().iter().any(|m| m["label"] == "unsaved"));
    assert_eq!((p["path"].as_str(), p["dirty"].as_bool()), (Some(f.as_str()), Some(true)));
    // The file on disk is still the last save.
    let p = call(&a, "project_open", json!({"path": f}));
    assert_eq!(p["project"]["tracks"], saved["project"]["tracks"]);
    assert_eq!(p["project"]["beats"], saved["project"]["beats"]);

    // Playback moves and stops.
    call(&a, "play", json!({"from": 0}));
    std::thread::sleep(Duration::from_millis(500));
    let s = call(&a, "player", json!({}));
    assert!(s["playing"] == true && s["t"].as_i64().unwrap() > S / 5, "{s}");
    let f2 = bytes(&a, "frame", json!({"w": 320, "h": 180}));
    assert!(i64::from_le_bytes(f2[8..16].try_into().unwrap()) > 0);
    call(&a, "pause", json!({}));

    // Export through the job queue.
    let out = d.join("out.mp4").to_string_lossy().into_owned();
    let set = json!({"width": 640, "height": 360, "fps": {"num": 30, "den": 1}, "preset": "ultrafast", "range": [0, 2 * S]});
    let c = call(&a, "export_check", json!({"settings": set, "path": out}));
    assert!(c["error"].is_null() && c["frames"] == 60 && c["bytes"].as_u64().unwrap() > 0, "{c}");
    let j = job(&a, &call(&a, "export", json!({"settings": set, "path": out})));
    assert_eq!(j["state"], "done", "{j}");
    assert_eq!(j["detail"]["report"]["frames"], 60);
    let m = mfx_core::media::probe(&out).unwrap();
    assert!(m.has_audio && m.width == 640);
    assert!(raw(&a, "export", json!({"settings": set, "path": v})).unwrap_err().contains("overwrite"));

    // Presets round trip; damaged ones are refused.
    call(&a, "preset_save", json!({"kind": "stack", "name": "Mine", "data": [{"id": "x", "effect": "glow", "intensity": 0.4}]}));
    call(&a, "preset_save", json!({"kind": "template", "name": "My template"}));
    assert!(raw(&a, "preset_save", json!({"kind": "stack", "name": "Bad", "data": [{"id": "x", "effect": "no_such"}]})).is_err());
    let pk = d.join("pack.mfxpreset").to_string_lossy().into_owned();
    assert_eq!(call(&a, "presets_export", json!({"path": pk})), 2);
    assert_eq!(call(&a, "presets_import", json!({"path": pk}))["added"], 2);
    let t = call(&a, "boot", json!({}))["presets"].as_array().unwrap().iter().find(|p| p["kind"] == "template").unwrap()["id"].clone();
    let p = call(&a, "project_new", json!({"name": "From template", "template": t}));
    assert!(p["project"]["media"].as_array().unwrap().is_empty() && p["project"]["tracks"].to_string().contains("placeholder"));

    // Missing media is reported and can be relinked by folder.
    std::fs::create_dir_all(d.join("moved")).unwrap();
    std::fs::rename(&v, d.join("moved/clip one.mp4")).unwrap();
    let p = call(&a, "project_open", json!({"path": f}));
    assert_eq!(p["missing"], json!([mid]));
    assert!(call(&a, "check_project", json!({})).to_string().contains("cannot be found"));
    assert_eq!(call(&a, "relink_folder", json!({"dir": d.join("moved")}))["linked"], 1);
    assert_eq!(call(&a, "project", json!({}))["missing"], json!([]));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn settings_favourites_and_stats() {
    let d = dir("set");
    let a = start(&d);
    call(&a, "settings_set", json!({"patch": {"language": "ar", "layout": {"left": 400}}}));
    assert!(raw(&a, "settings_set", json!({"patch": {"layout": 5}})).is_err());
    call(&a, "fav", json!({"kind": "effect", "id": "glow", "on": true}));
    let s = call(&a, "stats", json!({}));
    assert!(s["gpu"]["name"].is_string() && s["memory_mb"].as_u64().unwrap() > 100, "{s}");
    let x = call(&a, "diagnostics", json!({"path": d.join("diag.json")}));
    assert!(x["ffmpeg"].as_str().unwrap().contains("ffmpeg version"));
    drop(a);
    let b = call(&start(&d), "boot", json!({}));
    assert_eq!((b["settings"]["language"].as_str(), b["settings"]["layout"]["left"].as_i64(), b["settings"]["layout"]["right"].as_i64()), (Some("ar"), Some(400), Some(320)));
    assert_eq!(b["favs"]["effect"][0], "glow");
    let _ = std::fs::remove_dir_all(&d);
}
