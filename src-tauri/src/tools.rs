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
}

/// Function definitions sent with the request — only for tools that exist.
pub fn tool_defs(cfg: &AppConfig, caps: &ModelCaps) -> Vec<Value> {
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
    // Browser mode keeps web_search (it opens the browser) — nothing to remove.
    let _ = &mut defs;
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
                    ok_outcome(
                        "web_search",
                        &format!("Searched the web ({n} results{billing_suffix(&billing)})"),
                        v,
                    )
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

        other => err_outcome(other, "unknown tool"),
    }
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
    ToolOutcome { result, label: label_text.to_string(), ok: true }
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
                HWND(0),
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
    }
}

/// Whether the stop flag flipped during a turn.
pub fn stop_requested(state: &LopioState) -> bool {
    state.stop.load(Ordering::SeqCst)
}
