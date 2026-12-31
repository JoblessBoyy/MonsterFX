//! Application layer: everything between the engine and the window. The desktop shell and the
//! development server both call `App::call`, so what is tested in one is what runs in the other.
pub mod ai;
pub mod analysis;
pub mod db;
pub mod files;
pub mod player;
mod rpc;
pub mod secrets;
pub mod selftest;
pub mod view;

use anyhow::{anyhow, bail, ensure, Context, Result};
use mfx_core::commands::{apply_all, describe, Command, History};
use mfx_core::media::{FramePool, PcmStore};
use mfx_core::model::*;
use mfx_core::render::Renderer;
use mfx_core::store;
use mfx_core::time::{secs, Ticks};
use parking_lot::{Condvar, Mutex, RwLock};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug)]
pub enum Reply {
    Json(Value),
    Bytes(Vec<u8>, &'static str),
}
impl From<Value> for Reply {
    fn from(v: Value) -> Self {
        Reply::Json(v)
    }
}

pub struct Doc {
    pub hist: History,
    pub path: Option<PathBuf>,
    pub saved: u64,
    /// Revision last written to the recovery folder.
    pub kept: u64,
    pub missing: Vec<String>,
}
/// A change that has been worked out but not accepted.
pub struct Draft {
    pub project: Arc<Project>,
    pub commands: Vec<Command>,
    pub changes: Vec<String>,
    pub scope: Option<String>,
    pub base: u64,
    pub label: String,
    /// ai | beat
    pub source: String,
    /// Chat message the draft belongs to.
    pub message: Option<i64>,
    /// (model, request) for the project's AI log.
    pub log: Option<(String, String)>,
}

#[derive(Clone, Serialize)]
pub struct Job {
    pub id: String,
    pub kind: String,
    pub title: String,
    /// queued | running | done | failed | cancelled
    pub state: String,
    /// 0..1, or negative when the length is unknown.
    pub progress: f64,
    pub detail: Value,
    pub error: Option<String>,
    pub at: i64,
}
#[derive(Default)]
pub struct Jobs {
    list: Mutex<Vec<(Job, Arc<AtomicBool>)>>,
}
#[derive(Default)]
struct Events {
    q: Mutex<(u64, VecDeque<(u64, Value)>)>,
    cv: Condvar,
}
#[derive(Default)]
struct Gpu {
    r: Option<Renderer>,
    prefer: String,
}

pub struct Dirs {
    pub data: PathBuf,
    pub cache: PathBuf,
    pub recovery: PathBuf,
    pub backups: PathBuf,
}

pub struct App {
    pub dirs: Dirs,
    pub db: db::Db,
    pub secrets: Box<dyn secrets::Secrets>,
    pub doc: Mutex<Option<Doc>>,
    pub draft: Mutex<Option<Draft>>,
    pub frames: Arc<FramePool>,
    pub pcm: Arc<PcmStore>,
    pub player: player::Player,
    pub ai: ai::Ai,
    pub jobs: Jobs,
    settings: RwLock<Value>,
    events: Events,
    preview: Mutex<Gpu>,
    library: Mutex<Gpu>,
    /// One export at a time; others wait their turn.
    export_turn: Mutex<()>,
    pub view: view::View,
    pub started: Instant,
    /// Set by the shell when a project file was opened from Explorer.
    pub open_path: Mutex<Option<String>>,
}

fn defaults() -> Value {
    json!({
        "language": "en", "theme": "graphite", "accent": "violet", "density": "comfortable", "mode": "creator", "motion": true,
        "layout": {"left": 340, "right": 320, "bottom": 330, "left_open": true, "right_open": true, "bottom_open": true, "preset": "edit"},
        "timeline": {"snap": true, "ripple": false, "thumbs": true, "waveforms": true, "track_height": 56, "row": 28, "outline": 0, "columns": "both", "follow": true, "beats": true, "image_seconds": 5},
        "playback": {"device": "", "loop": false, "safe_areas": false, "mute_scrub": true},
        "preview": {"quality": "balanced", "adaptive": true},
        "cache": {"limit_gb": 20, "dir": ""},
        "proxy": {"auto": false, "use": true, "above": 1440},
        "gpu": {"backend": "auto", "hw_decode": true, "hw_export_decode": true, "frame_cache_mb": 768},
        "defaults": {"width": 1920, "height": 1080, "fps": {"num": 30, "den": 1}, "sample_rate": 48000, "folder": ""},
        "autosave": {"on": true, "seconds": 60},
        "shortcuts": {},
        "system_fonts": true,
        "updates": {"feed": ""},
        "welcome": {"tour": false, "tips": true},
        "ai": {"assign": {}, "fallback": [], "share_names": true, "share_frames": false, "keep_history": true}
    })
}

/// In-memory log shown on the diagnostics page. Anything that looks like a key is removed.
struct Log(Mutex<VecDeque<String>>);
static LOG: Log = Log(Mutex::new(VecDeque::new()));
impl log::Log for Log {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn || m.level() <= log::Level::Info && m.target().starts_with("mfx")
    }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) || r.target().starts_with("naga") {
            return;
        }
        let t = db::now() / 1000;
        let line = format!("{:02}:{:02}:{:02}Z {:5} {} {}", t / 3600 % 24, t / 60 % 60, t % 60, r.level(), r.target(), secrets::redact(&r.args().to_string(), None));
        let mut q = self.0.lock();
        q.push_back(line);
        if q.len() > 1500 {
            q.pop_front();
        }
    }
    fn flush(&self) {}
}
pub fn log_lines() -> Vec<String> {
    LOG.0.lock().iter().cloned().collect()
}

