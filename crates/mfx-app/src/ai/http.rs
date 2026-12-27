//! One client for every protocol: builds requests, reads streams, retries, and reports identity.
use super::providers::{Conn, Identity, Model, Protocol};
use crate::secrets::redact;
use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::watch;

#[derive(Clone, Debug)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub args: Value,
    /// Provider data that must be sent back unchanged (Gemini thought signatures).
    pub extra: Option<Value>,
}
#[derive(Clone, Debug)]
pub enum Msg {
    User { text: String, images: Vec<Arc<Vec<u8>>> },
    /// `raw` is the provider's own form of the turn, replayed when the protocol needs it.
    Assistant { text: String, calls: Vec<Call>, raw: Option<Value> },
    Tool { id: String, name: String, result: String, error: bool, images: Vec<Arc<Vec<u8>>> },
}
#[derive(Clone, Debug, Serialize)]
pub struct Tool {
    pub name: String,
    pub description: String,
    pub schema: Value,
}
#[derive(Default, Clone)]
pub struct Request {
    pub model: String,
    pub system: String,
    pub messages: Vec<Msg>,
    pub tools: Vec<Tool>,
    pub max_tokens: Option<u32>,
    pub stream: bool,
}
#[derive(Debug, Default, Clone)]
pub struct Answer {
    pub text: String,
    pub calls: Vec<Call>,
    pub raw: Option<Value>,
    pub identity: Identity,
    pub finish: String,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub request_id: Option<String>,
    pub ms: u64,
    pub first_ms: Option<u64>,
}

/// Error with enough detail to decide on retries and to tell the user what to do.
#[derive(Debug, Clone, Serialize)]
pub struct Fail {
    /// cancelled | network | timeout | auth | rate_limit | not_found | refused | server | bad_reply | setup
    pub kind: &'static str,
    pub message: String,
    pub status: Option<u16>,
    #[serde(skip)]
    pub wait: Option<Duration>,
}
impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for Fail {}
fn fail(kind: &'static str, m: impl Into<String>) -> Fail {
    Fail { kind, message: m.into(), status: None, wait: None }
}
impl Fail {
    pub fn retryable(&self) -> bool {
        matches!(self.kind, "network" | "timeout" | "rate_limit" | "server")
    }
}

/// One line of the diagnostic log. Holds no prompts, replies or keys.
#[derive(Clone, Debug, Serialize)]
pub struct LogLine {
    pub id: String,
    pub at: i64,
    pub connection: String,
    pub host: String,
    pub what: String,
    pub model: String,
    pub actual_model: Option<String>,
    pub actual_provider: Option<String>,
    pub status: Option<u16>,
    pub request_id: Option<String>,
    pub ms: u64,
    pub attempt: u32,
    pub error: Option<String>,
}

