//! Session screenshots. Only open handles own temporary files, never pathnames.
use snapkit::Outcome;
use std::{
    collections::VecDeque,
    fs::File,
    io::{Read, Seek, Write},
    path::Path,
};

const MAX_ITEMS: usize = 20;
const MAX_BYTES: u64 = 256 * 1024 * 1024;

struct Item {
    id: u64,
    bytes: u64,
    file: File,
}

#[derive(Default)]
pub struct Tray {
    last_id: u64,
    items: VecDeque<Item>,
}

#[cfg(windows)]
fn temporary(dir: &Path) -> std::io::Result<File> {
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
    // WinBase.h. No share rights, including DELETE. Windows closes the exact
    // file on process exit even when Rust destructors do not run.
    const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
    let uuid = windows::core::GUID::new().map_err(std::io::Error::other)?;
    OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .open(dir.join(format!("SnapKit-{uuid:?}.png")))
}

#[cfg(not(windows))]
fn temporary(dir: &Path) -> std::io::Result<File> {
    tempfile::tempfile_in(dir)
}

impl Tray {
    pub fn stash(&mut self, dir: &Path, png: &[u8]) -> Outcome<u64> {
        snapkit::size(png).map_err(|e| if e == "tooLarge" { e } else { "tempFailed" })?;
        let bytes = png.len() as u64;
        if bytes > MAX_BYTES {
            return Err("tooLarge");
        }
        let id = self.last_id.checked_add(1).ok_or("tempFailed")?;
        let mut file = temporary(dir).map_err(|_| "tempFailed")?;
        file.write_all(png).map_err(|_| "tempFailed")?;

        // Failed writes only drop the new handle. Evict once the write succeeds.
        self.last_id = id;
        self.items.push_front(Item { id, bytes, file });
        let mut total: u64 = self.items.iter().map(|x| x.bytes).sum();
        while self.items.len() > MAX_ITEMS || total > MAX_BYTES {
            if let Some(old) = self.items.pop_back() {
                total -= old.bytes;
            }
        }
        Ok(id)
    }

    pub fn list(&self) -> Vec<(u64, u64)> {
        self.items.iter().map(|x| (x.id, x.bytes)).collect()
    }

    pub fn read(&mut self, id: u64) -> Outcome<Vec<u8>> {
        let item = self
            .items
            .iter_mut()
            .find(|x| x.id == id)
            .ok_or("tempMissing")?;
        let mut png = vec![0; item.bytes as usize];
        item.file
            .rewind()
            .and_then(|_| item.file.read_exact(&mut png))
            .map_err(|_| "tempFailed")?;
        Ok(png)
    }

    pub fn clear(&mut self) {
        // Keep IDs monotonic so a stale UI selection cannot read another shot.
        self.items.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn sample(red: u8) -> Vec<u8> {
        snapkit::encode(snapkit::native::Frame {
            width: 1,
            height: 1,
            rgba: vec![red, 2, 3, 255],
        })
        .unwrap()
    }

    #[test]
    fn handles_survive_directory_changes_and_clear_invalidates_ids() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("临时 图片");
        fs::create_dir(&other).unwrap();
        let sentinel = other.join("SnapKit-untouched.png");
        fs::write(&sentinel, b"keep").unwrap();
        let mut tray = Tray::default();
        let a = sample(1);
        let b = sample(2);
        let old = tray.stash(dir.path(), &a).unwrap();
        let new = tray.stash(&other, &b).unwrap();
        assert_eq!(tray.list(), [(new, b.len() as u64), (old, a.len() as u64)]);
        assert_eq!(tray.read(old).unwrap(), a);
        assert_eq!(tray.read(new).unwrap(), b);
        assert_eq!(tray.read(old).unwrap(), a);
        tray.clear();
        assert!(tray.list().is_empty());
        assert!(tray.stash(&other, &b).unwrap() > new);
        assert_eq!(tray.read(old), Err("tempMissing"));
        drop(tray);
        assert_eq!(fs::read(&sentinel).unwrap(), b"keep");
        assert_eq!(fs::read_dir(&other).unwrap().count(), 1);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn failed_add_never_evicts_and_twenty_first_evicts_oldest() {
        let dir = tempfile::tempdir().unwrap();
        let mut tray = Tray::default();
        for n in 0..20 {
            tray.stash(dir.path(), &sample(n)).unwrap();
        }
        let before = tray.list();
        assert_eq!(before.len(), 20);
        assert_eq!(tray.stash(dir.path(), b"broken"), Err("tempFailed"));
        assert_eq!(
            tray.stash(&dir.path().join("absent"), &sample(21)),
            Err("tempFailed")
        );
        assert_eq!(tray.list(), before);
        assert_eq!(tray.read(before[19].0).unwrap(), sample(0));
        let next = tray.stash(dir.path(), &sample(21)).unwrap();
        assert_eq!(tray.list().len(), 20);
        assert_eq!(tray.list()[0].0, next);
        assert_eq!(tray.read(before[19].0), Err("tempMissing"));
        assert_eq!(tray.read(before[18].0).unwrap(), sample(1));
        tray.clear();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn byte_budget_is_inclusive_and_can_evict_multiple_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut tray = Tray::default();
        let p = sample(3);
        let first = tray.stash(dir.path(), &p).unwrap();
        let second = tray.stash(dir.path(), &p).unwrap();
        // Model large entries without writing 256 MiB into a test directory.
        tray.items[0].bytes = MAX_BYTES / 2;
        tray.items[1].bytes = MAX_BYTES / 2 - p.len() as u64;
        let third = tray.stash(dir.path(), &p).unwrap();
        assert_eq!(tray.list().len(), 3);
        tray.stash(dir.path(), &p).unwrap();
        assert_eq!(tray.read(first), Err("tempMissing"));
        assert_eq!(tray.list().len(), 3);
        assert_eq!(tray.list()[2].0, second);
        tray.items[2].bytes = 1;
        tray.items[1].bytes = 1;
        tray.items[0].bytes = MAX_BYTES - 2;
        tray.stash(dir.path(), &p).unwrap();
        assert_eq!(tray.read(third), Err("tempMissing"));
        assert_eq!(tray.list().len(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn exclusive_until_clear_then_same_name_is_unrelated() {
        let dir = tempfile::tempdir().unwrap();
        let mut tray = Tray::default();
        let id = tray.stash(dir.path(), &sample(42)).unwrap();
        let path = fs::read_dir(dir.path())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(path.extension().unwrap(), "png");
        assert!(File::open(&path).is_err());
        assert!(File::options().write(true).open(&path).is_err());
        assert!(fs::rename(&path, dir.path().join("other.png")).is_err());
        assert_eq!(tray.read(id).unwrap(), sample(42));
        tray.clear();
        assert!(!path.exists());
        File::create_new(&path).unwrap().write_all(b"keep").unwrap();
        drop(tray);
        assert_eq!(fs::read(path).unwrap(), b"keep");
    }
}
