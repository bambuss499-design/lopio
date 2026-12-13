//! The control UI: a click-through soft blue glow around all screen edges
//! while Lopio is controlling the PC, and the custom AI cursor — an arrow
//! with the assistant's name tag that glides in smooth curves, pulses on
//! click, and shows exactly where it is pointing. Windows has one real
//! pointer; these are drawn over it (the system cursor is hidden while the
//! AI cursor is up).

use crate::pc::capture::virtual_screen;
use crate::store::LopioState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Manager};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteObject, DrawTextW, SelectObject, SetBkMode,
    SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, COLORREF as _, DIB_RGB_COLORS, HBITMAP,
    HFONT, HGDIOBJ, HDC, TRANSPARENT,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, LoadCursorW, PeekMessageW, RegisterClassExW,
    ShowWindow, UpdateLayeredWindow, MSG, PWCHAR, SW_HIDE, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE,
    WINDOW_STYLE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};

use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, ULW_ALPHA};

// ---------------------------------------------------------------------------
// Shared globals
// ---------------------------------------------------------------------------

static GLOW_TX: OnceLock<Mutex<Option<Sender<UiCmd>>>> = OnceLock::new();
static CURSOR_TX: OnceLock<Mutex<Option<Sender<UiCmd>>>> = OnceLock::new();
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub enum UiCmd {
    Show(String), // name for the cursor tag
    Hide,
    Pulse,
}

fn send_cmd(slot: &OnceLock<Mutex<Option<Sender<UiCmd>>>>, cmd: UiCmd) {
    if let Some(tx) = slot.get().and_then(|m| m.lock().ok()).and_then(|g| g.clone()) {
        let _ = tx.send(cmd);
    }
}

/// Show glow + AI cursor (called when a PC-control tool runs).
pub fn show_all(app: &AppHandle) {
    let name = app
        .state::<LopioState>()
        .config
        .lock()
        .unwrap()
        .name
        .clone();
    ACTIVE.store(true, Ordering::SeqCst);
    send_cmd(&GLOW_TX, UiCmd::Show(String::new()));
    send_cmd(&CURSOR_TX, UiCmd::Show(name));
}

/// Pulse the cursor ring (call after a successful click).
pub fn pulse() {
    if ACTIVE.load(Ordering::SeqCst) {
        send_cmd(&CURSOR_TX, UiCmd::Pulse);
    }
}

/// Hide everything (end of turn, stop, or idle).
pub fn hide_all() {
    if ACTIVE.swap(false, Ordering::SeqCst) {
        send_cmd(&GLOW_TX, UiCmd::Hide);
        send_cmd(&CURSOR_TX, UiCmd::Hide);
    }
}

/// Start both background threads (called once during setup).
pub fn start() {
    start_glow();
    start_cursor();
}

// ---------------------------------------------------------------------------
// Window plumbing
// ---------------------------------------------------------------------------

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn register_class(name: &str) {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: Default::default(),
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: GetModuleHandleW(PCWSTR::null()).unwrap_or_default(),
            hIcon: Default::default(),
            hIconSm: Default::default(),
            hCursor: LoadCursorW(None, windows::Win32::UI::WindowsAndMessaging::IDC_ARROW),
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR(wide.as_ptr()),
        };
        let _ = RegisterClassExW(&wc);
    }
}

fn create_layered_window(class: &str, w: i32, h: i32) -> Result<HWND, String> {
    let cname: Vec<u16> = class.encode_utf16().chain(std::iter::once(0)).collect();
    let title: Vec<u16> = std::iter::once(0).collect();
    unsafe {
        CreateWindowExW(
            WS_EX_LAYERED
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | WS_EX_TRANSPARENT,
            PCWSTR(cname.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            0,
            0,
            w,
            h,
            None,
            None,
            GetModuleHandleW(PCWSTR::null()).unwrap_or_default(),
            None,
        )
        .map_err(|e| e.to_string())
    }
}

struct Dib {
    mem: HDC,
    bmp: HBITMAP,
    pub bits: *mut u8,
    pub len: usize,
    w: i32,
    h: i32,
}

impl Dib {
    fn new(w: i32, h: i32) -> Option<Dib> {
        unsafe {
            let screen = windows::Win32::Graphics::Gdi::GetDC(HWND::default());
            let mem = CreateCompatibleDC(screen);
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [Default::default()],
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(
                mem,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                windows::Win32::Foundation::HANDLE::default(),
                0,
            )
            .ok()?;
            windows::Win32::Graphics::Gdi::ReleaseDC(HWND::default(), screen);
            if bits.is_null() {
                return None;
            }
            Some(Dib {
                mem,
                bmp,
                bits: bits as *mut u8,
                len: (w * h * 4) as usize,
                w,
                h,
            })
        }
    }

    /// Zero the buffer and select it into its DC for GDI drawing.
    unsafe fn begin(&self) {
        std::ptr::write_bytes(self.bits, 0, self.len);
        let _ = SelectObject(self.mem, HGDIOBJ(self.bmp.0));
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(self.bmp.0));
            let _ = DeleteObject(HGDIOBJ(self.mem.0));
        }
    }
}

