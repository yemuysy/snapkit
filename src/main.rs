#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use snapkit::{decode, encode, native, recognize, size, Outcome, MAX_PNG};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};
use tauri::{
    ipc::{InvokeBody, Request, Response},
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
mod background;
mod folders;
mod hotkey;
mod login;
mod tray;

#[derive(Default)]
struct Session {
    dirty: AtomicBool,
    writing: AtomicBool,
    busy: AtomicBool,
    choices: Mutex<Vec<isize>>,
    pin: Mutex<Option<Vec<u8>>>,
    serial: std::sync::atomic::AtomicU32,
    pending: Mutex<Option<(u32, std::sync::mpsc::Sender<bool>)>>,
    tray: Mutex<tray::Tray>,
    hotkey: Mutex<Option<hotkey::Binding>>,
}
fn editor(w: &WebviewWindow) -> Outcome<()> {
    if w.label() == "main" {
        Ok(())
    } else {
        Err("busy")
    }
}
fn hwnd(w: &WebviewWindow) -> Outcome<isize> {
    #[cfg(windows)]
    {
        w.hwnd().map(|x| x.0 as isize).map_err(|_| "captureFailed")
    }
    #[cfg(not(windows))]
    {
        let _ = w;
        Err("captureFailed")
    }
}
struct Permit<'a>(&'a AtomicBool);
impl<'a> Permit<'a> {
    fn new(flag: &'a AtomicBool) -> Outcome<Self> {
        flag.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| "busy")?;
        Ok(Self(flag))
    }
}
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}
#[tauri::command]
fn mark(w: WebviewWindow, dirty: bool) -> Outcome<()> {
    editor(&w)?;
    w.state::<Session>().dirty.store(dirty, Ordering::SeqCst);
    Ok(())
}
#[tauri::command(rename = "background")]
fn background_config(w: WebviewWindow, enabled: bool, zh: bool) -> Outcome<bool> {
    background::configure(&w, enabled, zh)
}

#[tauri::command]
fn tray_paused(w: WebviewWindow, paused: bool) -> Outcome<()> {
    background::set_paused(&w, paused)
}

#[tauri::command]
fn login_status() -> Outcome<&'static str> {
    login::status()
}

#[tauri::command]
fn set_login(enabled: bool) -> Outcome<&'static str> {
    login::set_login(enabled)
}

#[tauri::command]
fn startup_ready(w: WebviewWindow, success: bool, _zh: bool) -> Outcome<()> {
    if login::requested() {
        if success {
            w.hide().map_err(|_| "trayFailed")?;
        } else {
            w.show().map_err(|_| "trayFailed")?;
            w.set_focus().map_err(|_| "trayFailed")?;
        }
    }
    Ok(())
}

