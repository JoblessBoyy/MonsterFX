//! Monster AI against scripted servers: discovery, sign-in, streaming, tools, fallback, identity
//! and key safety. No real service is contacted.
use mfx_app::ai::agent::Ask;
use mfx_app::secrets::Memory;
use mfx_app::{App, Reply};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
struct Req { path: String, headers: Vec<(String, String)>, body: Value }
impl Req {
    fn h(&self, k: &str) -> Option<&str> { self.headers.iter().find(|h| h.0 == k).map(|h| h.1.as_str()) }
}
struct Res { status: u16, headers: Vec<(&'static str, String)>, chunks: Vec<String>, delay: u64 }
fn js(v: Value) -> Res { Res { status: 200, headers: vec![("content-type", "application/json".into())], chunks: vec![v.to_string()], delay: 0 } }
fn err(status: u16, m: &str) -> Res { Res { status, ..js(json!({"error": {"message": m}})) } }
fn sse(l: Vec<Value>, done: bool) -> Res {
    let mut c: Vec<String> = l.into_iter().map(|v| format!("data: {v}\n\n")).collect();
    if done { c.push("data: [DONE]\n\n".into()); }
    Res { status: 200, headers: vec![("content-type", "text/event-stream".into())], chunks: c, delay: 0 }
}
struct Server { url: String, seen: Arc<Mutex<Vec<Req>>> }
fn serve(f: impl Fn(&Req, usize) -> Res + Send + Sync + 'static) -> Server {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}/v1", l.local_addr().unwrap().port());
    let seen = Arc::new(Mutex::new(vec![]));
    let (s2, f) = (seen.clone(), Arc::new(f));
    std::thread::spawn(move || for c in l.incoming().flatten() {
        let (s, f) = (s2.clone(), f.clone());
        std::thread::spawn(move || {
            let mut r = BufReader::new(c.try_clone().unwrap());
            let mut line = String::new();
            if r.read_line(&mut line).unwrap_or(0) == 0 { return }
            let path = line.split(' ').nth(1).unwrap_or("").to_string();
            let (mut headers, mut n) = (vec![], 0);
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap();
                let Some((k, v)) = h.trim_end().split_once(':') else { break };
                let (k, v) = (k.to_lowercase(), v.trim().to_string());
                if k == "content-length" { n = v.parse().unwrap(); }
                headers.push((k, v));
            }
            let mut b = vec![0; n];
            r.read_exact(&mut b).unwrap();
            let q = Req { path, headers, body: serde_json::from_slice(&b).unwrap_or(Value::Null) };
            let i = { let mut s = s.lock().unwrap(); s.push(q.clone()); s.len() - 1 };
            let a = f(&q, i);
            let mut o = format!("HTTP/1.1 {} X\r\nconnection: close\r\ntransfer-encoding: chunked\r\n", a.status);
            a.headers.iter().for_each(|(k, v)| o += &format!("{k}: {v}\r\n"));
            let mut c = c;
            let _ = c.write_all((o + "\r\n").as_bytes());
            for x in a.chunks {
                if a.delay > 0 { std::thread::sleep(Duration::from_millis(a.delay)); }
                // Split inside characters and lines, as networks do.
                for p in x.as_bytes().chunks(7) { if write!(c, "{:x}\r\n", p.len()).and_then(|_| c.write_all(p)).and_then(|_| c.write_all(b"\r\n")).is_err() { return } }
                let _ = c.flush();
            }
            let _ = c.write_all(b"0\r\n\r\n");
        });
    });
    Server { url, seen }
}
fn app(name: &str) -> Arc<App> {
    let d = std::env::temp_dir().join(format!("mfx-ai-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let a = App::new(d, Box::new(Memory::default())).unwrap();
    call(&a, "project_new", json!({"name": "T"}));
    a
}
fn try_call(a: &Arc<App>, c: &str, v: Value) -> Result<Value, String> {
    match a.call(c, v)? { Reply::Json(v) => Ok(v), Reply::Bytes(b, _) => Ok(json!(b.len())) }
}
fn call(a: &Arc<App>, c: &str, v: Value) -> Value { try_call(a, c, v).unwrap_or_else(|e| panic!("{c}: {e}")) }
const KEY: &str = "zz-very-secret-key-123";
fn connect(a: &Arc<App>, provider: &str, url: &str, model: &str, more: Value) -> String {
    let mut c = json!({"provider": provider, "base_url": url, "model": model, "name": provider, "timeout": 5, "retries": 2});
    mfx_core::commands::merge(&mut c, &more);
    call(a, "ai_save", json!({"connection": c, "key": KEY}))["id"].as_str().unwrap().into()
}
fn wait_job(a: &Arc<App>, id: &Value) -> Value {
    let t = Instant::now();
    loop {
        let l = call(a, "jobs", json!({}));
        let j = l.as_array().unwrap().iter().find(|j| j["id"] == *id).unwrap().clone();
        if j["state"] != "running" { return j }
        assert!(t.elapsed().as_secs() < 40, "job hangs");
        std::thread::sleep(Duration::from_millis(20));
    }
}
fn ask(a: &Arc<App>, text: &str, mode: &str, more: impl FnOnce(&mut Ask)) -> (Value, Vec<Value>) {
    let from = call(a, "events", json!({"since": -1}))["next"].as_i64().unwrap();
    let mut q = Ask { text: text.into(), mode: mode.into(), ..Default::default() };
    more(&mut q);
    a.ai_ask(q).unwrap();
    let (mut at, mut all, t) = (from, vec![], Instant::now());
    loop {
        let e = call(a, "events", json!({"since": at, "ms": 500}));
        at = e["next"].as_i64().unwrap();
        for e in e["events"].as_array().unwrap().iter().filter(|e| e["name"] == "ai") {
            all.push(e["data"].clone());
            if e["data"]["kind"] == "done" || e["data"]["kind"] == "failed" { return (e["data"]["message"].clone(), all) }
        }
        assert!(t.elapsed().as_secs() < 30, "no answer: {all:?}");
    }
}
fn chunk(text: &str) -> Value { json!({"model": "auto", "choices": [{"delta": {"content": text}}]}) }
fn last_text(q: &Req) -> String { q.body["messages"].as_array().unwrap().iter().rev().find(|m| m["role"] == "user").map(|m| m["content"].as_str().map(String::from).unwrap_or(m["content"].to_string())).unwrap() }

/// A FreeLLMAPI-like router.
fn router(q: &Req, _: usize) -> Res {
    if q.h("authorization") != Some(&format!("Bearer {KEY}")) { return err(401, &format!("bad key {}", q.h("authorization").unwrap_or(""))) }
    if q.path.ends_with("/models") { return js(json!({"data": [{"id": "auto"}, {"id": "llama-x", "context_window": 131072, "supports_tools": true}]})) }
    let u = last_text(q);
    let stream = q.body["stream"] == true;
    let mut r = if q.body["tools"].is_array() && u.contains("set_level") {
        // Arguments arrive in pieces.
        sse(vec![json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "c1", "function": {"name": "set_level", "arguments": "{\"le"}}]}}]}), json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "function": {"arguments": "vel\": 7}"}}]}, "finish_reason": "tool_calls"}]})], true)
    } else {
        let t = if u.contains("JSON") { "```json\n{\"ok\": true, \"n\": 3}\n```" } else if u.contains("colour") { "Blue." } else { "جاهز ready" };
        if stream { sse(vec![chunk(&t[..t.char_indices().nth(3).unwrap().0]), chunk(&t[t.char_indices().nth(3).unwrap().0..]), json!({"choices": [{"delta": {}, "finish_reason": "stop"}]})], true) } else { js(json!({"model": "auto", "choices": [{"message": {"content": t}, "finish_reason": "stop"}]})) }
    };
    r.headers.push(("x-routed-via", "groq/llama-3.3-70b".into()));
    r.headers.push(("x-request-id", "rq-1".into()));
    r
}

