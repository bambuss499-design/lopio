//! Persistent app configuration (JSON on disk, camelCase over IPC).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Voice,
    TextVoice,
    Text,
}

impl Mode {
    pub fn label(&self) -> &'static str {
        match self {
            Mode::Voice => "Voice to voice",
            Mode::TextVoice => "Text to voice",
            Mode::Text => "Text to text",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PermissionLevel {
    Standard,
    Full,
}

impl PermissionLevel {
    pub fn label(&self) -> &'static str {
        match self {
            PermissionLevel::Standard => "Standard",
            PermissionLevel::Full => "Full system access",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SttModelSize {
    Tiny,
    Base,
    Small,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WebAccess {
    Ask,
    Allow,
    Browser,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlayConfig {
    pub visible: bool,
    pub hide_from_capture: bool,
    pub x: Option<i32>,
    pub y: Option<i32>,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            visible: false,
            hide_from_capture: false,
            x: None,
            y: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub onboarded: bool,
    pub name: String,
    pub personality: String,
    pub model: Option<String>,
    pub voice_id: String,
    pub voice_speed: f64,
    pub stt_language: String,
    pub stt_model_size: SttModelSize,
    pub mode: Mode,
    pub permission_level: PermissionLevel,
    pub full_system_access: bool,
    pub wake_phrase: bool,
    pub hands_free: bool,
    pub push_to_talk_key: String,
    pub tts_muted: bool,
    /// Speak with the local Kokoro model (bm_george) instead of xKiro TTS.
    pub voice_offline: bool,
    pub web_access: WebAccess,
    pub overlay: OverlayConfig,
    pub mic_device_id: Option<String>,
    pub vad_sensitivity: f64,
    /// Models hidden after a refused test request (403/402) → reason.
    pub hidden_models: HashMap<String, String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            onboarded: false,
            name: "Lopio".into(),
            personality: String::new(),
            model: None,
            voice_id: "alfred".into(),
            voice_speed: 1.0,
            stt_language: "auto".into(),
            stt_model_size: SttModelSize::Base,
            mode: Mode::Text,
            permission_level: PermissionLevel::Standard,
            full_system_access: false,
            wake_phrase: false,
            hands_free: false,
            push_to_talk_key: "F9".into(),
            tts_muted: false,
            voice_offline: false,
            web_access: WebAccess::Ask,
            overlay: OverlayConfig::default(),
            mic_device_id: None,
            vad_sensitivity: 0.45,
            hidden_models: HashMap::new(),
        }
    }
}

pub fn config_path(dir: &PathBuf) -> PathBuf {
    dir.join("config.json")
}

pub fn load(dir: &PathBuf) -> AppConfig {
    let path = config_path(dir);
    let mut cfg = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<AppConfig>(&s).ok())
        .unwrap_or_default();
    // Enforce the name filter when loading the config: a name that no longer
    // passes falls back to the default.
    if !crate::name_filter::is_name_allowed(&cfg.name) {
        cfg.name = "Lopio".into();
    }
    cfg
}

pub fn save(dir: &PathBuf, cfg: &AppConfig) -> Result<(), String> {
    let path = config_path(dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())
}
