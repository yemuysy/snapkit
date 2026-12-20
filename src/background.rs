// Windows background lifecycle and tray menu.
use snapkit::Outcome;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
const TRAY_ID: &str = "snapkit-background";
const ERR: &str = "trayFailed";
#[derive(Default)]
pub struct State {
    enabled: AtomicBool,
    paused: AtomicBool,
    zh: AtomicBool,
}
#[cfg(windows)]
mod windows_impl {
    use super::*;
    use std::{
        io,
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        ptr::null,
        thread,
    };
    use tauri::{
        menu::{Menu, MenuItem, PredefinedMenuItem},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
        Runtime,
    };
    use windows_sys::Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, WAIT_OBJECT_0},
        System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE},
    };
    pub struct Instance {
        event: OwnedHandle,
    }
    pub fn first() -> io::Result<Option<Instance>> {
        let name: Vec<u16> = "Local\\io.github.yemuysy.snapkit.instance.v1"
            .encode_utf16()
            .chain([0])
            .collect();
        let quiet_login = crate::login::requested();
        unsafe {
            let raw = CreateEventW(null(), 0, 0, name.as_ptr());
            if raw.is_null() {
                return Err(io::Error::last_os_error());
            }
            let existing = windows_sys::Win32::Foundation::GetLastError() == ERROR_ALREADY_EXISTS;
            let event = OwnedHandle::from_raw_handle(raw);
            if existing {
                if !quiet_login && SetEvent(event.as_raw_handle()) == 0 {
                    return Err(io::Error::last_os_error());
                }
                return Ok(None);
            }
            Ok(Some(Instance { event }))
        }
    }
    impl Instance {
        pub fn listen(self, app: AppHandle) -> io::Result<()> {
            let handle = app.clone();
            thread::Builder::new()
                .name("snapkit-instance".into())
                .spawn(move || {
                    while unsafe { WaitForSingleObject(self.event.as_raw_handle(), INFINITE) }
                        == WAIT_OBJECT_0
                    {
                        let app = handle.clone();
                        if handle
                            .run_on_main_thread(move || {
                                if let Some(window) = app.get_webview_window("main") {
                                    let _ = window.show();
                                    let _ = window.unminimize();
                                    let _ = window.set_focus();
                                    let _ = app.emit("tray-command", "open");
                                }
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .map(|_| ())
        }
    }
    fn make_menu<R: Runtime>(app: &AppHandle<R>, zh: bool, paused: bool) -> tauri::Result<Menu<R>> {
        let menu = Menu::new(app)?;
        let text = |cn: &'static str, en: &'static str| if zh { cn } else { en };
        let open = MenuItem::with_id(
            app,
            "open",
            text("打开 SnapKit", "Open SnapKit"),
            true,
            None::<&str>,
        )?;
        let region = MenuItem::with_id(
            app,
            "region",
            text("框选截图", "Capture Region"),
            true,
            None::<&str>,
        )?;
        let pin = MenuItem::with_id(app, "pin", text("贴图", "Pin Image"), true, None::<&str>)?;
        let shelf = MenuItem::with_id(
            app,
            "shelf",
            text("临时截图", "Temporary Captures"),
            true,
            None::<&str>,
        )?;
        let id = if paused { "resume" } else { "pause" };
        let label = if paused {
            text("恢复快捷键", "Resume Shortcuts")
        } else {
            text("暂停快捷键", "Pause Shortcuts")
        };
        let toggle = MenuItem::with_id(app, id, label, true, None::<&str>)?;
        let quit = MenuItem::with_id(
            app,
            "quit",
            text("完全退出", "Quit SnapKit"),
            true,
            None::<&str>,
        )?;
        menu.append(&open)?;
        menu.append(&region)?;
        menu.append(&pin)?;
        menu.append(&shelf)?;
        menu.append(&toggle)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&quit)?;
        Ok(menu)
    }
    fn show_editor<R: Runtime>(app: &AppHandle<R>) {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }
    fn command<R: Runtime>(app: &AppHandle<R>, id: &str) {
        // Region, pin and shortcut toggles must not flash or steal the user's
        // current foreground window. Only an explicit Open reveals the editor.
        if id == "open" || id == "shelf" {
            // Opening the shelf is an explicit user action, so reveal the
            // editor before showing its modal dialog.
            show_editor(app);
        }
        let _ = app.emit("tray-command", id.to_owned());
    }
    fn install<R: Runtime>(app: &AppHandle<R>, zh: bool, paused: bool) -> tauri::Result<()> {
        let icon = app
            .default_window_icon()
            .ok_or_else(|| tauri::Error::AssetNotFound("SnapKit tray icon".into()))?;
        let menu = make_menu(app, zh, paused)?;
        TrayIconBuilder::<R>::with_id(TRAY_ID)
            .icon(icon.clone())
            .tooltip(if zh {
                "SnapKit 截图与贴图"
            } else {
                "SnapKit Screenshots and Pins"
            })
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| command(app, event.id().as_ref()))
            .on_tray_icon_event(|tray, event| {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                ) {
                    command(tray.app_handle(), "open");
                }
            })
            .build(app)?;
        Ok(())
    }
    pub fn configure(window: &WebviewWindow, enabled: bool, zh: bool) -> Outcome<bool> {
        let app = window.app_handle();
        let state = app.try_state::<State>().ok_or(ERR)?;
        let before = state.enabled.load(Ordering::Acquire);
        state.zh.store(zh, Ordering::Release);
        if !enabled {
            if app.tray_by_id(TRAY_ID).is_some() {
                app.remove_tray_by_id(TRAY_ID);
            }
            state.enabled.store(false, Ordering::Release);
            state.paused.store(false, Ordering::Release);
            return Ok(false);
        }
        if !before {
            state.paused.store(false, Ordering::Release);
        }
        let paused = state.paused.load(Ordering::Acquire);
        let result = if let Some(icon) = app.tray_by_id(TRAY_ID) {
            match make_menu(app, zh, paused) {
                Ok(menu) => icon.set_menu(Some(menu)).map_err(|_| ERR).and_then(|_| {
                    icon.set_tooltip(Some(if zh {
                        "SnapKit 截图与贴图"
                    } else {
                        "SnapKit Screenshots and Pins"
                    }))
                    .map_err(|_| ERR)
                }),
                Err(_) => Err(ERR),
            }
        } else {
            install(app, zh, paused).map_err(|_| ERR)
        };
        if result.is_err() {
            if app.tray_by_id(TRAY_ID).is_some() {
                app.remove_tray_by_id(TRAY_ID);
            }
            state.enabled.store(false, Ordering::Release);
            return Err(ERR);
        }
        state.enabled.store(true, Ordering::Release);
        if !before {
            state.paused.store(false, Ordering::Release);
        }
        Ok(true)
    }
    pub fn set_paused(window: &WebviewWindow, paused: bool) -> Outcome<()> {
        let app = window.app_handle();
        let state = app.try_state::<State>().ok_or(ERR)?;
        if !state.enabled.load(Ordering::Acquire) {
            return Err(ERR);
        }
        state.paused.store(paused, Ordering::Release);
        if let Some(icon) = app.tray_by_id(TRAY_ID) {
            icon.set_menu(Some(
                make_menu(app, state.zh.load(Ordering::Acquire), paused).map_err(|_| ERR)?,
            ))
            .map_err(|_| ERR)?;
        }
        Ok(())
    }
}
#[cfg(windows)]
pub use windows_impl::{configure, first, set_paused};
#[cfg(not(windows))]
pub struct Instance;
#[cfg(not(windows))]
pub fn first() -> std::io::Result<Option<Instance>> {
    Ok(Some(Instance))
}
#[cfg(not(windows))]
impl Instance {
    pub fn listen(self, _app: AppHandle) -> std::io::Result<()> {
        Ok(())
    }
}
#[cfg(not(windows))]
pub fn configure(_window: &WebviewWindow, _enabled: bool, _zh: bool) -> Outcome<bool> {
    Err("trayUnsupported")
}
#[cfg(not(windows))]
pub fn set_paused(_window: &WebviewWindow, _paused: bool) -> Outcome<()> {
    Err("trayUnsupported")
}
pub fn enabled(app: &AppHandle) -> bool {
    app.try_state::<State>()
        .is_some_and(|state| state.enabled.load(Ordering::Acquire))
}
