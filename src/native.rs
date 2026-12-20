//! One-shot, physical-pixel capture and bounded clipboard image exchange.
#[cfg(windows)]
#[path = "native/win.rs"]
mod win;
#[cfg(windows)]
pub use win::{
    capture_desktop, capture_window, copy_rgba, flush, read_rgba, select_region, windows,
};

#[derive(Debug)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Straight RGBA in row order from the top left. Desktop pixels are opaque.
    pub rgba: Vec<u8>,
}

#[cfg(any(test, windows))]
const HEADER: usize = 40; // BITMAPINFOHEADER, without a BMP file header.
#[cfg(any(test, windows))]
fn length(width: u32, height: u32) -> Result<usize, &'static str> {
    let pixels = u64::from(width) * u64::from(height);
    match pixels {
        0 => Err("captureFailed"),
        1..=36_000_000 => Ok(pixels as usize * 4),
        _ => Err("tooLarge"),
    }
}

#[cfg(any(test, windows))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[cfg(any(test, windows))]
impl Area {
    fn size(self) -> Option<(u32, u32)> {
        let width = self.right.checked_sub(self.left)?;
        let height = self.bottom.checked_sub(self.top)?;
        (width > 0 && height > 0).then_some((width as u32, height as u32))
    }
    fn clipped(self, bounds: Self) -> Option<Self> {
        let area = Self {
            left: self.left.max(bounds.left),
            top: self.top.max(bounds.top),
            right: self.right.min(bounds.right),
            bottom: self.bottom.min(bounds.bottom),
        };
        area.size().map(|_| area)
    }
}

#[cfg(any(test, windows))]
fn bgrx_to_rgba(buffer: &mut [u8]) {
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
}

#[cfg(any(test, windows))]
fn dib_length(frame: &Frame) -> Result<usize, &'static str> {
    if frame.width == 0 || frame.height == 0 {
        return Err("clipboardFailed");
    }
    let bytes = length(frame.width, frame.height)?;
    if bytes != frame.rgba.len() {
        return Err("clipboardFailed");
    }
    Ok(HEADER + bytes)
}

#[cfg(any(test, windows))]
fn write_dib(frame: &Frame, dst: &mut [u8]) -> Result<(), &'static str> {
    if dst.len() != dib_length(frame)? {
        return Err("clipboardFailed");
    }
    // CF_DIB: BI_RGB, 32-bit, positive height, bottom row first. No row padding.
    let (header, pixels) = dst.split_at_mut(HEADER);
    header.fill(0);
    header[0..4].copy_from_slice(&(HEADER as u32).to_le_bytes());
    header[4..8].copy_from_slice(&frame.width.to_le_bytes());
    header[8..12].copy_from_slice(&frame.height.to_le_bytes());
    header[12..14].copy_from_slice(&1u16.to_le_bytes());
    header[14..16].copy_from_slice(&32u16.to_le_bytes());
    header[20..24].copy_from_slice(&(pixels.len() as u32).to_le_bytes());
    let stride = frame.width as usize * 4;
    for (src, dest) in frame
        .rgba
        .rchunks_exact(stride)
        .zip(pixels.chunks_exact_mut(stride))
    {
        for (rgba, bgra) in src
            .as_chunks::<4>()
            .0
            .iter()
            .zip(dest.as_chunks_mut::<4>().0)
        {
            bgra.copy_from_slice(&[rgba[2], rgba[1], rgba[0], rgba[3]]);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn select_region(_owner: isize) -> Result<Frame, &'static str> {
    Err("captureFailed")
}
#[cfg(not(windows))]
pub fn capture_desktop() -> Result<Frame, &'static str> {
    Err("captureFailed")
}
#[cfg(not(windows))]
pub fn capture_window(_hwnd: isize) -> Result<Frame, &'static str> {
    Err("captureFailed")
}
#[cfg(not(windows))]
pub fn windows() -> Result<Vec<(isize, String)>, &'static str> {
    Err("captureFailed")
}
#[cfg(not(windows))]
pub fn copy_rgba(_owner: isize, _frame: &Frame) -> Result<(), &'static str> {
    Err("clipboardFailed")
}
#[cfg(not(windows))]
pub fn read_rgba(_owner: isize) -> Result<Frame, &'static str> {
    Err("clipboardFailed")
}
#[cfg(not(windows))]
pub fn flush() -> Result<(), &'static str> {
    Err("captureFailed")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn virtual_origin_and_partial_windows() {
        let screen = area(-1920, -900, 2560, 1440);
        assert_eq!(screen.size(), Some((4480, 2340)));
        let partly_visible = area(-2500, -1400, 50, 30);
        assert_eq!(
            partly_visible.clipped(screen),
            Some(area(-1920, -900, 50, 30))
        );
        assert_eq!(
            area(2200, 1200, 2900, 1800).clipped(screen),
            Some(area(2200, 1200, 2560, 1440))
        );
        assert_eq!(area(2560, 0, 2710, 100).clipped(screen), None);
        assert_eq!(area(14, 9, 8, 21).clipped(screen), None);
        assert_eq!(area(i32::MIN, 0, i32::MAX, 1).size(), None);
        assert_eq!(
            area(i32::MIN, i32::MIN, i32::MAX, i32::MAX).clipped(screen),
            Some(screen)
        );
    }

    #[test]
    fn pixel_and_buffer_limits_are_checked_before_allocation() {
        assert_eq!(length(6000, 6000), Ok(144_000_000));
        assert_eq!(length(1, 36_000_001), Err("tooLarge"));
        assert_eq!(length(u32::MAX, u32::MAX), Err("tooLarge"));
        assert_eq!(length(0, 1), Err("captureFailed"));
        let mut frame = Frame {
            width: 2,
            height: 2,
            rgba: vec![0; 15],
        };
        assert_eq!(dib_length(&frame), Err("clipboardFailed"));
        frame.rgba.push(1);
        assert_eq!(write_dib(&frame, &mut [0; 55]), Err("clipboardFailed"));
        frame.height = u32::MAX;
        assert_eq!(dib_length(&frame), Err("tooLarge"));
        frame.height = 0;
        assert_eq!(dib_length(&frame), Err("clipboardFailed"));
    }

    #[test]
    fn opaque_capture_and_bottom_up_clipboard_rows() {
        let mut frame = Frame {
            width: 1,
            height: 2,
            rgba: vec![1, 2, 3, 0, 4, 5, 6, 17],
        };
        bgrx_to_rgba(&mut frame.rgba);
        assert_eq!(frame.rgba, [3, 2, 1, 255, 6, 5, 4, 255]);
        let mut buffer = [0xab; 48];
        write_dib(&frame, &mut buffer).unwrap();
        assert_eq!(
            &buffer[..16],
            &[40, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 32, 0]
        );
        assert_eq!(&buffer[16..24], &[0, 0, 0, 0, 8, 0, 0, 0]);
        assert_eq!(&buffer[24..40], &[0u8; 16]);
        assert_eq!(&buffer[40..], &[4, 5, 6, 255, 1, 2, 3, 255]);
    }
}