unsafe fn ulw(hwnd: HWND, dib: &Dib, x: i32, y: i32) {
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA,
    };
    let pos = POINT { x, y };
    let size = SIZE { cx: dib.w, cy: dib.h };
    let src = POINT { x: 0, y: 0 };
    let _ = UpdateLayeredWindow(
        hwnd,
        None,
        Some(&pos),
        Some(&size),
        dib.mem,
        Some(&src),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );
}

// ---------------------------------------------------------------------------
// Glow: soft blue band around every screen edge + brighter corners
// ---------------------------------------------------------------------------

fn build_glow(dib: &Dib) {
    let (vx, vy, vw, vh) = virtual_screen();
    let _ = (vx, vy);
    let band = 44.0f32;
    unsafe {
        dib.begin();
        let bits = std::slice::from_raw_parts_mut(dib.bits, dib.len);
        for y in 0..dib.h {
            for x in 0..dib.w {
                let d = (x.min(vw - 1 - x).min(y.min(vh - 1 - y))) as f32;
                let mut a = if d < band {
                    let t = 1.0 - d / band;
                    (t * t * 150.0) as u32
                } else {
                    0
                };
                // Corners glow a little warmer.
                let cx = if x < vw / 2 { x } else { vw - 1 - x };
                let cy = if y < vh / 2 { y } else { vh - 1 - y };
                let cd = ((cx * cx + cy * cy) as f32).sqrt();
                if cd < band * 2.2 {
                    let t = 1.0 - cd / (band * 2.2);
                    a = (a + (t * t * 90.0) as u32).min(220);
                }
                if a > 0 {
                    // #3B82F6 premultiplied
                    let r = (59 * a) / 255;
                    let g = (130 * a) / 255;
                    let b = (246 * a) / 255;
                    let i = ((y * dib.w + x) * 4) as usize;
                    bits[i] = b as u8;
                    bits[i + 1] = g as u8;
                    bits[i + 2] = r as u8;
                    bits[i + 3] = a as u8;
                }
            }
        }
    }
}

fn start_glow() {
    let (tx, rx) = mpsc::channel::<UiCmd>();
    if let Ok(mut slot) = GLOW_TX.lock() {
        *slot = Some(tx);
    }
    std::thread::spawn(move || glow_thread(rx));
}

fn glow_thread(rx: Receiver<UiCmd>) {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    register_class("LopioGlow");
    let (vx, vy, vw, vh) = virtual_screen();
    let hwnd = match create_layered_window("LopioGlow", vw, vh) {
        Ok(h) => h,
        Err(_) => return,
    };
    let Some(dib) = Dib::new(vw, vh) else { return };
    build_glow(&dib);
    unsafe {
        ulw(hwnd, &dib, vx, vy);
    }
    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                UiCmd::Show(_) | UiCmd::Pulse => unsafe {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                },
                UiCmd::Hide => unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                },
            }
        }
        pump();
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}

fn pump() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, windows::Win32::UI::WindowsAndMessaging::PM_REMOVE).as_bool() {
            let _ = DefWindowProcW(msg.hwnd, msg.message, msg.wParam, msg.lParam);
        }
    }
}

// ---------------------------------------------------------------------------
// AI cursor: arrow + name tag + click pulse, gliding toward the real pointer
// ---------------------------------------------------------------------------

const CURSOR_W: i32 = 260;
const CURSOR_H: i32 = 96;

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((b as u32) << 16 | (g as u32) << 8 | r as u32)
}

