//! Only the native picker can change a custom directory. No path from the renderer.
use snapkit::{save_new, Outcome};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};

#[derive(Default, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Config {
    permanent: Option<PathBuf>,
    temporary: Option<PathBuf>,
}

fn file(app: &AppHandle) -> Outcome<PathBuf> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(|_| "prefsFailed")?
        .join("folders.json"))
}
fn read(path: &Path) -> Outcome<Config> {
    let mut bytes = Vec::new();
    match File::open(path) {
        Ok(f) => f
            .take(262145)
            .read_to_end(&mut bytes)
            .map_err(|_| "prefsFailed")?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(_) => return Err("prefsFailed"),
    };
    if bytes.len() > 262144 {
        return Err("prefsFailed");
    }
    let config: Config = serde_json::from_slice(&bytes).map_err(|_| "prefsFailed")?;
    if [&config.permanent, &config.temporary]
        .into_iter()
        .flatten()
        .any(|p| !p.is_absolute())
    {
        return Err("prefsFailed");
    }
    Ok(config)
}
fn write(path: &Path, new: &Config) -> Outcome<()> {
    let root = path.parent().ok_or("prefsFailed")?;
    fs::create_dir_all(root).map_err(|_| "prefsFailed")?;
    let mut tmp = tempfile::NamedTempFile::new_in(root).map_err(|_| "prefsFailed")?;
    let bytes = serde_json::to_vec(new).map_err(|_| "prefsFailed")?;
    tmp.write_all(&bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| "prefsFailed")?;
    tmp.persist(path).map_err(|_| "prefsFailed")?;
    Ok(())
}
fn resolve(app: &AppHandle, c: &Config, temp: bool) -> Outcome<PathBuf> {
    if temp {
        Ok(c.temporary
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("SnapKit")))
    } else if let Some(dir) = &c.permanent {
        Ok(dir.clone())
    } else {
        Ok(app
            .path()
            .picture_dir()
            .map_err(|_| "folderMissing")?
            .join("SnapKit"))
    }
}
fn ensure(p: &Path, custom: bool) -> Outcome<()> {
    if !custom {
        fs::create_dir_all(p).map_err(|_| "folderMissing")?;
    }
    if !p.is_absolute() || !p.is_dir() {
        return Err("folderMissing");
    }
    Ok(())
}
pub fn dir(app: &AppHandle, temp: bool) -> Outcome<PathBuf> {
    let c = read(&file(app)?)?;
    let d = resolve(app, &c, temp)?;
    ensure(
        &d,
        if temp {
            c.temporary.is_some()
        } else {
            c.permanent.is_some()
        },
    )?;
    Ok(d)
}

pub type Folders = [(Option<PathBuf>, bool); 2];
pub fn configure(app: &AppHandle, kind: &str, action: &str) -> Outcome<Folders> {
    let path = file(app)?;
    let mut cfg = read(&path)?;
    let temp = match kind {
        "temporary" => true,
        "permanent" => false,
        _ => return Err("prefsFailed"),
    };
    if action != "show" {
        let new = match action {
            "choose" => {
                let mut picker = rfd::FileDialog::new();
                if let Ok(old) = resolve(app, &cfg, temp) {
                    if old.is_dir() {
                        picker = picker.set_directory(old);
                    }
                }
                let chosen = picker.pick_folder().ok_or("cancelled")?;
                ensure(&chosen, true)?;
                Some(chosen)
            }
            "reset" => None,
            _ => return Err("prefsFailed"),
        };
        if temp {
            cfg.temporary = new
        } else {
            cfg.permanent = new
        }
        write(&path, &cfg)?;
    }
    Ok([
        (resolve(app, &cfg, false).ok(), cfg.permanent.is_some()),
        (resolve(app, &cfg, true).ok(), cfg.temporary.is_some()),
    ])
}

fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
fn unique(root: &Path, png: &[u8], time: u128) -> Outcome<PathBuf> {
    for n in 0..32 {
        let suffix = if n == 0 {
            String::new()
        } else {
            format!("-{n}")
        };
        let name = root.join(format!("SnapKit-{time}{suffix}.png"));
        match save_new(&name, png) {
            Ok(()) => return Ok(name),
            Err("exists") => continue,
            Err(e) => return Err(e),
        }
    }
    Err("exists")
}
pub fn save(app: &AppHandle, png: &[u8], choose: bool) -> Outcome<String> {
    let time = stamp();
    let path = if choose {
        let mut picker = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .set_file_name(format!("SnapKit-{time}.png"));
        if let Ok(c) = read(&file(app)?) {
            if let Ok(d) = resolve(app, &c, false) {
                if d.is_dir() {
                    picker = picker.set_directory(d);
                }
            }
        }
        let path = picker.save_file().ok_or("cancelled")?;
        save_new(&path, png)?;
        path
    } else {
        unique(&dir(app, false)?, png, time)?
    };
    Ok(path.to_string_lossy().into_owned())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locations_are_independent_and_survive_restart() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("profiles").join("folders.json");
        let mut c = read(&path).unwrap();
        assert!(c.permanent.is_none() && c.temporary.is_none());
        c.permanent = Some(d.path().join("保存 1"));
        c.temporary = Some(d.path().join("tmp"));
        write(&path, &c).unwrap();
        let mut c = read(&path).unwrap();
        assert_eq!(c.permanent, Some(d.path().join("保存 1")));
        c.permanent = None;
        write(&path, &c).unwrap();
        let c = read(&path).unwrap();
        assert_eq!(c.temporary, Some(d.path().join("tmp")));
        assert!(c.permanent.is_none());
        fs::write(&path, b"{").unwrap();
        assert!(read(&path).is_err());
        fs::write(&path, br#"{"temporary":"relative"}"#).unwrap();
        assert!(read(&path).is_err());
    }
    #[test]
    fn missing_user_location_never_falls_back() {
        let d = tempfile::tempdir().unwrap();
        let vanished = d.path().join("external");
        assert_eq!(ensure(&vanished, true), Err("folderMissing"));
        assert!(!vanished.exists());
        ensure(&vanished, false).unwrap();
        let p = vanished.join("SnapKit-7.png");
        fs::write(&p, b"keep").unwrap();
        let png = snapkit::encode(snapkit::native::Frame {
            width: 1,
            height: 1,
            rgba: vec![1, 0, 0, 255],
        })
        .unwrap();
        assert_eq!(
            unique(&vanished, &png, 7).unwrap(),
            vanished.join("SnapKit-7-1.png")
        );
        assert_eq!(fs::read(p).unwrap(), b"keep");
        assert_eq!(
            unique(&vanished, &png, 7).unwrap(),
            vanished.join("SnapKit-7-2.png")
        );
    }
}
