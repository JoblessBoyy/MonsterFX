//! Desktop shell: one window, file dialogs and the bridge to the engine.
#![cfg_attr(windows, windows_subsystem = "windows")]
use mfx_app::{App, Reply, secrets, selftest};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::{Arc, Mutex}, time::{Duration, Instant}};
use tauri::{AppHandle, DragDropEvent, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, ipc::Response};
use tauri_plugin_dialog::DialogExt;

struct Shell {
    app: Arc<App>,
    /// When the interface last asked for something. A window whose interface has died must still close.
    alive: Mutex<Instant>,
    data: PathBuf,
}

/// Runs on a worker thread: the window never waits for the engine.
async fn work<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn rpc(s: State<'_, Shell>, cmd: String, args: Value) -> Result<Response, String> {
    *s.alive.lock().unwrap() = Instant::now();
    let app = s.app.clone();
    match work(move || app.call(&cmd, args)).await?? {
        Reply::Json(v) => Ok(Response::new(v.to_string())),
        Reply::Bytes(b, _) => Ok(Response::new(b)),
    }
}

#[derive(serde::Deserialize)]
struct Filter {
    name: String,
    extensions: Vec<String>,
}

#[tauri::command]
async fn pick(w: WebviewWindow, kind: String, title: String, filters: Vec<Filter>, name: Option<String>) -> Result<Option<Vec<String>>, String> {
    let r = work(move || {
        let mut d = w.dialog().file().set_title(title).set_parent(&w);
        for f in &filters {
            d = d.add_filter(&f.name, &f.extensions.iter().map(String::as_str).collect::<Vec<_>>());
        }
        if let Some(n) = name {
            // Characters Windows does not allow in file names.
            d = d.set_file_name(n.replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], "-"));
        }
        match kind.as_str() {
            "folder" => d.blocking_pick_folder().map(|p| vec![p]),
            "files" => d.blocking_pick_files(),
            "save" => d.blocking_save_file().map(|p| vec![p]),
            _ => d.blocking_pick_file().map(|p| vec![p]),
        }
    })
    .await?;
    r.map(|v| v.into_iter().map(|p| p.into_path().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string())).collect()).transpose()
}

#[tauri::command]
fn reveal(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(format!("{path} is no longer there"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("explorer.exe");
        if p.is_dir() { c.arg(&p) } else { c.raw_arg(format!("/select,\"{}\"", p.display())) };
        c.spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    std::process::Command::new("xdg-open").arg(if p.is_dir() { p.as_path() } else { p.parent().unwrap_or(&p) }).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Opens a web address in the person's browser. Nothing else can be started this way.
#[tauri::command]
fn link(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.contains(['"', ' ', '\n', '\r']) {
        return Err("only web addresses can be opened".into());
    }
    #[cfg(windows)]
    let r = std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", &url]).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(drop).map_err(|e| e.to_string())
}

#[tauri::command]
fn fullscreen(w: WebviewWindow, on: bool) -> Result<(), String> {
    w.set_fullscreen(on).map_err(|e| e.to_string())
}
#[tauri::command]
fn title(w: WebviewWindow, text: String) -> Result<(), String> {
    w.set_title(&text).map_err(|e| e.to_string())
}
#[tauri::command]
fn quit(w: WebviewWindow, h: AppHandle, s: State<'_, Shell>) {
    remember(&w, &s);
    h.exit(0)
}

fn remember(w: &WebviewWindow, s: &Shell) {
    let max = w.is_maximized().unwrap_or(false);
    if let (Ok(z), Ok(f), false) = (w.inner_size(), w.scale_factor(), w.is_minimized().unwrap_or(false)) {
        let z = z.to_logical::<f64>(f);
        let _ = std::fs::write(s.data.join("window.json"), json!({"w": z.width, "h": z.height, "max": max}).to_string());
    }
}

fn window_event(w: &tauri::Window, e: &WindowEvent) {
    let Some(s) = w.try_state::<Shell>() else { return };
    let k = w.scale_factor().unwrap_or(1.0);
    match e {
        WindowEvent::CloseRequested { api, .. } => {
            // The interface asks about unsaved work first, then calls `quit`.
            if s.alive.lock().unwrap().elapsed() < Duration::from_secs(60) {
                api.prevent_close();
                s.app.emit("close", json!({}));
            }
        }
        WindowEvent::DragDrop(DragDropEvent::Enter { .. }) => s.app.emit("hover", json!({"on": true})),
        WindowEvent::DragDrop(DragDropEvent::Leave) => s.app.emit("hover", json!({"on": false})),
        WindowEvent::DragDrop(DragDropEvent::Drop { paths, position }) => {
            s.app.emit("hover", json!({"on": false}));
            s.app.emit("files", json!({"paths": paths, "x": position.x / k, "y": position.y / k}));
        }
        _ => {}
    }
}

fn project_arg(a: &[String]) -> Option<String> {
    a.iter().skip(1).find(|a| a.to_lowercase().ends_with(".mfx") && std::path::Path::new(a).is_file()).cloned()
}

fn start() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|h, args, _| {
            if let Some(w) = h.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            if let (Some(p), Some(s)) = (project_arg(&args), h.try_state::<Shell>()) {
                s.app.emit("open", json!({"path": p}));
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![rpc, pick, reveal, link, fullscreen, title, quit])
        .on_window_event(window_event)
        .setup(move |t| {
            let data = std::env::var_os("MONSTERFX_DATA").map(PathBuf::from).map_or_else(|| t.path().local_data_dir().map(|d| d.join("MonsterFX")), Ok)?;
            std::fs::create_dir_all(&data)?;
            let app = App::new(data.clone(), Box::new(secrets::System))?;
            *app.open_path.lock() = project_arg(&args);
            let g: Value = std::fs::read(data.join("window.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            t.manage(Shell { app, alive: Mutex::new(Instant::now()), data: data.clone() });
            WebviewWindowBuilder::new(t, "main", WebviewUrl::default())
                .title("MonsterFX")
                .inner_size(g["w"].as_f64().unwrap_or(1440.0), g["h"].as_f64().unwrap_or(860.0))
                .min_inner_size(1000.0, 620.0)
                .maximized(g["max"].as_bool().unwrap_or(true))
                .background_color(tauri::window::Color(14, 14, 18, 255))
                .data_directory(data.join("webview"))
                .on_navigation(|u| matches!(u.scheme(), "tauri") || u.host_str().is_some_and(|h| h.ends_with("tauri.localhost")))
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).is_some_and(|x| x == "--self-test") {
        let v = selftest::run(&PathBuf::from(a.get(2).map_or("self-test", String::as_str)));
        println!("{v:#}");
        std::process::exit(if v["ok"] == true { 0 } else { 1 });
    }
    if let Err(e) = start() {
        let text = format!("MonsterFX could not start.\n\n{e:#}\n\nIf the message mentions WebView2, install the Microsoft Edge WebView2 Runtime and try again.");
        eprintln!("{text}");
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
            let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
            MessageBoxW(std::ptr::null_mut(), w(&text).as_ptr(), w("MonsterFX").as_ptr(), MB_ICONERROR);
        }
        std::process::exit(1);
    }
}
