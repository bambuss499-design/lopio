//! Text-to-speech: xKiro `POST /v1/audio/speech` (model `xkiro-voice`),
//! spoken sentence by sentence as the reply streams, with real audio levels
//! pushed to the UI, mute support and instant stop (barge-in).

use crate::store::LopioState;
use crate::xkiro;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

// ---------------------------------------------------------------------------
// Playback thread (owns the audio device)
// ---------------------------------------------------------------------------

enum PlayCmd {
    Speak(Vec<u8>),
    Stop,
}

struct Playing {
    envelope: Vec<f32>,
    started: Instant,
}

/// RMS envelope of the sentence, one value per 50ms window, normalised 0..1.
fn envelope(samples: &[f32], channels: usize, sample_rate: u32) -> Vec<f32> {
    let per_window = (sample_rate as usize / 20).max(1) * channels.max(1);
    let mut out = Vec::new();
    for chunk in samples.chunks(per_window) {
        let sum: f32 = chunk.iter().map(|s| s * s).sum();
        let rms = (sum / chunk.len() as f32).sqrt();
        out.push(rms);
    }
    let peak = out.iter().cloned().fold(0.0f32, f32::max).max(1e-4);
    out.iter().map(|v| (v / peak).clamp(0.0, 1.0)).collect()
}

pub struct Player {
    tx: mpsc::Sender<PlayCmd>,
}

impl Player {
    pub fn start(app: AppHandle, tts_active: Arc<AtomicBool>) -> Player {
        let (tx, rx) = mpsc::channel::<PlayCmd>();
        std::thread::spawn(move || {
            let (_stream, handle) = match rodio::OutputStream::try_default() {
                Ok(v) => v,
                Err(_) => return,
            };
            let sink = match rodio::Sink::try_new(&handle) {
                Ok(s) => s,
                Err(_) => return,
            };
            let mut playing: Option<Playing> = None;
            loop {
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        PlayCmd::Stop => {
                            sink.stop();
                            if playing.take().is_some() {
                                tts_active.store(false, Ordering::SeqCst);
                                let _ = app.emit("tts_state", json!({ "speaking": false }));
                                let _ =
                                    app.emit("audio_level", json!({ "level": 0.0, "source": "tts" }));
                            }
                        }
                        PlayCmd::Speak(bytes) => {
                            let cursor = std::io::Cursor::new(bytes);
                            let mut decoder = match rodio::Decoder::new(cursor) {
                                Ok(d) => d,
                                Err(_) => continue,
                            };
                            let channels = decoder.channels().count() as u16;
                            let sample_rate = decoder.sample_rate();
                            let samples: Vec<f32> = decoder.convert_samples::<f32>().collect();
                            if samples.is_empty() {
                                continue;
                            }
                            let env = envelope(&samples, channels as usize, sample_rate);
                            sink.append(rodio::buffer::SamplesBuffer::new(
                                channels,
                                sample_rate,
                                samples,
                            ));
                            tts_active.store(true, Ordering::SeqCst);
                            playing = Some(Playing { envelope: env, started: Instant::now() });
                            let _ = app.emit("tts_state", json!({ "speaking": true }));
                        }
                    }
                }

                if let Some(p) = &playing {
                    if sink.empty() {
                        playing = None;
                        tts_active.store(false, Ordering::SeqCst);
                        let _ = app.emit("tts_state", json!({ "speaking": false }));
                        let _ = app.emit("audio_level", json!({ "level": 0.0, "source": "tts" }));
                    } else {
                        let idx = (p.started.elapsed().as_millis() / 50) as usize;
                        let level = p.envelope.get(idx).copied().unwrap_or(0.0);
                        let _ = app.emit("audio_level", json!({ "level": level, "source": "tts" }));
                    }
                }
                std::thread::sleep(Duration::from_millis(40));
            }
        });
        Player { tx }
    }

    pub fn speak(&self, bytes: Vec<u8>) {
        let _ = self.tx.send(PlayCmd::Speak(bytes));
    }

    pub fn stop(&self) {
        let _ = self.tx.send(PlayCmd::Stop);
    }
}

// ---------------------------------------------------------------------------
// Sentence splitter
// ---------------------------------------------------------------------------

/// Incremental sentence splitter: feed streamed chunks, get complete
/// sentences back (the trailing remainder stays buffered until `flush`).
pub struct Splitter {
    buf: String,
}

impl Splitter {
    pub fn new() -> Self {
        Self { buf: String::new() }
    }

    pub fn push(&mut self, chunk: &str) -> Vec<String> {
        self.buf.push_str(chunk);
        let mut out = Vec::new();
        while let Some(cut) = self.find_cut() {
            let sentence: String = self.buf.drain(..cut).collect();
            let trimmed = sentence.trim();
            if trimmed.chars().count() >= 3 {
                out.push(trimmed.to_string());
            }
        }
        out
    }

