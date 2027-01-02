//! Projects on disk, imports, thumbnails, proxies, presets, recovery and diagnostics.
use crate::{db, file_name, meta_of, poster_time, App};
use anyhow::{anyhow, bail, ensure, Context, Result};
use mfx_core::commands::Command;
use mfx_core::fx::Kind;
use mfx_core::media::{self, file_key, fnv};
use mfx_core::model::*;
use mfx_core::render::{encode_jpeg, Image, Opts};
use mfx_core::store;
use mfx_core::time::{from_secs, secs};
use mfx_core::{fonts, fx, presets};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;

pub const MEDIA_EXT: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "m4v", "mpg", "mpeg", "mts", "m2ts", "ts", "wmv", "flv", "3gp", "ogv", "gif", "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "tga", "mp3", "wav", "m4a", "aac", "flac", "ogg", "opus", "wma", "aif", "aiff"];
/// Version tag for cached library pictures; changes whenever the shaders do.
fn lib_tag() -> u64 {
    static T: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *T.get_or_init(|| {
        let mut s = String::from(crate::VERSION) + fx::PRELUDE;
        for k in [Kind::Effect, Kind::Transition, Kind::Overlay] {
            fx::list(k).iter().for_each(|d| s += &d.body);
        }
        fnv(s.as_bytes())
    })
}

impl App {
    // ---- projects ----
    pub fn project_new(self: &Arc<Self>, name: &str, settings: Settings, template: Option<&str>) -> Result<()> {
        let mut p = match template {
            Some(id) => match self.db.presets()?.iter().find(|x| x["id"] == id && x["kind"] == "template") {
                Some(u) => serde_json::from_value(u["data"].clone()).context("this template is damaged")?,
                None => presets::template(id)?,
            },
            None => Project::new(name, settings),
        };
        p.id = new_id();
        p.name = if name.trim().is_empty() { "Untitled project".into() } else { name.trim().into() };
        let bad = p.validate();
        ensure!(bad.is_empty(), "{}", bad.join("; "));
        self.install(p, None, template.is_some());
        Ok(())
    }
    pub fn project_open(self: &Arc<Self>, path: &str) -> Result<()> {
        let f = PathBuf::from(path);
        let p = match store::load(&f) {
            Ok(p) => p,
            Err(e) => {
                let copies = self.backups_for(path);
                if copies.is_empty() {
                    return Err(e);
                }
                bail!("{e:#}. {} earlier versions of this project were kept; restore one from Recent projects, Backups.", copies.len());
            }
        };
        self.db.recent_add(path, &p.id, &meta_of(&p))?;
        self.install(p, Some(f), false);
        Ok(())
    }
    pub fn project_save(self: &Arc<Self>, path: Option<&str>) -> Result<String> {
        let (mut p, rev, old) = self.with_doc(|d| Ok(((*d.hist.current).clone(), d.hist.revision, d.path.clone())))?;
        let mut f = path.map(PathBuf::from).or(old.clone()).ok_or_else(|| anyhow!("choose where to save the project"))?;
        if f.extension().is_none_or(|e| !e.eq_ignore_ascii_case(store::EXT)) {
            f = PathBuf::from(format!("{}.{}", f.to_string_lossy(), store::EXT));
        }
        if old.as_ref().is_some_and(|o| *o != f) {
            // Save As makes an independent project: its own recovery, backups and AI history.
            p.id = new_id();
        }
        store::save(&mut p, &f, Some(&self.dirs.backups))?;
        let _ = std::fs::remove_file(self.recovery_file(&p.id));
        let path = f.to_string_lossy().into_owned();
        self.with_doc(|d| {
            let last = d.hist.revision;
            d.path = Some(f);
            d.saved = rev;
            d.kept = rev;
            if d.hist.current.id != p.id {
                // Same content under a new id; not an edit, so it does not enter the history.
                let mut q = (*d.hist.current).clone();
                let _ = std::fs::remove_file(self.recovery_file(&q.id));
                q.id = p.id.clone();
                d.hist.current = Arc::new(q);
            }
            ensure!(last >= rev, "history went backwards");
            Ok(())
        })?;
        self.db.recent_add(&path, &p.id, &meta_of(&p))?;
        let (a, id) = (self.clone(), p.id.clone());
        std::thread::spawn(move || {
            let r = a.poster(&p, 480).and_then(|j| Ok(store::write_atomic(&a.dirs.data.join("posters").join(format!("{id}.jpg")), &j)?));
            if let Err(e) = r {
                log::warn!("project thumbnail: {e:#}");
            }
            a.emit("recent", Value::Null);
        });
        self.emit("doc", json!({"opened": false}));
        Ok(path)
    }
    pub fn project_close(&self) {
        let d = self.doc.lock().take();
        self.discard_draft();
        self.player.pause();
        if let Some(d) = d {
            let _ = std::fs::remove_file(self.recovery_file(&d.hist.current.id));
        }
        self.frames.clear();
        self.view.clear();
        self.emit("doc", json!({"opened": true}));
    }
    pub fn poster(&self, p: &Project, w: u32) -> Result<Vec<u8>> {
        let h = (w * p.settings.height / p.settings.width.max(1)).max(2) & !1;
        let i = self.thumb_gpu(|g| g.frame(p, poster_time(p), Opts { w, h, ..Default::default() }))?;
        encode_jpeg(&i, 84)
    }

