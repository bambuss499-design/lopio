//! Tauri commands — the IPC surface the frontend calls.

use crate::agent;
use crate::config::AppConfig;
use crate::name_filter;
use crate::store::{ActionEntry, LopioState};
use crate::xkiro::{self, ApiError, ModelInfo, UsageInfo};
use serde::Serialize;
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateOut {
    config: AppConfig,
    has_api_key: bool,
    usage: Option<UsageInfo>,
    models: Vec<ModelInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsOut {
    models: Vec<ModelInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn state_of(app: &AppHandle) -> tauri::State<'_, LopioState> {
    app.state::<LopioState>()
}

fn ensure_key(state: &LopioState) -> Option<String> {
    if let Some(k) = state.api_key.lock().unwrap().clone() {
        return Some(k);
    }
    let k = crate::credentials::load()?;
    *state.api_key.lock().unwrap() = Some(k.clone());
    Some(k)
}

/// Apply tier filtering (spec) plus models hidden after refused test requests.
fn filter_models(raw: Vec<ModelInfo>, cfg: &AppConfig, usage: Option<&UsageInfo>) -> Vec<ModelInfo> {
    raw.into_iter()
        .map(|mut m| {
            if let Some(reason) = cfg.hidden_models.get(&m.id) {
                m.hidden = true;
                m.hidden_reason = Some(reason.clone());
            }
            if !m.hidden && !xkiro::tier_allowed(&m.access_tier, usage) {
                m.hidden = true;
                m.hidden_reason = Some(match usage {
                    None => "Couldn't read your account — only free models are shown".to_string(),
                    Some(_) => {
                        "Not available on your account — needs a paid plan or wallet balance"
                            .to_string()
                    }
                });
            }
            m
        })
        .collect()
}

async fn fetch_models_best_effort() -> Result<Vec<ModelInfo>, ApiError> {
    tokio::time::timeout(Duration::from_secs(8), xkiro::get_models())
        .await
        .map_err(|_| ApiError::Network("timed out".into()))?
}

async fn cached_usage(app: &AppHandle) -> Option<UsageInfo> {
    let state = state_of(app);
    if let Some(u) = state.usage.lock().unwrap().clone() {
        return Some(u);
    }
    let key = ensure_key(&state)?;
    match tokio::time::timeout(Duration::from_secs(6), xkiro::get_usage(&key)).await {
        Ok(Ok(u)) => {
            *state.usage.lock().unwrap() = Some(u.clone());
            Some(u)
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// App state / config
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_app_state(app: AppHandle) -> AppStateOut {
    let state = state_of(&app);
    let config = state.config.lock().unwrap().clone();
    let has_api_key = ensure_key(&state).is_some();

    // Refresh the public catalog once per launch (fast, no auth needed).
    if state.models.lock().unwrap().is_empty() {
        if let Ok(models) = fetch_models_best_effort().await {
            *state.models.lock().unwrap() = models;
        }
    }
    let usage = cached_usage(&app).await;
    let raw = state.models.lock().unwrap().clone();
    AppStateOut {
        models: filter_models(raw, &config, usage.as_ref()),
        config,
        has_api_key,
        usage,
    }
}

fn merge_json(base: &mut Value, patch: &Value) {
    if let (Some(b), Some(p)) = (base.as_object_mut(), patch.as_object()) {
        for (k, v) in p {
            if v.is_null() {
                b.remove(k);
            } else if let Some(existing) = b.get_mut(k) {
                merge_json(existing, v);
            } else {
                b.insert(k.clone(), v.clone());
            }
        }
    }
}

#[tauri::command]
pub async fn save_config(app: AppHandle, patch: Value) -> Value {
    let state = state_of(&app);
    let current = state.config.lock().unwrap().clone();

    // Validate a name change with the filter BEFORE saving.
    if let Some(name) = patch.get("name").and_then(|n| n.as_str()) {
        if let Err(msg) = name_filter::check_name(name) {
            return json!({ "config": current, "error": msg });
        }
    }

    let mut merged = serde_json::to_value(&current).unwrap_or(Value::Null);
    merge_json(&mut merged, &patch);
    let new_cfg: AppConfig = match serde_json::from_value(merged) {
        Ok(c) => c,
        Err(e) => {
            return json!({ "config": current, "error": format!("Invalid settings: {e}") });
        }
    };
    // Re-check the final name (it may have arrived via a nested path).
    if let Err(msg) = name_filter::check_name(&new_cfg.name) {
        return json!({ "config": current, "error": msg });
    }
    if let Err(e) = state.save_config(&new_cfg) {
        return json!({ "config": current, "error": e });
    }
    *state.config.lock().unwrap() = new_cfg.clone();
    let _ = app.emit("config_changed", json!({ "config": new_cfg.clone() }));
    json!({ "config": new_cfg })
}

#[tauri::command]
pub async fn check_name(name: String) -> Value {
    match name_filter::check_name(&name) {
        Ok(()) => json!({ "ok": true }),
        Err(msg) => json!({ "ok": false, "message": msg }),
    }
}

// ---------------------------------------------------------------------------
// API key
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn validate_api_key(key: String) -> Value {
    let key = key.trim().to_string();
    match tokio::time::timeout(Duration::from_secs(15), xkiro::get_usage(&key)).await {
        Ok(Ok(usage)) => json!({ "ok": true, "usage": usage }),
        Ok(Err(e)) => json!({ "ok": false, "error": e.to_string() }),
        Err(_) => json!({ "ok": false, "error": "Timed out contacting xKiro — check your connection." }),
    }
}

#[tauri::command]
pub async fn set_api_key(app: AppHandle, key: String) -> Value {
    let key = key.trim().to_string();
    // Spec: check it with GET /v1/usage first, then store it.
    let usage = match tokio::time::timeout(Duration::from_secs(15), xkiro::get_usage(&key)).await {
        Ok(Ok(u)) => u,
        Ok(Err(e)) => return json!({ "ok": false, "error": e.to_string() }),
        Err(_) => {
            return json!({ "ok": false, "error": "Timed out contacting xKiro." });
        }
    };
    if let Err(e) = crate::credentials::store(&key) {
        return json!({ "ok": false, "error": e });
    }
    let state = state_of(&app);
    *state.api_key.lock().unwrap() = Some(key);
    *state.usage.lock().unwrap() = Some(usage);
    json!({ "ok": true })
}

#[tauri::command]
pub async fn has_api_key(app: AppHandle) -> bool {
    ensure_key(&state_of(&app)).is_some()
}

#[tauri::command]
pub async fn get_usage(app: AppHandle) -> Value {
    match cached_usage(&app).await {
        Some(u) => json!({ "usage": u }),
        None => json!({ "usage": null, "error": "Could not read usage — check the API key." }),
    }
}

// ---------------------------------------------------------------------------
// Models
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn list_models(app: AppHandle, refresh: bool) -> ModelsOut {
    let state = state_of(&app);
    if refresh || state.models.lock().unwrap().is_empty() {
        match fetch_models_best_effort().await {
            Ok(models) => *state.models.lock().unwrap() = models,
            Err(e) => {
                return ModelsOut {
                    models: Vec::new(),
                    error: Some(e.to_string()),
                };
            }
        }
    }
    let config = state.config.lock().unwrap().clone();
    let usage = cached_usage(&app).await;
    let raw = state.models.lock().unwrap().clone();
    ModelsOut {
        models: filter_models(raw, &config, usage.as_ref()),
        error: None,
    }
}

#[tauri::command]
pub async fn test_model(app: AppHandle, id: String) -> Value {
    let state = state_of(&app);
    let Some(key) = ensure_key(&state) else {
        return json!({ "ok": false, "hidden": false, "reason": "No API key stored." });
    };
    match tokio::time::timeout(Duration::from_secs(30), xkiro::test_model(&key, &id)).await {
        Ok(Ok(())) => json!({ "ok": true, "hidden": false }),
        Ok(Err(ApiError::PermissionDenied(m))) | Ok(Err(ApiError::PaymentRequired(m))) => {
            // Hide the model and tell the user why.
            {
                let mut cfg = state.config.lock().unwrap();
                cfg.hidden_models.insert(id.clone(), m.clone());
                let _ = state.save_config(&cfg);
            }
            json!({ "ok": false, "hidden": true, "reason": m })
        }
        Ok(Err(e)) => json!({ "ok": false, "hidden": false, "reason": e.to_string() }),
        Err(_) => json!({ "ok": false, "hidden": false, "reason": "Test request timed out." }),
    }
}

// ---------------------------------------------------------------------------
// Voices (public catalogue; playback arrives with the voice step)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_voices(app: AppHandle) -> Value {
    let state = state_of(&app);
    if let Some(v) = state.voices.lock().unwrap().clone() {
        return json!({ "voices": v });
    }
    match tokio::time::timeout(Duration::from_secs(10), xkiro::get_voices()).await {
        Ok(Ok(voices)) => {
            *state.voices.lock().unwrap() = Some(voices.clone());
            json!({ "voices": voices })
        }
        Ok(Err(e)) => json!({ "voices": [], "error": e.to_string() }),
        Err(_) => json!({ "voices": [], "error": "Voice catalogue timed out." }),
    }
}

// ---------------------------------------------------------------------------
// Chat
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn send_message(app: AppHandle, text: String) -> Value {
    let text = text.trim().to_string();
    if text.is_empty() {
        return json!({ "ok": false, "error": "Empty message." });
    }
    tauri::async_runtime::spawn(async move {
        agent::run_turn(app, text).await;
    });
    json!({ "ok": true })
}

#[tauri::command]
pub async fn stop_generation(app: AppHandle) -> Value {
    let state = state_of(&app);
    state.request_stop();
    state.deny_all_confirmations();
    json!({ "ok": true })
}

#[tauri::command]
pub async fn resolve_confirmation(app: AppHandle, id: String, approved: bool) -> Value {
    let state = state_of(&app);
    let ok = id
        .parse::<u64>()
        .map(|i| state.resolve_confirmation(i, approved))
        .unwrap_or(false);
    json!({ "ok": ok })
}

// ---------------------------------------------------------------------------
// Action log
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_action_log(app: AppHandle) -> Vec<ActionEntry> {
    let state = state_of(&app);
    let mem = state.actions.lock().unwrap().clone();
    if !mem.is_empty() {
        return mem;
    }
    state.load_action_log()
}

#[tauri::command]
pub async fn clear_action_log(app: AppHandle) -> Value {
    let state = state_of(&app);
    state.actions.lock().unwrap().clear();
    let _ = std::fs::remove_file(state.action_log_path());
    json!({ "ok": true })
}

// ---------------------------------------------------------------------------
// Permissions
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn set_full_access(app: AppHandle, enabled: bool) -> Value {
    let state = state_of(&app);
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.full_system_access = enabled;
    cfg.permission_level = if enabled {
        crate::config::PermissionLevel::Full
    } else {
        crate::config::PermissionLevel::Standard
    };
    if let Err(e) = state.save_config(&cfg) {
        return json!({ "ok": false, "error": e });
    }
    *state.config.lock().unwrap() = cfg.clone();
    let _ = app.emit("config_changed", json!({ "config": cfg }));
    json!({ "ok": true })
}

// ---------------------------------------------------------------------------
// Overlay (window itself arrives with the overlay step — settings persist now)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn overlay_set_visible(app: AppHandle, visible: bool) -> Value {
    let state = state_of(&app);
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.overlay.visible = visible;
    let _ = state.save_config(&cfg);
    *state.config.lock().unwrap() = cfg.clone();
    let _ = app.emit("config_changed", json!({ "config": cfg }));
    json!({ "ok": true })
}

#[tauri::command]
pub async fn overlay_set_hide_from_capture(app: AppHandle, hide: bool) -> Value {
    let state = state_of(&app);
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.overlay.hide_from_capture = hide;
    let _ = state.save_config(&cfg);
    *state.config.lock().unwrap() = cfg.clone();
    let _ = app.emit("config_changed", json!({ "config": cfg }));
    json!({ "ok": true })
}

#[tauri::command]
pub async fn overlay_expand(_app: AppHandle) -> Value {
    json!({ "ok": false, "error": "The overlay window arrives with the overlay step." })
}

// ---------------------------------------------------------------------------
// Voice / microphone — honest "not yet" until the voice step lands
// ---------------------------------------------------------------------------

const VOICE_PENDING: &str = "Voice features arrive with the voice step of the build.";

#[tauri::command]
pub async fn preview_voice(_app: AppHandle, _voice_id: String) -> Value {
    json!({ "ok": false, "error": VOICE_PENDING })
}

#[tauri::command]
pub async fn mic_test_start(_app: AppHandle) -> Value {
    json!({ "ok": false, "error": VOICE_PENDING })
}

#[tauri::command]
pub async fn mic_test_stop(_app: AppHandle) -> Value {
    json!({ "ok": false, "error": VOICE_PENDING })
}

#[tauri::command]
pub async fn get_mic_devices(_app: AppHandle) -> Result<Vec<()>, String> {
    Err(VOICE_PENDING.to_string())
}

#[tauri::command]
pub async fn stt_status(_app: AppHandle) -> Result<Value, String> {
    Err(VOICE_PENDING.to_string())
}

#[tauri::command]
pub async fn stt_download(_app: AppHandle, _size: String) -> Value {
    json!({ "ok": false, "error": VOICE_PENDING })
}

#[tauri::command]
pub async fn start_listening(_app: AppHandle, _kind: String) -> Value {
    json!({ "ok": false, "error": VOICE_PENDING })
}

#[tauri::command]
pub async fn stop_listening(_app: AppHandle) -> Value {
    json!({ "ok": false, "error": VOICE_PENDING })
}
