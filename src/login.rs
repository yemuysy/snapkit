//! Windows current-user login startup state for SnapKit.
//! Windows 当前用户登录启动项，只处理 SnapKit 自己精确登记的项目。
#[cfg(windows)]
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const APPROVAL: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
use snapkit::Outcome;
#[cfg(windows)]
use std::ffi::c_void;
use std::ffi::OsStr;
use std::path::Path;
#[cfg(windows)]
const NAME: &str = "SnapKit";
const ERR: &str = "loginFailed";
const MAX_COMMAND_CHARS: usize = 260;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ownership {
    Missing,
    Owned,
    Conflict,
}
#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn ownership(stored: Option<&str>, command: &str) -> Ownership {
    match stored {
        None => Ownership::Missing,
        Some(value) if value == command => Ownership::Owned,
        Some(_) => Ownership::Conflict,
    }
}
fn startup_blocked(data: Option<&[u8]>) -> bool {
    data.is_some_and(|bytes| !matches!(bytes.first(), Some(2 | 6)))
}
fn command_from_path(path: &Path) -> Outcome<String> {
    let path = path.to_str().ok_or(ERR)?;
    let command = format!(r#""{path}" --login"#);
    if command.chars().count() > MAX_COMMAND_CHARS {
        return Err(ERR);
    }
    Ok(command)
}
fn only_login<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut args = args.into_iter();
    matches!(args.next(), Some(value) if value.as_ref() == OsStr::new("--login"))
        && args.next().is_none()
}
pub fn requested() -> bool {
    only_login(std::env::args_os().skip(1))
}
#[cfg(windows)]
mod registry {
    use super::*;
    use std::ptr::null_mut;
    type Hkey = *mut c_void;
    const HKEY_CURRENT_USER: Hkey = 0x80000001usize as Hkey;
    const ERROR_SUCCESS: i32 = 0;
    const ERROR_FILE_NOT_FOUND: i32 = 2;
    const ERROR_PATH_NOT_FOUND: i32 = 3;
    const REG_SZ: u32 = 1;
    const RRF_RT_REG_SZ: u32 = 0x00000002;
    const RRF_RT_REG_BINARY: u32 = 0x00000008;

    // MSVC accepts the SDK spelling while MinGW's import library is lowercase.
    // Keep the platform spelling explicit so both supported Windows toolchains
    // produce the same current-user startup implementation.
    #[cfg_attr(target_env = "msvc", link(name = "Advapi32"))]
    #[cfg_attr(target_env = "gnu", link(name = "advapi32"))]
    unsafe extern "system" {
        fn RegGetValueW(
            hkey: Hkey,
            sub_key: *const u16,
            value_name: *const u16,
            flags: u32,
            value_type: *mut u32,
            data: *mut c_void,
            data_size: *mut u32,
        ) -> i32;
        fn RegSetKeyValueW(
            hkey: Hkey,
            sub_key: *const u16,
            value_name: *const u16,
            value_type: u32,
            data: *const c_void,
            data_size: u32,
        ) -> i32;
        fn RegDeleteKeyValueW(hkey: Hkey, sub_key: *const u16, value_name: *const u16) -> i32;
    }

    fn read_string(key: &str, name: &str) -> Outcome<Option<String>> {
        let key = wide(key);
        let name = wide(name);
        let mut data = vec![0u16; 4096];
        let mut bytes = (data.len() * 2) as u32;
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                data.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        match code {
            ERROR_SUCCESS => {
                if !bytes.is_multiple_of(2) || bytes as usize > data.len() * 2 {
                    return Err(ERR);
                }
                let mut end = bytes as usize / 2;
                while end > 0 && data[end - 1] == 0 {
                    end -= 1;
                }
                String::from_utf16(&data[..end]).map(Some).map_err(|_| ERR)
            }
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
            _ => Err(ERR),
        }
    }
    fn read_binary(key: &str, name: &str) -> Outcome<Option<Vec<u8>>> {
        let key = wide(key);
        let name = wide(name);
        let mut data = vec![0u8; 64];
        let mut bytes = data.len() as u32;
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_BINARY,
                null_mut(),
                data.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        match code {
            ERROR_SUCCESS => {
                if bytes as usize > data.len() {
                    return Err(ERR);
                }
                data.truncate(bytes as usize);
                Ok(Some(data))
            }
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
            _ => Err(ERR),
        }
    }