    // ---- recovery and backups ----
    fn recovery_file(&self, id: &str) -> PathBuf {
        self.dirs.recovery.join(format!("{id}.json"))
    }
    /// Write unsaved work to the recovery folder. The user's own file is never touched.
    pub fn autosave(&self) -> Result<()> {
        let work = {
            let d = self.doc.lock();
            d.as_ref().filter(|d| d.hist.revision != d.kept && d.hist.revision != d.saved).map(|d| (d.hist.current.clone(), d.path.clone(), d.hist.revision))
        };
        let Some((p, path, rev)) = work else { return Ok(()) };
        let v = json!({"at": db::now(), "pid": std::process::id(), "path": path, "meta": meta_of(&p), "project": *p});
        store::write_atomic(&self.recovery_file(&p.id), v.to_string().as_bytes())?;
        if let Some(d) = self.doc.lock().as_mut() {
            if d.hist.current.id == p.id {
                d.kept = rev;
            }
        }
        self.emit("autosaved", json!({"at": db::now()}));
        Ok(())
    }
    pub fn recovery_list(&self) -> Vec<Value> {
        let open = self.doc.lock().as_ref().map(|d| d.hist.current.id.clone());
        let mut out: Vec<Value> = std::fs::read_dir(&self.dirs.recovery)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let id = e.path().file_stem()?.to_string_lossy().into_owned();
                if e.path().extension()? != "json" || Some(&id) == open.as_ref() {
                    return None;
                }
                let mut v: Value = serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok()?;
                v.as_object_mut()?.remove("project");
                v["id"] = id.into();
                Some(v)
            })
            .collect();
        out.sort_by_key(|v| -v["at"].as_i64().unwrap_or(0));
        out
    }
    pub fn recovery_open(self: &Arc<Self>, id: &str) -> Result<()> {
        ensure!(id.chars().all(|c| c.is_ascii_alphanumeric()), "invalid id");
        let v: Value = serde_json::from_slice(&std::fs::read(self.recovery_file(id)).context("the recovered copy no longer exists")?)?;
        let p = store::parse(v["project"].to_string().as_bytes())?;
        self.install(p, v["path"].as_str().map(PathBuf::from), true);
        Ok(())
    }
    pub fn recovery_discard(&self, id: &str) -> Result<()> {
        ensure!(id.chars().all(|c| c.is_ascii_alphanumeric()), "invalid id");
        std::fs::remove_file(self.recovery_file(id))?;
        Ok(())
    }
    pub fn backups_for(&self, path: &str) -> Vec<Value> {
        let id = self.db.recents().unwrap_or_default().into_iter().find(|r| r["path"] == path).and_then(|r| r["id"].as_str().map(String::from)).unwrap_or_default();
        if id.is_empty() {
            return vec![];
        }
        let mut v: Vec<Value> = std::fs::read_dir(self.dirs.backups.join(id))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let m = e.metadata().ok()?;
                let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
                Some(json!({"file": e.path(), "at": at, "bytes": m.len()}))
            })
            .collect();
        v.sort_by_key(|v| -v["at"].as_i64().unwrap_or(0));
        v
    }
    pub fn backup_open(self: &Arc<Self>, file: &str, path: Option<&str>) -> Result<()> {
        let f = PathBuf::from(file);
        ensure!(f.starts_with(&self.dirs.backups), "that is not a MonsterFX backup");
        let mut p = store::load(&f)?;
        // Relative media paths were written for the original folder.
        if let Some(dir) = path.map(Path::new).and_then(|p| p.parent()) {
            for m in &mut p.media {
                if let Some(r) = m.rel_path.as_ref().map(|r| dir.join(r)).filter(|r| r.is_file() && !Path::new(&m.path).is_file()) {
                    m.path = r.to_string_lossy().into_owned();
                }
            }
        }
        self.install(p, path.map(PathBuf::from), true);
        Ok(())
    }

    // ---- media ----
    /// Probe files (folders are read one level deep) and add them as one undo step.
    pub fn import(self: &Arc<Self>, paths: Vec<String>) -> Result<Value> {
        let p = self.project()?;
        let first = !p.media.iter().any(|m| m.kind == MediaKind::Video);
        let mut files: Vec<PathBuf> = vec![];
        for f in paths.iter().map(PathBuf::from) {
            if f.is_dir() {
                let mut l: Vec<PathBuf> = std::fs::read_dir(&f)?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| MEDIA_EXT.contains(&e.to_string_lossy().to_lowercase().as_str()))).collect();
                l.sort();
                files.extend(l);
            } else {
                files.push(f);
            }
        }
        let mut found: Vec<String> = vec![];
        let mut fresh: Vec<Media> = vec![];
        let mut errors: Vec<Value> = vec![];
        let new: Vec<&PathBuf> = files.iter().filter(|f| match p.media.iter().find(|m| Path::new(&m.path) == f.as_path()) { Some(m) => { found.push(m.id.clone()); false } None => true }).collect();
        for part in new.chunks(4) {
            let r: Vec<_> = std::thread::scope(|s| part.iter().map(|f| { let t = store::clean(f.to_path_buf()).to_string_lossy().into_owned(); s.spawn(move || media::probe(&t)) }).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap_or_else(|_| Err(anyhow!("could not be read")))).collect());
            for (f, r) in part.iter().zip(r) {
                match r {
                    Ok(m) => fresh.push(m),
                    Err(e) => errors.push(json!({"file": file_name(f), "error": format!("{e:#}")})),
                }
            }
        }
        found.extend(fresh.iter().map(|m| m.id.clone()));
        if !fresh.is_empty() {
            let label = if fresh.len() == 1 { format!("Import {}", fresh[0].name) } else { format!("Import {} files", fresh.len()) };
            self.edit(None, fresh.iter().cloned().map(|media| Command::AddMedia { media }).collect(), Some(&label), None)?;
        }
        // Offer to match the first video. Settings never change without being asked.
        let s = &p.settings;
        let suggest = fresh.iter().find(|m| m.kind == MediaKind::Video).filter(|m| first && (m.width != s.width || m.height != s.height || m.fps.is_some_and(|f| (f.as_f64() - s.fps.as_f64()).abs() > 0.01))).map(|m| json!({"name": m.name, "width": m.width & !1, "height": m.height & !1, "fps": m.fps}));
        let cfg = self.settings();
        for m in &fresh {
            if m.has_audio {
                let (a, m) = (self.clone(), m.clone());
                std::thread::spawn(move || { if a.pcm.load(&m).is_ok() { a.emit("peaks", json!({"id": m.id})); } });
            }
            if m.kind == MediaKind::Video && cfg["proxy"]["auto"] == true && m.height as u64 >= cfg["proxy"]["above"].as_u64().unwrap_or(1440) {
                self.proxy(&m.id)?;
            }
        }
        Ok(json!({"ids": found, "errors": errors, "suggest": suggest}))
    }
    pub fn media(&self, id: &str) -> Result<Media> {
        self.project()?.media(id).cloned().or_else(|| self.draft.lock().as_ref().and_then(|d| d.project.media(id).cloned())).ok_or_else(|| anyhow!("that media is not in the project"))
    }
    fn cached(&self, folder: &str, name: &str, make: impl FnOnce() -> Result<Vec<u8>>) -> Result<Vec<u8>> {
        let f = self.dirs.cache.join(folder).join(name);
        if let Ok(b) = std::fs::read(&f) {
            if !b.is_empty() {
                return Ok(b);
            }
        }
        let b = make()?;
        if let Err(e) = store::write_atomic(&f, &b) {
            log::warn!("cache: {e:#}");
        }
        Ok(b)
    }
    pub fn media_strip(&self, id: &str, n: u32, h: u32) -> Result<Vec<u8>> {
        let m = self.media(id)?;
        ensure!(m.kind != MediaKind::Audio, "this file has no picture");
        let (n, h) = (n.clamp(1, 80), h.clamp(24, 360));
        self.cached("strips", &format!("{}-{n}-{h}.jpg", file_key(&m.path)), || media::filmstrip(&m, n, h))
    }
    /// Min/max pairs, 100 per second, as signed bytes.
    pub fn media_peaks(&self, id: &str) -> Result<Vec<u8>> {
        let m = self.media(id)?;
        self.cached("peaks", &format!("{}.pk", file_key(&m.path)), || Ok(media::peaks(self.pcm.load(&m)?.samples(), 100).into_iter().map(|b| b as u8).collect()))
    }
    pub fn proxy_path(&self, m: &Media) -> PathBuf {
        self.dirs.cache.join("proxies").join(format!("{}.mp4", file_key(&m.path)))
    }
    pub fn proxy(self: &Arc<Self>, id: &str) -> Result<String> {
        let m = self.media(id)?;
        ensure!(m.kind == MediaKind::Video, "proxies are only for video");
        let title = format!("Proxy for {}", m.name);
        Ok(self.job("proxy", &title, json!({"media_id": id}), move |a, on, stop| {
            let f = a.proxy_path(&m);
            std::fs::create_dir_all(f.parent().unwrap())?;
            if !f.is_file() {
                media::make_proxy(&m, &f, stop, &|p| on(p, Value::Null))?;
            }
            a.frames.set_proxy(&m.id, Some(f));
            a.emit("proxies", Value::Null);
            Ok(json!({"media_id": m.id}))
        }))
    }
    pub fn relink(self: &Arc<Self>, pairs: Vec<(String, String)>) -> Result<Value> {
        let p = self.project()?;
        let mut cmds = vec![];
        let mut warn = vec![];
        for (id, path) in pairs {
            let old = p.media(&id).ok_or_else(|| anyhow!("that media is not in the project"))?;
            let m = media::probe(&path)?;
            if old.duration > 0 && (m.duration - old.duration).abs() > from_secs(0.2) {
                warn.push(format!("{} lasts {:.1}s; the original lasted {:.1}s", m.name, secs(m.duration), secs(old.duration)));
            }
            cmds.push(Command::RelinkMedia { id, media: m });
        }
        ensure!(!cmds.is_empty(), "no matching files were found");
        let n = cmds.len();
        self.edit(None, cmds, Some("Relink media"), None)?;
        Ok(json!({"linked": n, "warnings": warn}))
    }

    // ---- library pictures ----
    /// `n` frames of an animated preview side by side.
    pub fn sample(&self, kind: &str, id: &str, params: &Params, n: u32, w: u32) -> Result<Vec<u8>> {
        let k = match kind { "effect" => Kind::Effect, "transition" => Kind::Transition, "overlay" => Kind::Overlay, _ => bail!("unknown library") };
        let (n, w) = (n.clamp(1, 24), w.clamp(64, 480) & !1);
        let h = (w * 9 / 16) & !1;
        let name = format!("{kind}-{id}-{n}-{w}-{:x}-{:x}.jpg", fnv(serde_json::to_string(params)?.as_bytes()), lib_tag());
        ensure!(id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "invalid id");
        self.cached("library", &name, || {
            let len = if kind == "transition" { 1.25 } else { 2.0 };
            // A lone frame shows the effect mid-way rather than at its start.
            let at = |i: u32| if n == 1 { if kind == "transition" { 0.75 } else { 0.7 } } else { 0.05 + len * i as f64 / n as f64 };
            let tiles = (0..n).map(|i| self.thumb_gpu(|g| g.sample(k, id, params, at(i), w, h))).collect::<Result<Vec<_>>>()?;
            encode_jpeg(&strip(&tiles), 80)
        })
    }
    /// Text styles, looks and templates.
    pub fn sample_project(&self, kind: &str, id: &str, data: &Value, n: u32, w: u32) -> Result<Vec<u8>> {
        let (n, w) = (n.clamp(1, 24), w.clamp(64, 640) & !1);
        let name = format!("{kind}-{:x}-{n}-{w}-{:x}.jpg", fnv(format!("{id}{data}").as_bytes()), lib_tag());
        self.cached("library", &name, || {
            let mut p;
            let mut span = (0.0, 2.6);
            match kind {
                "text" => {
                    let t: TextSpec = serde_json::from_value(data.clone())?;
                    p = Project::new("s", Settings { width: 960, height: 540, ..Default::default() });
                    let bg = Clip::new(Content::Overlay { overlay_id: "bg_gradient".into(), params: [("color".to_string(), Param::Str("#17142b".into())), ("color2".into(), Param::Str("#2a1f52".into())), ("color3".into(), Param::Str("#111827".into()))].into() }, "", 0, from_secs(8.0));
                    let v = p.tracks.iter().position(|t| t.kind == TrackKind::Video).unwrap();
                    p.tracks[v].clips.push(bg);
                    let mut t = t;
                    t.size = t.size.min(1900.0 / t.text.lines().map(|l| l.chars().count()).max().unwrap_or(1).max(4) as f64 * 1.5).max(40.0) * 1.35;
                    let mut c = Clip::new(Content::Text { text: Box::new(t) }, "", 0, from_secs(3.4));
                    c.transform.fit = "fit".into();
                    p.tracks[0].clips.push(c);
                    if n == 1 { span = (1.8, 0.0) }
                }
                "look" => {
                    let e: Vec<Effect> = serde_json::from_value(data.clone())?;
                    p = presets::template("travel_diary").or_else(|_| presets::template(presets::templates()[0].id))?;
                    p.tracks.retain(|t| t.kind == TrackKind::Video);
                    p.settings.width = 480;
                    p.settings.height = 270;
                    p.tracks = vec![Track::new(TrackKind::Adjustment, "a"), Track::new(TrackKind::Overlay, "o"), Track::new(TrackKind::Video, "v")];
                    let ov = |id: &str| Clip::new(Content::Overlay { overlay_id: id.into(), params: Default::default() }, "", 0, from_secs(8.0));
                    p.tracks[2].clips.push(Clip { content: Content::Overlay { overlay_id: "bg_gradient".into(), params: [("color".to_string(), Param::Str("#7fa6c9".into())), ("color2".into(), Param::Str("#e0a37e".into())), ("color3".into(), Param::Str("#2f4a3a".into()))].into() }, ..ov("bg_gradient") });
                    p.tracks[1].clips.push(ov("smoke_drift"));
                    let mut a = Clip::new(Content::Adjustment, "", 0, from_secs(8.0));
                    a.effects = e;
                    p.tracks[0].clips.push(a);
                    if n == 1 { span = (0.7, 0.0) }
                }
                "template" => {
                    p = if data.is_object() { serde_json::from_value(data.clone())? } else { presets::template(id)? };
                    let d = secs(p.duration());
                    span = if n == 1 { (d * 0.12 + 0.28, 0.0) } else { (0.1, d - 0.2) };
                }
                "lyrics" => {
                    use mfx_core::lyrics as ly;
                    let base = Project::new("s", Settings { width: 960, height: 540, ..Default::default() });
                    let mut l = ly::parse("SAY IT / LOUD\n\nصوتك / أعلى");
                    ly::spread(&mut l, from_secs(0.1), from_secs(3.4), &[])?;
                    let plan = ly::plan(&base, &ly::LyricEdit { style: id.into(), lines: l, size: 1.5, ..Default::default() })?;
                    p = mfx_core::commands::apply_all(&base, None, plan.commands)?.0;
                    span = if n == 1 { (1.3, 0.0) } else { (0.0, 3.3) };
                }
                _ => bail!("unknown library"),
            }
            let bad = p.validate();
            ensure!(bad.is_empty(), "{}", bad.join("; "));
            let (pw, ph) = (p.settings.width, p.settings.height);
            // Every tile is 16:9; tall projects are fitted inside.
            let th = (w * 9 / 16) & !1;
            let k = (w as f64 / pw as f64).min(th as f64 / ph as f64);
            let (iw, ih) = (((pw as f64 * k) as u32).max(2) & !1, ((ph as f64 * k) as u32).max(2) & !1);
            let tiles = (0..n)
                .map(|i| {
                    let t = from_secs(span.0 + span.1 * i as f64 / n as f64);
                    let f = self.thumb_gpu(|g| g.frame(&p, t, Opts { w: iw, h: ih, ..Default::default() }))?;
                    let mut o = Image { w, h: th, rgba: [10u8, 10, 14, 255].repeat((w * th) as usize) };
                    let (dx, dy) = ((w - iw) / 2, (th - ih) / 2);
                    for y in 0..ih {
                        let d = (((y + dy) * w + dx) * 4) as usize;
                        o.rgba[d..d + (iw * 4) as usize].copy_from_slice(&f.rgba[(y * iw * 4) as usize..][..(iw * 4) as usize]);
                    }
                    Ok(o)
                })
                .collect::<Result<Vec<_>>>()?;
            encode_jpeg(&strip(&tiles), 82)
        })
    }

    // ---- presets ----
    /// Check preset data by really using it, so a broken file cannot enter the library.
    pub fn check_preset(&self, kind: &str, data: &Value) -> Result<()> {
        let try_clip = |f: &dyn Fn(&mut Clip) -> Result<()>| -> Result<()> {
            let mut c = Clip::new(Content::Solid { color: "#000000".into() }, "x", 0, from_secs(4.0));
            f(&mut c)?;
            let p = Project::new("x", Default::default());
            mfx_core::commands::apply_all(&p, None, vec![Command::AddClip { track_id: None, clip: c, mode: Default::default() }]).map(|_| ())
        };
        let part = |v: &Value| v.clone();
        match kind {
            "stack" => {
                let e: Vec<Effect> = serde_json::from_value(part(data))?;
                ensure!(!e.is_empty(), "there are no effects to save");
                try_clip(&|c| { c.effects = e.clone(); Ok(()) })
            }
            "text" => {
                let t: TextSpec = serde_json::from_value(part(data))?;
                try_clip(&|c| { c.content = Content::Text { text: Box::new(t.clone()) }; Ok(()) })
            }
            "overlay" => {
                let c: Content = serde_json::from_value(part(&data["content"]))?;
                ensure!(matches!(c, Content::Overlay { .. }), "not an overlay");
                try_clip(&|k| { k.content = c.clone(); if let Some(b) = data["blend"].as_str() { k.blend = b.into() } Ok(()) })
            }
            "transition" => {
                let t: Transition = serde_json::from_value(part(data))?;
                try_clip(&|c| { c.transition_in = Some(t.clone()); Ok(()) })
            }
            "chain" => {
                let l: Vec<AudioFx> = serde_json::from_value(part(data))?;
                ensure!(!l.is_empty(), "there are no processors to save");
                try_clip(&|c| { c.audio.chain = l.clone(); Ok(()) })
            }
            "speed" => {
                let l: Vec<SpeedPoint> = serde_json::from_value(part(data))?;
                ensure!(l.len() >= 2 && l.iter().all(|p| p.speed.is_finite() && p.speed > 0.0 && (0.0..=1.0).contains(&p.at)), "not a valid speed curve");
                Ok(())
            }
            "beat" => serde_json::from_value::<mfx_core::beat::BeatEdit>(part(data)).map(|_| ()).map_err(Into::into),
            "export" => mfx_core::export::check(&serde_json::from_value(part(data))?),
            "template" => {
                let p: Project = serde_json::from_value(part(data))?;
                let bad = p.validate();
                ensure!(bad.is_empty(), "{}", bad.join("; "));
                Ok(())
            }
            _ => bail!("unknown kind of preset '{kind}'"),
        }
    }
    /// Turn the open project into a template: footage becomes empty slots.
    pub fn as_template(&self) -> Result<Value> {
        let mut p = (*self.project()?).clone();
        let kinds: std::collections::HashMap<String, MediaKind> = p.media.iter().map(|m| (m.id.clone(), m.kind)).collect();
        let mut n = 0;
        let lists = p.sequences.iter_mut().map(|s| &mut s.tracks);
        for t in std::iter::once(&mut p.tracks).chain(lists).flatten() {
            t.clips.retain(|c| c.media_id().is_none_or(|m| kinds.get(m) != Some(&MediaKind::Audio)) && !(t.kind.is_audio() && c.media_id().is_some()));
            for c in &mut t.clips {
                if c.media_id().is_some() {
                    n += 1;
                    c.content = Content::Placeholder { label: format!("Drop shot {n}"), hue: (n as f64 * 0.17) % 1.0 };
                    c.name = format!("Slot {n}");
                    c.source_in = 0;
                }
            }
        }
        p.media.clear();
        p.beats.clear();
        p.markers.clear();
        p.ai_operations.clear();
        ensure!(p.duration() > 0, "the timeline is empty");
        Ok(json!(p))
    }
    pub fn presets_export(&self, ids: &[String], path: &str) -> Result<usize> {
        let l: Vec<Value> = self.db.presets()?.into_iter().filter(|p| ids.is_empty() || ids.iter().any(|i| p["id"] == i.as_str())).map(|p| json!({"kind": p["kind"], "name": p["name"], "data": p["data"]})).collect();
        ensure!(!l.is_empty(), "there are no presets to export");
        store::write_atomic(Path::new(path), serde_json::to_string_pretty(&json!({"format": "monsterfx-presets", "version": 1, "items": l}))?.as_bytes())?;
        Ok(l.len())
    }
    pub fn presets_import(&self, path: &str) -> Result<Value> {
        let len = std::fs::metadata(path)?.len();
        ensure!(len < 64 << 20, "this file is too large to be a preset pack");
        let v: Value = serde_json::from_slice(&std::fs::read(path)?).context("this is not a MonsterFX preset file")?;
        ensure!(v["format"] == "monsterfx-presets", "this is not a MonsterFX preset file");
        let mut n = 0;
        let mut skipped = vec![];
        for i in v["items"].as_array().into_iter().flatten() {
            let (k, name) = (i["kind"].as_str().unwrap_or(""), i["name"].as_str().unwrap_or("Preset"));
            match self.check_preset(k, &i["data"]) {
                Ok(()) => { self.db.preset_save(&new_id(), k, name, &i["data"])?; n += 1; }
                Err(e) => skipped.push(format!("{name}: {e:#}")),
            }
        }
        Ok(json!({"added": n, "skipped": skipped}))
    }

    // ---- fonts and assets ----
    pub fn font_install(&self, paths: &[String]) -> Result<Vec<String>> {
        let dir = self.dirs.data.join("fonts");
        std::fs::create_dir_all(&dir)?;
        let mut out = vec![];
        for p in paths {
            let src = Path::new(p);
            // Check before copying, so a bad file never reaches the font folder.
            let fam = fonts::Fonts::bundled().add_file(src, "user")?;
            let to = dir.join(file_name(src));
            std::fs::copy(src, &to)?;
            fonts::Fonts::global().add_file(&to, "user")?;
            out.push(fam);
        }
        self.emit("fonts", Value::Null);
        Ok(out)
    }
    pub fn asset_add(&self, paths: &[String], category: &str, licence: &str) -> Result<usize> {
        ensure!(!category.trim().is_empty(), "choose a category");
        let dir = self.dirs.data.join("assets");
        std::fs::create_dir_all(&dir)?;
        for p in paths {
            let m = media::probe(p)?;
            let id = new_id();
            let ext = Path::new(p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let to = dir.join(format!("{id}.{ext}"));
            std::fs::copy(p, &to)?;
            let to = to.to_string_lossy().into_owned();
            let m = Media { path: to.clone(), ..m };
            self.db.asset_add(&id, &m.name, category.trim(), &to, licence.trim(), &json!(m))?;
        }
        Ok(paths.len())
    }
    pub fn asset_strip(&self, id: &str, n: u32, h: u32) -> Result<Vec<u8>> {
        let a = self.db.assets()?.into_iter().find(|a| a["id"] == id).ok_or_else(|| anyhow!("that asset was removed"))?;
        let m: Media = serde_json::from_value(a["media"].clone())?;
        self.cached("strips", &format!("{}-{n}-{h}.jpg", file_key(&m.path)), || media::filmstrip(&m, n.clamp(1, 24), h.clamp(24, 360)))
    }

    // ---- cache and diagnostics ----
    pub fn tidy_cache(&self) {
        let gb = self.settings()["cache"]["limit_gb"].as_f64().unwrap_or(20.0).max(0.5);
        media::trim_cache(&self.dirs.cache, (gb * (1u64 << 30) as f64) as u64);
    }
    pub fn cache_info(&self) -> Value {
        fn size(d: &Path) -> u64 {
            std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.metadata().map_or(0, |m| if m.is_dir() { size(&e.path()) } else { m.len() })).sum()
        }
        let l: Vec<Value> = ["audio", "strips", "peaks", "library", "proxies"].iter().map(|k| json!({"id": k, "bytes": size(&self.dirs.cache.join(k))})).collect();
        json!({"dir": self.dirs.cache, "parts": l})
    }
    pub fn cache_clear(&self, part: &str) -> Result<()> {
        ensure!(["audio", "strips", "peaks", "library", "proxies"].contains(&part), "unknown cache");
        if part == "audio" {
            self.player.pause();
            if let Ok(p) = self.project() { p.media.iter().for_each(|m| self.pcm.forget(&m.id)); }
        }
        if part == "proxies" {
            if let Ok(p) = self.project() { p.media.iter().for_each(|m| self.frames.set_proxy(&m.id, None)); }
        }
        let d = self.dirs.cache.join(part);
        for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            // A file still mapped by the mixer stays until the next clear.
            let _ = std::fs::remove_file(f.path());
        }
        Ok(())
    }
    pub fn stats(&self) -> Value {
        use sysinfo::{ProcessesToUpdate, System};
        static SYS: parking_lot::Mutex<Option<System>> = parking_lot::Mutex::new(None);
        let mut g = SYS.lock();
        let s = g.get_or_insert_with(System::new);
        s.refresh_memory();
        s.refresh_cpu_usage();
        let pid = sysinfo::Pid::from_u32(std::process::id());
        s.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
        let me = s.process(pid);
        let (fb, fc, fs) = self.frames.stats();
        let gpu = self.preview_gpu(|r| Ok(json!({"name": r.adapter.name, "backend": format!("{:?}", r.adapter.backend), "kind": format!("{:?}", r.adapter.device_type), "driver": r.adapter.driver_info, "used_mb": r.gpu_bytes() >> 20})));
        json!({"cpu": s.global_cpu_usage().round(), "cores": s.cpus().len(), "memory_mb": s.total_memory() >> 20, "memory_used_mb": s.used_memory() >> 20, "app_mb": me.map_or(0, |p| p.memory() >> 20), "app_cpu": me.map_or(0.0, |p| p.cpu_usage().round()),
            "gpu": gpu.as_ref().ok(), "gpu_error": gpu.as_ref().err().map(|e| format!("{e:#}")), "nvidia": nvidia(),
            "frames": {"mb": fb >> 20, "count": fc, "decoders": fs}, "preview": self.view.report(), "audio_error": self.player.status().error, "uptime": self.started.elapsed().as_secs()})
    }
    /// Report to attach to a bug. Contains no keys, prompts, file paths or media names.
    pub fn diagnostics(&self) -> Value {
        let conns: Vec<Value> = self.conns().unwrap_or_default().iter().map(|c| json!({"provider": c.provider, "encrypted": c.base_url.starts_with("https"), "model": c.model, "models": c.models.len(), "checked": c.checked, "timeout": c.timeout, "retries": c.retries})).collect();
        let ff = media::run("ffmpeg", &["-version"]).map(|v| String::from_utf8_lossy(&v).lines().next().unwrap_or("").to_string()).unwrap_or_else(|e| format!("missing: {e:#}"));
        let mut s = self.settings();
        for (a, b) in [("defaults", "folder"), ("cache", "dir"), ("updates", "feed"), ("playback", "device")] {
            s[a][b] = Value::Null;
        }
        let home = std::env::var("USERPROFILE").or(std::env::var("HOME")).unwrap_or_default();
        let hide = |l: String| if home.len() > 3 { l.replace(&home, "~").replace(&home.replace('\\', "\\\\"), "~") } else { l };
        let project = self.project().ok().map(|p| { let mut m = meta_of(&p); m["name"] = Value::Null; m["media"] = p.media.iter().map(|m| json!({"kind": m.kind, "codec": m.codec, "width": m.width, "height": m.height, "seconds": secs(m.duration)})).collect(); m });
        json!({"app": "MonsterFX", "version": crate::VERSION, "os": sysinfo::System::long_os_version(), "stats": self.stats(), "ffmpeg": ff, "encoders": mfx_core::export::encoders(), "settings": s, "ai_connections": conns, "ai_requests": self.ai.client.log.lock().iter().map(|l| { let mut v = json!(l); v["connection"] = Value::Null; v["error"] = l.error.as_ref().map(|e| hide(crate::secrets::redact(e, None))).into(); v }).collect::<Vec<_>>(), "project": project, "log": crate::log_lines().into_iter().map(hide).collect::<Vec<_>>()})
    }
}