pub struct Client {
    http: reqwest::Client,
    pub log: Mutex<VecDeque<LogLine>>,
}
pub type Cancel = watch::Receiver<bool>;
pub enum Event<'a> {
    Text(&'a str),
    /// A retry is about to happen.
    Retry { attempt: u32, wait: Duration, why: &'a str },
    /// The text sent so far belongs to a failed attempt.
    Reset,
}

async fn stop(c: &mut Cancel) {
    while !*c.borrow() {
        if c.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

impl Default for Client {
    fn default() -> Self {
        let http = reqwest::Client::builder()
            // A redirect could carry the key to another host.
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(15))
            .user_agent(concat!("MonsterFX/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("http client");
        Client { http, log: Default::default() }
    }
}

impl Client {
    fn auth(&self, r: reqwest::RequestBuilder, c: &Conn, key: Option<&str>) -> Result<reqwest::RequestBuilder, Fail> {
        let r = if c.protocol() == Protocol::Anthropic { r.header("anthropic-version", "2023-06-01") } else { r };
        let Some(k) = key.map(str::trim).filter(|k| !k.is_empty() && c.auth != "none") else { return Ok(r) };
        let header = match c.auth.as_str() {
            "bearer" => "authorization",
            "header" => c.header.as_str(),
            _ => match c.protocol() {
                Protocol::Openai => "authorization",
                Protocol::Anthropic => "x-api-key",
                Protocol::Gemini => "x-goog-api-key",
            },
        };
        let v = if header == "authorization" { format!("Bearer {k}") } else { k.to_string() };
        let mut v = reqwest::header::HeaderValue::from_str(&v).map_err(|_| fail("setup", "the key contains characters that cannot be sent"))?;
        v.set_sensitive(true);
        Ok(r.header(header, v))
    }

    fn push(&self, l: LogLine) {
        let mut g = self.log.lock();
        g.push_back(l);
        if g.len() > 300 {
            g.pop_front();
        }
    }

    fn net(e: reqwest::Error, c: &Conn, key: Option<&str>) -> Fail {
        let host = c.url("").map(|u| u.host_str().unwrap_or("").to_string() + &u.port().map_or(String::new(), |p| format!(":{p}"))).unwrap_or_default();
        if e.is_timeout() {
            return fail("timeout", format!("{host} did not answer within {} seconds", c.timeout));
        }
        let mut why = e.to_string();
        let mut s: Option<&dyn std::error::Error> = std::error::Error::source(&e);
        while let Some(x) = s {
            why = x.to_string();
            s = x.source();
        }
        let hint = if c.info().local { " Is it running?" } else { "" };
        fail("network", format!("could not connect to {host}: {}.{hint}", redact(&why, key).trim_end_matches('.')))
    }

    async fn status(resp: reqwest::Response, c: &Conn, key: Option<&str>) -> Result<reqwest::Response, Fail> {
        let st = resp.status();
        if st.is_success() {
            return Ok(resp);
        }
        let wait = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<f64>().ok()).map(|s| Duration::from_secs_f64(s.clamp(0.0, 60.0)));
        if st.is_redirection() {
            return Err(Fail { kind: "setup", message: "the service redirects to another address. Enter the final address instead; MonsterFX does not send keys through redirects.".into(), status: Some(st.as_u16()), wait: None });
        }
        let body = tokio::time::timeout(Duration::from_secs(10), resp.text()).await.ok().and_then(|r| r.ok()).unwrap_or_default();
        let j: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let j = if j.is_array() { j[0].clone() } else { j };
        let said = [&j["error"]["message"], &j["message"], &j["error"], &j["detail"]].into_iter().find_map(|v| v.as_str()).map(String::from).unwrap_or_else(|| body.chars().take(200).collect());
        let said = redact(&said.chars().take(500).collect::<String>(), key);
        let (kind, lead) = match st.as_u16() {
            401 | 403 => ("auth", "the key was not accepted"),
            404 => ("not_found", "the address or model was not found"),
            408 | 504 => ("timeout", "the service took too long"),
            429 => ("rate_limit", "the service is limiting requests"),
            500..=599 => ("server", "the service has a problem"),
            _ => ("refused", "the service refused the request"),
        };
        let _ = c;
        Err(Fail { kind, message: format!("{lead} (HTTP {}){}{said}", st.as_u16(), if said.is_empty() { "" } else { ": " }), status: Some(st.as_u16()), wait })
    }

    async fn get(&self, c: &Conn, key: Option<&str>, path: &str) -> Result<Value, Fail> {
        let t0 = Instant::now();
        let u = c.url(path).map_err(|e| fail("setup", e.to_string()))?;
        let host = u.host_str().unwrap_or("").to_string();
        let r = async {
            let r = self.auth(self.http.get(u), c, key)?.timeout(Duration::from_secs(c.timeout.min(30))).send().await.map_err(|e| Self::net(e, c, key))?;
            let r = Self::status(r, c, key).await?;
            r.json::<Value>().await.map_err(|_| fail("bad_reply", "the service answered, but not with a model list. Check the address."))
        }
        .await;
        self.push(LogLine { id: uuid::Uuid::new_v4().to_string(), at: crate::db::now(), connection: c.name.clone(), host, what: format!("GET {path}"), model: String::new(), actual_model: None, actual_provider: None, status: r.as_ref().err().and_then(|e| e.status).or(r.is_ok().then_some(200)), request_id: None, ms: t0.elapsed().as_millis() as u64, attempt: 1, error: r.as_ref().err().map(|e| e.message.clone()) });
        r
    }

    /// Models the service lists. Capabilities are filled in only where the service states them.
    pub async fn models(&self, c: &Conn, key: Option<&str>) -> Result<Vec<Model>, Fail> {
        let s = |v: &Value| v.as_str().map(String::from);
        let mut out: Vec<Model> = vec![];
        match c.protocol() {
            Protocol::Gemini => {
                let mut token = String::new();
                for _ in 0..10 {
                    let j = self.get(c, key, &format!("/models?pageSize=1000{}", if token.is_empty() { String::new() } else { format!("&pageToken={token}") })).await?;
                    for m in j["models"].as_array().into_iter().flatten() {
                        if m["supportedGenerationMethods"].as_array().is_some_and(|a| a.iter().any(|x| x == "generateContent")) {
                            let id = m["name"].as_str().unwrap_or("").trim_start_matches("models/").to_string();
                            out.push(Model { name: s(&m["displayName"]).unwrap_or(id.clone()), id, context: m["inputTokenLimit"].as_u64(), ..Default::default() });
                        }
                    }
                    match j["nextPageToken"].as_str() {
                        Some(t) if !t.is_empty() => token = t.into(),
                        _ => break,
                    }
                }
            }
            Protocol::Anthropic => {
                let j = self.get(c, key, "/models?limit=1000").await?;
                for m in j["data"].as_array().into_iter().flatten() {
                    let id = s(&m["id"]).unwrap_or_default();
                    out.push(Model { name: s(&m["display_name"]).unwrap_or(id.clone()), id, context: m["max_input_tokens"].as_u64(), vision: m["capabilities"]["image_input"]["supported"].as_bool(), ..Default::default() });
                }
            }
            Protocol::Openai => {
                let j = self.get(c, key, "/models").await?;
                let list = j["data"].as_array().or(j.as_array()).or(j["models"].as_array()).ok_or_else(|| fail("bad_reply", "the service answered, but not with a model list. Check the address."))?;
                for m in list {
                    let Some(id) = s(&m["id"]).or(s(&m["name"])) else { continue };
                    // Skip models that cannot chat, where the service labels them.
                    let kind = m["type"].as_str().unwrap_or("");
                    if ["embedding", "embeddings", "image", "audio", "rerank", "moderation", "transcribe", "video"].contains(&kind) {
                        continue;
                    }
                    let caps = &m["capabilities"];
                    let listed = |k: &str| m["supported_parameters"].as_array().map(|a| a.iter().any(|x| x == k));
                    let input = m["architecture"]["input_modalities"].as_array().or(m["input_modalities"].as_array()).map(|a| a.iter().any(|x| x == "image"));
                    out.push(Model {
                        name: s(&m["display_name"]).or(s(&m["name"])).unwrap_or(id.clone()),
                        context: ["context_length", "context_window", "max_context_length", "max_model_len"].iter().find_map(|k| m[*k].as_u64()),
                        tools: listed("tools").or(caps["function_calling"].as_bool()).or(m["supports_tools"].as_bool()),
                        vision: input.or(caps["vision"].as_bool()).or(m["supports_image_input"].as_bool()).or(m["supports_vision"].as_bool()),
                        owner: s(&m["owned_by"]),
                        route: super::providers::is_route(&id),
                        id,
                    });
                }
            }
        }
        for (i, r) in c.info().routes.iter().enumerate() {
            out.retain(|m| m.id != *r);
            out.insert(i, Model { id: r.to_string(), name: format!("{r} (let the router choose)"), route: true, ..Default::default() });
        }
        Ok(out)
    }

    /// Ask, retrying temporary failures with growing, jittered waits.
    pub async fn ask(&self, c: &Conn, key: Option<&str>, req: &Request, mut cancel: Cancel, on: &mut (dyn FnMut(Event) + Send)) -> Result<Answer, Fail> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            let t0 = Instant::now();
            let host = c.url("").ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
            let mut sent = false;
            let r = {
                let mut fwd = |e: Event| {
                    sent |= matches!(e, Event::Text(_));
                    on(e)
                };
                tokio::select! {
                    r = self.once(c, key, req, &mut fwd) => r,
                    _ = stop(&mut cancel) => Err(fail("cancelled", "stopped")),
                }
            };
            let (a, e) = (r.as_ref().ok(), r.as_ref().err());
            self.push(LogLine {
                id: uuid::Uuid::new_v4().to_string(),
                at: crate::db::now(),
                connection: c.name.clone(),
                host,
                what: "chat".into(),
                model: req.model.clone(),
                actual_model: a.and_then(|a| a.identity.actual_model.clone()),
                actual_provider: a.and_then(|a| a.identity.actual_provider.clone()),
                status: e.map_or(Some(200), |e| e.status),
                request_id: a.and_then(|a| a.request_id.clone()),
                ms: t0.elapsed().as_millis() as u64,
                attempt,
                error: e.map(|e| e.message.clone()),
            });
            let e = match r {
                Ok(a) => return Ok(a),
                Err(e) => e,
            };
            if !e.retryable() || attempt > c.retries {
                return Err(e);
            }
            if sent {
                on(Event::Reset);
            }
            let jitter = uuid::Uuid::new_v4().as_bytes()[0] as f64 / 255.0;
            let wait = e.wait.unwrap_or(Duration::from_secs_f64(0.7 * 2f64.powi(attempt as i32 - 1) * (0.6 + 0.8 * jitter)));
            on(Event::Retry { attempt, wait, why: &e.message });
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = stop(&mut cancel) => return Err(fail("cancelled", "stopped")),
            }
        }
    }

    async fn once(&self, c: &Conn, key: Option<&str>, req: &Request, on: &mut (dyn FnMut(Event) + Send)) -> Result<Answer, Fail> {
        let t0 = Instant::now();
        let stream = req.stream && c.stream;
        let (path, body) = build(c, req, stream);
        let u = c.url(&path).map_err(|e| fail("setup", e.to_string()))?;
        let endpoint = u.origin().ascii_serialization();
        let limit = Duration::from_secs(c.timeout.clamp(5, 3600));
        let send = self.auth(self.http.post(u), c, key)?.json(&body).send();
        let r = tokio::time::timeout(limit, send).await.map_err(|_| fail("timeout", format!("no answer within {} seconds", c.timeout)))?.map_err(|e| Self::net(e, c, key))?;
        let r = Self::status(r, c, key).await?;
        let h = |n: &str| r.headers().get(n).and_then(|v| v.to_str().ok()).map(String::from);
        let routed = h("x-routed-via");
        let request_id = h("x-request-id").or(h("request-id")).or(h("x-goog-request-id"));
        let sse = h("content-type").is_some_and(|t| t.contains("event-stream"));
        let mut asm = Assembler::new(c.protocol());
        let mut first = None;
        if sse {
            let mut s = r.bytes_stream();
            let mut buf: Vec<u8> = vec![];
            'read: loop {
                let chunk = tokio::time::timeout(limit, s.next()).await.map_err(|_| fail("timeout", format!("the reply stopped for {} seconds", c.timeout)))?;
                let done = chunk.is_none();
                if let Some(b) = chunk {
                    buf.extend(b.map_err(|e| Self::net(e, c, key))?);
                } else {
                    buf.push(b'\n');
                }
                while let Some(i) = buf.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = buf.drain(..=i).collect();
                    let line = String::from_utf8_lossy(&line);
                    let Some(d) = line.trim_end().strip_prefix("data:") else { continue };
                    let d = d.trim_start();
                    if d == "[DONE]" {
                        asm.done = true;
                        break 'read;
                    }
                    let Ok(j) = serde_json::from_str::<Value>(d) else { continue };
                    if let Some(t) = asm.feed(&j).map_err(|m| fail("server", redact(&m, key)))? {
                        first.get_or_insert(t0.elapsed().as_millis() as u64);
                        on(Event::Text(&t));
                    }
                }
                if done {
                    break;
                }
            }
            if !asm.done && asm.finish.is_empty() {
                return Err(fail("network", "the connection closed before the reply was complete"));
            }
        } else {
            let j: Value = tokio::time::timeout(limit, r.json()).await.map_err(|_| fail("timeout", "the reply took too long"))?.map_err(|_| fail("bad_reply", "the service answered with something that is not JSON. Check the address."))?;
            asm.whole(&j).map_err(|m| fail("bad_reply", redact(&m, key)))?;
            if !asm.text.is_empty() {
                on(Event::Text(&asm.text.clone()));
            }
        }
        let mut a = asm.finish()?;
        a.identity.connection = c.name.clone();
        a.identity.endpoint = endpoint;
        a.identity.selected = req.model.clone();
        a.identity.requested = req.model.clone();
        let (m, p) = (a.identity.actual_model.take(), a.identity.actual_provider.take());
        a.identity.fill(routed.as_deref(), m.as_deref(), p.as_deref());
        a.request_id = request_id;
        a.ms = t0.elapsed().as_millis() as u64;
        a.first_ms = first;
        Ok(a)
    }
}

