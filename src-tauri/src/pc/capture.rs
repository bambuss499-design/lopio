//! Screen capture: per-monitor screenshots as PNG data URLs, in physical
//! pixels (the process runs per-monitor DPI aware, so clicks land where the
//! picture shows).

use base64::Engine;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteObject, EnumDisplayMonitors,
    GetDC, GetDIBits, GetMonitorInfo, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ, HDC, HMONITOR, MONITORINFO, MONITORENUMPROC,
    MONITORINFOF_PRIMARY, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN};

#[derive(Clone, Debug)]
pub struct MonitorInfo {
    pub index: u32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub primary: bool,
}

pub fn monitors() -> Vec<MonitorInfo> {
    let mut out: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let ctx: *mut Vec<MonitorInfo> = &mut out;
        let cb: MONITORENUMPROC = Some(
            unsafe extern "system" fn(
                hmon: HMONITOR,
                _hdc: HDC,
                _rect: *mut RECT,
                data: LPARAM,
            ) -> BOOL {
                let list = &mut *(data.0 as *mut Vec<MonitorInfo>);
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    rcMonitor: RECT::default(),
                    rcWork: RECT::default(),
                    dwFlags: 0,
                };
                if GetMonitorInfo(hmon, &mut info).as_bool() {
                    let r = info.rcMonitor;
                    list.push(MonitorInfo {
                        index: list.len() as u32,
                        x: r.left,
                        y: r.top,
                        width: r.right - r.left,
                        height: r.bottom - r.top,
                        primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
                    });
                }
                BOOL(1)
            },
        );
        EnumDisplayMonitors(HDC::default(), None, cb, LPARAM(ctx as isize));
    }
    out
}

/// Monitor index the cursor is currently on (0 if enumeration failed).
pub fn cursor_monitor_index() -> u32 {
    let mut pt = POINT::default();
    let list = monitors();
    unsafe {
        if GetCursorPos(&mut pt).is_ok() {
            for m in &list {
                if pt.x >= m.x && pt.x < m.x + m.width && pt.y >= m.y && pt.y < m.y + m.height {
                    return m.index;
                }
            }
        }
    }
    0
}

fn monitor_rect(index: Option<u32>) -> Result<MonitorInfo, String> {
    let list = monitors();
    if list.is_empty() {
        return Err("No monitors found".into());
    }
    match index {
        Some(i) => list
            .into_iter()
            .find(|m| m.index == i)
            .ok_or_else(|| format!("Monitor {i} not found")),
        None => Ok(list
            .into_iter()
            .find(|m| m.primary)
            .unwrap_or_else(|| list.into_iter().next().unwrap())),
    }
}

pub struct Capture {
    pub width: u32,
    pub height: u32,
    /// RGBA8
    pub rgba: Vec<u8>,
}

pub fn capture(index: Option<u32>) -> Result<Capture, String> {
    let mon = monitor_rect(index)?;
    let (w, h) = (mon.width as i32, mon.height as i32);
    if w <= 0 || h <= 0 {
        return Err("Invalid monitor size".into());
    }
    unsafe {
        let screen = GetDC(HWND::default());
        if screen.is_invalid() {
            return Err("GetDC failed".into());
        }
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        if mem.is_invalid() || bmp.is_invalid() {
            let _ = ReleaseDC(HWND::default(), screen);
            return Err("Could not create capture bitmap".into());
        }
        let old = SelectObject(mem, HGDIOBJ(bmp.0));
        let ok = BitBlt(mem, 0, 0, w, h, screen, mon.x, mon.y, SRCCOPY);

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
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
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        GetDIBits(
            mem,
            bmp,
            0,
            h as u32,
            Some(bgra.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteObject(HGDIOBJ(mem.0));
        let _ = ReleaseDC(HWND::default(), screen);
        if !ok.as_bool() {
            return Err("BitBlt failed".into());
        }

        // BGRA → RGBA
        let mut rgba = vec![0u8; bgra.len()];
        for (i, px) in bgra.chunks_exact(4).enumerate() {
            let o = i * 4;
            rgba[o] = px[2];
            rgba[o + 1] = px[1];
            rgba[o + 2] = px[0];
            rgba[o + 3] = 255;
        }
        Ok(Capture { width: w as u32, height: h as u32, rgba })
    }
}

pub fn to_png(c: &Capture) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let mut enc = png::Encoder::new(&mut buf, c.width, c.height);
    enc.set_color(png::ColorType::Rgba8);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&c.rgba).map_err(|e| e.to_string())?;
    Ok(buf)
}

/// Screenshot as a data URL ready for a vision model.
pub fn screenshot_data_url(index: Option<u32>) -> Result<(String, MonitorInfo), String> {
    let mon = monitor_rect(index)?;
    let cap = capture(Some(mon.index))?;
    let png = to_png(&cap)?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(png);
    Ok((format!("data:image/png;base64,{b64}"), mon))
}

/// Virtual-desktop bounds (all monitors) — used by the control glow.
pub fn virtual_screen() -> (i32, i32, i32, i32) {
    unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}