#[test]
fn freellmapi_is_detected_and_identified() {
    let a = app("free");
    let s = serve(router);
    let id = connect(&a, "freellmapi", &s.url, "", json!({}));
    let j = wait_job(&a, &call(&a, "ai_test", json!({"id": id})));
    let d = &j["detail"];
    assert_eq!(d["ok"], true, "{j}");
    let st = |k: &str| d["steps"].as_array().unwrap().iter().find(|s| s["id"] == k).unwrap()["state"].as_str().unwrap().to_string();
    for k in ["address", "secure", "reach", "auth", "models", "chat", "stream", "tools", "json", "vision", "identity"] { assert_eq!(st(k), "ok", "{k}: {d}"); }
    assert_eq!(d["identity"]["actual_provider"], "groq");
    assert_eq!(d["identity"]["actual_model"], "llama-3.3-70b");
    assert_eq!(d["identity"]["requested"], "auto");
    let c = &call(&a, "ai", json!({}))["connections"][0];
    assert_eq!((c["checked"]["tools"].clone(), c["checked"]["vision"].clone()), (json!(true), json!(true)));
    let names: Vec<&str> = c["models"].as_array().unwrap().iter().filter_map(|m| m["id"].as_str()).collect();
    for n in ["auto", "auto:fast", "auto:smart", "llama-x"] { assert!(names.contains(&n), "{names:?}"); }
    // Unreported identity stays unreported.
    let s = serve(|q, _| if q.path.ends_with("/models") { err(404, "no") } else { js(json!({"model": "auto", "choices": [{"message": {"content": "hi"}, "finish_reason": "stop"}]})) });
    connect(&a, "freellmapi", &s.url, "auto", json!({"name": "silent"}));
    let c = call(&a, "ai", json!({}))["connections"][1]["id"].clone();
    let (m, _) = ask(&a, "hello", "ask", |q| q.connection = c.as_str().map(Into::into));
    assert_eq!(m["meta"]["identity"]["actual_model"], Value::Null);
    assert_eq!(m["meta"]["identity"]["actual_provider"], Value::Null);
    assert_eq!(m["meta"]["identity"]["selected"], "auto");
}

