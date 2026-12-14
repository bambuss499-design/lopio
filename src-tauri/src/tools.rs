//! Tool definitions and execution.
//!
//! Step 4 ships the web tools (xKiro POST /v1/search and /v1/fetch) plus
//! open_url. PC-control tools arrive with the PC-control step; nothing is
//! advertised here before it really exists.

use crate::config::{AppConfig, WebAccess};
use crate::prompt::ModelCaps;
use crate::store::LopioState;
use crate::xkiro;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager};

pub struct ToolOutcome {
    pub result: Value,
    pub label: String,
    pub ok: bool,
    /// Optional screenshot to append to the conversation as an image message.
    pub image: Option<String>,
}

/// Function definitions sent with the request — only for tools that exist.
pub fn tool_defs(_cfg: &AppConfig, caps: &ModelCaps) -> Vec<Value> {
    if !caps.tools {
        return Vec::new();
    }
    let mut defs = vec![
        json!({
            "type": "function",
            "function": {
                "name": "web_search",
                "description": "Search the live web and get titles, URLs and snippets as data. Use whenever the user asks for current information, prices, news or anything you are unsure about. In browser mode it opens the search in the user's browser instead.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "The search query" },
                        "max_results": { "type": "integer", "description": "1-20 results, default 10" }
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "web_fetch",
                "description": "Read up to 10 web pages and get clean markdown text back. Use after web_search when you need the actual page content.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "urls": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "1 to 10 http(s) URLs"
                        }
                    },
                    "required": ["urls"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "open_url",
                "description": "Open a URL in the user's default browser. Use when the user wants to see a page, video or trailer themselves.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "url": { "type": "string", "description": "An http(s) URL" }
                    },
                    "required": ["url"]
                }
            }
        }),
    ];
    defs.push(json!({
        "type": "function",
        "function": {
            "name": "screenshot",
            "description": "Take a screenshot of one monitor and see it yourself. The image is added to the conversation. After acting on the screen, take another screenshot to verify what really happened. monitor is the 0-based index (default: the monitor with the cursor); coordinates elsewhere are absolute screen pixels.",
            "parameters": {
                "type": "object",
                "properties": {
                    "monitor": { "type": "integer", "description": "0-based monitor index" }
                }
            }
        }
    }));
    defs.push(json!({
        "type": "function",
        "function": {
            "name": "read_screen",
            "description": "Read the UI elements currently on screen (control type, name, exact pixel rectangle) via Windows UI Automation — faster and lighter than a screenshot when you only need labels, buttons and fields.",
            "parameters": { "type": "object", "properties": {} }
        }
    }));
    defs.push(json!({
        "type": "function",
        "function": {
            "name": "mouse",
            "description": "Control the mouse. action: move, click, double, right, drag, scroll or stroke. Coordinates are absolute screen pixels. drag uses x,y (start) and x2,y2 (end). stroke takes points: [[x,y], ...] and draws smoothly with the button held. scroll takes notches (positive = up). Movements glide and can be interrupted with Esc or by grabbing the mouse.",
            "parameters": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["move", "click", "double", "right", "drag", "scroll", "stroke"] },
                    "x": { "type": "integer" },
                    "y": { "type": "integer" },
                    "x2": { "type": "integer" },
                    "y2": { "type": "integer" },
                    "notches": { "type": "integer" },
                    "points": { "type": "array", "items": { "type": "array", "items": { "type": "integer" } } }
                },
                "required": ["action"]
            }
        }
    }));
    defs.push(json!({
        "type": "function",
        "function": {
            "name": "type_text",
            "description": "Type text into the currently focused field (works with any characters). Lopio asks for confirmation when the focused window looks like a messaging app.",
            "parameters": {
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "required": ["text"]
            }
        }
    }));
    defs.push(json!({
        "type": "function",
        "function": {
            "name": "hotkey",
            "description": "Press a key combination, e.g. ctrl+shift+t, alt+tab, ctrl+s.",
            "parameters": {
                "type": "object",
                "properties": { "keys": { "type": "string" } },
                "required": ["keys"]
            }
        }
    }));
    defs.push(json!({
        "type": "function",
        "function": {
            "name": "open_app",
            "description": "Launch a Windows application by name (paint, obs, notepad, browser, …). Returns an honest error if it is not installed.",
            "parameters": {
                "type": "object",
                "properties": { "name": { "type": "string" } },
                "required": ["name"]
            }
        }
    }));
    defs.push(json!({
        "type": "function",
        "function": {
            "name": "switch_window",
            "description": "Bring an existing window to the front by part of its title.",
            "parameters": {
                "type": "object",
                "properties": { "title": { "type": "string" } },
                "required": ["title"]
            }
        }
    }));
    defs.push(json!({
        "type": "function",
        "function": {
            "name": "overlay",
            "description": "Show or hide Lopio's transparent corner overlay box (bottom-right).",
            "parameters": {
                "type": "object",
                "properties": { "action": { "type": "string", "enum": ["show", "hide"] } },
                "required": ["action"]
            }
        }
    }));
    defs.push(json!({
        "type": "function",
        "function": {
            "name": "run_shell",
            "description": "Run a Windows shell command. Requires Full system access and always asks the user first. Returns the command output.",
            "parameters": {
                "type": "object",
                "properties": { "command": { "type": "string" } },
                "required": ["command"]
            }
        }
    }));
    defs
}