    fn set_string(key: &str, name: &str, value: Option<&str>) -> Outcome<()> {
        let key = wide(key);
        let name = wide(name);
        let code = unsafe {
            if let Some(value) = value {
                let value = wide(value);
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    name.as_ptr(),
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as u32,
                )
            } else {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
            }
        };
        if code == ERROR_SUCCESS || (value.is_none() && code == ERROR_FILE_NOT_FOUND) {
            Ok(())
        } else {
            Err(ERR)
        }
    }

    pub(super) fn read_run() -> Outcome<Option<String>> {
        read_string(RUN, NAME)
    }
    pub(super) fn blocked() -> Outcome<bool> {
        Ok(startup_blocked(read_binary(APPROVAL, NAME)?.as_deref()))
    }
    pub(super) fn write_run(value: Option<&str>) -> Outcome<()> {
        set_string(RUN, NAME, value)
    }
}
#[cfg(windows)]
fn current_command() -> Outcome<String> {
    let path = std::env::current_exe().map_err(|_| ERR)?;
    command_from_path(&path)
}
#[cfg(windows)]
fn current_status(command: &str, stored: Option<&str>) -> Outcome<&'static str> {
    match ownership(stored, command) {
        Ownership::Missing => Ok("off"),
        Ownership::Conflict => Ok("conflict"),
        Ownership::Owned => {
            if registry::blocked()? {
                Ok("disabled")
            } else {
                Ok("on")
            }
        }
    }
}
#[cfg(windows)]
pub fn status() -> Outcome<&'static str> {
    let command = current_command()?;
    let stored = registry::read_run()?;
    current_status(&command, stored.as_deref())
}

#[cfg(windows)]
pub fn change(enabled: bool) -> Outcome<&'static str> {
    let command = current_command()?;
    let stored = registry::read_run()?;
    match ownership(stored.as_deref(), &command) {
        Ownership::Conflict => Ok("conflict"),
        Ownership::Missing if !enabled => Ok("off"),
        Ownership::Missing => {
            if registry::blocked()? {
                return Ok("disabled");
            }
            registry::write_run(Some(&command))?;
            current_status(&command, registry::read_run()?.as_deref())
        }
        Ownership::Owned if !enabled => {
            // Deliberately leave StartupApproved untouched.
            // 刻意保留 StartupApproved 的系统状态，不替用户恢复。
            registry::write_run(None)?;
            Ok("off")
        }
        Ownership::Owned => current_status(&command, stored.as_deref()),
    }
}
#[cfg(not(windows))]
pub fn status() -> Outcome<&'static str> {
    Err(ERR)
}

#[cfg(windows)]
pub fn set_login(enabled: bool) -> Outcome<&'static str> {
    change(enabled)
}

#[cfg(not(windows))]
pub fn set_login(_: bool) -> Outcome<&'static str> {
    Err(ERR)
}

#[cfg(not(windows))]
pub fn change(_: bool) -> Outcome<&'static str> {
    Err(ERR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_command_is_owned() {
        let command = r#""D:\soft\SnapKit\SnapKit.exe" --login"#;
        assert_eq!(ownership(None, command), Ownership::Missing);
        assert_eq!(ownership(Some(command), command), Ownership::Owned);
        assert_eq!(
            ownership(Some(r#""D:\other\SnapKit.exe" --login"#), command),
            Ownership::Conflict
        );
        assert_eq!(
            ownership(Some(r#""D:\soft\SnapKit\SnapKit.exe""#), command),
            Ownership::Conflict
        );
    }

    #[test]
    fn startup_approval_flags() {
        assert!(!startup_blocked(None));
        assert!(!startup_blocked(Some(&[2, 0, 0])));
        assert!(!startup_blocked(Some(&[6, 0, 0])));
        for bytes in [
            Some(&[0, 0][..]),
            Some(&[3, 0][..]),
            Some(&[7, 0][..]),
            Some(&[][..]),
        ] {
            assert!(startup_blocked(bytes));
        }
    }

    #[test]
    fn command_is_quoted_and_bounded() {
        let command = command_from_path(Path::new(r"D:\soft\SnapKit\SnapKit.exe")).unwrap();
        assert_eq!(command, r#""D:\soft\SnapKit\SnapKit.exe" --login"#);
        let long = "x".repeat(MAX_COMMAND_CHARS);
        assert_eq!(command_from_path(Path::new(&long)), Err(ERR));
        assert_eq!(
            command_from_path(Path::new("D:\\中文\\SnapKit.exe")).unwrap(),
            r#""D:\中文\SnapKit.exe" --login"#
        );
    }

    #[test]
    fn requested_accepts_only_single_login_argument() {
        assert!(only_login(["--login"]));
        assert!(!only_login(["--login", "--debug"]));
        assert!(!only_login(["--restore"]));
        assert!(!only_login(["SnapKit.exe", "--login"]));
        assert!(!only_login(std::iter::empty::<&str>()));
    }

    #[test]
    fn disabling_missing_or_conflicting_entry_is_non_destructive() {
        let command = r#""D:\soft\SnapKit\SnapKit.exe" --login"#;
        assert_eq!(ownership(None, command), Ownership::Missing);
        assert_eq!(
            ownership(Some(r#""D:\other\SnapKit.exe" --login"#), command),
            Ownership::Conflict
        );
        assert!(startup_blocked(Some(&[3, 0])));
        // Disable never interprets a system block as permission to edit another value
        // or to rewrite StartupApproved.
    }
}
