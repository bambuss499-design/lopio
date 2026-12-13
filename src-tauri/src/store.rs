//! Shared application state.

use crate::config::AppConfig;
use crate::stt::SttHandle;
use crate::voice::VoiceState;
use crate::xkiro::{ModelInfo, UsageInfo, VoiceInfo};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ActionEntry {
    pub id: String,
    pub at: String,
    pub label: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

pub struct LopioState {
    pub data_dir: PathBuf,
    pub config: Mutex<AppConfig>,
    pub api_key: Mutex<Option<String>>,
    pub usage: Mutex<Option<UsageInfo>>,
    /// Raw (unfiltered) catalog from GET /v1/models.
    pub models: Mutex<Vec<ModelInfo>>,
    pub voices: Mutex<Option<Vec<VoiceInfo>>>,
    /// Conversation history — never includes the system prompt.
    pub history: Mutex<Vec<Value>>,
    pub actions: Mutex<Vec<ActionEntry>>,
    pub stop: AtomicBool,
    pub confirms: Mutex<HashMap<u64, tokio::sync::oneshot::Sender<bool>>>,
    pub confirm_seq: AtomicU64,
    /// One assistant turn at a time.
    pub turn_lock: Mutex<()>,
    /// TTS playback + sentence queue.
    pub voice: Mutex<VoiceState>,
    /// Speech-to-text worker.
    pub stt: Mutex<SttHandle>,
}

impl LopioState {
    pub fn new(data_dir: PathBuf, config: AppConfig, app: &AppHandle) -> Self {
        let voice = VoiceState::new(app);
        let (stt, _audio_tx) = SttHandle::spawn(app.clone(), voice.tts_active.clone());
        Self {
            data_dir,
            config: Mutex::new(config),
            api_key: Mutex::new(None),
            usage: Mutex::new(None),
            models: Mutex::new(Vec::new()),
            voices: Mutex::new(None),
            history: Mutex::new(Vec::new()),
            actions: Mutex::new(Vec::new()),
            stop: AtomicBool::new(false),
            confirms: Mutex::new(HashMap::new()),
            confirm_seq: AtomicU64::new(1),
            turn_lock: Mutex::new(()),
            voice: Mutex::new(voice),
            stt: Mutex::new(stt),
        }
    }

    pub fn save_config(&self, cfg: &AppConfig) -> Result<(), String> {
        crate::config::save(&self.data_dir, cfg)
    }

    pub fn action_log_path(&self) -> PathBuf {
        self.data_dir.join("action_log.jsonl")
    }

    /// Append a real action to the readable log and notify the UI.
    pub fn push_action(&self, app: &AppHandle, label: &str, ok: bool, detail: Option<String>) {
        let entry = ActionEntry {
            id: format!("a{}-{}", chrono::Utc::now().timestamp_millis(), std::process::id()),
            at: chrono::Utc::now().to_rfc3339(),
            label: label.to_string(),
            ok,
            detail,
        };
        if let Ok(mut actions) = self.actions.lock() {
            actions.push(entry.clone());
            if actions.len() > 500 {
                let drain = actions.len() - 500;
                actions.drain(0..drain);
            }
        }
        // Best-effort persistence: one JSON line per action.
        if let Ok(line) = serde_json::to_string(&entry) {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.action_log_path())
            {
                let _ = writeln!(f, "{line}");
            }
        }
        let _ = app.emit("action", &entry);
    }

    pub fn load_action_log(&self) -> Vec<ActionEntry> {
        let text = std::fs::read_to_string(self.action_log_path()).unwrap_or_default();
        text.lines()
            .filter_map(|l| serde_json::from_str::<ActionEntry>(l).ok())
            .collect()
    }

    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    pub fn clear_stop(&self) {
        self.stop.store(false, Ordering::SeqCst);
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    /// Register a pending confirmation; returns (id, receiver).
    pub fn new_confirmation(&self) -> (u64, tokio::sync::oneshot::Receiver<bool>) {
        let id = self.confirm_seq.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = tokio::sync::oneshot::channel();
        if let Ok(mut map) = self.confirms.lock() {
            map.insert(id, tx);
        }
        (id, rx)
    }

    pub fn resolve_confirmation(&self, id: u64, approved: bool) -> bool {
        if let Ok(mut map) = self.confirms.lock() {
            if let Some(tx) = map.remove(&id) {
                let _ = tx.send(approved);
                return true;
            }
        }
        false
    }

    /// Deny everything still waiting (used by Stop).
    pub fn deny_all_confirmations(&self) {
        if let Ok(mut map) = self.confirms.lock() {
            for (_, tx) in map.drain() {
                let _ = tx.send(false);
            }
        }
    }
}
