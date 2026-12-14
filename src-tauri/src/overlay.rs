//! The corner overlay: small, transparent, frameless, always-on-top window
//! with a remembered position and an optional "hide from stream / screen
//! capture" flag (Windows WDA_EXCLUDEFROMCAPTURE).

use crate::store::LopioState;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{App, AppHandle, Manager, WebviewWindow, WebviewWindowBuilder};

pub const OVERLAY_W: f64 = 360.0;
pub const OVERLAY_H: f64 = 240.0;
const MARGIN: f64 = 16.0;

/// Generation counter so a drag only writes the position once it settles.
static MOVE_GEN: AtomicU64 = AtomicU64::new(0);
static LAST_SAVE: Mutex<u64> = Mutex::new(0);

fn save_position(app: &AppHandle, x: i32, y: i32) {
    MOVE_GEN.fetch_add(1, Ordering::SeqCst);
    let my_gen = MOVE_GEN.load(Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
        if MOVE_GEN.load(Ordering::SeqCst) != my_gen {
            return; // a newer move is coming
        }
        let state = app.state::<LopioState>();
        {
            let mut cfg = state.config.lock().unwrap();
            cfg.overlay.x = Some(x);
            cfg.overlay.y = Some(y);
            let _ = state.save_config(&cfg);
        }
        let mut last = LAST_SAVE.lock().unwrap();
        *last = my_gen;
    });
}

/// Create the overlay window (hidden unless configured visible).
pub fn create(app: &mut App) -> tauri::Result<()> {
    let state = app.state::<LopioState>();
    let cfg = state.config.lock().unwrap().clone();

    // Position: remembered physical coordinates, else bottom-right corner.
    let (px, py) = match (cfg.overlay.x, cfg.overlay.y) {
        (Some(x), Some(y)) => (x, y),
        _ => {
            let (w, h) = physical_overlay_size(app);
            let (mw, mh) = primary_physical_size(app);
            (mw - w - MARGIN as i32, mh - h - MARGIN as i32)
        }
    };

    let window = WebviewWindowBuilder::new(
        app,
        "overlay",
        tauri::WebviewUrl::App("overlay.html".into()),
    )
        .title("Lopio")
        .inner_size(OVERLAY_W, OVERLAY_H)
        .min_inner_size(280.0, 180.0)
        .transparent(true)
        .decorations(false)
        .resizable(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false)
        .focused(false)
        .build()?;

    // Remember where the user drags it (physical pixels).
    let handle = app.handle().clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Moved(pos) = event {
            save_position(&handle, pos.x, pos.y);
        }
    });

    // Restore the exact physical position (set_position takes an explicit
    // physical point, avoiding logical/physical ambiguity).
    let _ = window.set_position(tauri::PhysicalPosition::new(px, py));

    if cfg.overlay.visible {
        let _ = window.show();
    }
    if cfg.overlay.hide_from_capture {
        apply_hide_from_capture(&window, true);
    }
    Ok(())
}

fn physical_overlay_size(app: &App) -> (i32, i32) {
    let scale = app
        .primary_monitor()
        .ok()
        .flatten()
        .map(|m| m.scale_factor())
        .unwrap_or(1.0);
    ((OVERLAY_W * scale) as i32, (OVERLAY_H * scale) as i32)
}

fn primary_physical_size(app: &App) -> (i32, i32) {
    match app.primary_monitor().ok().flatten() {
        Some(m) => (m.size().width as i32, m.size().height as i32),
        None => (1920, 1080),
    }
}

fn apply_hide_from_capture(window: &WebviewWindow, hide: bool) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
        };
        if let Ok(hwnd) = window.hwnd() {
            let affinity = if hide { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
            // Re-wrap the handle: tauri's HWND may come from a different
            // `windows` crate version than ours; the raw pointer is the same.
            let raw = HWND(hwnd.0 as _);
            unsafe {
                let _ = SetWindowDisplayAffinity(raw, affinity);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, hide);
    }
}

pub fn set_visible(app: &AppHandle, visible: bool) -> Result<(), String> {
    let state = app.state::<LopioState>();
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.overlay.visible = visible;
        let _ = state.save_config(&cfg);
    }
    let Some(window) = app.get_webview_window("overlay") else {
        return Err("Overlay window is not available".into());
    };
    if visible {
        window.show().map_err(|e| e.to_string())?;
        let _ = window.set_focus();
    } else {
        window.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn set_hide_from_capture(app: &AppHandle, hide: bool) -> Result<(), String> {
    let state = app.state::<LopioState>();
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.overlay.hide_from_capture = hide;
        let _ = state.save_config(&cfg);
    }
    if let Some(window) = app.get_webview_window("overlay") {
        apply_hide_from_capture(&window, hide);
    }
    Ok(())
}

pub fn expand(app: &AppHandle) -> Result<(), String> {
    if let Some(main) = app.get_webview_window("main") {
        main.show().map_err(|e| e.to_string())?;
        let _ = main.unminimize();
        let _ = main.set_focus();
    }
    Ok(())
}
