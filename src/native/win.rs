#[path = "region.rs"]
mod region;
pub use region::select_region;

use super::{bgrx_to_rgba, dib_length, length, write_dib, Area, Frame};
use std::{mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{
        GetLastError, GlobalFree, SetLastError, ERROR_SUCCESS, HGLOBAL, HWND, LPARAM, RECT,
    },
    Graphics::{
        Dwm::{DwmFlush, DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
        Gdi::*,
    },
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
        },
        Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT},
    },
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

const CAPTURE: &str = "captureFailed";
const GONE: &str = "windowGone";
const CLIP: &str = "clipboardFailed";
const CF_DIB: u32 = 8;

struct Dpi(DPI_AWARENESS_CONTEXT);
impl Dpi {
    fn enter() -> Result<Self, &'static str> {
        // DWM supplies physical bounds. Use the same units for fallback rects and GDI.
        for mode in [
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE,
        ] {
            let previous = unsafe { SetThreadDpiAwarenessContext(mode) };
            if !previous.is_null() {
                return Ok(Self(previous));
            }
        }
        Err(CAPTURE)
    }
}
impl Drop for Dpi {
    fn drop(&mut self) {
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}
fn desktop() -> Result<Area, &'static str> {
    unsafe {
        let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let area = Area {
            left,
            top,
            right: left
                .checked_add(GetSystemMetrics(SM_CXVIRTUALSCREEN))
                .ok_or(CAPTURE)?,
            bottom: top
                .checked_add(GetSystemMetrics(SM_CYVIRTUALSCREEN))
                .ok_or(CAPTURE)?,
        };
        area.size().ok_or(CAPTURE)?;
        Ok(area)
    }
}

fn process(hwnd: HWND) -> Option<u32> {
    let mut pid = 0;
    if hwnd.is_null()
        || unsafe { IsWindow(hwnd) == 0 || GetWindowThreadProcessId(hwnd, &mut pid) == 0 }
        || pid == 0
    {
        None
    } else {
        Some(pid)
    }
}

struct Target {
    pid: u32,
    title: String,
    area: Area,
}
fn target(hwnd: HWND, bounds: Area) -> Option<Target> {
    let pid = process(hwnd)?;
    if pid == std::process::id() {
        return None;
    }
    // USER32 can invalidate an HWND between calls. All outputs are owned buffers;
    // the process, bounds and visibility are checked again after a window grab.
    unsafe {
        if hwnd == GetShellWindow()
            || hwnd == GetDesktopWindow()
            || GetAncestor(hwnd, GA_ROOT) != hwnd
            || IsWindowVisible(hwnd) == 0
            || IsIconic(hwnd) != 0
            || (GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE))
                != 0
        {
            return None;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut u32).cast(),
            size_of::<u32>() as u32,
        ) >= 0
            && cloaked != 0
        {
            return None;
        }
        let mut rect = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut rect as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        ) < 0
            && GetWindowRect(hwnd, &mut rect) == 0
        {
            return None;
        }
        let area = Area {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
        .clipped(bounds)?;
        if MonitorFromRect(&rect, MONITOR_DEFAULTTONULL).is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let count = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if count <= 0 {
            return None;
        }
        let raw = String::from_utf16_lossy(&buf[..count as usize]);
        let title = raw.trim();
        if title.is_empty() {
            return None;
        }
        Some(Target {
            pid,
            title: title.to_owned(),
            area,
        })
    }
}

struct Listing {
    bounds: Area,
    rows: Vec<(isize, String)>,
}
unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> i32 {
    // EnumWindows calls this synchronously, on the calling thread.
    let list = unsafe { &mut *(param as *mut Listing) };
    if let Some(t) = target(hwnd, list.bounds) {
        list.rows.push((hwnd as isize, t.title));
    }
    1
}
pub fn windows() -> Result<Vec<(isize, String)>, &'static str> {
    let _dpi = Dpi::enter()?;
    let mut listing = Listing {
        bounds: desktop()?,
        rows: Vec::new(),
    };
    if unsafe { EnumWindows(Some(collect), (&mut listing as *mut Listing) as LPARAM) } == 0 {
        return Err(CAPTURE);
    }
    Ok(listing.rows)
}

pub fn capture_desktop() -> Result<Frame, &'static str> {
    let _dpi = Dpi::enter()?;
    capture(desktop()?)
}

/// Wait for the compositor to apply hide/show operations used by a quiet
/// capture. This avoids a fixed sleep before every screenshot.
pub fn flush() -> Result<(), &'static str> {
    (unsafe { DwmFlush() } >= 0).then_some(()).ok_or(CAPTURE)
}

