//! Launch apps, open URLs, switch windows, run shell commands.

use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VK_MENU,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextW, IsWindowVisible, SetForegroundWindow,
    SW_SHOWNORMAL,
};

/// Open a URL in the default browser (ShellExecute — no shell injection).
pub fn open_url(url: &str) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("only http(s) URLs are accepted".into());
    }
    unsafe {
        let wide: Vec<u16> = std::ffi::OsStr::new(url)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let verb: Vec<u16> = std::ffi::OsStr::new("open")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let result = ShellExecuteW(
            HWND::default(),
            PCWSTR(verb.as_ptr()),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (result.0 as isize) <= 32 {
            return Err(format!("Windows could not open {url}"));
        }
    }
    Ok(())
}

fn resolve(name: &str) -> Option<PathBuf> {
    let lower = name.to_lowercase();

    // Friendly aliases the model will reach for.
    let alias: &[&str] = match lower.as_str() {
        "paint" | "mspaint" => &["mspaint.exe"],
        "obs" | "obs studio" => &["obs64.exe", "obs.exe"],
        "notepad" => &["notepad.exe"],
        "explorer" | "files" | "file explorer" => &["explorer.exe"],
        "cmd" | "command prompt" | "terminal" => &["cmd.exe"],
        "powershell" => &["powershell.exe"],
        "calc" | "calculator" => &["calc.exe"],
        "task manager" => &["taskmgr.exe"],
        "settings" => &["SystemSettings.exe"],
        "snipping tool" | "snip" => &["SnippingTool.exe"],
        _ => &[],
    };

    let mut candidates: Vec<String> = Vec::new();
    for a in alias {
        candidates.push(a.to_string());
    }
    if lower.ends_with(".exe") || lower.contains('\\') || lower.contains('/') {
        candidates.push(name.to_string());
    } else {
        candidates.push(format!("{name}.exe"));
        candidates.push(format!("{}.exe", lower.replace(' ', "-")));
        candidates.push(format!("{}.exe", lower.replace(' ', "")));
    }

    // PATH search.
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            for c in &candidates {
                let p = dir.join(c);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }

    // Common install locations.
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Ok(v) = std::env::var(var) {
            roots.push(PathBuf::from(v));
        }
    }
    roots.push(PathBuf::from(r"C:\Windows\System32"));
    for root in &roots {
        for sub in ["", r"Microsoft\Windows\CurrentVersion\App Paths"] {
            for c in &candidates {
                let p = if sub.is_empty() {
                    root.join(c)
                } else {
                    root.join(sub).join(c)
                };
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Launch an application. Returns what actually launched, or an honest error.
pub fn open_app(name: &str) -> Result<String, String> {
    let lower = name.to_lowercase();
    if matches!(
        lower.as_str(),
        "browser" | "web browser" | "default browser" | "internet"
    ) {
        open_url("https://www.google.com")?;
        return Ok("Opened the default browser".into());
    }

    let path = resolve(name).ok_or_else(|| {
        format!(
            "Couldn't find “{name}” — it may not be installed (checked PATH and common folders)"
        )
    })?;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let verb: Vec<u16> = std::ffi::OsStr::new("open")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let result = ShellExecuteW(
            HWND::default(),
            PCWSTR(verb.as_ptr()),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (result.0 as isize) <= 32 {
            return Err(format!("Windows refused to launch {}", path.display()));
        }
    }
    Ok(format!("Launched {}", path.display()))
}

fn title_of(hwnd: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

/// Bring the first visible window whose title contains `title` to the front.
pub fn switch_window(title: &str) -> Result<String, String> {
    let needle = title.to_lowercase();
    let mut found: Vec<HWND> = Vec::new();
    unsafe {
        let ctx: *mut Vec<HWND> = &mut found;
        let cb = Some(
            unsafe extern "system" fn(hwnd: HWND, data: LPARAM) -> BOOL {
                if !IsWindowVisible(hwnd).as_bool() {
                    return BOOL(1);
                }
                let list = &mut *(data.0 as *mut Vec<HWND>);
                let t = {
                    let mut buf = [0u16; 512];
                    let n = GetWindowTextW(hwnd, &mut buf);
                    String::from_utf16_lossy(&buf[..n as usize])
                };
                if !t.trim().is_empty() {
                    list.push(hwnd);
                }
                BOOL(1)
            },
        );
        EnumWindows(cb, LPARAM(ctx as isize));
    }

    for hwnd in &found {
        let t = title_of(*hwnd).to_lowercase();
        if t.contains(&needle) {
            unsafe {
                let ok = SetForegroundWindow(*hwnd).as_bool();
                if !ok {
                    // The usual trick: press ALT so Windows allows focus.
                    let alt_down = INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: VK_MENU.0,
                                wScan: 0,
                                dwFlags: KEYBD_EVENT_FLAGS(0),
                                time: 0,
                                dwExtraInfo: 0,
                            },
                        },
                    };
                    let alt_up = INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: VK_MENU.0,
                                wScan: 0,
                                dwFlags: KEYEVENTF_KEYUP,
                                time: 0,
                                dwExtraInfo: 0,
                            },
                        },
                    };
                    SendInput(&[alt_down], std::mem::size_of::<INPUT>() as i32);
                    SetForegroundWindow(*hwnd);
                    SendInput(&[alt_up], std::mem::size_of::<INPUT>() as i32);
                }
            }
            return Ok(format!("Switched to window “{title_of(*hwnd)}”"));
        }
    }
    Err(format!("No visible window matches “{title}”"))
}

/// The title of the window that currently has focus (for confirmations).
pub fn foreground_title() -> String {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            String::new()
        } else {
            title_of(hwnd)
        }
    }
}

/// Run a shell command (Standard level blocks this — see permissions).
pub fn run_shell(command: &str) -> Result<String, String> {
    use std::process::Command;
    let mut child = Command::new("cmd")
        .args(["/C", command])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not run command: {e}"))?;

    // Give it up to 10 seconds, then kill.
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let out = child
                    .wait_with_output()
                    .map_err(|e| e.to_string())?;
                let mut text = String::from_utf8_lossy(&out.stdout).to_string();
                text.push_str(&String::from_utf8_lossy(&out.stderr));
                let text = text.trim().to_string();
                let snippet: String = text.chars().take(4000).collect();
                return if status.success() {
                    Ok(if snippet.is_empty() {
                        "Command finished with no output".into()
                    } else {
                        snippet
                    })
                } else {
                    Err(format!(
                        "Command failed ({}): {snippet}",
                        status.code().map(|c| c.to_string()).unwrap_or_else(|| "?".into())
                    ))
                };
            }
            Ok(None) => {
                if start.elapsed() > std::time::Duration::from_secs(10) {
                    let _ = child.kill();
                    return Err("Command timed out after 10s".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}
