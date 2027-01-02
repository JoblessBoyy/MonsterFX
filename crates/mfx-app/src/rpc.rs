//! Every request the interface can make.
use crate::ai::agent::Ask;
use crate::{db, file_name, meta_of, App, Draft, Reply};
use anyhow::{anyhow, bail, ensure, Context, Result};
use mfx_core::beat::{self, BeatEdit};
use mfx_core::commands::{apply_all, Command};
use mfx_core::model::*;
use mfx_core::time::{secs, Ticks, TPS};
use mfx_core::{audio, export, fonts, fx, presets, store};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct Args(Value);
impl Args {
    fn get<T: DeserializeOwned>(&self, k: &str) -> Result<T> {
        serde_json::from_value(self.0.get(k).cloned().unwrap_or(Value::Null)).with_context(|| format!("'{k}' is missing or invalid"))
    }
    fn opt<T: DeserializeOwned>(&self, k: &str) -> Option<T> {
        self.0.get(k).filter(|v| !v.is_null()).and_then(|v| serde_json::from_value(v.clone()).ok())
    }
    fn s(&self, k: &str) -> Result<String> {
        self.get(k)
    }
}

impl App {
    /// Run one request. Errors are complete sentences meant for the user.
    pub fn call(self: &Arc<Self>, cmd: &str, args: Value) -> Result<Reply, String> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.dispatch(cmd, Args(args)))).unwrap_or_else(|_| Err(anyhow!("an internal error stopped this action; details are in the log"))).map_err(|e| {
            let t = crate::secrets::redact(&format!("{e:#}"), None);
            log::warn!("{cmd}: {t}");
            t
        })
    }

    fn dispatch(self: &Arc<Self>, cmd: &str, a: Args) -> Result<Reply> {
        let ok = || Ok(Reply::Json(Value::Null));
        let jpg = |b: Vec<u8>| Ok(Reply::Bytes(b, "image/jpeg"));
        Ok(match cmd {
            // ---- start-up ----
            "boot" => json!({
                "version": crate::VERSION, "tps": TPS, "settings": self.settings(), "os": std::env::consts::OS,
                "effects": fx::effects(), "transitions": fx::transitions(), "overlays": fx::overlays(), "blend_modes": fx::BLEND_MODES,
                "clip_props": CLIP_PROPS, "text_props": TEXT_PROPS, "eases": ["linear", "hold", "ease_in", "ease_out", "ease_in_out", "back", "bounce", "elastic"],
                "stacks": presets::stacks(), "text_presets": presets::text_presets(), "chains": presets::chains(), "templates": presets::templates(),
                "speed_ramps": presets::speed_ramps(), "audio": audio::dsp::list(), "lyric_styles": mfx_core::lyrics::STYLES, "text_default": TextSpec::default(),
                "fonts": fonts::Fonts::global().families(), "favs": self.db.favs()?, "presets": self.db.presets()?, "assets": self.db.assets()?,
                "recents": self.db.recents()?, "recovery": self.recovery_list(), "media_ext": crate::files::MEDIA_EXT,
                "open": self.open_path.lock().take(), "sample": std::env::current_exe().is_ok_and(|p| p.parent().is_some_and(|d| d.join("sample").is_dir())), "data_dir": self.dirs.data,
            })
            .into(),
            "events" => self.wait_events(a.get("since")?, a.opt("ms").unwrap_or(20_000)).into(),
            "log" => json!(crate::log_lines()).into(),
            "report" => { log::warn!("interface: {}", a.s("text")?.chars().take(2000).collect::<String>()); return ok() }

            // ---- settings ----
            "settings_set" => { self.set_settings(&a.get("patch")?)?; self.settings().into() }
            "settings_replace" => { self.replace_setting(&a.s("section")?, &a.opt::<String>("key").unwrap_or_default(), a.get("value")?)?; self.settings().into() }
            "settings_reset" => { self.reset_settings()?; self.settings().into() }
            "audio_devices" => json!(crate::player::devices()).into(),
            "fav" => { self.db.fav(&a.s("kind")?, &a.s("id")?, a.get("on")?)?; self.db.favs()?.into() }

            // ---- projects ----
            "project_new" => { self.project_new(&a.s("name")?, a.opt("settings").unwrap_or_default(), a.opt::<String>("template").as_deref())?; self.doc_view().into() }
            "project_open" => { self.project_open(&a.s("path")?)?; self.doc_view().into() }
            "project_save" => json!({"path": self.project_save(a.opt::<String>("path").as_deref())?}).into(),
            "project_close" => { self.project_close(); return ok() }
            "project" => self.doc_view().into(),
            // The sample that comes with the program, copied so that edits never touch the installed one.
            "sample_copy" => {
                let from = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("sample"))).filter(|p| p.is_dir()).context("the sample project is not installed")?;
                let to = self.dirs.data.join("Sample project");
                if !to.is_dir() {
                    copy_tree(&from, &to)?;
                }
                let f = std::fs::read_dir(&to)?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "mfx")).context("the sample project is not installed")?;
                json!(f).into()
            }
            "project_peek" => json!(meta_of(&store::load(Path::new(&a.s("path")?))?)).into(),
            "project_duplicate" => {
                let (from, to) = (a.s("path")?, a.s("to")?);
                let mut p = store::load(Path::new(&from))?;
                p.id = new_id();
                p.name = Path::new(&to).file_stem().map_or(p.name.clone(), |s| s.to_string_lossy().into_owned());
                store::save(&mut p, Path::new(&to), None)?;
                self.db.recent_add(&to, &p.id, &meta_of(&p))?;
                json!(self.db.recents()?).into()
            }
            "project_collect" => {
                let (p, dir) = (self.project()?, a.s("dir")?);
                let miss = store::missing(&p);
                ensure!(miss.is_empty(), "{} media files are missing. Relink them first.", miss.len());
                json!(self.job("collect", &format!("Collect {}", p.name), Value::Null, move |_, on, stop| {
                    let f = store::collect(&p, Path::new(&dir), &|x| { on(x, Value::Null); })?;
                    ensure!(!stop.load(std::sync::atomic::Ordering::Relaxed), "cancelled");
                    Ok(json!({"path": f}))
                })).into()
            }
            "poster" => {
                let id = a.s("id")?;
                ensure!(id.chars().all(|c| c.is_ascii_alphanumeric()), "invalid id");
                return jpg(std::fs::read(self.dirs.data.join("posters").join(format!("{id}.jpg"))).context("no thumbnail yet")?);
            }
            "recents" => json!(self.db.recents()?).into(),
            "recent_remove" => { self.db.recent_remove(a.opt::<String>("path").as_deref())?; json!(self.db.recents()?).into() }
            "recovery" => json!(self.recovery_list()).into(),
            "recovery_open" => { self.recovery_open(&a.s("id")?)?; self.doc_view().into() }
            "recovery_discard" => { self.recovery_discard(&a.s("id")?)?; json!(self.recovery_list()).into() }
            "backups" => json!(self.backups_for(&a.s("path")?)).into(),
            "backup_open" => { self.backup_open(&a.s("file")?, a.opt::<String>("path").as_deref())?; self.doc_view().into() }

            // ---- editing ----
            "edit" => {
                let cmds: Vec<Command> = a.get("cmds")?;
                let scope = a.opt::<String>("scope");
                let made = self.edit(scope.as_deref(), cmds, a.opt::<String>("label").as_deref(), a.opt("key"))?;
                let mut v = self.doc_view();
                v["made"] = json!(made);
                v.into()
            }
            "seal" => { self.with_doc(|d| { d.hist.seal(); Ok(()) })?; return ok() }
            "undo" | "redo" => {
                let l = self.step(cmd == "undo")?;
                let mut v = self.doc_view();
                v["label"] = json!(l);
                v.into()
            }

            // ---- drafts ----
            "draft_show" => { self.view.show_draft(self, a.get("on")?); return ok() }
            "draft_apply" => { self.apply_draft()?; self.doc_view().into() }
            "draft_discard" => { self.discard_draft(); return ok() }
            "draft" => { let d = self.draft.lock(); d.as_ref().map_or(Value::Null, |d| json!({"project": *d.project, "changes": d.changes, "label": d.label, "source": d.source, "scope": d.scope, "message": d.message})).into() }

            // ---- media ----
            "import" => self.import(a.get("paths")?)?.into(),
            "relink" => self.relink(vec![(a.s("id")?, a.s("path")?)])?.into(),
            "relink_folder" => { let l = store::find_missing(&*self.project()?, Path::new(&a.s("dir")?)); self.relink(l)?.into() }
            "strip" => return jpg(self.media_strip(&a.s("id")?, a.opt("n").unwrap_or(1), a.opt("h").unwrap_or(90))?),
            "peaks" => Reply::Bytes(self.media_peaks(&a.s("id")?)?, "application/octet-stream"),
            "proxy" => json!(self.proxy(&a.s("id")?)?).into(),
            "proxy_remove" => { let m = self.media(&a.s("id")?)?; self.frames.set_proxy(&m.id, None); let _ = std::fs::remove_file(self.proxy_path(&m)); self.emit("proxies", Value::Null); return ok() }
            "proxies" => json!(self.project()?.media.iter().filter(|m| self.frames.has_proxy(&m.id)).map(|m| m.id.clone()).collect::<Vec<_>>()).into(),

            // ---- library ----
            "sample" => return jpg(self.sample(&a.s("kind")?, &a.s("id")?, &a.opt("params").unwrap_or_default(), a.opt("n").unwrap_or(1), a.opt("w").unwrap_or(240))?),
            "sample_project" => return jpg(self.sample_project(&a.s("kind")?, &a.opt::<String>("id").unwrap_or_default(), &a.opt("data").unwrap_or(Value::Null), a.opt("n").unwrap_or(1), a.opt("w").unwrap_or(320))?),
            "preset_save" => {
                let (kind, data) = (a.s("kind")?, if a.s("kind")? == "template" { self.as_template()? } else { a.get("data")? });
                let name = a.s("name")?;
                ensure!(!name.trim().is_empty(), "give the preset a name");
                self.check_preset(&kind, &data)?;
                self.db.preset_save(&a.opt::<String>("id").unwrap_or_else(new_id), &kind, name.trim(), &data)?;
                json!(self.db.presets()?).into()
            }
            "preset_delete" => { self.db.preset_delete(&a.s("id")?)?; json!(self.db.presets()?).into() }
            "presets_export" => json!(self.presets_export(&a.opt::<Vec<String>>("ids").unwrap_or_default(), &a.s("path")?)?).into(),
            "presets_import" => { let mut r = self.presets_import(&a.s("path")?)?; r["presets"] = json!(self.db.presets()?); r.into() }
            "fonts" => json!(fonts::Fonts::global().families()).into(),
            "font_install" => json!(self.font_install(&a.get::<Vec<String>>("paths")?)?).into(),
            "asset_add" => { self.asset_add(&a.get::<Vec<String>>("paths")?, &a.s("category")?, &a.opt::<String>("licence").unwrap_or_default())?; json!(self.db.assets()?).into() }
            "asset_remove" => { if let Some(f) = self.db.asset_remove(&a.s("id")?)? { let used = self.project().is_ok_and(|p| p.media.iter().any(|m| m.path == f)); if !used { let _ = std::fs::remove_file(f); } } json!(self.db.assets()?).into() }
            "asset_strip" => return jpg(self.asset_strip(&a.s("id")?, a.opt("n").unwrap_or(1), a.opt("h").unwrap_or(120))?),
            // Size of a title's text in fractions of the frame, for the handles on the preview.
            "text_box" => {
                let t: TextSpec = a.get("text")?;
                let s = self.project()?.settings.clone();
                let (w, h) = (s.width as f32 / s.width.min(s.height) as f32 * 1080.0, s.height as f32 / s.width.min(s.height) as f32 * 1080.0);
                let b = mfx_core::text::layout(&t, w).bounds;
                json!([b.left() / w, b.top() / h, b.right() / w, b.bottom() / h]).into()
            }
            "word_times" => json!(mfx_core::text::even_word_times(&a.s("text")?, a.get("duration")?)).into(),

            // ---- viewing ----
            "frame" => Reply::Bytes(self.preview_frame(a.opt("t"), a.get("w")?, a.get("h")?, a.opt("bypass"))?, "application/octet-stream"),
            "still" => {
                let (p, t, path) = (self.project()?, a.get::<Ticks>("t")?, a.s("path")?);
                let i = self.preview_gpu(|g| g.frame(&p, t, mfx_core::render::Opts { w: p.settings.width, h: p.settings.height, scope: self.view.scope.lock().as_deref(), ..Default::default() }))?;
                let b = if path.to_lowercase().ends_with(".jpg") { mfx_core::render::encode_jpeg(&i, 95)? } else { mfx_core::render::encode_png(&i)? };
                store::write_atomic(Path::new(&path), &b)?;
                return ok();
            }
            "scope" => {
                let s = a.opt::<String>("id");
                let p = self.project()?;
                if let Some(s) = &s { ensure!(p.sequence(s).is_some(), "that compound clip no longer exists"); }
                *self.view.scope.lock() = s.clone();
                self.player.set_project(p, s);
                return ok();
            }
            "play" => { self.player.play(a.opt("from"), a.opt("rate").unwrap_or(1.0), a.opt("range"), a.opt("loop").unwrap_or(false)); json!(self.player.status()).into() }
            "pause" => json!(self.player.pause()).into(),
            "seek" => { self.player.seek(a.get("t")?); return ok() }
            "player" => json!(self.player.status()).into(),

            // ---- beats ----
            "beat_analyze" => {
                let m = self.media(&a.s("media_id")?)?;
                ensure!(m.has_audio, "{} has no sound", m.name);
                json!(self.job("beats", &format!("Find beats in {}", m.name), json!({"media_id": m.id}), move |app, _, _| {
                    let pcm = app.pcm.load(&m)?;
                    let an = beat::analyze(pcm.samples())?;
                    let r = json!({"media_id": m.id, "bpm": an.bpm, "confidence": an.confidence});
                    app.edit(None, vec![Command::SetBeats { media_id: m.id.clone(), analysis: Some(an) }], None, None)?;
                    app.emit("doc", json!({"opened": false}));
                    Ok(r)
                })).into()
            }
            "beat_correct" => {
                let id = a.s("media_id")?;
                let p = self.project()?;
                let m = p.media(&id).ok_or_else(|| anyhow!("that media is not in the project"))?;
                let old = p.beats.get(&id).ok_or_else(|| anyhow!("analyse the music first"))?;
                let n = beat::regrid(old, a.get("bpm")?, a.get("first")?, a.opt("bar").unwrap_or(4), m.duration)?;
                self.edit(None, vec![Command::SetBeats { media_id: id, analysis: Some(n) }], Some("Correct tempo"), a.opt("key"))?;
                self.doc_view().into()
            }
            "beat_set" => {
                // Hand-edited beats for one media item.
                let id = a.s("media_id")?;
                let p = self.project()?;
                let mut an = p.beats.get(&id).cloned().ok_or_else(|| anyhow!("analyse the music first"))?;
                an.beats = a.get("beats")?;
                an.beats.sort_by_key(|b| b.t);
                an.manual = true;
                self.edit(None, vec![Command::SetBeats { media_id: id, analysis: Some(an) }], Some("Edit beats"), None)?;
                self.doc_view().into()
            }
            "beat_markers" => {
                let p = self.project()?;
                let c = p.clip(&a.s("clip_id")?).ok_or_else(|| anyhow!("choose the music clip"))?;
                let an = c.media_id().and_then(|m| p.beats.get(m)).ok_or_else(|| anyhow!("analyse the music first"))?;
                let bs = beat::timeline_beats(c, an);
                let drops: Vec<Ticks> = beat::timeline_beats(c, &beat::BeatAnalysis { beats: an.drops.iter().map(|t| beat::Beat { t: *t, strength: 1.0, downbeat: true, strong: true }).collect(), ..an.clone() }).iter().map(|b| b.t).collect();
                let mut cmds = vec![Command::ClearMarkers { kinds: ["beat", "downbeat", "drop"].map(String::from).to_vec() }];
                cmds.extend(beat::marker_commands(&bs, &drops, c.start, c.end()));
                self.edit(None, cmds, Some("Add beat markers"), None)?;
                self.doc_view().into()
            }
            "beat_plan" => {
                let o: BeatEdit = a.get("options")?;
                let (p, rev) = self.with_doc(|d| Ok((d.hist.current.clone(), d.hist.revision)))?;
                let plan = beat::plan(&p, &o)?;
                let (np, _) = apply_all(&p, None, plan.commands.clone())?;
                let clips = |p: &Project| p.tracks.iter().map(|t| t.clips.len()).sum::<usize>();
                let added = clips(&np) as i64 - clips(&p) as i64;
                let mut notes = plan.notes;
                notes.insert(0, format!("{} edits, {added} new clips", plan.commands.len()));
                self.set_draft(Draft { project: Arc::new(np), commands: plan.commands, changes: notes.clone(), scope: None, base: rev, label: "AI Beat Edit".into(), source: "beat".into(), message: None, log: None });
                json!({"notes": notes}).into()
            }

            // ---- lyric video ----
            "lyric_parse" => json!(mfx_core::lyrics::parse(&a.s("text")?)).into(),
            // Times for every word: tapped (`times`) or spread between `from` and `to`.
            "lyric_times" => {
                use mfx_core::lyrics as ly;
                let mut l = ly::parse(&a.s("text")?);
                let to: Ticks = a.get("to")?;
                let bs = if a.opt("snap").unwrap_or(false) { ly::beats(&*self.project()?) } else { vec![] };
                match a.opt::<Vec<Ticks>>("times") {
                    Some(mut t) => {
                        ly::snap(&mut t, &bs);
                        ly::with_times(&mut l, &t, to)?
                    }
                    None => ly::spread(&mut l, a.get("from")?, to, &bs)?,
                }
                json!(l).into()
            }
            "lyric_build" => {
                let mut o: mfx_core::lyrics::LyricEdit = a.get("options")?;
                let p = self.project()?;
                // The stored folder decides what is replaced, whatever the window still remembers.
                o.folder = p.lyrics.as_ref().map(|l| l.folder.clone()).unwrap_or_default();
                let plan = mfx_core::lyrics::plan(&p, &o)?;
                self.edit(None, plan.commands, Some("Build lyric video"), None)?;
                json!({"notes": plan.notes}).into()
            }

            // ---- export ----
            "encoders" => json!(export::encoders()).into(),
            "export_check" => {
                let s: ExportSettings = a.get("settings")?;
                let p = self.project()?;
                let d = s.range.map_or(p.duration(), |r| r.1 - r.0);
                let free = a.opt::<String>("path").and_then(|f| free_space(Path::new(&f)));
                let est = export::estimate(&s, d);
                let mut warn: Vec<String> = store::missing(&p).iter().filter_map(|m| p.media(m)).map(|m| format!("{} is missing and will be blank", m.name)).collect();
                if free.is_some_and(|f| f < est + est / 5) { warn.push("There may not be enough free disk space.".into()); }
                json!({"error": export::check(&s).err().map(|e| e.to_string()).or((d <= 0).then(|| "the timeline is empty".to_string())), "bytes": est, "seconds": secs(d), "frames": s.fps.ticks_to_frame(d), "warnings": warn, "free": free}).into()
            }
            "export" => json!(self.export(a.get("settings")?, a.s("path")?)?).into(),
            "jobs" => json!(self.job_list()).into(),
            "job_cancel" => { self.cancel_job(&a.s("id")?); return ok() }

            // ---- AI ----
            "ai" => self.ai_state()?.into(),
            "ai_save" => self.ai_save(a.get("connection")?, a.opt("key"))?.into(),
            "ai_remove" => { self.ai_remove(&a.s("id")?)?; self.ai_state()?.into() }
            "ai_models" => self.ai_models(&a.s("id")?)?.into(),
            "ai_test" => {
                let (id, model) = (a.s("id")?, a.opt("model"));
                let c = self.conn(&id)?;
                json!(self.job("ai_test", &format!("Test {}", c.name), json!({"connection": id}), move |app, _, _| app.ai_test(&id, model, &|s| app.emit("ai_test", json!({"connection": id, "step": s}))))).into()
            }
            "ai_ask" => self.ai_ask(a.get::<Ask>("ask")?)?.into(),
            "ai_stop" => { self.ai_stop(); return ok() }
            "ai_busy" => json!(self.ai.agent.busy.lock().as_ref().map(|b| b.0.clone())).into(),
            "ai_conversations" => json!(self.db.conversations(&self.project()?.id)?).into(),
            "ai_conversation" => json!(self.db.messages(&a.s("id")?)?).into(),
            "ai_conversation_delete" => { self.db.conversation_delete(&a.s("id")?)?; json!(self.db.conversations(&self.project()?.id)?).into() }
            "ai_log" => json!(self.ai.client.log.lock().iter().rev().collect::<Vec<_>>()).into(),
            "check_project" => crate::analysis::project(self, &*self.project()?).into(),
            "analyze_audio" => { let m = self.media(&a.s("media_id")?)?; crate::analysis::audio(self.pcm.load(&m)?.samples()).into() }

            // ---- system ----
            "stats" => self.stats().into(),
            "cache" => self.cache_info().into(),
            "cache_clear" => { self.cache_clear(&a.s("part")?)?; self.cache_info().into() }
            "diagnostics" => { let v = self.diagnostics(); if let Some(p) = a.opt::<String>("path") { store::write_atomic(Path::new(&p), serde_json::to_string_pretty(&v)?.as_bytes())?; } v.into() }
            "update_check" => self.update_check()?.into(),
            _ => bail!("unknown request '{cmd}'"),
        })
    }

    pub fn export(self: &Arc<Self>, s: ExportSettings, path: String) -> Result<String> {
        export::check(&s)?;
        let p = self.project()?;
        let out = PathBuf::from(&path);
        ensure!(!p.media.iter().any(|m| Path::new(&m.path) == out), "this would overwrite one of the project's own media files");
        ensure!(out.parent().is_some_and(|d| d.is_dir()), "the folder does not exist");
        let cfg = self.settings();
        let start = json!({"path": path, "stage": "queued"});
        Ok(self.job("export", &format!("Export {}", file_name(&out)), start, move |app, on, stop| {
            let _turn = loop {
                if let Some(g) = app.export_turn.try_lock_for(std::time::Duration::from_millis(200)) { break g }
                ensure!(!stop.load(std::sync::atomic::Ordering::Relaxed), "cancelled");
            };
            let path = out.to_string_lossy().into_owned();
            let r = export::export(&p, &s, &out, &app.pcm, &app.dirs.cache.join("export"), cfg["gpu"]["backend"].as_str().unwrap_or("auto"), cfg["gpu"]["hw_export_decode"] != false, stop, &|q| {
                let f = if q.total > 0 { q.frame as f64 / q.total as f64 } else { -1.0 };
                let mut v = json!(q);
                v["path"] = path.clone().into();
                on(f, v);
            })?;
            Ok(json!({"path": r.path, "report": r}))
        }))
    }

    /// Ask the configured address for the newest version. Nothing is contacted unless one is set.
    fn update_check(&self) -> Result<Value> {
        let feed = self.settings()["updates"]["feed"].as_str().unwrap_or("").trim().to_string();
        if feed.is_empty() {
            return Ok(json!({"current": crate::VERSION, "state": "unset"}));
        }
        let u: reqwest::Url = feed.parse().context("the update address is not valid")?;
        ensure!(u.scheme() == "https" || crate::ai::providers::is_private(&u), "the update address must use https");
        let v: Value = self.ai.rt.block_on(async { reqwest::Client::new().get(u).timeout(std::time::Duration::from_secs(20)).send().await?.error_for_status()?.json().await }).context("the update address could not be read")?;
        let new = v["version"].as_str().context("the update address did not return a version")?;
        let n = |s: &str| s.trim_start_matches('v').split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
        Ok(json!({"current": crate::VERSION, "state": if n(new) > n(crate::VERSION) { "available" } else { "latest" }, "version": new, "url": v["url"], "notes": v["notes"], "at": db::now()}))
    }
}

fn free_space(p: &Path) -> Option<u64> {
    let dir = p.ancestors().skip(1).find(|d| d.is_dir())?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
        }
        let w: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
        let (mut a, mut t, mut f) = (0u64, 0u64, 0u64);
        // SAFETY: `w` is NUL-terminated and the out-pointers are valid for the call.
        (unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut a, &mut t, &mut f) } != 0).then_some(a)
    }
    #[cfg(not(windows))]
    {
        let o = std::process::Command::new("df").args(["-Pk"]).arg(dir).output().ok()?;
        String::from_utf8_lossy(&o.stdout).lines().nth(1)?.split_whitespace().nth(3)?.parse::<u64>().ok().map(|k| k * 1024)
    }
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let t = to.join(e.file_name());
        if e.path().is_dir() { copy_tree(&e.path(), &t)? } else { std::fs::copy(e.path(), t)?; }
    }
    Ok(())
}