#[tauri::command]
fn finish(w: WebviewWindow) -> Outcome<()> {
    editor(&w)?;
    if w.state::<Session>().writing.load(Ordering::SeqCst) {
        return Err("busy");
    }
    w.app_handle().exit(0);
    Ok(())
}
#[tauri::command]
async fn shortcut(w: WebviewWindow, index: usize, key: String) -> Outcome<()> {
    editor(&w)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = w.state::<Session>();
        let mut old = state.hotkey.lock().map_err(|_| "busy")?;
        hotkey::change(&mut old, w.clone(), index, &key)
    })
    .await
    .map_err(|_| "hotkeyFailed")?
}
#[tauri::command]
async fn locations(w: WebviewWindow, kind: String, action: String) -> Outcome<folders::Folders> {
    editor(&w)?;
    let state = w.state::<Session>();
    let _guard = Permit::new(&state.writing)?;
    let app = w.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || folders::configure(&app, &kind, &action))
        .await
        .map_err(|_| "prefsFailed")?
}
#[tauri::command]
fn tray_list(w: WebviewWindow) -> Outcome<Vec<(u64, u64)>> {
    editor(&w)?;
    Ok(w.state::<Session>().tray.lock().map_err(|_| "busy")?.list())
}
#[tauri::command]
async fn tray_open(w: WebviewWindow, id: u64) -> Outcome<Response> {
    editor(&w)?;
    let state = w.state::<Session>();
    let _guard = Permit::new(&state.busy)?;
    let app = w.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Session>()
            .tray
            .lock()
            .map_err(|_| "busy")?
            .read(id)
            .map(Response::new)
    })
    .await
    .map_err(|_| "tempFailed")?
}
#[tauri::command]
fn tray_clear(w: WebviewWindow) -> Outcome<()> {
    editor(&w)?;
    let state = w.state::<Session>();
    let _guard = Permit::new(&state.busy)?;
    state.tray.lock().map_err(|_| "busy")?.clear();
    Ok(())
}
#[tauri::command]
async fn targets(w: WebviewWindow) -> Outcome<Vec<(isize, String)>> {
    editor(&w)?;
    let list = tauri::async_runtime::spawn_blocking(native::windows)
        .await
        .map_err(|_| "captureFailed")??;
    *w.state::<Session>().choices.lock().map_err(|_| "busy")? = list.iter().map(|x| x.0).collect();
    Ok(list)
}
#[tauri::command]
fn reveal(w: WebviewWindow) -> Outcome<()> {
    editor(&w)?;
    w.show()
        .and_then(|_| w.unminimize())
        .and_then(|_| w.set_focus())
        .map_err(|_| "captureFailed")
}
#[tauri::command]
async fn clipboard_image(w: WebviewWindow) -> Outcome<Response> {
    editor(&w)?;
    let owner = hwnd(&w)?;
    tauri::async_runtime::spawn_blocking(move || {
        native::read_rgba(owner).and_then(encode).map(Response::new)
    })
    .await
    .map_err(|_| "clipboardFailed")?
}
#[tauri::command]
async fn capture(w: WebviewWindow, mode: String, target: isize, quiet: bool) -> Outcome<Response> {
    editor(&w)?;
    let state = w.state::<Session>();
    let _permit = Permit::new(&state.busy)?;
    let owner = hwnd(&w)?;
    if mode == "active"
        && (target == 0
            || target == owner
            || (hotkey::foreground() != owner && hotkey::foreground() != target))
    {
        return Err("windowGone");
    }
    if !matches!(mode.as_str(), "active" | "window" | "screen" | "region") {
        return Err("captureFailed");
    }
    if mode == "window" && !state.choices.lock().map_err(|_| "busy")?.contains(&target) {
        return Err("windowGone");
    }
    state.choices.lock().map_err(|_| "busy")?.clear();
    // Keep a previous pin out of all new captures, including full-screen pins.
    let minimized = w.is_minimized().map_err(|_| "captureFailed")?;
    let was_visible = w.is_visible().map_err(|_| "captureFailed")?;
    let pin = match w.app_handle().get_webview_window("pin") {
        Some(p) if p.is_visible().map_err(|_| "captureFailed")? => Some(p),
        _ => None,
    };
    if let Some(p) = &pin {
        p.hide().map_err(|_| "captureFailed")?;
    }
    if w.hide().is_err() {
        if let Some(p) = pin {
            let _ = p.show();
        }
        return Err("captureFailed");
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        let frame = match mode.as_str() {
            "screen" => {
                native::flush()?;
                native::capture_desktop()
            }
            "window" => {
                native::flush()?;
                native::capture_window(target)
            }
            "active" if hotkey::foreground() == target => {
                native::flush()?;
                let frame = native::capture_window(target)?;
                if hotkey::foreground() != target {
                    return Err("windowGone");
                }
                Ok(frame)
            }
            "active" => Err("windowGone"),
            _ => native::select_region(owner),
        }?;
        // Snipaste-like behavior: every completed capture publishes the same
        // frame to the Windows image clipboard while retaining the in-memory
        // canvas and avoiding any automatic disk write. Clipboard failure is
        // best-effort so a valid screenshot is never lost.
        let png = snapkit::encode_ref(&frame)?;
        // Clipboard publication is best effort. A busy clipboard must not make
        // a valid screenshot disappear from the in-memory canvas.
        let copied = native::copy_rgba(owner, &frame).is_ok();
        Ok((png, copied))
    })
    .await;
    if let Some(p) = pin {
        let _ = p.show();
    }
    // Quick captures are deliberately silent. Showing the editor after the
    // overlay closes causes the desktop to flash and steals the user's focus.
    // Toolbar captures retain the old editor behavior.
    if !quiet {
        let _ = w.show();
        if matches!(&result, Ok(Err("cancelled"))) {
            if minimized {
                let _ = w.minimize();
            }
        } else {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    } else if was_visible {
        let _ = w.hide();
    }
    if matches!(&result, Ok(Ok((_, false)))) {
        let _ = w.emit("clipboard-status", "clipboardFailed");
    }
    result
        .map_err(|_| "captureFailed")?
        .map(|(png, _)| Response::new(png))
}
fn bytes(req: &Request<'_>) -> Outcome<Vec<u8>> {
    match req.body() {
        InvokeBody::Raw(b) if b.len() <= MAX_PNG => Ok(b.clone()),
        _ => Err("badImage"),
    }
}
#[tauri::command]
async fn output(w: WebviewWindow, request: Request<'_>) -> Outcome<String> {
    editor(&w)?;
    let data = bytes(&request)?;
    let head = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|s| s.to_str().ok())
            .unwrap_or("")
            .to_string()
    };
    let op = head("x-action");
    let language = head("x-recognition");
    let state = w.state::<Session>();
    let _permit = Permit::new(&state.busy)?;
    let _write = if matches!(op.as_str(), "save" | "saveAs" | "stash") {
        Some(Permit::new(&state.writing)?)
    } else {
        None
    };
    let owner = hwnd(&w)?;
    let app = w.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        match op.as_str() {
            "copy" => native::copy_rgba(owner, &decode(&data)?)?,
            "save" | "saveAs" => return folders::save(&app, &data, op == "saveAs"),
            "stash" => {
                let dir = folders::dir(&app, true)?;
                let id = app
                    .state::<Session>()
                    .tray
                    .lock()
                    .map_err(|_| "busy")?
                    .stash(&dir, &data)?;
                return Ok(id.to_string());
            }
            "ocr" => return recognize(&data, &language),
            "pin" => {
                if let Err(e) = attach_pin(&app, data) {
                    if let Some(main) = app.get_webview_window("main") {
                        let _ = reveal(main);
                    }
                    return Err(e);
                }
                if let Some(main) = app.get_webview_window("main") {
                    if main.is_visible().unwrap_or(false) {
                        let _ = main.minimize();
                    }
                }
            }
            _ => return Err("badImage"),
        };
        Ok(String::new())
    })
    .await
    .map_err(|_| "busy")?
}
// The editor must remain available until the pin WebView has actually decoded the PNG.
fn attach_pin(app: &AppHandle, data: Vec<u8>) -> Outcome<()> {
    let (width, height) = size(&data)?;
    let state = app.state::<Session>();
    let ticket = state.serial.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = std::sync::mpsc::channel();
    *state.pending.lock().map_err(|_| "pinFailed")? = Some((ticket, tx));
    let result = offer_pin(app, data, width, height).and_then(|()| {
        if rx.recv_timeout(Duration::from_secs(8)) == Ok(true) {
            Ok(())
        } else {
            Err("pinFailed")
        }
    });
    state.pending.lock().map_err(|_| "pinFailed")?.take();
    state.pin.lock().map_err(|_| "pinFailed")?.take();
    result
}
#[tauri::command]
fn pin_ticket(w: WebviewWindow) -> Outcome<u32> {
    if w.label() != "pin" {
        return Err("pinFailed");
    }
    w.state::<Session>()
        .pending
        .lock()
        .map_err(|_| "pinFailed")?
        .as_ref()
        .map(|p| p.0)
        .ok_or("pinFailed")
}
#[tauri::command]
fn pin_ready(w: WebviewWindow, ticket: u32, ok: bool) -> Outcome<()> {
    if w.label() != "pin" {
        return Err("pinFailed");
    }
    let state = w.state::<Session>();
    let mut pending = state.pending.lock().map_err(|_| "pinFailed")?;
    if pending.as_ref().is_none_or(|p| p.0 != ticket) {
        return Err("pinFailed");
    }
    pending
        .take()
        .ok_or("pinFailed")?
        .1
        .send(ok)
        .map_err(|_| "pinFailed")
}
fn offer_pin(app: &AppHandle, data: Vec<u8>, width: u32, height: u32) -> Outcome<()> {
    let state = app.state::<Session>();
    let scale = (650.0 / width as f64).min(480.0 / height as f64).min(1.0);
    let dims = tauri::LogicalSize::new(
        (width as f64 * scale).max(200.0),
        (height as f64 * scale + 34.).max(120.),
    );
    *state.pin.lock().map_err(|_| "pinFailed")? = Some(data);
    if let Some(pin) = app.get_webview_window("pin") {
        let _ = pin.set_size(dims);
        pin.show().map_err(|_| "pinFailed")?;
        pin.emit("new-pin", ()).map_err(|_| "pinFailed")?;
        let _ = pin.set_focus();
        return Ok(());
    }
    let created = WebviewWindowBuilder::new(app, "pin", WebviewUrl::App("pin.html".into()))
        .title("SnapKit")
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(true)
        .inner_size(dims.width, dims.height)
        .min_inner_size(180., 100.)
        .center()
        .build();
    if created.is_err() {
        state.pin.lock().map_err(|_| "pinFailed")?.take();
        return Err("pinFailed");
    }
    Ok(())
}
#[tauri::command]
fn pin_data(w: WebviewWindow) -> Outcome<Response> {
    if w.label() != "pin" {
        return Err("pinFailed");
    }
    let state = w.state::<Session>();
    let data = state
        .pin
        .lock()
        .map_err(|_| "pinFailed")?
        .take()
        .ok_or("pinFailed")?;
    Ok(Response::new(data))
}
#[tauri::command]
async fn pin_control(w: WebviewWindow, action: String) -> Outcome<()> {
    if w.label() != "pin" {
        return Err("pinFailed");
    }
    match action.as_str() {
        "close" => w.destroy(),
        "drag" => w.start_dragging(),
        "in" | "out" => {
            let factor = if action == "in" { 1.2 } else { 1. / 1.2 };
            let old: tauri::LogicalSize<f64> = w
                .inner_size()
                .map_err(|_| "pinFailed")?
                .to_logical(w.scale_factor().unwrap_or(1.));
            let (max_w, max_h) = w
                .current_monitor()
                .ok()
                .flatten()
                .map(|m| {
                    let s = m.size().to_logical::<f64>(m.scale_factor());
                    (s.width, s.height)
                })
                .unwrap_or((1920., 1080.));
            w.set_size(tauri::LogicalSize::new(
                (old.width * factor).clamp(180., max_w.max(180.)),
                ((old.height - 34.) * factor + 34.).clamp(100., max_h.max(100.)),
            ))
        }
        _ => return Err("pinFailed"),
    }
    .map_err(|_| "pinFailed")
}
fn main() {
    let instance = match background::first() {
        Ok(Some(instance)) => instance,
        Ok(None) => return,
        Err(_) => return,
    };
    tauri::Builder::default()
        .manage(Session::default())
        .manage(background::State::default())
        .setup(move |app| {
            instance
                .listen(app.handle().clone())
                .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) })?;
            Ok(())
        })
        .on_window_event(|w, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } if w.label() == "main" => {
                if background::enabled(w.app_handle()) {
                    let s = w.state::<Session>();
                    if !s.writing.load(Ordering::SeqCst) && !s.busy.load(Ordering::SeqCst) {
                        api.prevent_close();
                        let _ = w.hide();
                        return;
                    }
                }
                let s = w.state::<Session>();
                if s.dirty.load(Ordering::SeqCst)
                    || s.writing.load(Ordering::SeqCst)
                    || s.busy.load(Ordering::SeqCst)
                    || s.tray.try_lock().map_or(true, |v| !v.list().is_empty())
                {
                    api.prevent_close();
                    let _ = w.emit("ask-close", ());
                }
            }
            tauri::WindowEvent::Destroyed if w.label() == "main" => w.app_handle().exit(0),
            tauri::WindowEvent::Destroyed if w.label() == "pin" => {
                if let Ok(mut ack) = w.state::<Session>().pending.lock() {
                    ack.take();
                }
                if let Ok(mut buf) = w.state::<Session>().pin.lock() {
                    buf.take();
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            mark,
            background_config,
            tray_paused,
            login_status,
            set_login,
            startup_ready,
            finish,
            shortcut,
            locations,
            tray_list,
            tray_open,
            tray_clear,
            targets,
            reveal,
            clipboard_image,
            capture,
            output,
            pin_ticket,
            pin_ready,
            pin_data,
            pin_control
        ])
        .run(tauri::generate_context!())
        .expect("Could not start SnapKit / 无法启动 SnapKit");
}
