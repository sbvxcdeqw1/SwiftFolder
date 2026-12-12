//! Optional bridge for standard Windows Open dialogs. The original owner
//! continues to validate the file and apply its own extension filter.
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        WindowsAndMessaging::*,
    },
};
use windows::core::w;

thread_local! {static SINK:RefCell<Option<flume::Sender<isize>>>=const{RefCell::new(None)};}
/// Foreground event subscription owned by the UI thread.
pub struct Hook(HWINEVENTHOOK);
impl Drop for Hook {
    fn drop(&mut self) {
        SINK.with_borrow_mut(|s| *s = None);
        // SAFETY: created on and owned by the UI thread.
        unsafe {
            let _ = UnhookWinEvent(self.0);
        }
    }
}
impl Hook {
    /// Listen for foreign dialogs without injecting code.
    pub fn start(tx: flume::Sender<isize>) -> Option<Self> {
        // SAFETY: out-of-context callback, no DLL or code in other processes.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(foreground),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook.is_invalid() {
            return None;
        }
        SINK.with_borrow_mut(|s| *s = Some(tx));
        Some(Self(hook))
    }
}

unsafe extern "system" fn foreground(
    _: HWINEVENTHOOK,
    _: u32,
    h: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if !h.0.is_null() && class(h) == "#32770" {
        SINK.with_borrow(|slot| {
            if let Some(tx) = slot {
                let _ = tx.try_send(h.0 as isize);
            }
        });
    }
}