/// Draw arrow + tag into the DIB (transparent background preserved).
unsafe fn draw_cursor_base(dib: &Dib, name: &str) {
    dib.begin();
    let bits = std::slice::from_raw_parts_mut(dib.bits, dib.len);
    let put = |bits: &mut [u8], x: i32, y: i32, r: u8, g: u8, b: u8, a: u8| {
        if x < 0 || y < 0 || x >= CURSOR_W || y >= CURSOR_H {
            return;
        }
        let i = ((y * CURSOR_W + x) * 4) as usize;
        // premultiplied
        bits[i] = ((b as u32 * a as u32) / 255) as u8;
        bits[i + 1] = ((g as u32 * a as u32) / 255) as u8;
        bits[i + 2] = ((r as u32 * a as u32) / 255) as u8;
        bits[i + 3] = a;
    };

    // Arrow polygon (classic pointer), scaled up slightly.
    let pts: [(f32, f32); 7] = [
        (2.0, 2.0),
        (2.0, 24.0),
        (7.5, 18.5),
        (11.5, 27.0),
        (15.5, 25.2),
        (11.5, 17.0),
        (19.0, 17.0),
    ];
    // Filled scanline polygon.
    let min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min) as i32;
    let max_y = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max) as i32;
    for y in min_y..=max_y {
        let fy = y as f32 + 0.5;
        let mut xs: Vec<f32> = Vec::new();
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            if (a.1 <= fy && b.1 > fy) || (b.1 <= fy && a.1 > fy) {
                let t = (fy - a.1) / (b.1 - a.1);
                xs.push(a.0 + t * (b.0 - a.0));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for pair in xs.chunks_exact(2) {
            for x in (pair[0] as i32)..(pair[1] as i32) {
                put(bits, x, y, 255, 255, 255, 255);
            }
        }
    }
    // Dark outline: draw the polygon offset slightly in each direction first
    // (cheap approximation: edge pixels darkened).
    for y in min_y..=max_y {
        for x in 1..(20 as i32) {
            let i = ((y * CURSOR_W + x) * 4) as usize;
            if i + 3 < bits.len() && bits[i + 3] == 255 {
                // if white pixel adjacent to transparent → outline it dark
                let above = i >= CURSOR_W as usize * 4;
                if !above || bits[i - CURSOR_W as usize * 4 + 3] == 0 {
                    bits[i] = 10;
                    bits[i + 1] = 17;
                    bits[i + 2] = 40;
                }
            }
        }
    }

    // Name tag to the right of the arrow.
    let tag_x = 24;
    let tag_y = 30;
    let text: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let text_len = text.len().saturating_sub(1) as i32;
    let mut rect = RECT {
        left: tag_x + 10,
        top: tag_y + 5,
        right: tag_x + 10 + (name.chars().count() as i32) * 8 + 24,
        bottom: tag_y + 29,
    };

    let mem = dib.mem;
    // Rounded-rect background: manual fill with alpha.
    for y in tag_y..tag_y + 34 {
        for x in tag_x..rect.right + 6 {
            let in_x = x >= tag_x && x <= rect.right + 4;
            let in_y = y >= tag_y && y <= tag_y + 33;
            if in_x && in_y {
                let i = ((y * CURSOR_W + x) * 4) as usize;
                if i + 3 < bits.len() {
                    let a = 215u32;
                    bits[i] = ((14u32 * a) / 255) as u8;
                    bits[i + 1] = ((21u32 * a) / 255) as u8;
                    bits[i + 2] = ((48u32 * a) / 255) as u8;
                    bits[i + 3] = a as u8;
                }
            }
        }
    }
    let _ = in_x_unused();

    // GDI text on top (writes opaque color, alpha stays 0 → fix below).
    let font = create_tag_font();
    let old_font = SelectObject(mem, HGDIOBJ(font.0));
    SetBkMode(mem, TRANSPARENT);
    SetTextColor(mem, rgb(230, 236, 255));
    DrawTextW(mem, &mut { text.clone() }, &mut rect, DT_LEFT_FLAG | DT_VCENTER_FLAG | DT_SINGLELINE_FLAG);
    SelectObject(mem, old_font);
    let _ = windows::Win32::Graphics::Gdi::DeleteObject(HGDIOBJ(font.0));

    // Fix alpha where GDI painted text (color present, alpha 0).
    let bits = std::slice::from_raw_parts_mut(dib.bits, dib.len);
    for y in tag_y..tag_y + 34 {
        for x in tag_x..rect.right + 6 {
            let i = ((y * CURSOR_W + x) * 4) as usize;
            if i + 3 < bits.len() && bits[i + 3] == 0 {
                if bits[i] != 0 || bits[i + 1] != 0 || bits[i + 2] != 0 {
                    bits[i + 3] = 255;
                }
            }
        }
    }
}