fn b64(b: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(b)
}

/// Path and JSON body for a protocol.
fn build(c: &Conn, r: &Request, stream: bool) -> (String, Value) {
    let max = r.max_tokens.unwrap_or(c.max_tokens);
    match c.protocol() {
        Protocol::Openai => {
            let mut ms = vec![];
            if !r.system.is_empty() {
                ms.push(json!({"role": "system", "content": r.system}));
            }
            let parts = |text: &str, im: &[Arc<Vec<u8>>]| -> Value {
                if im.is_empty() {
                    return text.into();
                }
                let mut v = vec![json!({"type": "text", "text": text})];
                v.extend(im.iter().map(|i| json!({"type": "image_url", "image_url": {"url": format!("data:image/jpeg;base64,{}", b64(i))}})));
                v.into()
            };
            // Pictures cannot go in tool results here, so they follow in a user turn.
            let mut later: Vec<Arc<Vec<u8>>> = vec![];
            for m in &r.messages {
                if !matches!(m, Msg::Tool { .. }) && !later.is_empty() {
                    ms.push(json!({"role": "user", "content": parts("Picture from the previous tool result:", &std::mem::take(&mut later))}));
                }
                match m {
                    Msg::User { text, images } => ms.push(json!({"role": "user", "content": parts(text, images)})),
                    Msg::Assistant { text, calls, raw } => {
                        let mut v = json!({"role": "assistant", "content": if text.is_empty() && !calls.is_empty() { Value::Null } else { text.clone().into() }});
                        if !calls.is_empty() {
                            v["tool_calls"] = calls.iter().map(|c| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": c.args.to_string()}})).collect();
                        }
                        if let Some(x) = raw.as_ref().map(|r| &r["reasoning_content"]).filter(|x| x.is_string() && c.provider == "deepseek" && !calls.is_empty()) {
                            v["reasoning_content"] = x.clone();
                        }
                        ms.push(v);
                    }
                    Msg::Tool { id, result, images, .. } => {
                        ms.push(json!({"role": "tool", "tool_call_id": id, "content": result}));
                        later.extend(images.iter().cloned());
                    }
                }
            }
            if !later.is_empty() {
                ms.push(json!({"role": "user", "content": parts("Picture from the previous tool result:", &later)}));
            }
            let mut b = json!({"model": r.model, "messages": ms, "stream": stream});
            b[if c.provider == "openai" { "max_completion_tokens" } else { "max_tokens" }] = max.into();
            if let Some(t) = c.temperature {
                b["temperature"] = t.into();
            }
            if !r.tools.is_empty() {
                b["tools"] = r.tools.iter().map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.schema}})).collect();
            }
            ("/chat/completions".into(), b)
        }
        Protocol::Anthropic => {
            let mut ms: Vec<Value> = vec![];
            let img = |i: &Arc<Vec<u8>>| json!({"type": "image", "source": {"type": "base64", "media_type": "image/jpeg", "data": b64(i)}});
            for m in &r.messages {
                let (role, content): (&str, Vec<Value>) = match m {
                    Msg::User { text, images } => ("user", images.iter().map(img).chain([json!({"type": "text", "text": text})]).collect()),
                    Msg::Assistant { text, calls, raw } => (
                        "assistant",
                        match raw.as_ref().and_then(|r| r["content"].as_array()) {
                            Some(v) => v.clone(),
                            None => (!text.is_empty()).then(|| json!({"type": "text", "text": text})).into_iter().chain(calls.iter().map(|c| json!({"type": "tool_use", "id": c.id, "name": c.name, "input": c.args}))).collect(),
                        },
                    ),
                    Msg::Tool { id, result, error, images, .. } => ("user", vec![json!({"type": "tool_result", "tool_use_id": id, "is_error": error, "content": ([json!({"type": "text", "text": result})].into_iter().chain(images.iter().map(img)).collect::<Vec<_>>())})]),
                };
                // Results of parallel calls must share one user turn.
                match ms.last_mut() {
                    Some(l) if l["role"] == role => l["content"].as_array_mut().unwrap().extend(content),
                    _ => ms.push(json!({"role": role, "content": content})),
                }
            }
            let mut b = json!({"model": r.model, "messages": ms, "max_tokens": max, "stream": stream});
            if !r.system.is_empty() {
                b["system"] = r.system.clone().into();
            }
            if let Some(t) = c.temperature {
                b["temperature"] = t.into();
            }
            if !r.tools.is_empty() {
                b["tools"] = r.tools.iter().map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.schema})).collect();
            }
            ("/messages".into(), b)
        }
        Protocol::Gemini => {
            let mut ms: Vec<Value> = vec![];
            let img = |i: &Arc<Vec<u8>>| json!({"inlineData": {"mimeType": "image/jpeg", "data": b64(i)}});
            for m in &r.messages {
                let (role, parts): (&str, Vec<Value>) = match m {
                    Msg::User { text, images } => ("user", [json!({"text": text})].into_iter().chain(images.iter().map(img)).collect()),
                    Msg::Assistant { text, calls, .. } => (
                        "model",
                        (!text.is_empty()).then(|| json!({"text": text})).into_iter().chain(calls.iter().map(|c| {
                            let mut v = json!({"functionCall": {"name": c.name, "args": c.args}});
                            if let Some(s) = &c.extra {
                                v["thoughtSignature"] = s.clone();
                            }
                            v
                        })).collect(),
                    ),
                    Msg::Tool { name, result, error, images, .. } => ("user", [json!({"functionResponse": {"name": name, "response": {if *error { "error" } else { "result" }: result}}})].into_iter().chain(images.iter().map(img)).collect()),
                };
                match ms.last_mut() {
                    Some(l) if l["role"] == role => l["parts"].as_array_mut().unwrap().extend(parts),
                    _ => ms.push(json!({"role": role, "parts": parts})),
                }
            }
            let mut b = json!({"contents": ms, "generationConfig": {"maxOutputTokens": max}});
            if !r.system.is_empty() {
                b["systemInstruction"] = json!({"parts": [{"text": r.system}]});
            }
            if let Some(t) = c.temperature {
                b["generationConfig"]["temperature"] = t.into();
            }
            if !r.tools.is_empty() {
                let clean = |s: &Value| {
                    // Gemini accepts a subset of JSON Schema.
                    fn go(v: &Value) -> Value {
                        match v {
                            Value::Object(o) => o.iter().filter(|(k, v)| !(k.as_str() == "additionalProperties" || k.as_str() == "properties" && v.as_object().is_some_and(|o| o.is_empty()))).map(|(k, v)| (k.clone(), go(v))).collect(),
                            Value::Array(a) => a.iter().map(go).collect(),
                            v => v.clone(),
                        }
                    }
                    go(s)
                };
                b["tools"] = json!([{"functionDeclarations": r.tools.iter().map(|t| {
                    let mut d = json!({"name": t.name, "description": t.description});
                    if t.schema["properties"].as_object().is_some_and(|o| !o.is_empty()) { d["parameters"] = clean(&t.schema); }
                    d
                }).collect::<Vec<_>>()}]);
            }
            let m = r.model.trim_start_matches("models/");
            (format!("/models/{m}:{}", if stream { "streamGenerateContent?alt=sse" } else { "generateContent" }), b)
        }
    }
}

