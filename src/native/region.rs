//! Temporary interactive overlay. The dedicated thread owns its windows and message queue.
use super::{capture, desktop, process, Area, Dpi, Frame, CAPTURE};
use std::{
    cell::Cell,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{
                GetCapture, GetFocus, ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE,
            },
            WindowsAndMessaging::*,
        },
    },
};

const CANCEL: &str = "cancelled";
const KEY: u32 = 0x00ff00ff;
const CLASS: *const u16 = w!("SnapKit.Region.1");
thread_local! {
    static DRAG:Cell<Option<(POINT,POINT)>>=const{Cell::new(None)};
    static CANCELLED:Cell<bool>=const{Cell::new(false)};
}

fn selection(start: POINT, end: POINT) -> Option<Area> {
    if start.x == end.x && start.y == end.y {
        return None;
    }
    // MSG.pt keeps full signed screen coordinates even on very wide desktops.
    Some(Area {
        left: start.x.min(end.x),
        top: start.y.min(end.y),
        right: start.x.max(end.x).checked_add(1)?,
        bottom: start.y.max(end.y).checked_add(1)?,
    })
}

struct Class(HINSTANCE);
impl Drop for Class {
    fn drop(&mut self) {
        unsafe {
            UnregisterClassW(CLASS, self.0);
        }
    }
}
struct Overlay(HWND);
impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.0, 1);
            if GetCapture() == self.0 {
                ReleaseCapture();
            }
            ShowWindow(self.0, SW_HIDE);
            DestroyWindow(self.0);
        }
    }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        if !dc.is_null() {
            FillRect(dc, &ps.rcPaint, GetStockObject(BLACK_BRUSH));
            if let Some((start, end)) = DRAG.get() {
                if let Some(area) = selection(start, end) {
                    let mut origin = POINT::default();
                    if ClientToScreen(hwnd, &mut origin) != 0 {
                        let mut rect = RECT {
                            left: area.left - origin.x,
                            top: area.top - origin.y,
                            right: area.right - origin.x,
                            bottom: area.bottom - origin.y,
                        };
                        SetDCBrushColor(dc, KEY);
                        FillRect(dc, &rect, GetStockObject(DC_BRUSH));
                        let scale = (GetDpiForWindow(hwnd).clamp(96, 576) as i32 + 48) / 96;
                        for _ in 0..(2 * scale) {
                            FrameRect(dc, &rect, GetStockObject(WHITE_BRUSH));
                            InflateRect(&mut rect, 1, 1);
                        }
                        label(dc, area, end, origin, scale);
                    }
                }
            }
        }
        EndPaint(hwnd, &ps);
    }
}