fn arg<'a>(args: &'a Value, key: &str) -> Option<&'a Value> {
    args.get(key)
}

pub async fn execute(app: &AppHandle, name: &str, args: Value) -> ToolOutcome {
    let state = app.state::<LopioState>();
    let (cfg, key, usage) = {
        let cfg = state.config.lock().unwrap().clone();
        let key = state.api_key.lock().unwrap().clone();
        let usage = state.usage.lock().unwrap().clone();
        (cfg, key, usage)
    };

    match name {
        "web_search" => {
            let Some(query) = arg(&args, "query").and_then(|q| q.as_str()) else {
                return err_outcome("web_search", "missing query");
            };
            let max = arg(&args, "max_results").and_then(|m| m.as_u64()).unwrap_or(10).clamp(1, 20);

            if cfg.web_access == WebAccess::Browser {
                // Read results in the browser instead of charging the wallet.
                let url = format!(
                    "https://duckduckgo.com/?q={}",
                    urlencode(query)
                );
                return match open_url(&url) {
                    Ok(()) => ok_outcome(
                        "web_search",
                        &format!("Opened search in browser: {query}"),
                        json!({ "ok": true, "opened": url, "note": "Opened in the user's browser — results are there" }),
                    ),
                    Err(e) => err_outcome("web_search", &e),
                };
            }

            // Paid plan → included (wallet never charged). Free/no plan → ask
            // first when webAccess is "ask", because past the free daily
            // allowance it charges the wallet.
            let plan_includes = usage.as_ref().map(|u| u.plan_active()).unwrap_or(false);
            if !plan_includes && cfg.web_access == WebAccess::Ask {
                let (id, rx) = state.new_confirmation();
                let desc = format!(
                    "Search the web for “{query}”? Your plan does not include web search, \
                     so this may charge your wallet ($0.01 per search past the free daily \
                     allowance)."
                );
                let _ = app.emit(
                    "confirm_request",
                    json!({ "id": id.to_string(), "tool": "web_search", "description": desc }),
                );
                state.push_action(app, &format!("Asked to search: {query}"), true, None);
                let approved = rx.await.unwrap_or(false);
                if !approved {
                    return err_outcome("web_search", "The user declined the web search");
                }
            }

            let key = match key {
                Some(k) => k,
                None => return err_outcome("web_search", "No API key stored"),
            };
            let body = json!({
                "model": "xkiro/web-search",
                "query": query,
                "max_results": max,
                "allow_wallet_charge": true
            });
            match xkiro::post_json(&key, "/search", &body).await {
                Ok(v) => {
                    let billing = v
                        .pointer("/usage/billing")
                        .and_then(|b| b.as_str())
                        .unwrap_or("")
                        .to_string();
                    let n = v
                        .get("results")
                        .and_then(|r| r.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0);
                    let note = billing_suffix(&billing);
                    ok_outcome("web_search", &format!("Searched the web ({n} results{note})"), v)
                }
                Err(e) => err_outcome("web_search", &e.to_string()),
            }
        }

        "web_fetch" => {
            let Some(urls) = arg(&args, "urls").and_then(|u| u.as_array()) else {
                return err_outcome("web_fetch", "missing urls");
            };
            let urls: Vec<String> = urls
                .iter()
                .filter_map(|u| u.as_str())
                .take(10)
                .map(|s| s.to_string())
                .collect();
            if urls.is_empty() {
                return err_outcome("web_fetch", "no urls given");
            }
            for u in &urls {
                if !(u.starts_with("http://") || u.starts_with("https://")) {
                    return err_outcome("web_fetch", "only http(s) URLs are accepted");
                }
            }

            let plan_includes = usage.as_ref().map(|u| u.plan_active()).unwrap_or(false);
            if !plan_includes && cfg.web_access == WebAccess::Ask {
                let (id, rx) = state.new_confirmation();
                let desc = format!(
                    "Read {} page(s) from the web? Your plan does not include page reads, so \
                     this may charge your wallet ($0.01 per page past the free daily allowance).",
                    urls.len()
                );
                let _ = app.emit(
                    "confirm_request",
                    json!({ "id": id.to_string(), "tool": "web_fetch", "description": desc }),
                );
                let approved = rx.await.unwrap_or(false);
                if !approved {
                    return err_outcome("web_fetch", "The user declined the page reads");
                }
            }

            let key = match key {
                Some(k) => k,
                None => return err_outcome("web_fetch", "No API key stored"),
            };
            let body = json!({ "model": "xkiro/web-fetch", "urls": urls, "allow_wallet_charge": true });
            match xkiro::post_json(&key, "/fetch", &body).await {
                Ok(v) => {
                    let n = v
                        .get("results")
                        .and_then(|r| r.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0);
                    ok_outcome("web_fetch", &format!("Read {n} page(s)"), v)
                }
                Err(e) => err_outcome("web_fetch", &e.to_string()),
            }
        }

        "open_url" => {
            let Some(url) = arg(&args, "url").and_then(|u| u.as_str()) else {
                return err_outcome("open_url", "missing url");
            };
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return err_outcome("open_url", "only http(s) URLs are accepted");
            }
            match open_url(url) {
                Ok(()) => ok_outcome(
                    "open_url",
                    &format!("Opened {url}"),
                    json!({ "ok": true, "url": url }),
                ),
                Err(e) => err_outcome("open_url", &e),
            }
        }


        // ---- PC control (glow + AI cursor come up while these run) --------
        "screenshot" => {
            crate::control_ui::show_all(app);
            let mon = arg(&args, "monitor").and_then(|m| m.as_u64()).map(|m| m as u32);
            match crate::pc::capture::screenshot_data_url(mon) {
                Ok((url, info)) => ToolOutcome {
                    result: json!({
                        "ok": true,
                        "monitor": info.index,
                        "x": info.x,
                        "y": info.y,
                        "width": info.width,
                        "height": info.height,
                        "note": "The screenshot image follows this message"
                    }),
                    label: format!("Screenshot of monitor {}", info.index),
                    ok: true,
                    image: Some(url),
                },
                Err(e) => err_outcome("screenshot", &e),
            }
        }

        "read_screen" => {
            crate::control_ui::show_all(app);
            match crate::pc::uia::read_screen() {
                Ok(ui) => ok_outcome("read_screen", "Read the screen UI", json!({ "ok": true, "ui": ui })),
                Err(e) => err_outcome("read_screen", &e),
            }
        }

        "mouse" => {
            crate::control_ui::show_all(app);
            let action = arg(&args, "action").and_then(|a| a.as_str()).unwrap_or("click");
            let gx = arg(&args, "x").and_then(|v| v.as_i64()).map(|v| v as i32);
            let gy = arg(&args, "y").and_then(|v| v.as_i64()).map(|v| v as i32);
            let need = |gx: Option<i32>, gy: Option<i32>| -> Result<(i32, i32), String> {
                match (gx, gy) {
                    (Some(x), Some(y)) => Ok((x, y)),
                    _ => Err("missing x/y coordinates".into()),
                }
            };
            match action {
                "move" => match need(gx, gy) {
                    Ok((x, y)) => match crate::pc::input::glide_to(x, y, false).await {
                        Ok(()) => ok_outcome("mouse", &format!("Moved mouse to {x},{y}"), json!({"ok": true})),
                        Err(e) => err_outcome("mouse", &e),
                    },
                    Err(e) => err_outcome("mouse", &e),
                },
                "click" | "double" | "right" => match need(gx, gy) {
                    Ok((x, y)) => {
                        let res = crate::pc::input::click(x, y, action).await;
                        match res {
                            Ok(()) => {
                                crate::control_ui::pulse();
                                let verb = match action {
                                    "right" => "Right-clicked",
                                    "double" => "Double-clicked",
                                    _ => "Clicked",
                                };
                                ok_outcome("mouse", &format!("{verb} at {x},{y}"), json!({"ok": true}))
                            }
                            Err(e) => err_outcome("mouse", &e),
                        }
                    }
                    Err(e) => err_outcome("mouse", &e),
                },
                "drag" => {
                    let x2 = arg(&args, "x2").and_then(|v| v.as_i64()).map(|v| v as i32);
                    let y2 = arg(&args, "y2").and_then(|v| v.as_i64()).map(|v| v as i32);
                    match (need(gx, gy), x2, y2) {
                        (Ok((x1, y1)), Some(x2), Some(y2)) => {
                            match crate::pc::input::drag(x1, y1, x2, y2).await {
                                Ok(()) => ok_outcome(
                                    "mouse",
                                    &format!("Dragged {x1},{y1} to {x2},{y2}"),
                                    json!({"ok": true}),
                                ),
                                Err(e) => err_outcome("mouse", &e),
                            }
                        }
                        (Err(e), _, _) => err_outcome("mouse", &e),
                        (Ok(_), None, _) | (Ok(_), _, None) => {
                            err_outcome("mouse", "drag needs x, y, x2 and y2")
                        }
                    }
                }
                "scroll" => {
                    let notches = arg(&args, "notches").and_then(|v| v.as_i64()).unwrap_or(3) as i32;
                    match need(gx, gy) {
                        Ok((x, y)) => match crate::pc::input::scroll_at(x, y, notches).await {
                            Ok(()) => ok_outcome("mouse", &format!("Scrolled {notches} at {x},{y}"), json!({"ok": true})),
                            Err(e) => err_outcome("mouse", &e),
                        },
                        Err(e) => err_outcome("mouse", &e),
                    }
                }
                "stroke" => {
                    let pts: Vec<(i32, i32)> = arg(&args, "points")
                        .and_then(|p| p.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|pt| {
                                    let a = pt.as_array()?;
                                    Some((a.get(0)?.as_i64()? as i32, a.get(1)?.as_i64()? as i32))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    match crate::pc::input::stroke(&pts).await {
                        Ok(()) => ok_outcome(
                            "mouse",
                            &format!("Drew a stroke ({} points)", pts.len()),
                            json!({"ok": true, "points": pts.len()}),
                        ),
                        Err(e) => err_outcome("mouse", &e),
                    }
                }
                other => err_outcome("mouse", &format!("unknown mouse action: {other}")),
            }
        }

        "type_text" => {
            crate::control_ui::show_all(app);
            let Some(text) = arg(&args, "text").and_then(|t| t.as_str()) else {
                return err_outcome("type_text", "missing text");
            };
            let fg = crate::pc::apps::foreground_title();
            let fg_lower = fg.to_lowercase();
            const MESSAGING: &[&str] = &[
                "whatsapp", "discord", "slack", "telegram", "teams", "signal",
                "instagram", "messenger", "facebook", "gmail", "outlook",
            ];
            if MESSAGING.iter().any(|m| fg_lower.contains(m)) {
                let ok = ask_confirmation(
                    app,
                    "type_text",
                    format!("Type into “{fg}”? That looks like a messaging app."),
                )
                .await;
                if !ok {
                    return err_outcome("type_text", "The user declined typing into that window");
                }
            }
            match crate::pc::input::type_text(text) {
                Ok(()) => ok_outcome(
                    "type_text",
                    &format!("Typed {} characters", text.chars().count()),
                    json!({"ok": true}),
                ),
                Err(e) => err_outcome("type_text", &e),
            }
        }

        "hotkey" => {
            crate::control_ui::show_all(app);
            let Some(keys) = arg(&args, "keys").and_then(|k| k.as_str()) else {
                return err_outcome("hotkey", "missing keys");
            };
            match crate::pc::input::hotkey(keys) {
                Ok(()) => ok_outcome("hotkey", &format!("Pressed {keys}"), json!({"ok": true})),
                Err(e) => err_outcome("hotkey", &e),
            }
        }

        "open_app" => {
            crate::control_ui::show_all(app);
            let Some(name) = arg(&args, "name").and_then(|n| n.as_str()) else {
                return err_outcome("open_app", "missing name");
            };
            match crate::pc::apps::open_app(name) {
                Ok(msg) => ok_outcome("open_app", &msg, json!({"ok": true, "message": msg})),
                Err(e) => err_outcome("open_app", &e),
            }
        }

        "switch_window" => {
            crate::control_ui::show_all(app);
            let Some(title) = arg(&args, "title").and_then(|t| t.as_str()) else {
                return err_outcome("switch_window", "missing title");
            };
            match crate::pc::apps::switch_window(title) {
                Ok(msg) => ok_outcome("switch_window", &msg, json!({"ok": true, "message": msg})),
                Err(e) => err_outcome("switch_window", &e),
            }
        }

        "overlay" => {
            let show = arg(&args, "action").and_then(|a| a.as_str()) != Some("hide");
            match crate::overlay::set_visible(app, show) {
                Ok(()) => {
                    let msg = if show {
                        "Showed the corner overlay"
                    } else {
                        "Hid the corner overlay"
                    };
                    ok_outcome("overlay", msg, json!({"ok": true}))
                }
                Err(e) => err_outcome("overlay", &e),
            }
        }

        "run_shell" => {
            let full = cfg.permission_level == crate::config::PermissionLevel::Full
                && cfg.full_system_access;
            if !full {
                return err_outcome(
                    "run_shell",
                    "Blocked: shell commands need Full system access (Settings → Permissions)",
                );
            }
            let Some(command) = arg(&args, "command").and_then(|c| c.as_str()) else {
                return err_outcome("run_shell", "missing command");
            };
            let ok = ask_confirmation(
                app,
                "run_shell",
                format!("Run this shell command? {command}"),
            )
            .await;
            if !ok {
                return err_outcome("run_shell", "The user declined the shell command");
            }
            crate::control_ui::show_all(app);
            match crate::pc::apps::run_shell(command) {
                Ok(out) => ok_outcome("run_shell", &format!("Ran: {command}"), json!({"ok": true, "output": out})),
                Err(e) => err_outcome("run_shell", &e),
            }
        }

        other => err_outcome(other, "unknown tool"),
    }
}

/// Ask the user to confirm an action (both permission levels).
async fn ask_confirmation(app: &AppHandle, tool: &str, description: String) -> bool {
    let state = app.state::<LopioState>();
    let (id, rx) = state.new_confirmation();
    let _ = app.emit(
        "confirm_request",
        json!({ "id": id.to_string(), "tool": tool, "description": description }),
    );
    rx.await.unwrap_or(false)
}

fn billing_suffix(billing: &str) -> String {
    match billing {
        "" => String::new(),
        "plan" => ", included in plan".to_string(),
        "free" => ", free allowance".to_string(),
        "wallet" => ", charged to wallet".to_string(),
        other => format!(", {other}"),
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => out.push(c),
            ' ' => out.push('+'),
            _ => {
                for b in c.encode_utf8(&mut [0u8; 4]).as_bytes() {
                    out.push_str(&format!("%{b:02X}"));
                }
            }
        }
    }
    out
}

fn ok_outcome(_name: &str, label_text: &str, result: Value) -> ToolOutcome {
    ToolOutcome { result, label: label_text.to_string(), ok: true, image: None }
}

/// Open a URL in the default browser (ShellExecute — no shell injection).
fn open_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let wide: Vec<u16> = std::ffi::OsStr::new(url)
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
            // ShellExecute returns a value > 32 on success.
            if (result.0 as isize) <= 32 {
                return Err(format!("Windows could not open {url}"));
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Err("Opening URLs is only supported on Windows".into())
    }
}

fn err_outcome(_label: &str, message: &str) -> ToolOutcome {
    ToolOutcome {
        result: json!({ "ok": false, "error": message }),
        label: message.to_string(),
        ok: false,
        image: None,
    }
}

/// Whether the stop flag flipped during a turn.
pub fn stop_requested(state: &LopioState) -> bool {
    state.stop.load(Ordering::SeqCst)
}