pub fn capture_window(hwnd: isize) -> Result<Frame, &'static str> {
    let _dpi = Dpi::enter()?;
    let hwnd = hwnd as HWND;
    let before = target(hwnd, desktop()?).ok_or(GONE)?;
    let frame = capture(before.area)?;
    let after = target(hwnd, desktop()?).ok_or(GONE)?;
    if before.pid != after.pid || before.area != after.area {
        return Err(GONE);
    }
    Ok(frame)
}

struct Screen(HDC);
impl Drop for Screen {
    fn drop(&mut self) {
        unsafe {
            ReleaseDC(null_mut(), self.0);
        }
    }
}
struct Surface {
    memory: HDC,
    bitmap: HBITMAP,
}
impl Drop for Surface {
    fn drop(&mut self) {
        // Destroy the memory DC first, including on an early error. Its selected
        // bitmap must be detached before it can be released or read by GetDIBits.
        unsafe {
            if !self.memory.is_null() {
                DeleteDC(self.memory);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
        }
    }
}

fn capture(area: Area) -> Result<Frame, &'static str> {
    let dc = unsafe { GetDC(null_mut()) };
    if dc.is_null() {
        return Err(CAPTURE);
    }
    let screen = Screen(dc);
    copy_area(screen.0, area, SRCCOPY | CAPTUREBLT)
}

fn copy_area(source: HDC, area: Area, mode: ROP_CODE) -> Result<Frame, &'static str> {
    let (width, height) = area.size().ok_or(CAPTURE)?;
    let len = length(width, height)?;
    let mut rgba = Vec::new();
    rgba.try_reserve_exact(len).map_err(|_| "tooLarge")?;
    let (w, h) = (width as i32, height as i32);
    // Both source and destination are owned by this call or its caller. Don't
    // read a bitmap while it remains selected in the destination DC.
    unsafe {
        let mut surface = Surface {
            memory: CreateCompatibleDC(source),
            bitmap: null_mut(),
        };
        if surface.memory.is_null() {
            return Err(CAPTURE);
        }
        surface.bitmap = CreateCompatibleBitmap(source, w, h);
        if surface.bitmap.is_null() {
            return Err(CAPTURE);
        }
        let prior = SelectObject(surface.memory, surface.bitmap);
        if prior.is_null() || prior as isize == -1 {
            return Err(CAPTURE);
        }
        let copied = BitBlt(
            surface.memory,
            0,
            0,
            w,
            h,
            source,
            area.left,
            area.top,
            mode,
        );
        if SelectObject(surface.memory, prior) != surface.bitmap || copied == 0 {
            return Err(CAPTURE);
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: len as u32,
                ..Default::default()
            },
            ..Default::default()
        };
        rgba.resize(len, 0);
        if GetDIBits(
            source,
            surface.bitmap,
            0,
            height,
            rgba.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        ) != h
        {
            return Err(CAPTURE);
        }
    }
    bgrx_to_rgba(&mut rgba);
    Ok(Frame {
        width,
        height,
        rgba,
    })
}

// Ownership transfers only if SetClipboardData succeeds.
struct Block(HGLOBAL);
impl Drop for Block {
    fn drop(&mut self) {
        unsafe {
            GlobalFree(self.0);
        }
    }
}
struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

fn prepare(frame: &Frame) -> Result<Block, &'static str> {
    let len = dib_length(frame)?;
    // GMEM_ZEROINIT initializes every byte before creating the Rust slice.
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, len);
        if handle.is_null() {
            return Err(CLIP);
        }
        let block = Block(handle);
        let data = GlobalLock(handle);
        if data.is_null() {
            return Err(CLIP);
        }
        let encoded = write_dib(frame, std::slice::from_raw_parts_mut(data.cast(), len));
        SetLastError(ERROR_SUCCESS);
        if GlobalUnlock(handle) == 0 && GetLastError() != ERROR_SUCCESS {
            return Err(CLIP);
        }
        encoded?;
        Ok(block)
    }
}

pub fn copy_rgba(owner: isize, frame: &Frame) -> Result<(), &'static str> {
    let owner = owner as HWND;
    if process(owner) != Some(std::process::id()) {
        return Err(CLIP);
    }
    let block = prepare(frame)?;
    // All allocation, formatting and validation happen before opening or
    // replacing the clipboard. A busy clipboard is left alone.
    unsafe {
        if process(owner) != Some(std::process::id()) || OpenClipboard(owner) == 0 {
            return Err(CLIP);
        }
        let _clipboard = Clipboard;
        if EmptyClipboard() == 0 || SetClipboardData(CF_DIB, block.0).is_null() {
            return Err(CLIP);
        }
        std::mem::forget(block);
    }
    Ok(())
}

