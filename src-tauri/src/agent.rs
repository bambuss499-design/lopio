//! The conversation loop: system prompt first, streaming, tool execution,
//! honesty checks with one correction retry, and honest failure reporting.

use crate::honesty::{self, Violation};
use crate::prompt::{self, ModelCaps};
use crate::store::LopioState;
use crate::tools;
use crate::xkiro::{self, ApiError};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager};

static TURN_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Whether a turn is currently running (used by the Esc stop thread).
pub fn is_active() -> bool {
    TURN_ACTIVE.load(Ordering::SeqCst)
}

fn emit_state(app: &AppHandle, state: &str) {
    let _ = app.emit("state", json!({ "state": state }));
}

fn emit_delta(app: &AppHandle, text: &str) {
    let _ = app.emit("assistant_delta", json!({ "text": text }));
}

fn emit_message(app: &AppHandle, text: &str, actions: &[String]) {
    let _ = app.emit(
        "assistant_message",
        json!({
            "id": format!("m{}", chrono::Utc::now().timestamp_millis()),
            "text": text,
            "actions": actions,
        }),
    );
}

fn emit_error(app: &AppHandle, message: &str) {
    let _ = app.emit("error", json!({ "message": message }));
}

fn emit_notice(app: &AppHandle, text: &str) {
    let _ = app.emit("notice", json!({ "text": text }));
}

/// Load the API key from memory or the Credential Manager into memory.
fn ensure_key(state: &LopioState) -> Option<String> {
    if let Some(k) = state.api_key.lock().unwrap().clone() {
        return Some(k);
    }
    let k = crate::credentials::load()?;
    *state.api_key.lock().unwrap() = Some(k.clone());
    Some(k)
}

async fn resolve_caps(state: &LopioState) -> ModelCaps {
    let model = state.config.lock().unwrap().model.clone();
    let Some(model) = model else {
        return ModelCaps::default();
    };
    // Refresh the catalog once if we don't have it (public endpoint).
    if state.models.lock().unwrap().is_empty() {
        if let Ok(models) = xkiro::get_models().await {
            *state.models.lock().unwrap() = models;
        }
    }
    state
        .models
        .lock()
        .unwrap()
        .iter()
        .find(|m| m.id == model)
        .map(|m| ModelCaps { tools: m.capabilities.tools, vision: m.capabilities.vision })
        .unwrap_or_default()
}

/// Run one full assistant turn for `user_text`.
pub async fn run_turn(app: AppHandle, user_text: String) {
    if TURN_ACTIVE.swap(true, Ordering::SeqCst) {
        emit_notice(&app, "Still working on the previous request");
        return;
    }
    let outcome = turn(&app, user_text).await;
    TURN_ACTIVE.store(false, Ordering::SeqCst);
    crate::control_ui::hide_all();
    emit_state(&app, "idle");
    if let Err(msg) = outcome {
        emit_error(&app, &msg);
    }
}

