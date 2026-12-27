//! `MonsterFX --self-test <folder>`: runs the installed program's own engine end to end and writes
//! the outcome to result.json. Used on clean Windows machines, where no developer tools exist.
use crate::secrets::{Memory, Secrets, System};
use crate::{App, Reply};
use anyhow::{anyhow, ensure, Result};
use mfx_core::media;
use mfx_core::time::TPS;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn call(a: &Arc<App>, c: &str, v: Value) -> Result<Value> {
    match a.call(c, v).map_err(|e| anyhow!("{c}: {e}"))? {
        Reply::Json(v) => Ok(v),
        Reply::Bytes(b, _) => Ok(json!(b.len())),
    }
}
fn wait(a: &Arc<App>, id: Value) -> Result<Value> {
    let t = Instant::now();
    loop {
        let j = call(a, "jobs", json!({}))?.as_array().and_then(|l| l.iter().find(|j| j["id"] == id).cloned()).ok_or_else(|| anyhow!("task vanished"))?;
        match j["state"].as_str() {
            Some("running") => ensure!(t.elapsed().as_secs() < 600, "task did not finish"),
            Some("done") => return Ok(j["detail"].clone()),
            _ => return Err(anyhow!("{}", j["error"])),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Make the media used by the sample project and the self-test.
pub fn demo_media(dir: &Path) -> Result<Vec<String>> {
    std::fs::create_dir_all(dir)?;
    let mut out = vec![];
    for (i, g) in ["mandelbrot=s=1280x720:r=30:start_scale=2.4:end_scale=0.4:end_pts=180", "gradients=s=1280x720:r=30:c0=0x1d2b8f:c1=0xa55cf5:c2=0xf43f5e:n=3:speed=0.02:d=6", "life=s=320x180:r=30:mold=20:ratio=0.2:death_color=0x7c3aed:life_color=0x22d3ee,scale=1280:720:flags=neighbor"].iter().enumerate() {
        let f = dir.join(format!("Shot {}.mp4", i + 1)).to_string_lossy().into_owned();
        media::run("ffmpeg", &["-v", "error", "-y", "-f", "lavfi", "-i", g, "-t", "6", "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p", "-g", "30", &f])?;
        out.push(f);
    }
    let raw = dir.join("music.raw");
    let pcm = mfx_core::beat::demo_track(120.0, 16.0, 0.0, Some(8.0));
    std::fs::write(&raw, pcm.iter().flat_map(|s| s.iter().flat_map(|x| x.to_le_bytes())).collect::<Vec<u8>>())?;
    let f = dir.join("Music 120 BPM.wav").to_string_lossy().into_owned();
    media::run("ffmpeg", &["-v", "error", "-y", "-f", "f32le", "-ar", "48000", "-ac", "2", "-i", &raw.to_string_lossy(), "-c:a", "pcm_s16le", &f])?;
    std::fs::remove_file(raw)?;
    out.push(f);
    Ok(out)
}

/// Build the sample project from generated media: a beat edit with titles, a grade and overlays.
pub fn sample_project(a: &Arc<App>, dir: &Path) -> Result<String> {
    let files = demo_media(&dir.join("Media"))?;
    call(a, "project_new", json!({"name": "Neon Beat (sample)", "settings": {"width": 1280, "height": 720, "fps": {"num": 30, "den": 1}, "sample_rate": 48000}}))?;
    let ids = call(a, "import", json!({"paths": files}))?["ids"].clone();
    let music = ids[3].clone();
    wait(a, call(a, "beat_analyze", json!({"media_id": music}))?)?;
    call(a, "edit", json!({"cmds": [{"op": "add_clip", "clip": {"id": "music", "name": "Music", "start": 0, "duration": 16 * TPS, "content": {"type": "media", "media_id": music}, "audio": {"fade_out": TPS}}}]}))?;
    call(a, "beat_plan", json!({"options": {"music_clip": "music", "media_ids": [ids[0], ids[1], ids[2]], "pattern": "music_video", "actions": ["zoom_punch", "transitions", "flash"], "intensity": 0.6, "markers": true}}))?;
    call(a, "draft_apply", json!({}))?;
    let boot = call(a, "boot", json!({}))?;
    let find = |l: &str, n: &str| boot[l].as_array().and_then(|x| x.iter().find(|p| p["name"] == n)).cloned().ok_or_else(|| anyhow!("missing {n}"));
    let mut t1 = find("text_presets", "Bilingual Title").or_else(|_| find("text_presets", "Cinematic Arabic"))?["text"].clone();
    t1["text"] = "مونستر إف إكس\nMONSTER FX".into();
    let mut t2 = find("text_presets", "Cinematic Arabic")?["text"].clone();
    t2["text"] = "كل نبضة لها صورة".into();
    let grade = find("stacks", "Violet Night")?["effects"].clone();
    call(a, "edit", json!({"label": "Titles and look", "cmds": [
        {"op": "add_clip", "clip": {"id": "title1", "name": "Title", "start": TPS / 2, "duration": 4 * TPS, "content": {"type": "text", "text": t1}}},
        {"op": "add_clip", "clip": {"id": "title2", "name": "Lyric", "start": 9 * TPS, "duration": 4 * TPS, "content": {"type": "text", "text": t2}}},
        {"op": "add_clip", "clip": {"id": "dust", "name": "Dust", "start": 0, "duration": 16 * TPS, "content": {"type": "overlay", "overlay_id": "dust_motes"}, "blend": "screen"}},
        {"op": "add_clip", "clip": {"id": "grade", "name": "Look", "start": 0, "duration": 16 * TPS, "content": {"type": "adjustment"}, "effects": grade}}
    ]}))?;
    let f = dir.join("Neon Beat (sample).mfx").to_string_lossy().into_owned();
    call(a, "project_save", json!({"path": f}))?;
    Ok(f)
}

pub fn run(dir: &Path) -> Value {
    let mut steps: Vec<Value> = vec![];
    let mut good = true;
    let mut step = |name: &str, f: &mut dyn FnMut() -> Result<Value>| {
        let t = Instant::now();
        let r = f();
        good &= r.is_ok();
        steps.push(json!({"step": name, "ok": r.is_ok(), "ms": t.elapsed().as_millis() as u64, "detail": match r { Ok(v) => v, Err(e) => format!("{e:#}").into() }}));
    };
    let _ = std::fs::create_dir_all(dir);
    step("ffmpeg", &mut || Ok(json!({"path": media::tool("ffmpeg"), "version": String::from_utf8_lossy(&media::run("ffmpeg", &["-version"])?).lines().next().unwrap_or("")})));
    step("credential store", &mut || {
        let id = format!("self-test-{}", mfx_core::model::new_id());
        System.set(&id, "value-1")?;
        ensure!(System.get(&id)?.as_deref() == Some("value-1"), "the value read back differs");
        System.remove(&id)?;
        ensure!(System.get(&id)?.is_none(), "the value was not removed");
        Ok(json!(System.place()))
    });
    let mut app = None;
    step("start", &mut || {
        app = Some(App::new(dir.join("data"), Box::new(Memory::default()))?);
        Ok(Value::Null)
    });
    if let Some(a) = app {
        let mut file = String::new();
        step("graphics", &mut || Ok(call(&a, "stats", json!({}))?["gpu"].clone()).and_then(|g| { ensure!(!g.is_null(), "no graphics device"); Ok(g) }));
        step("sample project", &mut || { file = sample_project(&a, &dir.join("Sample"))?; Ok(json!(file)) });
        step("save and reopen", &mut || {
            let one = call(&a, "project", json!({}))?["project"].clone();
            call(&a, "project_open", json!({"path": file}))?;
            let two = call(&a, "project", json!({}))?["project"].clone();
            ensure!(one["tracks"] == two["tracks"] && one["beats"] == two["beats"], "the reopened project differs");
            Ok(json!({"clips": two["tracks"].as_array().map(|t| t.iter().map(|t| t["clips"].as_array().map_or(0, |c| c.len())).sum::<usize>())}))
        });
        step("preview", &mut || {
            let t = Instant::now();
            for i in 0..12 { call(&a, "frame", json!({"t": i * TPS, "w": 1280, "h": 720}))?; }
            Ok(json!({"frames": 12, "average_ms": t.elapsed().as_millis() as u64 / 12}))
        });
        step("playback", &mut || {
            call(&a, "play", json!({"from": 0}))?;
            std::thread::sleep(Duration::from_millis(1500));
            let s = call(&a, "player", json!({}))?;
            call(&a, "pause", json!({}))?;
            ensure!(s["t"].as_i64().unwrap_or(0) > TPS / 2, "playback did not advance: {s}");
            Ok(json!({"seconds": s["t"].as_i64().unwrap_or(0) as f64 / TPS as f64, "audio_device": s["audio"], "note": s["error"]}))
        });
        for (c, k) in [("mp4", "h264"), ("mov", "prores"), ("webm", "vp9")] {
            step(&format!("export {c} {k}"), &mut || {
                let out = dir.join(format!("export.{c}")).to_string_lossy().into_owned();
                let id = call(&a, "export", json!({"path": out, "settings": {"container": c, "codec": k, "width": 1280, "height": 720, "preset": "veryfast", "range": [0, if k == "h264" { 3 * TPS } else { TPS }]}}))?;
                Ok(wait(&a, id)?["report"].clone())
            });
        }
        step("working encoders", &mut || call(&a, "encoders", json!({})));
        a.shutdown();
    }
    let v = json!({"ok": good, "version": crate::VERSION, "os": sysinfo::System::long_os_version(), "steps": steps});
    let _ = mfx_core::store::write_atomic(&dir.join("result.json"), serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes());
    v
}