/// Load and memory of an NVIDIA card, asked for at most every three seconds.
fn nvidia() -> Value {
    use std::time::{Duration, Instant};
    static LAST: parking_lot::Mutex<Option<(Instant, Value)>> = parking_lot::Mutex::new(None);
    static GONE: AtomicBool = AtomicBool::new(false);
    if GONE.load(Relaxed) {
        return Value::Null;
    }
    let mut l = LAST.lock();
    if let Some((t, v)) = l.as_ref().filter(|l| l.0.elapsed() < Duration::from_secs(3)) {
        let _ = t;
        return v.clone();
    }
    let mut c = std::process::Command::new("nvidia-smi");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let v = match c.args(["--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu", "--format=csv,noheader,nounits"]).output() {
        Ok(o) if o.status.success() => {
            let t = String::from_utf8_lossy(&o.stdout);
            let n: Vec<f64> = t.lines().next().unwrap_or("").split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if n.len() == 4 { json!({"load": n[0], "used_mb": n[1], "total_mb": n[2], "temp": n[3]}) } else { Value::Null }
        }
        _ => { GONE.store(true, Relaxed); Value::Null }
    };
    *l = Some((Instant::now(), v.clone()));
    v
}

fn strip(t: &[Image]) -> Image {
    let (w, h, n) = (t[0].w, t[0].h, t.len() as u32);
    let mut o = Image { w: w * n, h, rgba: vec![0; (w * n * h * 4) as usize] };
    for (i, t) in t.iter().enumerate() {
        for y in 0..h {
            let d = ((y * w * n + i as u32 * w) * 4) as usize;
            o.rgba[d..d + (w * 4) as usize].copy_from_slice(&t.rgba[(y * w * 4) as usize..][..(w * 4) as usize]);
        }
    }
    o
}