fn label(dc: HDC, area: Area, end: POINT, origin: POINT, scale: i32) {
    let Some((w, h)) = area.size() else {
        return;
    };
    let text: Vec<u16> = format!("{w} × {h} px").encode_utf16().collect();
    unsafe {
        let monitor = MonitorFromPoint(end, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let screen = info.rcMonitor;
        let font = CreateFontW(
            -16 * scale,
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET.into(),
            0,
            0,
            0,
            0,
            w!("Segoe UI"),
        );
        let prior = if !font.is_null() {
            SelectObject(dc, font)
        } else {
            null_mut()
        };
        let mut size = SIZE::default();
        let count = text.len() as i32;
        if GetTextExtentPoint32W(dc, text.as_ptr(), count, &mut size) != 0 {
            let pad = 6 * scale;
            let width = size.cx + pad * 2;
            let height = size.cy + pad * 2;
            let place = |a: i32, start: i32, limit: i32, extent: i32| {
                if a + pad * 3 + extent <= limit {
                    a + pad * 3
                } else {
                    (a - extent - pad * 3).max(start)
                }
            };
            let x = place(end.x, screen.left, screen.right, width) - origin.x;
            let y = place(end.y, screen.top, screen.bottom, height) - origin.y;
            let rect = RECT {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            };
            FillRect(dc, &rect, GetStockObject(BLACK_BRUSH));
            SetTextColor(dc, 0xffffff);
            SetBkColor(dc, 0);
            TextOutW(dc, x + pad, y + pad, text.as_ptr(), count);
        }
        if !prior.is_null() {
            SelectObject(dc, prior);
        }
        if !font.is_null() {
            DeleteObject(font);
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return 1,
        WM_CLOSE | WM_KILLFOCUS | WM_CAPTURECHANGED | WM_CANCELMODE | WM_DISPLAYCHANGE
        | WM_RBUTTONDOWN => {
            CANCELLED.set(true);
            unsafe {
                PostMessageW(hwnd, WM_NULL, 0, 0);
            }
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    0
}

// Do not parent this window to the hidden Tauri window on a different UI thread.
fn choose(owner: HWND, bounds: Area) -> Result<Area, &'static str> {
    let (width, height) = bounds.size().ok_or(CAPTURE)?;
    unsafe {
        let instance = GetModuleHandleW(null());
        if instance.is_null() {
            return Err(CAPTURE);
        }
        let class = WNDCLASSW {
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_CROSS),
            lpszClassName: CLASS,
            lpfnWndProc: Some(proc),
            ..Default::default()
        };
        // One live class per process also prevents competing selectors.
        if class.hCursor.is_null() || RegisterClassW(&class) == 0 {
            return Err(CAPTURE);
        }
        let _class = Class(instance);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            CLASS,
            w!("SnapKit"),
            WS_POPUP,
            bounds.left,
            bounds.top,
            width as i32,
            height as i32,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(CAPTURE);
        }
        let _overlay = Overlay(hwnd);
        if SetLayeredWindowAttributes(hwnd, KEY, 145, LWA_ALPHA | LWA_COLORKEY) == 0
            || SetTimer(hwnd, 1, 200, None) == 0
            || SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                bounds.left,
                bounds.top,
                width as i32,
                height as i32,
                SWP_NOACTIVATE,
            ) == 0
        {
            return Err(CAPTURE);
        }
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc) == 0
            || (rc.left, rc.top, rc.right, rc.bottom)
                != (bounds.left, bounds.top, bounds.right, bounds.bottom)
        {
            return Err(CAPTURE);
        }
        InvalidateRect(hwnd, null(), 0);
        let active = || {
            GetFocus() == hwnd
                && GetForegroundWindow() == hwnd
                && IsWindowVisible(hwnd) != 0
                && process(owner) == Some(std::process::id())
                && (DRAG.get().is_none() || GetCapture() == hwnd)
        };
        if !active() {
            return Err(CANCEL);
        }
        let mut msg = MSG::default();
        while !CANCELLED.get() {
            let result = GetMessageW(&mut msg, null_mut(), 0, 0);
            if result < 0 {
                return Err(CAPTURE);
            }
            if result == 0 || CANCELLED.get() {
                return Err(CANCEL);
            }
            if msg.hwnd == hwnd {
                match msg.message {
                    WM_KEYDOWN | WM_SYSKEYDOWN if msg.wParam == VK_ESCAPE as usize => {
                        return Err(CANCEL)
                    }
                    WM_RBUTTONDOWN => return Err(CANCEL),
                    WM_TIMER => {
                        // Bound the lifetime if the owner disappears or the shell takes focus.
                        if !active() {
                            return Err(CANCEL);
                        }
                        continue;
                    }
                    WM_LBUTTONDOWN => {
                        SetCapture(hwnd);
                        if GetCapture() != hwnd {
                            return Err(CANCEL);
                        }
                        DRAG.set(Some((msg.pt, msg.pt)));
                        continue;
                    }
                    WM_MOUSEMOVE => {
                        if let Some((start, _)) = DRAG.get() {
                            DRAG.set(Some((start, msg.pt)));
                            InvalidateRect(hwnd, null(), 0);
                        }
                        continue;
                    }
                    WM_LBUTTONUP => {
                        if let Some((start, _)) = DRAG.get() {
                            if !active() || CANCELLED.get() {
                                return Err(CANCEL);
                            }
                            return selection(start, msg.pt)
                                .and_then(|a| a.clipped(bounds))
                                .ok_or(CANCEL);
                        }
                        continue;
                    }
                    _ => {}
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Err(CANCEL)
}

pub fn select_region(owner: isize) -> Result<Frame, &'static str> {
    // Isolate window lifetime, thread-local DPI, capture, and WM_QUIT from both
    // the app loop and any reusable async worker that waits for the result.
    std::thread::Builder::new()
        .name("SnapKit selector".into())
        .spawn(move || {
            let _dpi = Dpi::enter()?;
            let owner = owner as HWND;
            if process(owner) != Some(std::process::id()) {
                return Err(CANCEL);
            }
            let bounds = desktop()?;
            let area = choose(owner, bounds)?;
            // Overlay dropped and destroyed before the single screenshot.
            if unsafe { DwmFlush() } < 0 {
                return Err(CAPTURE);
            }
            let rect = RECT {
                left: area.left,
                top: area.top,
                right: area.right,
                bottom: area.bottom,
            };
            if process(owner) != Some(std::process::id())
                || desktop()? != bounds
                || unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONULL) }.is_null()
            {
                return Err(CANCEL);
            }
            capture(area)
        })
        .map_err(|_| CAPTURE)?
        .join()
        .map_err(|_| CAPTURE)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_both_directions_across_virtual_origin() {
        let a = POINT { x: -1300, y: -87 };
        let b = POINT { x: 299, y: 812 };
        let area = selection(a, b).unwrap();
        assert_eq!(area.size(), Some((1600, 900)));
        assert_eq!(selection(b, a), Some(area));
        assert_eq!(selection(a, a), None);
        assert_eq!(selection(a, POINT { x: i32::MAX, y: 2 }), None);
        let wide = selection(POINT { x: -33000, y: 0 }, POINT { x: 36999, y: 0 }).unwrap();
        assert_eq!(wide.size(), Some((70000, 1)));
    }
}