async fn turn(app: &AppHandle, user_text: String) -> Result<(), String> {
    let state = app.state::<LopioState>();
    state.clear_stop();

    let key = ensure_key(&state).ok_or_else(|| {
        "No xKiro API key is stored yet — add one in Settings.".to_string()
    })?;
    let cfg = state.config.lock().unwrap().clone();
    if cfg.model.is_none() {
        return Err("No model chosen yet — pick one in Settings → Models.".into());
    }
    let caps = resolve_caps(&state).await;
    let system = prompt::build_system_prompt(&cfg, &caps);
    let tool_defs = tools::tool_defs(&cfg, &caps);
    // Speak live only when no tool round can interrupt the text; otherwise
    // wait for the final (honesty-checked) reply.
    let live_speak = tool_defs.is_empty();
    state.voice.lock().unwrap().halt();

    // History already excludes the system prompt (spec) and the UI renders
    // only user text, assistant replies and action lines.
    let mut history = state.history.lock().unwrap().clone();
    history.push(json!({ "role": "user", "content": user_text }));
    let request_implies_action = honesty::request_implies_action(&user_text);

    // Messages that exist only inside this request (tool dance, corrections).
    let mut pending: Vec<Value> = Vec::new();
    let mut actions: Vec<String> = Vec::new();
    let mut tool_success_this_turn = false;
    // Never repeat an action that already succeeded in this turn:
    // signature → (result, label).
    let mut done: HashMap<String, (Value, String)> = HashMap::new();
    let mut corrections = 0u32;
    let mut tool_rounds = 0u32;

    loop {
        if state.stopped() {
            emit_notice(app, "Stopped");
            return Ok(());
        }

        let mut messages = Vec::with_capacity(history.len() + pending.len() + 1);
        messages.push(json!({ "role": "system", "content": system }));
        messages.extend(history.iter().cloned());
        messages.extend(pending.iter().cloned());

        let mut body = json!({
            "model": cfg.model.clone().unwrap_or_default(),
            "messages": messages,
            "stream": true,
        });
        if !tool_defs.is_empty() {
            body["tools"] = json!(tool_defs);
        }

        emit_state(app, "thinking");

        // Buffer the reply when the honesty check must run before showing it.
        let buffer = request_implies_action;
        let mut buffered = String::new();
        let app_delta = app.clone();

        let outcome = xkiro::chat_stream(
            &key,
            &body,
            |chunk| {
                if buffer {
                    buffered.push_str(chunk);
                } else {
                    emit_delta(&app_delta, chunk);
                    if live_speak {
                        state.voice.lock().unwrap().say_chunk(chunk);
                    }
                }
            },
            || state.stopped(),
        )
        .await;

        let outcome = match outcome {
            Ok(o) => o,
            Err(ApiError::RateLimited { retry_after, message, should_retry }) => {
                let wait = retry_after.unwrap_or(5).min(60);
                if should_retry && retry_after.unwrap_or(0) <= 60 && !state.stopped() {
                    emit_notice(
                        app,
                        &format!("Rate limited — waiting {wait}s, then retrying once"),
                    );
                    tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
                    // Single retry after the server-mandated wait.
                    let retry = xkiro::chat_stream(
                        &key,
                        &body,
                        |chunk| {
                            if buffer {
                                buffered.push_str(chunk);
                            } else {
                                emit_delta(&app_delta, chunk);
                                if live_speak {
                                    state.voice.lock().unwrap().say_chunk(chunk);
                                }
                            }
                        },
                        || state.stopped(),
                    )
                    .await;
                    match retry {
                        Ok(o) => o,
                        Err(e) => return Err(e.to_string()),
                    }
                } else {
                    return Err(
                        ApiError::RateLimited { retry_after, message, should_retry }.to_string(),
                    );
                }
            }
            Err(e) => return Err(e.to_string()),
        };

        if state.stopped() {
            emit_notice(app, "Stopped");
            return Ok(());
        }

        // ---- tool calls ---------------------------------------------------
        if !outcome.tool_calls.is_empty() {
            tool_rounds += 1;
            if tool_rounds > 8 {
                return Err("The model kept calling tools without finishing — stopped for safety.".into());
            }

            let assistant_msg = if outcome.text.is_empty() {
                json!({
                    "role": "assistant",
                    "content": Value::Null,
                    "tool_calls": outcome.tool_calls.iter().map(|c| json!({
                        "id": c.id,
                        "type": "function",
                        "function": { "name": c.name, "arguments": c.arguments }
                    })).collect::<Vec<_>>()
                })
            } else {
                json!({
                    "role": "assistant",
                    "content": outcome.text,
                    "tool_calls": outcome.tool_calls.iter().map(|c| json!({
                        "id": c.id,
                        "type": "function",
                        "function": { "name": c.name, "arguments": c.arguments }
                    })).collect::<Vec<_>>()
                })
            };
            pending.push(assistant_msg);

            for call in &outcome.tool_calls {
                let args: Value = serde_json::from_str(&call.arguments).unwrap_or(json!({}));
                let signature = format!("{}:{}", call.name, canonical(&args));
                // Screenshots and UI reads are volatile: never replay a cached
                // result — the screen changes.
                let volatile = matches!(call.name.as_str(), "screenshot" | "read_screen");

                let cached = if volatile { None } else { done.get(&signature).cloned() };
                let (result, image) = if let Some((cached_result, cached_label)) = cached {
                    // Never repeat an action that already succeeded.
                    let label = format!("{cached_label} (already done)");
                    state.push_action(app, &label, true, None);
                    (cached_result, None)
                } else {
                    let out = tools::execute(app, &call.name, args).await;
                    if out.ok {
                        tool_success_this_turn = true;
                        actions.push(out.label.clone());
                        if !volatile {
                            done.insert(signature, (out.result.clone(), out.label.clone()));
                        }
                    }
                    state.push_action(app, &out.label, out.ok, None);
                    let image = out.image.clone();
                    (out.result, image)
                };

                pending.push(json!({
                    "role": "tool",
                    "tool_call_id": call.id,
                    "content": result.to_string()
                }));
                if let Some(url) = image {
                    // Vision: the screenshot travels as an image message right
                    // after its tool result.
                    pending.push(json!({
                        "role": "user",
                        "content": [
                            { "type": "text",
                              "text": "Screenshot captured — this is what the screen looks like right now." },
                            { "type": "image_url", "image_url": { "url": url } }
                        ]
                    }));
                }
            }
            continue;
        }

        // ---- final text ---------------------------------------------------
        let text = if buffer { buffered.clone() } else { outcome.text.clone() };

        if buffer {
            let violation =
                honesty::check_reply(&text, tool_success_this_turn, caps.tools);
            if violation != Violation::None {
                corrections += 1;
                if corrections < 2 {
                    let correction =
                        honesty::correction_message(&violation, &actions);
                    // Request-only: discarded reply + correction, never stored
                    // as history until a reply passes.
                    pending.push(json!({ "role": "assistant", "content": text }));
                    pending.push(json!({ "role": "user", "content": correction }));
                    continue;
                }
                // Still failing: tell the user honestly.
                let fallback = honesty::fallback_message(&cfg.name);
                state.push_action(
                    app,
                    "Reply failed the honesty check twice",
                    false,
                    Some(violation.reason().to_string()),
                );
                {
                    let voice = state.voice.lock().unwrap();
                    voice.say_chunk(&fallback);
                    voice.say_flush();
                }
                emit_message(app, &fallback, &actions);
                return Ok(());
            }
        }

        // Passed — store the turn in history (system prompt never stored).
        {
            let mut hist = state.history.lock().unwrap();
            hist.extend(pending.drain(..));
            hist.push(json!({ "role": "assistant", "content": text }));
        }
        {
            let voice = state.voice.lock().unwrap();
            if buffer || !live_speak {
                voice.say_chunk(&text);
            }
            voice.say_flush();
        }
        emit_message(app, &text, &actions);
        return Ok(());
    }
}

/// Stable string for tool-argument deduplication.
fn canonical(args: &Value) -> String {
    match args {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .iter()
                .map(|k| format!("{k}={}", map[*k]))
                .collect();
            parts.join("|")
        }
        other => other.to_string(),
    }
}