fn class(h: HWND) -> String {
    let mut buf = [0; 64];
    // SAFETY: buf is writable; invalid handles give length zero.
    let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn caption(h: HWND) -> String {
    let mut buf = vec![0u16; 32768];
    let mut count = 0;
    // SAFETY: system-marshalled WM_GETTEXT, bounded buffer and timeout.
    unsafe {
        SendMessageTimeoutW(
            h,
            WM_GETTEXT,
            WPARAM(buf.len()),
            LPARAM(buf.as_mut_ptr() as isize),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            100,
            Some(&raw mut count),
        );
    }
    String::from_utf16_lossy(&buf[..count.min(buf.len())])
}

#[derive(Clone, Debug)]
/// Identity and controls of a validated Open dialog.
pub struct Dialog {
    window: isize,
    pid: u32,
    edit: isize,
    button: isize,
    /// Initial directory, if the address bar exposes a filesystem path.
    pub folder: Option<PathBuf>,
    /// Caption supplied by the caller.
    pub title: String,
}
fn is_open(label: &str) -> bool {
    matches!(
        label.replace('&', "").trim().to_lowercase().as_str(),
        "открыть" | "open" | "выбрать файл" | "загрузить" | "upload"
    )
}

impl Dialog {
    /// Recognize an Open dialog while it is still foreground.
    pub fn inspect(raw: isize) -> Option<Self> {
        // A foreground event can precede construction of the edit box.
        // Called on a worker; stop waiting if focus moves elsewhere.
        for delay in [0, 80, 150, 300, 500] {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            if unsafe { GetForegroundWindow() }.0 as isize != raw {
                return None;
            }
            if let Some(result) = Self::ready(raw) {
                if result.folder.is_some() || delay >= 150 {
                    return (unsafe { GetForegroundWindow() }.0 as isize == raw).then_some(result);
                }
            }
        }
        None
    }

    fn ready(raw: isize) -> Option<Self> {
        let h = HWND(raw as _);
        // SAFETY: inspect standard children only, fail closed for absent controls.
        unsafe {
            if h.0.is_null() || class(h) != "#32770" {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&raw mut pid));
            if pid == 0 || pid == std::process::id() {
                return None;
            }
            let button = GetDlgItem(Some(h), 1).ok()?;
            if class(button) != "Button" || !is_open(&caption(button)) {
                return None;
            }
            let outer = GetDlgItem(Some(h), 1148).ok()?;
            if class(outer) != "ComboBoxEx32" {
                return None;
            }
            let combo = FindWindowExW(Some(outer), None, w!("ComboBox"), None).ok()?;
            let edit = FindWindowExW(Some(combo), None, w!("Edit"), None).ok()?;
            if !IsWindowVisible(outer).as_bool() {
                return None;
            }
            let mut title = [0; 260];
            let n = GetWindowTextW(h, &mut title);
            let title = String::from_utf16_lossy(&title[..n.max(0) as usize]);
            let folder = FindWindowExW(Some(h), None, w!("WorkerW"), None)
                .ok()
                .and_then(|worker| {
                    FindWindowExW(Some(worker), None, w!("ReBarWindow32"), None).ok()
                })
                .and_then(|bar| FindWindowExW(Some(bar), None, w!("Address Band Root"), None).ok())
                .and_then(|addr| {
                    FindWindowExW(Some(addr), None, w!("msctls_progress32"), None).ok()
                })
                .and_then(|progress| {
                    // Windows 11 hosts the address under Breadcrumb Parent.
                    // The adjacent toolbar carries only the "Address bar" label.
                    let parent = FindWindowExW(Some(progress), None, w!("Breadcrumb Parent"), None)
                        .unwrap_or(progress);
                    FindWindowExW(Some(parent), None, w!("ToolbarWindow32"), None).ok()
                })
                .and_then(|toolbar| {
                    caption(toolbar)
                        .split_once(": ")
                        .map(|(_, path)| PathBuf::from(path))
                })
                .filter(|p| p.is_absolute());
            Some(Self {
                window: raw,
                pid,
                edit: edit.0 as isize,
                button: button.0 as isize,
                folder,
                title,
            })
        }
    }
    /// Check that the original owner and child controls still exist.
    pub fn valid(&self) -> bool {
        let h = HWND(self.window as _);
        let mut pid = 0;
        // SAFETY: recheck the original process and child handles on every handoff.
        unsafe {
            GetWindowThreadProcessId(h, Some(&raw mut pid)) != 0
                && pid == self.pid
                && IsWindowVisible(h).as_bool()
                && IsChild(h, HWND(self.edit as _)).as_bool()
                && GetDlgItem(Some(h), 1).is_ok_and(|b| b.0 as isize == self.button)
        }
    }
    /// Compare dialog instances, including their edit controls.
    pub fn same(&self, other: &Self) -> bool {
        self.window == other.window && self.edit == other.edit && self.pid == other.pid
    }
    /// Return to the native picker.
    pub fn focus(&self) {
        if self.valid() {
            // SAFETY: no activation of a reused window.
            unsafe {
                let _ = SetForegroundWindow(HWND(self.window as _));
            }
        }
    }
    /// Hand an explicitly chosen path to the native picker.
    pub fn choose(&self, path: &Path) -> bool {
        use std::os::windows::ffi::OsStrExt;
        if !path.is_absolute() || !self.valid() || !is_open(&caption(HWND(self.button as _))) {
            return false;
        }
        let mut text: Vec<u16> = path.as_os_str().encode_wide().collect();
        if text.contains(&0) {
            return false;
        }
        text.push(0);
        let mut accepted = 0;
        // SAFETY: WM_SETTEXT copies UTF-16 synchronously. Click the original
        // Open button only if that edit accepted the full path.
        unsafe {
            if SendMessageTimeoutW(
                HWND(self.edit as _),
                WM_SETTEXT,
                WPARAM(0),
                LPARAM(text.as_ptr() as isize),
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                300,
                Some(&raw mut accepted),
            )
            .0 == 0
                || accepted == 0
                || !self.valid()
            {
                return false;
            }
            if caption(HWND(self.edit as _)) != path.to_string_lossy() {
                return false;
            }
            self.focus();
            PostMessageW(Some(HWND(self.button as _)), BM_CLICK, WPARAM(0), LPARAM(0)).is_ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "opens a temporary Windows file dialog"]
    fn native_round_trip() {
        use std::{
            os::windows::process::CommandExt,
            process::Command,
            time::{Duration, Instant},
        };
        let path =
            std::env::temp_dir().join(format!("SwiftFolder тест {}.txt", std::process::id()));
        std::fs::write(&path, b"test").unwrap();
        // The fixture is identified by its child PID even on background CI desktops.
        let mut child = Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .env("SWIFT_TEST_FILE", &path)
            .args([
                "-NoProfile",
                "-STA",
                "-Command",
                r#"
            Add-Type -AssemblyName System.Windows.Forms
            $d=[System.Windows.Forms.OpenFileDialog]::new()
            $d.Title='SwiftFolder bridge test'
            $d.InitialDirectory=[IO.Path]::GetDirectoryName($env:SWIFT_TEST_FILE)
            if($d.ShowDialog() -eq 'OK' -and $d.FileName -eq $env:SWIFT_TEST_FILE){exit 0}
            exit 1"#,
            ])
            .spawn()
            .unwrap();
        let start = Instant::now();

        let mut sent = false;
        let mut folder_ok = false;
        let mut success = false;
        while start.elapsed() < Duration::from_secs(10) {
            if let Some(status) = child.try_wait().unwrap() {
                success = status.success();
                break;
            }
            if !sent
                && let Ok(h) = unsafe { FindWindowW(w!("#32770"), w!("SwiftFolder bridge test")) }
            {
                let mut pid = 0;
                unsafe {
                    GetWindowThreadProcessId(h, Some(&raw mut pid));
                }
                if pid == child.id()
                    && let Some(dialog) = Dialog::ready(h.0 as isize)
                    && dialog.pid == pid
                    && dialog.title == "SwiftFolder bridge test"
                    && dialog.folder.is_some()
                {
                    folder_ok = dialog.folder.as_deref() == path.parent();
                    sent = dialog.choose(&path);
                }
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_file(path);
        assert!(
            sent && success && folder_ok,
            "native handoff sent={sent}, accepted={success} folder={folder_ok}"
        );
    }

    #[test]
    fn does_not_submit_save_or_confirmation_dialogs() {
        assert!(is_open("&Открыть"));
        assert!(is_open("&Open"));
        for label in ["Save", "Сохранить", "ОК", "Да", "Выполнить"] {
            assert!(!is_open(label));
        }
    }
}