#[test]
fn keys_never_leak() {
    let a = app("keys");
    let s = serve(router);
    // The service echoes the key in its error message.
    let id = connect(&a, "freellmapi", &s.url, "auto", json!({}));
    a.secrets.set(&id, "wrong-key-that-is-echoed").unwrap();
    let j = wait_job(&a, &call(&a, "ai_test", json!({"id": id})));
    assert_eq!(j["detail"]["ok"], false);
    let all = format!("{j}{}{}{}{}", call(&a, "ai", json!({})), call(&a, "ai_log", json!({})), call(&a, "diagnostics", json!({})), call(&a, "log", json!({})));
    assert!(!all.contains("wrong-key") && !all.contains(KEY), "{all}");
    let db = std::fs::read(a.dirs.data.join("monsterfx.db")).unwrap();
    let wal = std::fs::read(a.dirs.data.join("monsterfx.db-wal")).unwrap_or_default();
    for b in [db, wal] { assert!(!b.windows(9).any(|w| w == b"wrong-key" || w == b"zz-very-s")); }
    // A saved key is not sent to a new address, and plain http needs consent.
    let mut c = call(&a, "ai", json!({}))["connections"][0].clone();
    c["base_url"] = "https://other.example/v1".into();
    assert!(try_call(&a, "ai_save", json!({"connection": c})).unwrap_err().contains("enter the key again"));
    c["base_url"] = "http://other.example/v1".into();
    assert!(try_call(&a, "ai_save", json!({"connection": c, "key": "k"})).unwrap_err().contains("HTTPS"));
    // Redirects are not followed.
    let trap = serve(|_, _| js(json!({"data": []})));
    let to = trap.url.clone();
    let s = serve(move |_, _| Res { headers: vec![("location", to.clone())], status: 302, chunks: vec![], delay: 0 });
    let id2 = connect(&a, "custom_openai", &s.url, "m", json!({}));
    assert!(try_call(&a, "ai_models", json!({"id": id2})).unwrap_err().contains("redirect"));
    assert!(trap.seen.lock().unwrap().is_empty());
    call(&a, "ai_remove", json!({"id": id}));
    assert_eq!(a.secrets.get(&id).unwrap(), None);
}

/// Seconds on the timeline, one solid clip to work with.
fn with_clip(a: &Arc<App>) -> String {
    let p = call(a, "project", json!({}));
    let t = p["project"]["tracks"].as_array().unwrap().iter().rev().find(|t| t["kind"] == "video").unwrap()["id"].clone();
    let c = mfx_core::model::Clip::new(mfx_core::model::Content::Solid { color: "#336699".into() }, "Blue", 0, mfx_core::time::from_secs(4.0));
    call(a, "edit", json!({"cmds": [{"op": "add_clip", "track_id": t, "clip": c}]}));
    c.id
}

