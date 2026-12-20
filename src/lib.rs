//! PNG transfer, local OCR, and one-shot screen capture for SnapKit.
pub mod native;
use native::Frame;
use std::{
    io::{Cursor, Write},
    path::Path,
};

pub type Outcome<T> = Result<T, &'static str>;
const LIMIT: u64 = 36_000_000;
pub const MAX_PNG: usize = 150_000_000;

fn checked_size(width: u32, height: u32) -> Outcome<usize> {
    let n = u64::from(width) * u64::from(height);
    if n == 0 || n > LIMIT || width > 32767 || height > 32767 {
        return Err("tooLarge");
    }
    Ok(n as usize * 4)
}
pub fn encode(frame: Frame) -> Outcome<Vec<u8>> {
    encode_ref(&frame)
}

/// Encode a frame without taking ownership, so capture callers can publish the
/// same physical pixels to CF_DIB without cloning a potentially huge buffer.
pub fn encode_ref(frame: &Frame) -> Outcome<Vec<u8>> {
    if checked_size(frame.width, frame.height)? != frame.rgba.len() {
        return Err("badImage");
    }
    let mut data = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut data, frame.width, frame.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fastest);
        let mut writer = enc.write_header().map_err(|_| "badImage")?;
        writer
            .write_image_data(&frame.rgba)
            .map_err(|_| "badImage")?;
        writer.finish().map_err(|_| "badImage")?;
    }
    if data.len() > MAX_PNG {
        return Err("tooLarge");
    }
    Ok(data)
}
fn reader(data: &[u8]) -> Outcome<png::Reader<Cursor<&[u8]>>> {
    if data.len() > MAX_PNG {
        return Err("tooLarge");
    }
    if !data.ends_with(b"\0\0\0\0IEND\xaeB\x60\x82") {
        return Err("badImage");
    }
    let mut dec = png::Decoder::new(Cursor::new(data));
    dec.set_ignore_text_chunk(true);
    dec.set_ignore_iccp_chunk(true);
    dec.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let r = dec.read_info().map_err(|_| "badImage")?;
    let (w, h) = r.info().size();
    checked_size(w, h)?;
    if r.info().animation_control.is_some() {
        return Err("badImage");
    }
    Ok(r)
}
pub fn size(data: &[u8]) -> Outcome<(u32, u32)> {
    // Validate the compressed stream row by row without allocating a second image.
    let mut r = reader(data)?;
    let dimensions = r.info().size();
    while r.next_row().map_err(|_| "badImage")?.is_some() {}
    r.finish().map_err(|_| "badImage")?;
    Ok(dimensions)
}
pub fn decode(data: &[u8]) -> Outcome<Frame> {
    let mut r = reader(data)?;
    let (width, height) = r.info().size();
    let len = checked_size(width, height)?;
    if r.output_buffer_size() != Some(len) {
        return Err("badImage");
    }
    let mut rgba = vec![0; len];
    let out = r.next_frame(&mut rgba).map_err(|_| "badImage")?;
    if out.color_type != png::ColorType::Rgba || out.buffer_size() != len {
        return Err("badImage");
    }
    r.finish().map_err(|_| "badImage")?;
    Ok(Frame {
        width,
        height,
        rgba,
    })
}
// Only accept flattened canvas exports. Never overwrite an existing target.
pub fn save_new(path: &Path, bytes: &[u8]) -> Outcome<()> {
    size(bytes)?;
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("png"))
    {
        return Err("pngOnly");
    }
    let dir = path.parent().ok_or("saveFailed")?;
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|_| "saveFailed")?;
    file.write_all(bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| "saveFailed")?;
    file.persist_noclobber(path).map_err(|e| {
        if e.error.kind() == std::io::ErrorKind::AlreadyExists {
            "exists"
        } else {
            "saveFailed"
        }
    })?;
    Ok(())
}
#[cfg(windows)]
mod local_ocr {
    #![allow(dead_code)]
    // The reviewed, MIT-licensed DocNest source is pinned by scripts/ocr.cjs.
    include!("ocr.rs");
    use windows::Storage::Streams::DataWriter;
    pub fn recognize(bytes: &[u8], lang: &str) -> super::Outcome<String> {
        let (w, h) = super::size(bytes)?;
        let max = OcrEngine::MaxImageDimension().map_err(|_| "ocrFailed")?;
        if w > max || h > max {
            return Err("ocrSize");
        }
        let engine = match lang {
            "auto" => OcrEngine::TryCreateFromUserProfileLanguages(),
            "zh" | "en" => Language::CreateLanguage(&HSTRING::from(if lang == "zh" {
                "zh-Hans-CN"
            } else {
                "en-US"
            }))
            .and_then(|l| OcrEngine::TryCreateFromLanguage(&l)),
            _ => return Err("ocrUnavailable"),
        }
        .map_err(|_| "ocrUnavailable")?;
        let read = || -> Result<String> {
            let memory = InMemoryRandomAccessStream::new()?;
            let sink = memory.GetOutputStreamAt(0)?;
            let writer = DataWriter::CreateDataWriter(&sink)?;
            writer.WriteBytes(bytes)?;
            writer.StoreAsync()?.join()?;
            writer.DetachStream()?;
            read_image(&engine, &memory.cast::<IRandomAccessStream>()?)
        };
        let text = read().map_err(|_| "ocrFailed")?;
        Ok(text.trim().to_owned())
    }
}
#[cfg(windows)]
pub use local_ocr::recognize;
#[cfg(not(windows))]
pub fn recognize(_data: &[u8], _language: &str) -> Outcome<String> {
    Err("ocrUnavailable")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn png() -> Vec<u8> {
        encode(Frame {
            width: 2,
            height: 1,
            rgba: vec![12, 20, 77, 255, 0, 0, 0, 255],
        })
        .unwrap()
    }
    #[test]
    fn png_round_trip() {
        let data = png();
        assert_eq!(size(&data), Ok((2, 1)));
        assert_eq!(decode(&data).unwrap().rgba, [12, 20, 77, 255, 0, 0, 0, 255]);
        assert!(decode(&data[..19]).is_err());
    }
    #[test]
    fn truncated_png_is_never_saved() {
        let full = png();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("incomplete.png");
        for n in [1, 8, 16, full.len() / 2] {
            let mut b = full[..full.len() - n].to_vec();
            assert_eq!(save_new(&path, &b), Err("badImage"));
            b.extend_from_slice(&full[full.len() - 12..]);
            assert_eq!(size(&b), Err("badImage"));
        }
        assert!(!path.exists());
    }
    #[test]
    fn bounds() {
        assert_eq!(checked_size(3840, 2160), Ok(33_177_600));
        for (w, h) in [(0, 1), (8192, 8192), (u32::MAX, u32::MAX), (32768, 1)] {
            assert!(checked_size(w, h).is_err())
        }
        assert!(encode(Frame {
            width: 4,
            height: 1,
            rgba: vec![0; 4]
        })
        .is_err());
    }
    #[test]
    fn no_clobber() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("接收.png");
        save_new(&file, &png()).unwrap();
        std::fs::write(&file, b"keep").unwrap();
        assert_eq!(save_new(&file, &png()), Err("exists"));
        assert_eq!(std::fs::read(&file).unwrap(), b"keep");
        assert_eq!(
            save_new(&file.with_extension("pdf"), &png()),
            Err("pngOnly")
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