fn in_x_unused() {}

use windows::Win32::Graphics::Gdi::DT_SINGLELINE as DT_SINGLELINE_FLAG;
use windows::Win32::Graphics::Gdi::DT_VCENTER as DT_VCENTER_FLAG;
use windows::Win32::Graphics::Gdi::DT_LEFT as DT_LEFT_FLAG;

fn create_tag_font() -> HFONT {
    unsafe {
        let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
        windows::Win32::Graphics::Gdi::CreateFontW(
            -14, // 14px cell height
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,  // DEFAULT_CHARSET
            0,
            0,
            5,  // CLEARTYPE_QUALITY
            0,
            PCWSTR(face.as_ptr()),
        )
    }
}

fn start_cursor() {
    let (tx, rx) = mpsc::channel::<UiCmd>();
    if let Ok(mut slot) = CURSOR_TX.lock() {
        *slot = Some(tx);
    }
    std::thread::spawn(move || cursor_thread(rx));
}

fn cursor_thread(rx: Receiver<UiCmd>) {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    register_class("LopioCursor");
    let hwnd = match create_layered_window("LopioCursor", CURSOR_W, CURSOR_H) {
        Ok(h) => h,
        Err(_) => return,
    };
    let Some(dib) = Dib::new(CURSOR_W, CURSOR_H) else { return };

    let mut visible = false;
    let mut name = String::from("Lopio");
    let mut base: Vec<u8> = vec![0; dib.len];
    let mut pos = (0.0f64, 0.0f64);
    let mut initialized = false;
    let mut pulse_at: Option<std::time::Instant> = None;
    let mut system_cursor_hidden = false;

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                UiCmd::Show(n) => {
                    name = n;
                    unsafe { draw_cursor_base(&dib, &name) };
                    base = unsafe { std::slice::from_raw_parts(dib.bits, dib.len) }.to_vec();
                    visible = true;
                    initialized = false;
                    if !system_cursor_hidden {
                        unsafe {
                            while windows::Win32::UI::WindowsAndMessaging::ShowCursor(0) >= 0 {}
                        }
                        system_cursor_hidden = true;
                    }
                }
                UiCmd::Hide => {
                    visible = false;
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                    if system_cursor_hidden {
                        unsafe {
                            while windows::Win32::UI::WindowsAndMessaging::ShowCursor(1) < 0 {}
                        }
                        system_cursor_hidden = false;
                    }
                }
                UiCmd::Pulse => pulse_at = Some(std::time::Instant::now()),
            }
        }

        if visible {
            let mut pt = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            let target = (pt.x as f64, pt.y as f64);
            if !initialized {
                pos = target;
                initialized = true;
            } else {
                pos.0 += (target.0 - pos.0) * 0.35;
                pos.1 += (target.1 - pos.1) * 0.35;
            }

            // Compose: base + pulse ring.
            unsafe {
                std::ptr::copy_nonoverlapping(base.as_ptr(), dib.bits, dib.len);
                if let Some(at) = pulse_at {
                    let elapsed = at.elapsed().as_secs_f64();
                    if elapsed > 0.35 {
                        pulse_at = None;
                    } else {
                        let t = elapsed / 0.35;
                        let radius = 8.0 + t * 26.0;
                        let alpha = ((1.0 - t) * 210.0) as u32;
                        let bits = std::slice::from_raw_parts_mut(dib.bits, dib.len);
                        let cx = 6.0f32;
                        let cy = 6.0f32;
                        let r0 = radius as i32;
                        for dy in -r0..=r0 {
                            for dx in -r0..=r0 {
                                let dist = ((dx * dx + dy * dy) as f32).sqrt();
                                if (dist - radius).abs() < 2.5 {
                                    let x = cx as i32 + dx;
                                    let y = cy as i32 + dy;
                                    if x >= 0 && y >= 0 && x < CURSOR_W && y < CURSOR_H {
                                        let i = ((y * CURSOR_W + x) * 4) as usize;
                                        let a = alpha.min(255);
                                        bits[i] = ((59 * a) / 255) as u8;
                                        bits[i + 1] = ((130 * a) / 255) as u8;
                                        bits[i + 2] = ((246 * a) / 255) as u8;
                                        bits[i + 3] = a as u8;
                                    }
                                }
                            }
                        }
                    }
                }
                ulw(
                    hwnd,
                    &dib,
                    pos.0.round() as i32 - 2,
                    pos.1.round() as i32 - 2,
                );
            }
        }

        pump();
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}