#[test]
fn tools_make_a_draft_that_applies_as_one_undo_step() {
    let a = app("tools");
    let clip = with_clip(&a);
    let id = clip.clone();
    let s = serve(move |q, i| {
        let call = |n: &str, name: &str, a: Value| json!({"index": n.parse::<i32>().unwrap(), "id": format!("c{i}{n}"), "function": {"name": name, "arguments": a.to_string()}});
        let say = |c: Vec<Value>| sse(vec![json!({"model": "m-real", "choices": [{"delta": {"tool_calls": c}, "finish_reason": "tool_calls"}]})], true);
        match i {
            0 => say(vec![call("0", "inspect_timeline", json!({})), call("1", "search_effects", json!({"query": "glitch"}))]),
            1 => {
                let t = q.body["messages"].as_array().unwrap();
                assert!(t.iter().filter(|m| m["role"] == "tool").count() == 2 && t.iter().any(|m| m["content"].to_string().contains(&id)));
                // One good edit, one with a bad value, one that does not exist, broken JSON.
                say(vec![call("0", "add_effect", json!({"clip_id": id, "effect": "digital_glitch", "intensity": 0.5})), call("1", "add_effect", json!({"clip_id": id, "effect": "glow", "intensity": 9})), call("2", "run_shell", json!({"cmd": "dir"})), json!({"index": 3, "id": "x", "function": {"name": "split_clip", "arguments": "{broken"}}), call("4", "split_clip", json!({"clip_id": id, "time": 2.0})), call("5", "add_text", json!({"text": "أهلا World", "start": 0, "duration": 2}))])
            }
            _ => {
                let m: Vec<String> = q.body["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").map(|m| m["content"].to_string()).collect();
                assert!(m.iter().any(|m| m.contains("between 0 and 1")) && m.iter().any(|m| m.contains("no tool 'run_shell'")) && m.iter().any(|m| m.contains("must be a JSON object")), "{m:?}");
                sse(vec![chunk("Added a glitch"), chunk(" and a title."), json!({"choices": [{"delta": {}, "finish_reason": "stop"}]})], true)
            }
        }
    });
    connect(&a, "custom_openai", &s.url, "m", json!({}));
    let rev = call(&a, "project", json!({}))["rev"].clone();
    let (m, ev) = ask(&a, "glitch it", "edit", |_| {});
    assert_eq!(m["text"], "Added a glitch and a title.", "{m}");
    assert_eq!(m["meta"]["state"], "proposed");
    assert_eq!(m["meta"]["changes"].as_array().unwrap().len(), 3, "{m}");
    assert!(ev.iter().any(|e| e["kind"] == "text"));
    assert_eq!(m["meta"]["identities"][0]["actual_model"], "m-real");
    let p = call(&a, "project", json!({}));
    assert_eq!(p["rev"], rev, "nothing changes before the user accepts");
    // The project moves on; the proposal is replayed on top.
    call(&a, "edit", json!({"cmds": [{"op": "add_marker", "t": 5}]}));
    let p = call(&a, "draft_apply", json!({}));
    let clips: Vec<Value> = p["project"]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap().clone()).collect();
    assert_eq!(clips.len(), 3);
    assert!(clips.iter().any(|c| c["effects"][0]["effect"] == "digital_glitch"));
    assert_eq!(p["project"]["markers"].as_array().unwrap().len(), 1);
    assert_eq!(p["project"]["ai_operations"].as_array().unwrap().len(), 1);
    let p = call(&a, "undo", json!({}));
    assert_eq!(p["project"]["tracks"].as_array().unwrap().iter().map(|t| t["clips"].as_array().unwrap().len()).sum::<usize>(), 1, "one undo reverts all of it");
    let c = call(&a, "ai_conversations", json!({}));
    let l = call(&a, "ai_conversation", json!({"id": c[0]["id"]}));
    assert_eq!(l[1]["meta"]["state"], "applied");
    // The key is not sent anywhere but in the header, and prompts are not in the log.
    assert!(!call(&a, "diagnostics", json!({})).to_string().contains("glitch it"));
    assert!(s.seen.lock().unwrap().iter().all(|q| !q.body.to_string().contains(KEY)));
    // Read-only mode refuses edits.
    assert!(mfx_app::ai::tools::for_mode("ask").iter().all(|t| !t.name.starts_with("add_")));
}