/// Read the bounded CF_DIB representation written by SnapKit or another
/// Windows image editor and normalize it into the same top-left RGBA frame
/// used by the capture pipeline. This avoids relying on WebView2's optional
/// clipboard permission for Ctrl+V.
pub fn read_rgba(owner: isize) -> Result<Frame, &'static str> {
    let owner = owner as HWND;
    if process(owner) != Some(std::process::id()) {
        return Err(CLIP);
    }
    unsafe {
        if process(owner) != Some(std::process::id()) || OpenClipboard(owner) == 0 {
            return Err(CLIP);
        }
        let _clipboard = Clipboard;
        let handle = GetClipboardData(CF_DIB);
        if handle.is_null() {
            return Err(CLIP);
        }
        let total = GlobalSize(handle);
        if total < 40 {
            return Err(CLIP);
        }
        let locked = GlobalLock(handle);
        if locked.is_null() {
            return Err(CLIP);
        }
        let bytes = std::slice::from_raw_parts(locked.cast::<u8>(), total);
        let result = (|| {
            let header = u32::from_le_bytes(bytes[0..4].try_into().ok()?) as usize;
            if !(40..=total).contains(&header) {
                return None;
            }
            let width = i32::from_le_bytes(bytes[4..8].try_into().ok()?);
            let signed_height = i32::from_le_bytes(bytes[8..12].try_into().ok()?);
            let planes = u16::from_le_bytes(bytes[12..14].try_into().ok()?);
            let bits = u16::from_le_bytes(bytes[14..16].try_into().ok()?);
            let compression = u32::from_le_bytes(bytes[16..20].try_into().ok()?);
            if width <= 0
                || signed_height == 0
                || planes != 1
                || !matches!(bits, 24 | 32)
                || compression != 0
            {
                return None;
            }
            let height = signed_height.checked_abs()? as u32;
            let width = width as u32;
            let pixels = length(width, height).ok()?;
            let row_bytes = (u64::from(width) * u64::from(bits)).div_ceil(32) * 4;
            let needed = u64::try_from(header).ok()? + row_bytes.checked_mul(u64::from(height))?;
            if needed > u64::try_from(total).ok()? {
                return None;
            }
            let mut rgba = vec![0u8; pixels];
            for y in 0..height as usize {
                let source_y = if signed_height > 0 {
                    height as usize - 1 - y
                } else {
                    y
                };
                let row = header + row_bytes as usize * source_y;
                let dest = y * width as usize * 4;
                for x in 0..width as usize {
                    let source = row + x * (usize::from(bits) / 8);
                    let out = dest + x * 4;
                    rgba[out] = bytes[source + 2];
                    rgba[out + 1] = bytes[source + 1];
                    rgba[out + 2] = bytes[source];
                    rgba[out + 3] = if bits == 32 && bytes[source + 3] != 0 {
                        bytes[source + 3]
                    } else {
                        255
                    };
                }
            }
            Some(Frame {
                width,
                height,
                rgba,
            })
        })()
        .ok_or(CLIP);
        GlobalUnlock(handle);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_bitmap_crop_and_clipboard_payload_only() {
        // In-memory DIB source only. No screen DC, user window or clipboard access.
        unsafe {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: 3,
                    biHeight: -2,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut data = null_mut();
            let src = Surface {
                memory: CreateCompatibleDC(null_mut()),
                bitmap: CreateDIBSection(
                    null_mut(),
                    &info,
                    DIB_RGB_COLORS,
                    &mut data,
                    null_mut(),
                    0,
                ),
            };
            assert!(!src.memory.is_null() && !src.bitmap.is_null() && !data.is_null());
            let pixels: [u8; 24] = [
                0, 0, 0, 0, 0, 0, 255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0, 5, 7, 9, 0,
            ];
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), data.cast(), pixels.len());
            assert!(!SelectObject(src.memory, src.bitmap).is_null());
            let bounds = Area {
                left: 1,
                top: 0,
                right: 3,
                bottom: 2,
            };
            use windows_sys::Win32::System::Threading::{
                GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS,
            };
            let handles = || GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS);
            let baseline = handles();
            for _ in 0..128 {
                let frame = copy_area(src.memory, bounds, SRCCOPY).unwrap();
                assert_eq!((frame.width, frame.height), (2, 2));
                assert_eq!(
                    frame.rgba,
                    [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 7, 5, 255]
                );
                let block = prepare(&frame).unwrap();
                let bytes = GlobalLock(block.0);
                assert!(!bytes.is_null());
                let packed = std::slice::from_raw_parts(bytes.cast::<u8>(), 56);
                assert_eq!(
                    &packed[40..],
                    &[255, 0, 0, 255, 5, 7, 9, 255, 0, 0, 255, 255, 0, 255, 0, 255]
                );
                GlobalUnlock(block.0);
            }
            // Diagnostic only. Other tests in a parallel run could affect this count.
            eprintln!(
                "GDI objects before / after 128 synthetic crops: {baseline} / {}",
                handles()
            );
        }
    }
}
