//! One Windows message queue for all optional user-selected keys. No input hook.
use snapkit::Outcome;
use tauri::WebviewWindow;
const ERR: &str = "hotkeyFailed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    flags: u32,
    code: u32,
}

fn parse(s: &str) -> Outcome<Key> {
    let mut parts = s.split('+').collect::<Vec<_>>();
    let word = parts.pop().ok_or(ERR)?;
    let code = match word.as_bytes() {
        [v @ (b'A'..=b'Z' | b'0'..=b'9')] => *v as u32,
        _ => {
            let n = word
                .strip_prefix('F')
                .and_then(|f| f.parse::<u32>().ok())
                .filter(|i| (1..=11).contains(i))
                .ok_or(ERR)?;
            0x70 + n - 1
        }
    };
    let mut flags = 0;
    for p in parts {
        let f = match p {
            "Ctrl" => 2,
            "Shift" => 4,
            "Alt" => 1,
            _ => return Err(ERR),
        };
        if flags & f != 0 {
            return Err(ERR);
        }
        flags |= f;
    }
    // Avoid unmodified text, OS defaults, and the editor's own key bindings.
    if flags & 3 == 0
        || (flags == 1 && code == 0x73)
        || (flags == 2 && code < 0x70 && !word.as_bytes()[0].is_ascii_digit())
        || (flags == 6 && matches!(word, "1" | "2" | "3" | "Z" | "S"))
    {
        return Err(ERR);
    }
    Ok(Key { code, flags })
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{ptr::null_mut, sync::mpsc, thread};
    use tauri::Emitter;
    use windows_sys::Win32::{
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT},
            WindowsAndMessaging::{
                GetForegroundWindow, GetMessageW, PeekMessageW, PostThreadMessageW, MSG,
                PM_NOREMOVE, WM_APP, WM_HOTKEY, WM_QUIT,
            },
        },
    };

    struct Update {
        index: usize,
        key: Option<Key>,
        answer: mpsc::Sender<Outcome<()>>,
    }
    pub struct Binding {
        tid: u32,
        tx: mpsc::Sender<Update>,
        live: [bool; 4],
    }
    impl Drop for Binding {
        fn drop(&mut self) {
            unsafe {
                PostThreadMessageW(self.tid, WM_QUIT, 0, 0);
            }
        }
    }
    type Slot = Option<(i32, Key)>;
    fn swap(slots: &mut [Slot; 4], i: usize, new: Option<Key>) -> Outcome<()> {
        let old = slots[i];
        if old.map(|s| s.1) == new {
            return Ok(());
        }
        // Reserve the replacement before relinquishing the working shortcut.
        let next = if let Some(k) = new {
            if slots.iter().flatten().any(|x| x.1 == k) {
                return Err(ERR);
            }
            let id = (i + 1) as i32;
            let id = if old.is_some_and(|s| s.0 == id) {
                id + 4
            } else {
                id
            };
            if unsafe { RegisterHotKey(null_mut(), id, k.flags | MOD_NOREPEAT, k.code) } == 0 {
                return Err(ERR);
            }
            Some((id, k))
        } else {
            None
        };
        if let Some((id, _)) = old {
            if unsafe { UnregisterHotKey(null_mut(), id) } == 0 {
                if let Some((id, _)) = next {
                    unsafe {
                        UnregisterHotKey(null_mut(), id);
                    }
                }
                return Err(ERR);
            }
        }
        slots[i] = next;
        Ok(())
    }
    fn worker(w: WebviewWindow) -> Outcome<Binding> {
        let (started, ready) = mpsc::channel();
        let (tx, rx) = mpsc::channel::<Update>();
        thread::Builder::new()
            .name("capture-shortcuts".into())
            .spawn(move || unsafe {
                let mut slots: [Slot; 4] = [None; 4];
                let mut msg = MSG::default();
                PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
                if started.send(GetCurrentThreadId()).is_err() {
                    return;
                }
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    if msg.message == WM_APP {
                        let Ok(update) = rx.try_recv() else { continue };
                        let result = swap(&mut slots, update.index, update.key);
                        if update.answer.send(result).is_err() {
                            break;
                        }
                    } else if msg.message == WM_HOTKEY {
                        if let Some(i) = slots
                            .iter()
                            .position(|v| v.is_some_and(|(id, _)| id == msg.wParam as i32))
                        {
                            let target = if i == 2 {
                                let hwnd=GetForegroundWindow();
                                let mut pid=0;
                                windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd,&mut pid);
                                if pid==0||pid==std::process::id(){0}else{hwnd as isize}
                            } else {
                                0
                            };
                            if w.emit("hot-trigger", (i, target)).is_err() {
                                break;
                            }
                        }
                    }
                }
                for (id, _) in slots.iter().flatten() {
                    UnregisterHotKey(null_mut(), *id);
                }
            })
            .map_err(|_| ERR)?;
        let tid = ready.recv().map_err(|_| ERR)?;
        Ok(Binding {
            tid,
            tx,
            live: [false; 4],
        })
    }
    pub fn change(
        slot: &mut Option<Binding>,
        w: WebviewWindow,
        index: usize,
        s: &str,
    ) -> Outcome<()> {
        if index >= 4 {
            return Err(ERR);
        }
        let key = if s.is_empty() { None } else { Some(parse(s)?) };
        if slot.is_none() {
            if key.is_none() {
                return Ok(());
            }
            *slot = Some(worker(w)?);
        }
        let binding = slot.as_mut().ok_or(ERR)?;
        let (answer, done) = mpsc::channel();
        if binding.tx.send(Update { index, key, answer }).is_err()
            || unsafe { PostThreadMessageW(binding.tid, WM_APP, 0, 0) } == 0
        {
            slot.take();
            return Err(ERR);
        }
        let result = done.recv().map_err(|_| ERR).and_then(|v| v);
        if result.is_ok() {
            binding.live[index] = key.is_some()
        }
        if !binding.live.contains(&true) {
            slot.take();
        }
        result
    }
    pub fn foreground() -> isize {
        unsafe { GetForegroundWindow() as isize }
    }
}
#[cfg(windows)]
pub use platform::*;
#[cfg(not(windows))]
pub struct Binding;
#[cfg(not(windows))]
pub fn change(_: &mut Option<Binding>, _: WebviewWindow, _index: usize, s: &str) -> Outcome<()> {
    if !s.is_empty() {
        parse(s)?;
    }
    Err(ERR)
}
#[cfg(not(windows))]
pub fn foreground() -> isize {
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hotkey_validation() {
        assert_eq!(
            parse("Ctrl+Shift+F8").unwrap(),
            Key {
                flags: 6,
                code: 0x77
            }
        );
        for k in [
            "Ctrl+1",
            "Ctrl+2",
            "Ctrl+3",
            "Ctrl+4",
            "Alt+Q",
            "Ctrl+Alt+1",
            "Ctrl+F10",
            "Alt+Shift+M",
        ] {
            assert!(parse(k).is_ok(), "{k}")
        }
        for k in [
            "",
            "S",
            "Ctrl+S",
            "Shift+J",
            "Win+V",
            "Alt+F4",
            "Ctrl+F12",
            "Ctrl+Shift+S",
            "Ctrl+Shift+1",
            "Ctrl+Ctrl+Alt+X",
            "Ctrl+Alt+Space",
        ] {
            assert!(parse(k).is_err(), "{k}")
        }
    }
}