#[test]
fn anthropic_and_gemini_protocols() {
    let a = app("proto");
    let clip = with_clip(&a);
    let id = clip.clone();
    let an = serve(move |q, i| {
        assert_eq!((q.h("x-api-key"), q.h("anthropic-version"), q.h("authorization")), (Some(KEY), Some("2023-06-01"), None));
        assert!(q.path.ends_with("/v1/messages"));
        if i == 0 {
            assert!(q.body["system"].as_str().unwrap().contains("Monster AI") && q.body["tools"][0]["input_schema"].is_object() && q.body["max_tokens"].is_number());
            sse(vec![json!({"type": "message_start", "message": {"model": "claude-test", "usage": {"input_tokens": 5}}}), json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": "", "signature": ""}}), json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "hm"}}), json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "sig"}}), json!({"type": "content_block_start", "index": 1, "content_block": {"type": "tool_use", "id": "t1", "name": "update_transform", "input": {}}}), json!({"type": "content_block_delta", "index": 1, "delta": {"type": "input_json_delta", "partial_json": "{\"clip_id\": \""}}), json!({"type": "content_block_delta", "index": 1, "delta": {"type": "input_json_delta", "partial_json": format!("{id}\", \"scale\": 0.5}}")}}), json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": {"output_tokens": 9}}), json!({"type": "message_stop"})], false)
        } else {
            let m = q.body["messages"].as_array().unwrap();
            let l = &m[m.len() - 2]["content"];
            assert_eq!((l[0]["signature"].as_str(), l[1]["input"]["scale"].as_f64()), (Some("sig"), Some(0.5)), "thinking is sent back unchanged");
            assert_eq!(m[m.len() - 1]["content"][0]["tool_use_id"], "t1");
            sse(vec![json!({"type": "message_start", "message": {"model": "claude-test"}}), json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}), json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Scaled."}}), json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}}), json!({"type": "message_stop"})], false)
        }
    });
    let c1 = connect(&a, "custom_anthropic", &an.url, "claude-x", json!({}));
    let (m, _) = ask(&a, "half size", "edit", |q| q.connection = Some(c1));
    assert_eq!((m["text"].as_str(), m["meta"]["changes"].as_array().map(|c| c.len())), (Some("Scaled."), Some(1)), "{m}");
    assert_eq!(m["meta"]["identity"]["actual_model"], "claude-test");
    let ge = serve(|q, i| {
        assert_eq!((q.h("x-goog-api-key"), q.path.contains("key=")), (Some(KEY), false));
        if i == 0 {
            assert!(q.path.ends_with("/models/gem-1:streamGenerateContent?alt=sse"), "{}", q.path);
            assert!(!q.body.to_string().contains("additionalProperties"));
            sse(vec![json!({"modelVersion": "gem-1-real", "candidates": [{"content": {"parts": [{"functionCall": {"name": "inspect_project", "args": {}}, "thoughtSignature": "ts"}]}, "finishReason": "STOP"}]})], false)
        } else {
            let m = q.body["contents"].as_array().unwrap();
            assert_eq!(m[m.len() - 2]["parts"][0]["thoughtSignature"], "ts");
            assert_eq!(m[m.len() - 1]["parts"][0]["functionResponse"]["name"], "inspect_project");
            sse(vec![json!({"modelVersion": "gem-1-real", "candidates": [{"content": {"parts": [{"text": "Four seconds."}]}, "finishReason": "STOP"}]})], false)
        }
    });
    let c2 = connect(&a, "gemini", &ge.url, "gem-1", json!({}));
    let (m, _) = ask(&a, "how long", "ask", |q| q.connection = Some(c2));
    assert_eq!(m["text"], "Four seconds.", "{m}");
    assert_eq!(m["meta"]["identity"]["actual_model"], "gem-1-real");
}

