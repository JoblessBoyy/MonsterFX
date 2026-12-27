//! Development server: the real interface and the real engine in an ordinary browser.
//!
//!   cargo run -p mfx-dev -- serve [port] [data folder]     (listens on this computer only)
//!   cargo run -p mfx-dev -- self-test <folder>
//!   cargo run -p mfx-dev -- sample <folder>
use mfx_app::{secrets, selftest, App, Reply};
use serde_json::Value;
use std::path::{Path, PathBuf};
use tiny_http::{Header, Method, Request, Response, Server};

fn head(k: &str, v: &str) -> Header {
    Header::from_bytes(k, v).unwrap()
}
fn handle(app: &std::sync::Arc<App>, ui: &Path, mut r: Request) {
    let url = r.url().split('?').next().unwrap_or("/").to_string();
    // Refuse other origins: a web page must not be able to drive the editor.
    let host = r.headers().iter().find(|h| h.field.equiv("host")).map(|h| h.value.to_string()).unwrap_or_default();
    let origin = r.headers().iter().find(|h| h.field.equiv("origin")).map(|h| h.value.to_string());
    if !(host.starts_with("127.0.0.1:") || host.starts_with("localhost:")) || origin.is_some_and(|o| o != format!("http://{host}")) {
        let _ = r.respond(Response::empty(403));
        return;
    }
    if let (Method::Post, Some(cmd)) = (r.method().clone(), url.strip_prefix("/rpc/")) {
        let mut b = String::new();
        let _ = r.as_reader().read_to_string(&mut b);
        let args: Value = serde_json::from_str(&b).unwrap_or(Value::Null);
        let _ = match app.call(cmd, args) {
            Ok(Reply::Json(v)) => r.respond(Response::from_string(v.to_string()).with_header(head("content-type", "application/json"))),
            Ok(Reply::Bytes(b, t)) => r.respond(Response::from_data(b).with_header(head("content-type", t))),
            Err(e) => r.respond(Response::from_string(e).with_status_code(400).with_header(head("content-type", "text/plain; charset=utf-8"))),
        };
        return;
    }
    let rel = url.trim_start_matches('/');
    let f = ui.join(if rel.is_empty() || rel.contains("..") { "index.html" } else { rel });
    let kind = match f.extension().and_then(|e| e.to_str()) { Some("html") => "text/html; charset=utf-8", Some("js") => "text/javascript", Some("css") => "text/css", Some("svg") => "image/svg+xml", Some("png") => "image/png", Some("ttf") => "font/ttf", Some("woff2") => "font/woff2", _ => "application/octet-stream" };
    let _ = match std::fs::read(&f) {
        Ok(b) => r.respond(Response::from_data(b).with_header(head("content-type", kind))),
        Err(_) => r.respond(Response::empty(404)),
    };
}
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| a.get(i).cloned();
    match arg(0).as_deref() {
        Some("self-test") => {
            let v = selftest::run(&PathBuf::from(arg(1).unwrap_or("self-test".into())));
            println!("{v:#}");
            std::process::exit(if v["ok"] == true { 0 } else { 1 });
        }
        Some("sample") => {
            let dir = PathBuf::from(arg(1).unwrap_or("Sample".into()));
            let app = App::new(std::env::temp_dir().join(format!("mfx-sample-{}", std::process::id())), Box::new(secrets::Memory::default()))?;
            println!("{}", selftest::sample_project(&app, &dir)?);
        }
        _ => {
            let port = arg(1).unwrap_or("4173".into());
            let data = arg(2).map(PathBuf::from).unwrap_or(std::env::temp_dir().join("monsterfx-dev"));
            let ui = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ui/dist");
            let app = App::new(data, Box::new(secrets::Memory::default()))?;
            let s = Server::http(format!("127.0.0.1:{port}")).map_err(|e| anyhow::anyhow!("{e}"))?;
            println!("http://127.0.0.1:{port}");
            for r in s.incoming_requests() {
                let (app, ui) = (app.clone(), ui.clone());
                std::thread::spawn(move || handle(&app, &ui, r));
            }
        }
    }
    Ok(())
}