/// Collects a reply from stream events or a whole body.
struct Assembler {
    proto: Protocol,
    text: String,
    calls: Vec<(String, String, String, Option<Value>)>,
    blocks: Vec<Value>,
    partial: Vec<String>,
    reasoning: String,
    model: Option<String>,
    provider: Option<String>,
    finish: String,
    usage: (Option<u64>, Option<u64>),
    done: bool,
}
impl Assembler {
    fn new(proto: Protocol) -> Self {
        Assembler { proto, text: String::new(), calls: vec![], blocks: vec![], partial: vec![], reasoning: String::new(), model: None, provider: None, finish: String::new(), usage: (None, None), done: false }
    }
    fn say(&mut self, t: &str) -> Option<String> {
        self.text += t;
        (!t.is_empty()).then(|| t.to_string())
    }
    fn feed(&mut self, j: &Value) -> Result<Option<String>, String> {
        if !j["error"].is_null() {
            return Err(j["error"]["message"].as_str().or(j["error"].as_str()).unwrap_or("the service reported an error").to_string());
        }
        let s = |v: &Value| v.as_str().map(String::from);
        match self.proto {
            Protocol::Openai => {
                self.model = s(&j["model"]).filter(|m| !m.is_empty()).or(self.model.take());
                self.provider = s(&j["provider"]).or(self.provider.take());
                if let Some(u) = j["usage"].as_object() {
                    self.usage = (u.get("prompt_tokens").and_then(|v| v.as_u64()), u.get("completion_tokens").and_then(|v| v.as_u64()));
                }
                let c = &j["choices"][0];
                if let Some(f) = c["finish_reason"].as_str() {
                    self.finish = f.into();
                }
                let d = if c["delta"].is_object() { &c["delta"] } else { &c["message"] };
                self.reasoning += d["reasoning_content"].as_str().unwrap_or("");
                for (n, t) in d["tool_calls"].as_array().into_iter().flatten().enumerate() {
                    let id = t["id"].as_str().unwrap_or("");
                    let i = t["index"].as_u64().map(|i| i as usize).unwrap_or(if id.is_empty() { self.calls.len().saturating_sub(1) } else { self.calls.len().max(n) }).min(self.calls.len());
                    if i == self.calls.len() {
                        self.calls.push(Default::default());
                    }
                    let c = &mut self.calls[i];
                    if !id.is_empty() {
                        c.0 = id.into();
                    }
                    if c.1.is_empty() {
                        c.1 = t["function"]["name"].as_str().unwrap_or("").into();
                    }
                    match &t["function"]["arguments"] {
                        Value::String(a) => c.2 += a,
                        Value::Object(o) => c.2 = Value::Object(o.clone()).to_string(),
                        _ => {}
                    }
                }
                // Some services send content as a list of parts.
                let t = match &d["content"] {
                    Value::String(t) => t.clone(),
                    Value::Array(a) => a.iter().filter_map(|p| p["text"].as_str()).collect(),
                    _ => String::new(),
                };
                Ok(self.say(&t))
            }
            Protocol::Anthropic => match j["type"].as_str().unwrap_or("") {
                "message_start" => {
                    self.model = s(&j["message"]["model"]);
                    self.usage.0 = j["message"]["usage"]["input_tokens"].as_u64();
                    Ok(None)
                }
                "content_block_start" => {
                    self.blocks.push(j["content_block"].clone());
                    self.partial.push(String::new());
                    let t = j["content_block"]["text"].as_str().unwrap_or("").to_string();
                    Ok(self.say(&t))
                }
                "content_block_delta" => {
                    let i = (j["index"].as_u64().unwrap_or(0) as usize).min(self.blocks.len().saturating_sub(1));
                    let Some(b) = self.blocks.get_mut(i) else { return Ok(None) };
                    let d = &j["delta"];
                    let mut add = |k: &str| {
                        let t = d[k].as_str().unwrap_or("");
                        b[k] = format!("{}{t}", b[k].as_str().unwrap_or("")).into();
                        t.to_string()
                    };
                    match d["type"].as_str().unwrap_or("") {
                        "text_delta" => { let t = add("text"); return Ok(self.say(&t)); }
                        "thinking_delta" => { add("thinking"); }
                        "signature_delta" => { add("signature"); }
                        "input_json_delta" => self.partial[i] += d["partial_json"].as_str().unwrap_or(""),
                        _ => {}
                    }
                    Ok(None)
                }
                "message_delta" => {
                    self.finish = s(&j["delta"]["stop_reason"]).unwrap_or_default();
                    self.usage.1 = j["usage"]["output_tokens"].as_u64();
                    Ok(None)
                }
                "message_stop" => { self.done = true; Ok(None) }
                _ => Ok(None),
            },
            Protocol::Gemini => {
                self.model = s(&j["modelVersion"]).or(self.model.take());
                if let Some(u) = j["usageMetadata"].as_object() {
                    self.usage = (u.get("promptTokenCount").and_then(|v| v.as_u64()), u.get("candidatesTokenCount").and_then(|v| v.as_u64()));
                }
                if let Some(b) = j["promptFeedback"]["blockReason"].as_str() {
                    return Err(format!("the request was blocked by the provider ({b})"));
                }
                let c = &j["candidates"][0];
                if let Some(f) = c["finishReason"].as_str() {
                    self.finish = f.to_lowercase();
                }
                let mut t = String::new();
                for p in c["content"]["parts"].as_array().into_iter().flatten() {
                    if p["functionCall"].is_object() {
                        let n = self.calls.len();
                        self.calls.push((format!("call_{n}"), s(&p["functionCall"]["name"]).unwrap_or_default(), p["functionCall"]["args"].to_string(), p.get("thoughtSignature").cloned()));
                    } else if p["thought"] != true {
                        t += p["text"].as_str().unwrap_or("");
                    }
                }
                Ok(self.say(&t))
            }
        }
    }
    fn whole(&mut self, j: &Value) -> Result<(), String> {
        if self.proto == Protocol::Anthropic && j["error"].is_null() {
            let Some(c) = j["content"].as_array() else { return Err("the reply has no content. Check the address and protocol.".into()) };
            self.model = j["model"].as_str().map(String::from);
            self.finish = j["stop_reason"].as_str().unwrap_or("").into();
            self.usage = (j["usage"]["input_tokens"].as_u64(), j["usage"]["output_tokens"].as_u64());
            self.blocks = c.clone();
            self.partial = vec![String::new(); c.len()];
            self.text = c.iter().filter_map(|b| b["text"].as_str()).collect();
            return Ok(());
        }
        let key = if self.proto == Protocol::Openai { "choices" } else { "candidates" };
        if j["error"].is_null() && j["promptFeedback"].is_null() && !j[key].as_array().is_some_and(|a| !a.is_empty()) {
            return Err("the reply has no content. Check the address and protocol.".into());
        }
        self.feed(j).map(|_| ())
    }
    fn finish(mut self) -> Result<Answer, Fail> {
        let mut calls = vec![];
        let args = |s: &str| -> Result<Value, Fail> {
            if s.trim().is_empty() || s == "null" {
                return Ok(json!({}));
            }
            // Broken arguments are handed on as text: the tool layer rejects them and tells the model.
            Ok(serde_json::from_str(s).unwrap_or_else(|_| Value::String(s.into())))
        };
        let mut raw = None;
        if self.proto == Protocol::Anthropic {
            for (b, p) in self.blocks.iter_mut().zip(&self.partial) {
                if b["type"] == "tool_use" {
                    if !p.is_empty() {
                        b["input"] = args(p)?;
                    }
                    calls.push(Call { id: b["id"].as_str().unwrap_or("").into(), name: b["name"].as_str().unwrap_or("").into(), args: b["input"].clone(), extra: None });
                    if !b["input"].is_object() {
                        b["input"] = json!({});
                    }
                }
            }
            self.blocks.retain(|b| !(b["type"] == "text" && b["text"].as_str().unwrap_or("").is_empty()));
            raw = Some(json!({"content": self.blocks}));
        } else {
            for (n, (id, name, a, extra)) in self.calls.iter().enumerate() {
                calls.push(Call { id: if id.is_empty() { format!("call_{n}") } else { id.clone() }, name: name.clone(), args: args(a)?, extra: extra.clone() });
            }
            if !self.reasoning.is_empty() {
                raw = Some(json!({"reasoning_content": self.reasoning}));
            }
        }
        calls.retain(|c| !c.name.is_empty());
        Ok(Answer { text: self.text, calls, raw, identity: Identity { actual_model: self.model, actual_provider: self.provider, ..Default::default() }, finish: self.finish, input_tokens: self.usage.0, output_tokens: self.usage.1, ..Default::default() })
    }
}