impl App {
    pub fn new(data: PathBuf, secrets: Box<dyn secrets::Secrets>) -> Result<Arc<Self>> {
        if log::set_logger(&LOG).is_ok() {
            log::set_max_level(log::LevelFilter::Info);
            let old = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |i| {
                log::error!("internal error: {i}");
                old(i);
            }));
        }
        std::fs::create_dir_all(&data).with_context(|| format!("cannot create {}", data.display()))?;
        let db = db::Db::open(Some(&data.join("monsterfx.db"))).context("the settings database cannot be opened")?;
        let mut settings = defaults();
        if let Some(s) = db.get("settings") {
            mfx_core::commands::merge(&mut settings, &s);
        }
        let cache = settings["cache"]["dir"].as_str().filter(|d| !d.is_empty()).map(PathBuf::from).filter(|d| std::fs::create_dir_all(d).is_ok()).unwrap_or(data.join("cache"));
        let dirs = Dirs { recovery: data.join("recovery"), backups: data.join("backups"), cache, data };
        for d in [&dirs.cache, &dirs.recovery, &dirs.backups] {
            std::fs::create_dir_all(d)?;
        }
        let pcm = Arc::new(PcmStore::new(dirs.cache.join("audio")));
        let app = Arc::new(App {
            player: player::Player::new(pcm.clone()),
            frames: Default::default(),
            pcm,
            db,
            secrets,
            doc: Default::default(),
            draft: Default::default(),
            ai: Default::default(),
            jobs: Default::default(),
            settings: RwLock::new(settings),
            events: Default::default(),
            preview: Default::default(),
            library: Default::default(),
            export_turn: Default::default(),
            view: Default::default(),
            started: Instant::now(),
            open_path: Default::default(),
            dirs,
        });
        app.apply_settings();
        log::info!("MonsterFX {VERSION} started");
        let a = app.clone();
        std::thread::Builder::new().name("startup".into()).spawn(move || {
            let f = mfx_core::fonts::Fonts::global();
            f.add_dir(&a.dirs.data.join("fonts"), "user");
            if a.settings()["system_fonts"] == true {
                if let Some(w) = std::env::var_os("WINDIR") {
                    f.add_dir(&PathBuf::from(w).join("Fonts"), "system");
                }
                if let Some(l) = std::env::var_os("LOCALAPPDATA") {
                    f.add_dir(&PathBuf::from(l).join("Microsoft/Windows/Fonts"), "system");
                }
            }
            a.emit("fonts", Value::Null);
            mfx_core::export::encoders();
            a.emit("encoders", Value::Null);
            a.tidy_cache();
        })?;
        let w = Arc::downgrade(&app);
        std::thread::Builder::new().name("autosave".into()).spawn(move || {
            let mut last = Instant::now();
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let Some(a) = w.upgrade() else { return };
                let s = a.settings.read()["autosave"].clone();
                if s["on"] != false && last.elapsed().as_secs() >= s["seconds"].as_u64().unwrap_or(60).max(5) {
                    last = Instant::now();
                    if let Err(e) = a.autosave() {
                        log::error!("autosave failed: {e:#}");
                        a.emit("toast", json!({"level": "error", "text": format!("Autosave failed: {e:#}")}));
                    }
                }
            }
        })?;
        Ok(app)
    }

    // ---- events ----
    pub fn emit(&self, name: &str, v: Value) {
        let mut q = self.events.q.lock();
        q.0 += 1;
        let n = q.0;
        q.1.push_back((n, json!({"name": name, "data": v})));
        if q.1.len() > 4000 {
            q.1.pop_front();
        }
        self.events.cv.notify_all();
    }
    /// Wait for events after `since`. A negative value asks only for the current position.
    fn wait_events(&self, since: i64, ms: u64) -> Value {
        let mut q = self.events.q.lock();
        if since < 0 {
            return json!({"next": q.0, "events": []});
        }
        if q.0 <= since as u64 {
            self.events.cv.wait_for(&mut q, Duration::from_millis(ms.min(25_000)));
        }
        json!({"next": q.0, "events": q.1.iter().filter(|e| e.0 > since as u64).map(|e| &e.1).collect::<Vec<_>>()})
    }

    // ---- settings ----
    pub fn settings(&self) -> Value {
        self.settings.read().clone()
    }
    pub fn set_settings(&self, patch: &Value) -> Result<()> {
        ensure!(patch.is_object(), "invalid settings");
        {
            let mut s = self.settings.write();
            let mut n = s.clone();
            mfx_core::commands::merge(&mut n, patch);
            // Unknown sections or wrong types would come back as broken defaults on the next start.
            for (k, d) in defaults().as_object().unwrap() {
                ensure!(std::mem::discriminant(&n[k]) == std::mem::discriminant(d), "the setting '{k}' has the wrong type");
            }
            self.db.set("settings", &n)?;
            *s = n;
        }
        self.apply_settings();
        self.emit("settings", self.settings());
        Ok(())
    }
    /// Replace a map outright; a merge cannot remove entries.
    pub fn replace_setting(&self, section: &str, key: &str, v: Value) -> Result<()> {
        {
            let mut s = self.settings.write();
            if key.is_empty() { s[section] = v } else { s[section][key] = v }
            self.db.set("settings", &s)?;
        }
        self.emit("settings", self.settings());
        Ok(())
    }
    pub fn reset_settings(&self) -> Result<()> {
        let mut d = defaults();
        d["ai"] = self.settings()["ai"].clone();
        self.db.set("settings", &d)?;
        *self.settings.write() = d;
        self.apply_settings();
        self.emit("settings", self.settings());
        Ok(())
    }
    fn apply_settings(&self) {
        let s = self.settings.read();
        self.frames.hwaccel.store(s["gpu"]["hw_decode"] != false, Relaxed);
        self.frames.use_proxies.store(s["proxy"]["use"] != false, Relaxed);
        self.frames.budget.store(s["gpu"]["frame_cache_mb"].as_u64().unwrap_or(768).clamp(128, 16384) << 20, Relaxed);
        self.player.set_device(s["playback"]["device"].as_str().unwrap_or(""));
        let p = s["gpu"]["backend"].as_str().unwrap_or("auto");
        for g in [&self.preview, &self.library] {
            let mut g = g.lock();
            if g.prefer != p {
                g.prefer = p.into();
                g.r = None;
            }
        }
    }

    // ---- graphics ----
    fn gpu<R>(&self, which: &Mutex<Gpu>, f: impl FnOnce(&mut Renderer) -> Result<R>) -> Result<R> {
        let mut g = which.lock();
        if g.r.is_none() {
            let r = Renderer::new(self.frames.clone(), &g.prefer.clone()).context("graphics could not be started")?;
            log::info!("graphics: {} ({:?})", r.adapter.name, r.adapter.backend);
            g.r = Some(r);
        }
        let r = f(g.r.as_mut().unwrap());
        if let Err(e) = &r {
            let t = format!("{e:#}").to_lowercase();
            if t.contains("graphics device") || t.contains("lost") {
                // Driver reset or laptop GPU switch: start fresh on the next frame.
                log::error!("graphics restarted: {e:#}");
                g.r = None;
            }
        }
        r
    }
    pub fn preview_gpu<R>(&self, f: impl FnOnce(&mut Renderer) -> Result<R>) -> Result<R> {
        self.gpu(&self.preview, f)
    }
    /// A second renderer, so thumbnails never hold up playback.
    pub fn thumb_gpu<R>(&self, f: impl FnOnce(&mut Renderer) -> Result<R>) -> Result<R> {
        self.gpu(&self.library, f)
    }

    // ---- document ----
    pub fn with_doc<R>(&self, f: impl FnOnce(&mut Doc) -> Result<R>) -> Result<R> {
        f(self.doc.lock().as_mut().ok_or_else(|| anyhow!("no project is open"))?)
    }
    pub fn project(&self) -> Result<Arc<Project>> {
        self.with_doc(|d| Ok(d.hist.current.clone()))
    }
    pub fn doc_view(&self) -> Value {
        let d = self.doc.lock();
        let Some(d) = d.as_ref() else { return Value::Null };
        let (u, r) = d.hist.labels();
        json!({"rev": d.hist.revision, "project": *d.hist.current, "path": d.path, "dirty": d.hist.revision != d.saved, "undo": &u[u.len().saturating_sub(60)..], "redo": &r[..r.len().min(60)], "missing": d.missing})
    }
    /// Make a project the open one.
    fn install(self: &Arc<Self>, p: Project, path: Option<PathBuf>, dirty: bool) {
        self.player.pause();
        self.frames.clear();
        self.discard_draft();
        let missing = store::missing(&p);
        for m in p.media.iter().filter(|m| m.kind == MediaKind::Video) {
            let f = self.proxy_path(m);
            self.frames.set_proxy(&m.id, f.is_file().then_some(f));
        }
        let hist = History::new(p);
        let cur = hist.current.clone();
        *self.doc.lock() = Some(Doc { saved: if dirty { u64::MAX } else { 0 }, kept: if dirty { u64::MAX } else { 0 }, hist, path, missing });
        self.player.seek(0);
        self.player.set_project(cur.clone(), None);
        self.view.clear();
        let a = self.clone();
        // Decode sound ahead of time so the first play starts at once.
        std::thread::spawn(move || {
            for m in cur.media.iter().filter(|m| m.has_audio) {
                if a.project().map_or(true, |p| p.id != cur.id) {
                    return;
                }
                if let Err(e) = a.pcm.load(m) {
                    log::warn!("sound of {} could not be read: {e:#}", m.name);
                }
            }
        });
        self.emit("doc", json!({"opened": true}));
    }
    /// Run commands as one undo step.
    pub fn edit(&self, scope: Option<&str>, cmds: Vec<Command>, label: Option<&str>, key: Option<String>) -> Result<Vec<String>> {
        let made = self.with_doc(|d| {
            ensure!(!cmds.is_empty(), "nothing to do");
            let view = &d.hist.current;
            let label = label.map(String::from).unwrap_or_else(|| describe(&cmds[0], view) + &if cmds.len() > 1 { format!(" and {} more", cmds.len() - 1) } else { String::new() });
            let gone: Vec<String> = cmds.iter().filter_map(|c| match c { Command::RemoveMedia { id } | Command::RelinkMedia { id, .. } => Some(id.clone()), _ => None }).collect();
            let (p, made) = apply_all(&d.hist.current, scope, cmds)?;
            d.hist.commit(p, &label, key);
            if !gone.is_empty() {
                gone.iter().for_each(|id| { self.frames.forget(id); self.pcm.forget(id); });
                d.missing = store::missing(&d.hist.current);
            }
            Ok(made)
        })?;
        self.changed();
        Ok(made)
    }
    /// Tell the player about the current project.
    fn changed(&self) {
        let p = self.doc.lock().as_ref().map(|d| d.hist.current.clone());
        if let Some(p) = p {
            let scope = self.view.scope.lock().clone().filter(|s| p.sequence(s).is_some());
            *self.view.scope.lock() = scope.clone();
            if !self.view.draft.load(Relaxed) {
                self.player.set_project(p, scope);
            }
        }
    }
    fn step(&self, undo: bool) -> Result<Option<String>> {
        let l = self.with_doc(|d| {
            let l = if undo { d.hist.undo() } else { d.hist.redo() };
            // A relink may have been undone.
            for m in &d.hist.current.media {
                self.frames.forget(&m.id);
            }
            d.missing = store::missing(&d.hist.current);
            Ok(l)
        })?;
        self.changed();
        Ok(l)
    }

    // ---- drafts ----
    pub fn set_draft(&self, d: Draft) {
        let v = json!({"changes": d.changes, "label": d.label, "source": d.source, "message": d.message, "scope": d.scope});
        *self.draft.lock() = Some(d);
        self.view.show_draft(self, true);
        self.emit("draft", v);
    }
    pub fn discard_draft(&self) {
        let d = self.draft.lock().take();
        if let Some(d) = d {
            self.view.show_draft(self, false);
            self.mark_message(d.message, "discarded");
            self.emit("draft", Value::Null);
        }
    }
    fn mark_message(&self, id: Option<i64>, state: &str) {
        let Some(id) = id else { return };
        let conv = self.db.message_get(id);
        if let Ok(Some(mut meta)) = conv {
            meta["state"] = state.into();
            let _ = self.db.message_meta(id, &meta);
        }
        self.emit("ai", json!({"kind": "state", "id": id, "state": state}));
    }
    pub fn apply_draft(&self) -> Result<()> {
        let Some(d) = self.draft.lock().take() else { bail!("there is nothing to apply") };
        let r = self.with_doc(|doc| {
            let mut p = if doc.hist.revision == d.base {
                (*d.project).clone()
            } else {
                // The project moved on while the proposal was open; replay it on the current state.
                apply_all(&doc.hist.current, d.scope.as_deref(), d.commands.clone()).context("the project changed since this was proposed, and the proposal no longer fits. Ask for it again")?.0
            };
            if let Some((model, request)) = &d.log {
                p.ai_operations.push(AiOperation { at: db::now() as u64, model: model.clone(), request: request.clone(), changes: d.changes.clone() });
            }
            doc.hist.commit(p, &d.label, None);
            Ok(())
        });
        if let Err(e) = r {
            *self.draft.lock() = Some(d);
            return Err(e);
        }
        self.view.show_draft(self, false);
        self.mark_message(d.message, "applied");
        self.emit("draft", Value::Null);
        self.changed();
        self.emit("doc", json!({"opened": false}));
        Ok(())
    }

    // ---- jobs ----
    pub fn job(self: &Arc<Self>, kind: &str, title: &str, detail: Value, f: impl FnOnce(&Arc<App>, &dyn Fn(f64, Value), &AtomicBool) -> Result<Value> + Send + 'static) -> String {
        let id = new_id();
        let stop = Arc::new(AtomicBool::new(false));
        let j = Job { id: id.clone(), kind: kind.into(), title: title.into(), state: "running".into(), progress: -1.0, detail, error: None, at: db::now() };
        {
            let mut l = self.jobs.list.lock();
            l.push((j.clone(), stop.clone()));
            while l.len() > 60 {
                let Some(i) = l.iter().position(|j| j.0.state != "running" && j.0.state != "queued") else { break };
                l.remove(i);
            }
        }
        self.emit("job", json!(j));
        let (app, jid) = (self.clone(), id.clone());
        std::thread::Builder::new().name(format!("job-{kind}")).spawn(move || {
            let last = Mutex::new(Instant::now() - Duration::from_secs(1));
            let on = |p: f64, d: Value| {
                let mut l = last.lock();
                if l.elapsed() > Duration::from_millis(120) {
                    *l = Instant::now();
                    app.update_job(&jid, |j| {
                        j.progress = p;
                        if !d.is_null() { j.detail = d }
                    });
                }
            };
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&app, &on, &stop)));
            let cancelled = stop.load(Relaxed);
            app.update_job(&jid, |j| match r {
                Ok(Ok(v)) => { j.state = "done".into(); j.progress = 1.0; if !v.is_null() { j.detail = v } }
                Ok(Err(_)) if cancelled => j.state = "cancelled".into(),
                Ok(Err(e)) => { j.state = "failed".into(); j.error = Some(format!("{e:#}")); }
                Err(_) => { j.state = "failed".into(); j.error = Some("an internal error stopped this task; details are in the log".into()); }
            });
        }).expect("thread");
        id
    }
    fn update_job(&self, id: &str, f: impl FnOnce(&mut Job)) {
        let mut l = self.jobs.list.lock();
        if let Some(j) = l.iter_mut().find(|j| j.0.id == id) {
            f(&mut j.0);
            if let Some(e) = &j.0.error { log::warn!("{} failed: {e}", j.0.title); }
            let v = json!(j.0);
            drop(l);
            self.emit("job", v);
        }
    }
    pub fn job_list(&self) -> Vec<Job> {
        self.jobs.list.lock().iter().map(|j| j.0.clone()).collect()
    }
    fn cancel_job(&self, id: &str) {
        if let Some(j) = self.jobs.list.lock().iter().find(|j| j.0.id == id) {
            j.1.store(true, Relaxed);
        }
    }

    /// Keep unsaved work before the window goes away.
    pub fn shutdown(&self) {
        let _ = self.autosave();
        self.player.quit();
        self.jobs.list.lock().iter().for_each(|j| j.1.store(true, Relaxed));
        self.ai_stop();
        log::info!("closed");
    }
}

pub(crate) fn poster_time(p: &Project) -> Ticks {
    let d = p.duration();
    p.settings.fps.snap(d / 4).min((d - 1).max(0))
}
pub(crate) fn meta_of(p: &Project) -> Value {
    json!({"name": p.name, "seconds": secs(p.duration()), "width": p.settings.width, "height": p.settings.height, "fps": p.settings.fps.as_f64(), "clips": p.tracks.iter().map(|t| t.clips.len()).sum::<usize>()})
}
pub(crate) fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}
