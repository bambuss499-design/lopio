//! Mouse and keyboard control: smooth glides along curves, clicks, drags,
//! scroll, strokes and text/hotkey input — all interruptible by Esc or by
//! the user grabbing the mouse.

use super::{interrupted, STOPPED_MSG};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
    KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL,
    MOUSEINPUT, MOUSE_EVENT_FLAGS, VIRTUAL_KEY, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

fn send(inputs: &[INPUT]) -> Result<(), String> {
    let n = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if n as usize != inputs.len() {
        return Err("SendInput failed".into());
    }
    Ok(())
}

fn mouse_input(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: data as u32,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn key_input(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

pub fn cursor_pos() -> (i32, i32) {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}

fn esc_down() -> bool {
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000 != 0 }
}

/// Ease-out cubic.
fn ease(t: f64) -> f64 {
    1.0 - (1.0 - t).powi(3)
}

/// Glide from the current position to (x, y) along a gentle curve.
/// `holding` = we are holding the left button during the glide (drag/stroke).
pub async fn glide_to(x: i32, y: i32, holding: bool) -> Result<(), String> {
    let (sx, sy) = cursor_pos();
    if (sx, sy) == (x, y) {
        return Ok(());
    }
    let dx = x as f64 - sx as f64;
    let dy = y as f64 - sy as f64;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    // Control point: midpoint nudged perpendicular for a natural arc.
    let cx = (sx as f64 + x as f64) / 2.0 - dy / len * len * 0.12;
    let cy = (sy as f64 + y as f64) / 2.0 + dx / len * len * 0.12;

    let steps = ((len / 14.0) as u32).clamp(8, 60);
    for i in 1..=steps {
        if interrupted(holding) || esc_down() {
            return Err(STOPPED_MSG.into());
        }
        let t = ease(i as f64 / steps as f64);
        let inv = 1.0 - t;
        let px = inv * inv * sx as f64 + 2.0 * inv * t * cx + t * t * x as f64;
        let py = inv * inv * sy as f64 + 2.0 * inv * t * cy + t * t * y as f64;
        unsafe {
            let _ = SetCursorPos(px.round() as i32, py.round() as i32);
        }
        tokio::time::sleep(std::time::Duration::from_millis(16)).await;
    }
    unsafe {
        let _ = SetCursorPos(x, y);
    }
    Ok(())
}

pub async fn click(x: i32, y: i32, button: &str) -> Result<(), String> {
    glide_to(x, y, false).await?;
    if interrupted(false) {
        return Err(STOPPED_MSG.into());
    }
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    let (down, up) = match button {
        "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
    };
    send(&[mouse_input(down, 0)])?;
    tokio::time::sleep(std::time::Duration::from_millis(45)).await;
    let check = if interrupted(true) {
        Err(STOPPED_MSG.to_string())
    } else {
        Ok(())
    };
    send(&[mouse_input(up, 0)])?;
    check?;
    if button == "double" {
        tokio::time::sleep(std::time::Duration::from_millis(70)).await;
        if interrupted(false) {
            return Err(STOPPED_MSG.into());
        }
        send(&[mouse_input(MOUSEEVENTF_LEFTDOWN, 0)])?;
        tokio::time::sleep(std::time::Duration::from_millis(45)).await;
        let check = if interrupted(true) {
            Err(STOPPED_MSG.to_string())
        } else {
            Ok(())
        };
        send(&[mouse_input(MOUSEEVENTF_LEFTUP, 0)])?;
        check?;
    }
    Ok(())
}

pub async fn drag(x1: i32, y1: i32, x2: i32, y2: i32) -> Result<(), String> {
    glide_to(x1, y1, false).await?;
    if interrupted(false) {
        return Err(STOPPED_MSG.into());
    }
    tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    send(&[mouse_input(MOUSEEVENTF_LEFTDOWN, 0)])?;
    tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    let glide = glide_to(x2, y2, true).await;
    let _ = send(&[mouse_input(MOUSEEVENTF_LEFTUP, 0)]);
    glide
}

pub async fn scroll_at(x: i32, y: i32, notches: i32) -> Result<(), String> {
    glide_to(x, y, false).await?;
    if interrupted(false) {
        return Err(STOPPED_MSG.into());
    }
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    send(&[mouse_input(MOUSEEVENTF_WHEEL, notches * 120)])?;
    Ok(())
}

/// Draw a smooth stroke through the points while holding the button.
pub async fn stroke(points: &[(i32, i32)]) -> Result<(), String> {
    let Some(&first) = points.first() else {
        return Err("No points given".into());
    };
    if points.len() < 2 {
        return Err("A stroke needs at least two points".into());
    }
    glide_to(first.0, first.1, false).await?;
    if interrupted(false) {
        return Err(STOPPED_MSG.into());
    }
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    send(&[mouse_input(MOUSEEVENTF_LEFTDOWN, 0)])?;
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    let mut result = Ok(());
    for &(px, py) in &points[1..] {
        if let Err(e) = glide_to(px, py, true).await {
            result = Err(e);
            break;
        }
    }
    // Always release, even after an interruption.
    let _ = send(&[mouse_input(MOUSEEVENTF_LEFTUP, 0)]);
    result
}

fn vk_for_token(tok: &str) -> Result<u16, String> {
    let t = tok.trim().to_lowercase();
    let mut chars = t.chars();
    let single = chars.next();
    if single.is_some() && chars.next().is_none() {
        let c = single.unwrap();
        if c.is_ascii_lowercase() {
            return Ok(c as u16 - 32); // 'a' → VK_A (0x41)
        }
        if c.is_ascii_digit() {
            return Ok(c as u16); // '0' → 0x30
        }
    }
    Ok(match t.as_str() {
        "ctrl" | "control" => 0x11,
        "shift" => 0x10,
        "alt" | "menu" => 0x12,
        "win" | "meta" | "super" => 0x5B,
        "enter" | "return" => 0x0D,
        "esc" | "escape" => 0x1B,
        "tab" => 0x09,
        "space" => 0x20,
        "backspace" => 0x08,
        "delete" | "del" => 0x2E,
        "up" => 0x26,
        "down" => 0x28,
        "left" => 0x25,
        "right" => 0x27,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" | "page_up" => 0x21,
        "pagedown" | "page_down" => 0x22,
        "insert" | "ins" => 0x2D,
        "printscreen" | "print" => 0x2C,
        "pause" | "break" => 0x13,
        "capslock" => 0x14,
        _ => {
            if let Some(f) = t.strip_prefix('f') {
                if let Ok(n) = f.parse::<u16>() {
                    if (1..=24).contains(&n) {
                        return Ok(0x70 + n - 1);
                    }
                }
            }
            return Err(format!("Unknown key: {tok}"));
        }
    })
}

/// Press a hotkey combo like "ctrl+shift+t" or "alt+tab".
pub fn hotkey(spec: &str) -> Result<(), String> {
    let parts: Vec<&str> = spec
        .split(['+', '-'])
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return Err("Empty hotkey".into());
    }
    let mut vks = Vec::new();
    for p in &parts {
        vks.push(vk_for_token(p)?);
    }
    let mut inputs = Vec::new();
    for vk in &vks {
        inputs.push(key_input(*vk, 0, KEYBD_EVENT_FLAGS(0)));
    }
    for vk in vks.iter().rev() {
        inputs.push(key_input(*vk, 0, KEYEVENTF_KEYUP));
    }
    send(&inputs)
}

/// Type arbitrary text with unicode key events (works in any field).
pub fn type_text(text: &str) -> Result<(), String> {
    for c in text.chars() {
        let mut buf = [0u16; 2];
        let units: &[u16] = c.encode_utf16(&mut buf);
        let mut inputs = Vec::with_capacity(units.len() * 2);
        for &u in units {
            inputs.push(key_input(0, u, KEYEVENTF_UNICODE));
            inputs.push(key_input(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
        send(&inputs)?;
    }
    Ok(())
}