    pub fn flush(&mut self) -> Vec<String> {
        let rest = self.buf.trim().to_string();
        self.buf.clear();
        if rest.chars().count() >= 3 {
            vec![rest]
        } else {
            Vec::new()
        }
    }

    fn find_cut(&self) -> Option<usize> {
        let chars: Vec<(usize, char)> = self.buf.char_indices().collect();
        for (i, c) in chars {
            if !matches!(c, '.' | '!' | '?' | '\u{2026}') {
                continue;
            }
            let cut = i + c.len_utf8();
            let rest = &self.buf[cut..];
            let trimmed = self.buf[..cut].trim();
            if rest.is_empty() {
                if trimmed.chars().count() >= 60 {
                    return Some(cut);
                }
                return None;
            }
            let next = rest.trim_start();
            if next.is_empty() {
                return None;
            }
            let first = next.chars().next()?;
            if first.is_uppercase() || matches!(first, '"' | '\'' | '\u{201c}' | '(' | '[') {
                return Some(cut);
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Voice service (queue + synthesis worker)
// ---------------------------------------------------------------------------

enum SpeakCmd {
    Chunk(String),
    Flush,
    Halt,
}

/// Cheap handle to the player for the worker task.
#[derive(Clone)]
struct PlayerHandle {
    tx: mpsc::Sender<PlayCmd>,
}

impl PlayerHandle {
    fn speak(&self, bytes: Vec<u8>) {
        let _ = self.tx.send(PlayCmd::Speak(bytes));
    }
    fn stop(&self) {
        let _ = self.tx.send(PlayCmd::Stop);
    }
}

pub struct VoiceState {
    pub player: Player,
    speak_tx: tokio::sync::mpsc::UnboundedSender<SpeakCmd>,
    /// True while TTS audio is audible (the mic must not hear itself).
    pub tts_active: Arc<AtomicBool>,
}

impl VoiceState {
    pub fn new(app: &AppHandle) -> VoiceState {
        let tts_active = Arc::new(AtomicBool::new(false));
        let player = Player::start(app.clone(), tts_active.clone());
        let play = PlayerHandle { tx: player.tx.clone() };
        let (speak_tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SpeakCmd>();
        let app = app.clone();

        tauri::async_runtime::spawn(async move {
            let mut splitter = Splitter::new();
            while let Some(cmd) = rx.recv().await {
                match cmd {
                    SpeakCmd::Halt => {
                        splitter = Splitter::new();
                        play.stop();
                    }
                    SpeakCmd::Chunk(text) => {
                        for sentence in splitter.push(&text) {
                            synth_and_speak(&app, &play, &sentence).await;
                        }
                    }
                    SpeakCmd::Flush => {
                        for sentence in splitter.flush() {
                            synth_and_speak(&app, &play, &sentence).await;
                        }
                    }
                }
            }
        });

        VoiceState { player, speak_tx, tts_active }
    }

    /// Streamed text → spoken sentences (sentence by sentence).
    pub fn say_chunk(&self, text: &str) {
        let _ = self.speak_tx.send(SpeakCmd::Chunk(text.to_string()));
    }

    /// Speak whatever is left in the buffer.
    pub fn say_flush(&self) {
        let _ = self.speak_tx.send(SpeakCmd::Flush);
    }

    /// Stop speaking now and drop anything queued (barge-in / Stop button).
    pub fn halt(&self) {
        let _ = self.speak_tx.send(SpeakCmd::Halt);
        self.player.stop();
    }
}

async fn synth_and_speak(app: &AppHandle, play: &PlayerHandle, sentence: &str) {
    let state = app.state::<LopioState>();
    let (key, voice_id, speed, muted, mode_is_text) = {
        let cfg = state.config.lock().unwrap();
        let key = state.api_key.lock().unwrap().clone();
        (
            key,
            cfg.voice_id.clone(),
            cfg.voice_speed,
            cfg.tts_muted,
            matches!(cfg.mode, crate::config::Mode::Text),
        )
    };
    if muted || mode_is_text {
        return;
    }
    let Some(key) = key else { return };
    match xkiro::tts(&key, sentence, &voice_id, speed).await {
        Ok(bytes) => play.speak(bytes),
        Err(e) => {
            let _ = app.emit("notice", json!({ "text": format!("Voice: {e}") }));
        }
    }
}

/// One-off preview of a voice (Settings / onboarding).
pub async fn preview_voice(app: &AppHandle, voice_id: &str) -> Result<(), String> {
    let state = app.state::<LopioState>();
    let key = state
        .api_key
        .lock()
        .unwrap()
        .clone()
        .or_else(crate::credentials::load)
        .ok_or_else(|| "No API key stored.".to_string())?;
    let speed = state.config.lock().unwrap().voice_speed;
    let text = "Good evening. I am at your service — this is how I sound.";
    let bytes = xkiro::tts(&key, text, voice_id, speed)
        .await
        .map_err(|e| e.to_string())?;
    let voice = state.voice.lock().unwrap();
    voice.halt();
    voice.player.speak(bytes);
    Ok(())
}
