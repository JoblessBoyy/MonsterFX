//! AI connections, model discovery and the Monster AI assistant.
pub mod agent;
pub mod http;
pub mod providers;
pub mod tools;

use crate::App;
use anyhow::{anyhow, bail, ensure, Result};
use http::{Answer, Event, Fail, Msg, Request, Tool};
use providers::{Checked, Conn, Model};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

/// What different jobs can be given to different models.
pub const TASKS: &[(&str, &str)] = &[("chat", "Questions and advice"), ("edit", "Timeline editing"), ("beat", "Beat edits"), ("typography", "Titles and typography"), ("effects", "Effects and colour"), ("analyze", "Analysis"), ("vision", "Looking at frames")];

pub struct Ai {
    pub rt: tokio::runtime::Runtime,
    pub client: Arc<http::Client>,
    pub agent: agent::Agent,
}
impl Default for Ai {
    fn default() -> Self {
        Ai { rt: tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("ai").enable_all().build().expect("async runtime"), client: Default::default(), agent: Default::default() }
    }
}

impl App {
    pub fn conns(&self) -> Result<Vec<Conn>> {
        Ok(self.db.connections()?.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
    }
    pub fn conn(&self, id: &str) -> Result<Conn> {
        self.conns()?.into_iter().find(|c| c.id == id).ok_or_else(|| anyhow!("that AI connection no longer exists"))
    }
    /// Connection for the UI: says whether a key exists, never what it is.
    fn conn_view(&self, c: &Conn) -> Value {
        let mut v = json!(c);
        let k = self.secrets.get(&c.id);
        v["has_key"] = matches!(&k, Ok(Some(_))).into();
        v["key_error"] = k.err().map(|e| e.to_string()).into();
        v["private"] = c.url("").map(|u| providers::is_private(&u)).unwrap_or(false).into();
        v["encrypted"] = c.url("").map(|u| u.scheme() == "https").unwrap_or(false).into();
        v
    }
    pub fn ai_state(&self) -> Result<Value> {
        let s = self.settings();
        Ok(json!({"providers": providers::PROVIDERS, "tasks": TASKS, "connections": self.conns()?.iter().map(|c| self.conn_view(c)).collect::<Vec<_>>(), "assign": s["ai"]["assign"], "fallback": s["ai"]["fallback"], "key_store": self.secrets.place()}))
    }
    /// `key`: None keeps the stored key, an empty string removes it.
    pub fn ai_save(&self, v: Value, key: Option<String>) -> Result<Value> {
        let mut c: Conn = serde_json::from_value(v)?;
        let info = c.info();
        if c.base_url.trim().is_empty() {
            c.base_url = info.base_url.into();
        }
        if c.name.trim().is_empty() {
            c.name = info.name.into();
        }
        c.base_url = c.base_url.trim().trim_end_matches('/').into();
        c.timeout = c.timeout.clamp(5, 3600);
        c.retries = c.retries.min(8);
        c.max_tokens = c.max_tokens.clamp(16, 1_000_000);
        c.check()?;
        let old = if c.id.is_empty() { None } else { self.conn(&c.id).ok() };
        if c.id.is_empty() {
            c.id = mfx_core::model::new_id();
        }
        if let Some(o) = &old {
            let host = |c: &Conn| c.url("").ok().map(|u| u.origin().ascii_serialization());
            if host(o) != host(&c) {
                // A key belongs to the address it was entered for.
                if key.is_none() && self.secrets.get(&c.id)?.is_some() {
                    bail!("the address changed, so enter the key again. MonsterFX does not send a saved key to a different address.");
                }
                c.models.clear();
                c.checked = None;
            }
        }
        if let Some(k) = &key {
            let k = k.trim();
            if k.is_empty() {
                self.secrets.remove(&c.id)?;
            } else {
                ensure!(k.len() <= 2000 && !k.chars().any(|c| c.is_control()), "that does not look like a key");
                self.secrets.set(&c.id, k)?;
            }
        }
        self.db.connection_save(&c.id, &json!(c))?;
        Ok(self.conn_view(&c))
    }
    pub fn ai_remove(&self, id: &str) -> Result<()> {
        self.secrets.remove(id)?;
        self.db.connection_remove(id)?;
        let mut s = self.settings();
        if let Some(a) = s["ai"]["assign"].as_object_mut() {
            a.retain(|_, v| v["connection"] != id);
        }
        if let Some(a) = s["ai"]["fallback"].as_array_mut() {
            a.retain(|v| v["connection"] != id);
        }
        self.set_settings(&json!({"ai": {"fallback": s["ai"]["fallback"]}}))?;
        self.replace_setting("ai", "assign", s["ai"]["assign"].clone())
    }
    pub fn ai_models(&self, id: &str) -> Result<Value> {
        let mut c = self.conn(id)?;
        c.check()?;
        let key = self.secrets.get(id)?;
        c.models = self.ai.rt.block_on(self.ai.client.models(&c, key.as_deref()))?;
        self.db.connection_save(id, &json!(c))?;
        Ok(json!(c.models))
    }

    /// Work out what a connection can do by really using it. Reports each step as it finishes.
    pub fn ai_test(self: &Arc<Self>, id: &str, model: Option<String>, step: &dyn Fn(Value)) -> Result<Value> {
        let mut c = self.conn(id)?;
        let key = self.secrets.get(id)?;
        let cl = self.ai.client.clone();
        let (_keep, cancel) = tokio::sync::watch::channel(false);
        let mut steps: Vec<Value> = vec![];
        let mut put = |id: &str, name: &str, state: &str, detail: String, ms: Option<u64>| {
            let v = json!({"id": id, "name": name, "state": state, "detail": detail, "ms": ms});
            step(v.clone());
            steps.push(v);
        };
        let done = |steps: Vec<Value>, ok: bool, c: &Conn, extra: Value| Ok(json!({"ok": ok, "steps": steps, "connection": self.conn_view(c), "identity": extra}));
        // 1 address, 2 security
        let u = match c.check().and_then(|_| c.url("")) {
            Ok(u) => u,
            Err(e) => {
                put("address", "Address", "failed", e.to_string(), None);
                return done(steps, false, &c, Value::Null);
            }
        };
        put("address", "Address", "ok", u.to_string(), None);
        match (u.scheme(), providers::is_private(&u)) {
            ("https", _) => put("secure", "Encryption", "ok", "Requests are encrypted (HTTPS).".into(), None),
            (_, true) => put("secure", "Encryption", "ok", "Not encrypted, but the address is on this computer or your local network.".into(), None),
            _ => put("secure", "Encryption", "warning", "Not encrypted. You allowed this for the connection; the key can be read on the way.".into(), None),
        }
        // 3 reachable, 4 key, 5 models: all answered by the model list.
        let t = Instant::now();
        let list = self.ai.rt.block_on(cl.models(&c, key.as_deref()));
        let ms = Some(t.elapsed().as_millis() as u64);
        match &list {
            Ok(m) => {
                put("reach", "Connection", "ok", "The service answered.".into(), ms);
                put("models", "Model list", if m.is_empty() { "warning" } else { "ok" }, format!("{} models offered", m.len()), ms);
                c.models = m.clone();
            }
            Err(e) if matches!(e.kind, "network" | "timeout" | "setup") => {
                put("reach", "Connection", "failed", e.message.clone(), ms);
                return done(steps, false, &c, Value::Null);
            }
            Err(e) => {
                put("reach", "Connection", "ok", "The service answered.".into(), ms);
                if e.kind == "auth" {
                    put("auth", "Key", "failed", e.message.clone(), None);
                    return done(steps, false, &c, Value::Null);
                }
                // Many compatible servers have no list; the user can type a model name.
                put("models", "Model list", "warning", format!("No list available: {}", e.message), ms);
            }
        }
        // 6 choose a model
        let pick = model.filter(|m| !m.is_empty()).or((!c.model.is_empty()).then(|| c.model.clone())).or_else(|| c.models.first().map(|m| m.id.clone()));
        let Some(m) = pick else {
            put("chat", "Chat", "failed", "Type a model name first: the service does not list any.".into(), None);
            return done(steps, false, &c, Value::Null);
        };
        put("model", "Model", "ok", m.clone(), None);
        let ask = |c: &Conn, r: Request, chunks: &mut u32| -> Result<Answer, Fail> {
            let mut on = |e: Event| if matches!(e, Event::Text(_)) { *chunks += 1 };
            self.ai.rt.block_on(cl.ask(c, key.as_deref(), &r, cancel.clone(), &mut on))
        };
        let user = |t: &str| vec![Msg::User { text: t.into(), images: vec![] }];
        let mut plain = c.clone();
        plain.retries = c.retries.min(1);
        // 7 chat. Token room is generous because reasoning models think before they answer.
        let base = Request { model: m.clone(), max_tokens: Some(c.max_tokens.clamp(256, 1024)), ..Default::default() };
        let mut n = 0;
        let a = match ask(&plain, Request { messages: user("Reply with the single word: ready"), ..base.clone() }, &mut n) {
            Ok(a) => a,
            Err(e) => {
                put(if e.kind == "auth" { "auth" } else { "chat" }, if e.kind == "auth" { "Key" } else { "Chat" }, "failed", e.message, None);
                self.db.connection_save(id, &json!(c))?;
                return done(steps, false, &c, Value::Null);
            }
        };
        put("auth", "Key", "ok", if key.is_some() { "Accepted." } else { "The service does not ask for one." }.into(), None);
        put("chat", "Chat", if a.text.trim().is_empty() { "warning" } else { "ok" }, if a.text.trim().is_empty() { "The model answered with no text.".into() } else { format!("Answered: {}", a.text.trim().chars().take(80).collect::<String>()) }, Some(a.ms));
        let mut ck = Checked { at: crate::db::now(), ok: true, model: m.clone(), ..Default::default() };
        // 8 streaming
        let mut n = 0;
        plain.stream = true;
        let s = ask(&plain, Request { messages: user("Count from one to ten in words."), stream: true, ..base.clone() }, &mut n);
        ck.stream = Some(s.is_ok() && n > 1);
        match s {
            Ok(a) => put("stream", "Live replies", if n > 1 { "ok" } else { "warning" }, if n > 1 { format!("{n} parts, first after {} ms", a.first_ms.unwrap_or(0)) } else { "Replies arrive in one piece.".into() }, Some(a.ms)),
            Err(e) => put("stream", "Live replies", "warning", e.message, None),
        }
        // 9 tools
        let tool = Tool { name: "set_level".into(), description: "Set the volume level.".into(), schema: json!({"type": "object", "properties": {"level": {"type": "integer", "description": "0 to 10"}}, "required": ["level"], "additionalProperties": false}) };
        let r = ask(&plain, Request { messages: user("Use the set_level tool to set the level to 7."), tools: vec![tool], ..base.clone() }, &mut n);
        match r {
            Ok(a) if a.calls.iter().any(|c| c.name == "set_level" && c.args["level"].as_f64() == Some(7.0)) => {
                ck.tools = Some(true);
                put("tools", "Editing tools", "ok", "The model can use tools.".into(), Some(a.ms));
            }
            Ok(a) => {
                ck.tools = Some(false);
                put("tools", "Editing tools", "warning", "The model did not call the tool. MonsterFX will ask for structured replies instead.".into(), Some(a.ms));
            }
            Err(e) => {
                if e.kind == "refused" || e.kind == "not_found" { ck.tools = Some(false); }
                put("tools", "Editing tools", "warning", format!("Not available ({}). MonsterFX will ask for structured replies instead.", e.message), None);
            }
        }
        // 10 structured replies and vision
        let r = ask(&plain, Request { messages: user("Reply with only this JSON and nothing else: {\"ok\": true, \"n\": 3}"), ..base.clone() }, &mut n);
        ck.json = r.as_ref().ok().map(|a| agent::find_json(&a.text).is_some_and(|v| v["ok"] == true && v["n"] == 3));
        put("json", "Structured replies", if ck.json == Some(true) { "ok" } else { "warning" }, match &r { Ok(_) if ck.json == Some(true) => "Valid JSON.".into(), Ok(_) => "The model did not return clean JSON.".into(), Err(e) => e.message.clone() }, None);
        let img = mfx_core::render::Image { w: 64, h: 64, rgba: [20u8, 60, 230, 255].repeat(64 * 64) };
        let r = ask(&plain, Request { messages: vec![Msg::User { text: "What colour is this picture? Answer with one word in English.".into(), images: vec![Arc::new(mfx_core::render::encode_jpeg(&img, 90)?)] }], ..base }, &mut n);
        ck.vision = match &r {
            Ok(a) => Some(a.text.to_lowercase().contains("blue")),
            Err(e) if e.kind == "refused" || e.kind == "not_found" => Some(false),
            _ => None,
        };
        put("vision", "Seeing pictures", if ck.vision == Some(true) { "ok" } else { "info" }, match (&ck.vision, &r) { (Some(true), _) => "The model can look at frames.".into(), (_, Err(e)) => format!("Not available: {}", e.message), _ => "This model does not read pictures.".into() }, None);
        let who = &a.identity;
        put("identity", "Who answered", "ok", format!("Model: {}. Provider: {}.", who.actual_model.as_deref().unwrap_or("not reported by provider"), who.actual_provider.as_deref().unwrap_or("not reported")), None);
        if c.model.is_empty() {
            c.model = m;
        }
        c.checked = Some(ck);
        self.db.connection_save(id, &json!(c))?;
        done(steps, true, &c, json!(who))
    }

    /// Connection and model for a kind of work, then the fallbacks in order.
    pub fn ai_route(&self, task: &str, only_fallbacks: bool) -> Result<Vec<(Conn, String)>> {
        let s = self.settings();
        let conns: Vec<Conn> = self.conns()?.into_iter().filter(|c| c.enabled).collect();
        let find = |v: &Value| -> Option<(Conn, String)> {
            let c = conns.iter().find(|c| v["connection"] == c.id.as_str())?;
            let m = v["model"].as_str().filter(|m| !m.is_empty()).unwrap_or(&c.model).to_string();
            Some((c.clone(), m))
        };
        let a = &s["ai"]["assign"];
        let mut out = vec![];
        if !only_fallbacks {
            let first = find(&a[task]).or_else(|| find(&a["chat"])).or_else(|| conns.iter().find(|c| c.checked.as_ref().is_some_and(|k| k.ok)).or(conns.first()).map(|c| (c.clone(), c.model.clone())));
            let first = first.ok_or_else(|| anyhow!("no AI service is connected yet. Open Settings, AI providers to add one."))?;
            ensure!(!first.1.is_empty(), "choose a model for '{}' in Settings, AI providers", first.0.name);
            out.push(first);
        }
        for f in s["ai"]["fallback"].as_array().into_iter().flatten().filter_map(find).collect::<Vec<(Conn, String)>>() {
            if !out.iter().any(|x: &(Conn, String)| x.0.id == f.0.id && x.1 == f.1) {
                out.push(f);
            }
        }
        Ok(out)
    }
}
pub fn model_name(c: &Conn, m: &str) -> String {
    c.models.iter().find(|x: &&Model| x.id == m).map_or(m.to_string(), |x| x.name.clone())
}