#[test]
fn retry_fallback_and_structured_replies() {
    let a = app("fall");
    let clip = with_clip(&a);
    // Fails twice, then answers: the user only sees a retry.
    let s = serve(|_, i| if i < 2 { Res { headers: vec![("retry-after", "0".into())], ..err(429, "slow down") } } else { js(json!({"model": "a1", "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}]})) });
    let c = connect(&a, "custom_openai", &s.url, "a", json!({"name": "First"}));
    let (m, ev) = ask(&a, "hi", "ask", |_| {});
    assert_eq!(m["text"], "ok");
    assert_eq!(ev.iter().filter(|e| e["kind"] == "retry").count(), 2);
    call(&a, "ai_remove", json!({"id": c}));
    // Dead service, then a model without tools that must answer in JSON.
    let dead = serve(|_, _| err(500, "down"));
    let c1 = connect(&a, "custom_openai", &dead.url, "a", json!({"name": "First", "retries": 0}));
    let id = clip.clone();
    let s = serve(move |q, i| {
        if q.body["tools"].is_array() { return err(400, "this model does not support tools") }
        let t = match i {
            1 => "{\"say\": \"\", \"calls\": [{\"name\": \"update_transform\", oops".to_string(),
            2 => { assert!(last_text(q).contains("not valid JSON")); format!("Sure!\n```json\n{}\n```", json!({"say": "Fading.", "calls": [{"name": "update_transform", "arguments": {"clip_id": id, "opacity": 0.5}}]})) }
            _ => { assert!(last_text(q).contains("update_transform ok")); json!({"say": "Done.", "calls": []}).to_string() }
        };
        js(json!({"model": "b1", "choices": [{"message": {"content": t}, "finish_reason": "stop"}]}))
    });
    let c2 = connect(&a, "custom_openai", &s.url, "b", json!({"name": "Second"}));
    call(&a, "settings_set", json!({"patch": {"ai": {"assign": {"edit": {"connection": c1, "model": "a"}}, "fallback": [{"connection": c2, "model": "b"}]}}}));
    let (m, _) = ask(&a, "fade", "edit", |_| {});
    assert_eq!(m["text"], "Fading.\n\nDone.", "{m}");
    let n = m["meta"]["notices"].to_string();
    assert!(n.contains("Switched to Second") && n.contains("does not accept tools"), "{n}");
    assert_eq!(m["meta"]["changes"].as_array().unwrap().len(), 1);
    call(&a, "draft_discard", json!({}));
    // Prose that merely describes a command does nothing.
    let s = serve(|_, _| js(json!({"model": "b1", "choices": [{"message": {"content": "I will run delete_clip now: delete_clip(all)"}, "finish_reason": "stop"}]})));
    let c3 = connect(&a, "custom_openai", &s.url, "b", json!({"name": "Third", "tools": "off"}));
    let (m, _) = ask(&a, "x", "edit", |q| q.connection = Some(c3));
    assert_eq!(m["meta"]["changes"], Value::Null);
    assert_eq!(call(&a, "draft", json!({})), Value::Null);
}

#[test]
fn stop_and_timeouts() {
    let a = app("stop");
    let s = serve(|_, _| Res { delay: 300, ..sse((0..60).map(|i| chunk(&format!("w{i} "))).collect(), true) });
    connect(&a, "custom_openai", &s.url, "m", json!({}));
    let b = a.clone();
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(900)); b.call("ai_stop", json!({})).ok(); });
    let t = Instant::now();
    let (m, _) = ask(&a, "count", "ask", |_| {});
    assert!(m["text"] == "Stopped." && t.elapsed().as_secs() < 4, "{m}");
    // A stream that is cut off is an error, not a short answer.
    let s = serve(|_, _| sse(vec![chunk("half an ans")], false));
    let c = connect(&a, "custom_openai", &s.url, "m", json!({"retries": 0}));
    let (m, _) = ask(&a, "x", "ask", |q| q.connection = Some(c));
    assert!(m["role"] == "error" && m["text"].as_str().unwrap().contains("before the reply was complete"), "{m}");
    let c = connect(&a, "custom_openai", "http://127.0.0.1:9/v1", "m", json!({"retries": 0}));
    let (m, _) = ask(&a, "x", "ask", |q| q.connection = Some(c));
    assert!(m["text"].as_str().unwrap().contains("could not connect"), "{m}");
}

#[test]
fn lyric_video_tools() {
    use mfx_app::ai::{http::Call, tools::{for_mode, Session}};
    let a = app("lyrics");
    let clip = with_clip(&a);
    let p = a.project().unwrap();
    let mut s = Session { app: a.clone(), project: p.clone(), scope: None, selection: vec![], playhead: 0, commands: vec![], changes: vec![], tools: for_mode("typography"), images: false, share_names: true };
    let run = |s: &mut Session, name: &str, args: Value| s.run(&Call { id: "1".into(), name: name.into(), args, extra: Default::default() }).map(|o| (o.value, o.image)).map_err(|e| e.to_string());
    let e = run(&mut s, "build_lyric_edit", json!({"style": "red_flash"})).unwrap_err();
    assert!(e.contains("give the lyrics"), "{e}");
    let e = run(&mut s, "build_lyric_edit", json!({"lyrics": "one two", "word_times": "1"})).unwrap_err();
    assert!(e.contains("2 words"), "{e}");
    assert!(run(&mut s, "build_lyric_edit", json!({"lyrics": "one", "style": "nope"})).is_err());
    let (v, _) = run(&mut s, "build_lyric_edit", json!({"lyrics": "HELLO WORLD\nمن اسوء الايام", "word_times": "0.5, 1, 2, 2.5, 3"})).unwrap();
    assert_eq!((v["style"].as_str(), v["lines"].as_array().unwrap().len()), (Some("night_carnival"), 2));
    let texts = |p: &mfx_core::model::Project| p.tracks.iter().flat_map(|t| &t.clips).filter_map(|c| match &c.content { mfx_core::model::Content::Text { text } => Some((c.id.clone(), text.font_arabic.clone(), c.start)), _ => None }).collect::<Vec<_>>();
    let first = texts(&s.project);
    assert_eq!(first.len(), 2);
    // A style by itself restyles every line and keeps the words and their times.
    run(&mut s, "build_lyric_edit", json!({"style": "dark_streaks"})).unwrap();
    let second = texts(&s.project);
    assert!(second.len() == 2 && second.iter().all(|t| t.1 == second[0].1) && second[0].1 != first[0].1 && second[1].2 == first[1].2);
    let (v, _) = run(&mut s, "inspect_project", json!({})).unwrap();
    assert_eq!(v["lyric_video"]["lines"][0]["words"], json!([0.5, 1.0]));
    let id = second[0].0.clone();
    assert!(run(&mut s, "set_word_times", json!({"clip_id": id, "times": "0.6"})).is_err());
    run(&mut s, "set_word_times", json!({"clip_id": id, "times": "0.6, 1.2", "appear": true})).unwrap();
    run(&mut s, "set_motion_blur", json!({"clip_id": clip, "amount": 1})).unwrap();
    run(&mut s, "set_parent", json!({"clip_id": id, "parent_id": clip})).unwrap();
    run(&mut s, "group_layers", json!({"clip_ids": [clip], "name": "Base"})).unwrap();
    let (v, _) = run(&mut s, "nest_clips", json!({"clip_ids": [clip], "name": "Comp"})).unwrap();
    run(&mut s, "set_motion_blur", json!({"clip_id": v["clip_id"], "amount": 0.5})).unwrap();
    // The same commands give the same result when replayed on the untouched project.
    assert_eq!(texts(&mfx_core::commands::apply_all(&p, None, s.commands.clone()).unwrap().0), texts(&s.project));

    let f = std::env::temp_dir().join(format!("mfx-look-{}.mp4", std::process::id()));
    mfx_core::media::run("ffmpeg", &["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=s=320x180:d=2:r=30", "-pix_fmt", "yuv420p", f.to_str().unwrap()]).unwrap();
    let m = mfx_core::media::probe(f.to_str().unwrap()).unwrap();
    let mid = m.id.clone();
    s.project = Arc::new({ let mut p = (*s.project).clone(); p.media.push(m); p });
    let e = run(&mut s, "look_at_media", json!({"media_id": mid})).unwrap_err();
    assert!(e.contains("not allowed sharing frames"), "{e}");
    s.images = true;
    let (v, image) = run(&mut s, "look_at_media", json!({"media_id": mid, "frames": 6})).unwrap();
    assert!(v["stills"] == 6 && image.unwrap().starts_with(&[0xff, 0xd8]));
    assert!(run(&mut s, "look_at_media", json!({"media_id": mid, "from": 5})).is_err());
    let _ = std::fs::remove_file(f);
}
