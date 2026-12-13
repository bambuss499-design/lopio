//! Speech to text: local whisper.cpp (whisper-rs) with an energy VAD so
//! silence and background noise never reach the model (which would make it
//! invent words). Model downloads on first use with progress events.

use crate::store::LopioState;
use serde_json::json;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const MODEL_BASE_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

const SAMPLE_RATE: u32 = 16_000;
const FRAME_MS: usize = 20;
const FRAME_LEN: usize = SAMPLE_RATE as usize * FRAME_MS / 1000; // 320

pub fn model_dir(data_dir: &PathBuf) -> PathBuf {
    data_dir.join("models")
}

pub fn model_path(data_dir: &PathBuf, size: &str) -> PathBuf {
    model_dir(data_dir).join(format!("ggml-{size}.bin"))
}

pub fn model_url(size: &str) -> String {
    format!("{MODEL_BASE_URL}/ggml-{size}.bin")
}

// ---------------------------------------------------------------------------
// Commands / handles
// ---------------------------------------------------------------------------

pub enum SttCmd {
    Start {
        wake: Option<String>,
        language: Option<String>,
        auto_stop: bool,
        device: Option<String>,
    },
    Stop {
        /// Mic test: reply with whatever was heard (possibly "").
        reply: Option<tokio::sync::oneshot::Sender<String>>,
    },
}

#[derive(Clone)]
pub struct SttHandle {
    cmd_tx: mpsc::Sender<SttCmd>,
    active: Arc<AtomicBool>,
}

impl SttHandle {
    pub fn active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }
}

impl SttHandle {
    pub fn start(
        &self,
        wake: Option<String>,
        language: Option<String>,
        auto_stop: bool,
        device: Option<String>,
    ) -> Result<(), String> {
        self.cmd_tx
            .send(SttCmd::Start { wake, language, auto_stop, device })
            .map_err(|e| e.to_string())
    }

    pub fn stop(&self, reply: Option<tokio::sync::oneshot::Sender<String>>) -> Result<(), String> {
        self.cmd_tx.send(SttCmd::Stop { reply }).map_err(|e| e.to_string())
    }
}

// ---------------------------------------------------------------------------
// Model download (async, called from commands)
// ---------------------------------------------------------------------------

pub async fn download_model(app: &AppHandle, size: &str) -> Result<(), String> {
    let state = app.state::<LopioState>();
    let path = model_path(&state.data_dir, size);
    if path.exists() && path.metadata().map(|m| m.len() > 5_000_000).unwrap_or(false) {
        return Ok(());
    }
    std::fs::create_dir_all(model_dir(&state.data_dir)).map_err(|e| e.to_string())?;

    let url = model_url(size);
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let res = client.get(&url).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("Model download failed: HTTP {}", res.status()));
    }
    let total = res.content_length().unwrap_or(0);
    let tmp = path.with_extension("bin.part");
    let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    use futures_util::StreamExt;
    let mut stream = res.bytes_stream();
    let mut got: u64 = 0;
    let mut last_pct = 0u64;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut file, &chunk).map_err(|e| e.to_string())?;
        got += chunk.len() as u64;
        if total > 0 {
            let pct = got * 100 / total;
            if pct >= last_pct + 2 || pct >= 100 {
                last_pct = pct;
                let _ = app.emit(
                    "stt_progress",
                    json!({ "stage": format!("Downloading Whisper {size}"), "pct": pct }),
                );
            }
        }
    }
    drop(file);
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    let _ = app.emit("stt_progress", json!({ "stage": "Ready", "pct": 100 }));
    Ok(())
}

// ---------------------------------------------------------------------------
// Worker thread: capture → VAD → whisper
// ---------------------------------------------------------------------------

struct Vad {
    noise_floor: f32,
    threshold_mult: f32,
    above: u32,
    below: u32,
    in_speech: bool,
    roll: Vec<f32>,
}

impl Vad {
    fn new(sensitivity: f32) -> Vad {
        Vad {
            noise_floor: 0.01,
            // Higher sensitivity setting ⇒ stricter threshold (ignores more
            // background noise, per the Settings copy).
            threshold_mult: 2.0 + sensitivity.clamp(0.1, 0.9) * 8.0,
            above: 0,
            below: 0,
            in_speech: false,
            roll: Vec::new(),
        }
    }
}

struct Session {
    wake: Option<String>,
    language: Option<String>,
    auto_stop: bool,
    sensitivity: f32,
    input_rate: u32,
    vad: Vad,
    /// Resampler state: sample before the current chunk + fractional position
    /// of the next output sample (in input-sample units, rebased per chunk).
    prev: f32,
    phase: f64,
    /// Current 20ms frame being assembled at 16k.
    frame: Vec<f32>,
    /// The utterance in progress (16k mono).
    utterance: Vec<f32>,
    /// Most recent completed utterance text (for the mic test).
    last_text: String,
    last_level: f32,
    level_at: Instant,
}

struct Worker {
    app: AppHandle,
    cmd_rx: mpsc::Receiver<SttCmd>,
    audio_rx: mpsc::Receiver<Vec<f32>>,
    /// Sender handed to the cpal callback (and to build_capture).
    callback_tx: mpsc::Sender<Vec<f32>>,
    tts_active: Arc<AtomicBool>,
    active: Arc<AtomicBool>,
    stream: Option<cpal::Stream>,
    session: Option<Session>,
    ctx: Option<(String, whisper_rs::WhisperContext)>,
}

impl SttHandle {
    /// Spawn the worker. Returns the handle plus the audio sender that the
    /// cpal callback will push samples into.
    pub fn spawn(
        app: AppHandle,
        tts_active: Arc<AtomicBool>,
    ) -> (SttHandle, mpsc::Sender<Vec<f32>>) {
        let (cmd_tx, cmd_rx) = mpsc::channel::<SttCmd>();
        let (audio_tx, audio_rx) = mpsc::channel::<Vec<f32>>();
        let active = Arc::new(AtomicBool::new(false));
        let handle = SttHandle { cmd_tx, active: active.clone() };
        let worker_tx = audio_tx.clone();
        std::thread::spawn(move || {
            let mut worker = Worker::new(app, cmd_rx, audio_rx, worker_tx, tts_active, active);
            worker.run();
        });
        (handle, audio_tx)
    }
}

impl Worker {
    fn new(
        app: AppHandle,
        cmd_rx: mpsc::Receiver<SttCmd>,
        audio_rx: mpsc::Receiver<Vec<f32>>,
        callback_tx: mpsc::Sender<Vec<f32>>,
        tts_active: Arc<AtomicBool>,
        active: Arc<AtomicBool>,
    ) -> Worker {
        Worker {
            app,
            cmd_rx,
            audio_rx,
            callback_tx,
            tts_active,
            active,
            stream: None,
            session: None,
            ctx: None,
        }
    }

    fn run(&mut self) {
        loop {
            while let Ok(cmd) = self.cmd_rx.try_recv() {
                match cmd {
                    SttCmd::Start { wake, language, auto_stop, device } => {
                        self.start_session(wake, language, auto_stop, device);
                    }
                    SttCmd::Stop { reply } => self.stop_session(reply),
                }
            }

            let mut budget = 40;
            while budget > 0 {
                match self.audio_rx.try_recv() {
                    Ok(chunk) => {
                        self.on_audio(chunk);
                        budget -= 1;
                    }
                    Err(_) => break,
                }
            }

            if let Some(session) = &mut self.session {
                if session.level_at.elapsed() >= Duration::from_millis(90) {
                    session.level_at = Instant::now();
                    let level = if self.tts_active.load(Ordering::SeqCst) {
                        0.0
                    } else {
                        session.last_level
                    };
                    let _ = self
                        .app
                        .emit("audio_level", json!({ "level": level, "source": "mic" }));
                }
            }

            std::thread::sleep(Duration::from_millis(8));
        }
    }

    fn start_session(
        &mut self,
        wake: Option<String>,
        language: Option<String>,
        auto_stop: bool,
        device: Option<String>,
    ) {
        self.stream = None;
        let sensitivity = self
            .app
            .state::<LopioState>()
            .config
            .lock()
            .unwrap()
            .vad_sensitivity as f32;
        let sender = self.callback_tx.clone();
        match build_capture(&self.app, device, sender) {
            Ok((stream, rate)) => {
                self.stream = Some(stream);
                self.session = Some(Session {
                    wake,
                    language,
                    auto_stop,
                    sensitivity,
                    input_rate: rate,
                    vad: Vad::new(sensitivity),
                    prev: 0.0,
                    phase: 0.0,
                    frame: Vec::with_capacity(FRAME_LEN * 2),
                    utterance: Vec::new(),
                    last_text: String::new(),
                    last_level: 0.0,
                    level_at: Instant::now(),
                });
            }
            Err(e) => {
                self.active.store(false, Ordering::SeqCst);
                let _ = self.app.emit("error", json!({ "message": e }));
            }
        }
        if self.session.is_some() {
            self.active.store(true, Ordering::SeqCst);
        }
    }

    fn stop_session(&mut self, reply: Option<tokio::sync::oneshot::Sender<String>>) {
        self.active.store(false, Ordering::SeqCst);
        let session = self.session.take();
        self.stream = None; // stops capture
        let _ = self
            .app
            .emit("audio_level", json!({ "level": 0.0, "source": "mic" }));
        let Some(mut session) = session else {
            if let Some(tx) = reply {
                let _ = tx.send(String::new());
            }
            return;
        };

        let mut pcm = std::mem::take(&mut session.utterance);
        if pcm.len() < SAMPLE_RATE as usize / 4 {
            pcm.clear(); // too short to be words
        }
        let text = if pcm.is_empty() {
            session.last_text.clone()
        } else {
            self.transcribe(&pcm, session.language.as_deref())
                .unwrap_or_default()
        };
        if let Some(tx) = reply {
            let _ = tx.send(text);
        }
    }

    fn on_audio(&mut self, chunk: Vec<f32>) {
        // Never hear ourselves.
        if self.tts_active.load(Ordering::SeqCst) {
            if let Some(s) = &mut self.session {
                s.frame.clear();
                s.vad.above = 0;
                s.vad.below = 0;
                if s.vad.in_speech {
                    s.vad.in_speech = false;
                    let pcm = std::mem::take(&mut s.utterance);
                    drop(s);
                    self.transcribe_and_submit(pcm, true);
                }
            }
            return;
        }
        let Some(session) = &mut self.session else { return };

        // Linear resample the device rate down to 16k mono.
        let in_rate = session.input_rate as f64;
        let step = in_rate / SAMPLE_RATE as f64;
        let mut out: Vec<f32> = Vec::with_capacity(chunk.len() + 8);
        let mut phase = session.phase;
        for (i, &s) in chunk.iter().enumerate() {
            let x1 = (i + 1) as f64; // s sits here
            while phase <= x1 {
                let a = if i == 0 { session.prev } else { chunk[i - 1] };
                let t = (phase - (x1 - 1.0)) as f32;
                out.push(a + (s - a) * t);
                phase += step;
            }
        }
        if let Some(&last) = chunk.last() {
            session.prev = last;
        }
        session.phase = phase - chunk.len() as f64;

        session.frame.extend_from_slice(&out);
        let mut frames: Vec<Vec<f32>> = Vec::new();
        while session.frame.len() >= FRAME_LEN {
            frames.push(session.frame.drain(..FRAME_LEN).collect());
        }
        drop(session);
        for frame in frames {
            self.vad_step(frame);
        }
    }

    fn vad_step(&mut self, frame: Vec<f32>) {
        let rms = {
            let sum: f32 = frame.iter().map(|s| s * s).sum();
            (sum / frame.len() as f32).sqrt()
        };
        let session = self.session.as_mut().unwrap();
        session.last_level = (rms * 6.0).clamp(0.0, 1.0);

        let threshold = (session.vad.noise_floor * session.vad.threshold_mult).max(0.008);
        let speaking = rms > threshold;

        if !session.vad.in_speech {
            session.vad.noise_floor =
                (session.vad.noise_floor * 0.99 + rms * 0.01).clamp(0.002, 0.2);
            session.vad.roll.extend_from_slice(&frame);
            let keep = SAMPLE_RATE as usize * 400 / 1000;
            if session.vad.roll.len() > keep {
                let excess = session.vad.roll.len() - keep;
                session.vad.roll.drain(..excess);
            }
            if speaking {
                session.vad.above += 1;
                if session.vad.above >= 3 {
                    session.vad.in_speech = true;
                    session.vad.below = 0;
                    session.utterance.clear();
                    session.utterance.extend_from_slice(&session.vad.roll);
                }
            } else {
                session.vad.above = 0;
            }
        } else {
            session.utterance.extend_from_slice(&frame);
            if speaking {
                session.vad.below = 0;
            } else {
                session.vad.below += 1;
            }
            let speech_ended = session.vad.below >= 45; // 900ms of quiet
            let too_long = session.utterance.len() > SAMPLE_RATE as usize * 30;
            if speech_ended || too_long {
                session.vad.in_speech = false;
                session.vad.above = 0;
                session.vad.below = 0;
                let pcm = std::mem::take(&mut session.utterance);
                drop(session);
                self.transcribe_and_submit(pcm, false);
            }
        }
    }

    /// Transcribe a finished utterance, apply the wake phrase, emit it.
    fn transcribe_and_submit(&mut self, pcm: Vec<f32>, from_tts_cut: bool) {
        if pcm.len() < SAMPLE_RATE as usize * 3 / 10 {
            return; // under 300ms — clicks and noise
        }
        let (language, wake, auto_stop) = match &self.session {
            Some(s) => (s.language.clone(), s.wake.clone(), s.auto_stop),
            None => return,
        };
        let text = self
            .transcribe(&pcm, language.as_deref())
            .unwrap_or_default()
            .trim()
            .to_string();
        if text.is_empty() {
            if auto_stop && !from_tts_cut {
                self.stop_session(None);
            }
            return;
        }

        let submit = match &wake {
            Some(wake) => {
                let norm = |s: &str| -> String {
                    s.chars()
                        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
                        .collect::<String>()
                        .to_lowercase()
                };
                let ntext = norm(&text);
                let nwake = norm(wake);
                ntext
                    .strip_prefix(nwake.trim())
                    .map(|rest| rest.trim().to_string())
                    .unwrap_or_default()
            }
            None => text.clone(),
        };

        if submit.is_empty() {
            return; // waiting for the wake phrase — keep listening
        }

        let _ = self
            .app
            .emit("transcript", json!({ "text": submit.clone(), "final": true }));
        if let Some(session) = &mut self.session {
            session.last_text = submit;
        }
        if auto_stop && !from_tts_cut {
            self.stop_session(None);
        }
    }

    fn transcribe(&mut self, pcm: &[f32], language: Option<&str>) -> Option<String> {
        let (path, size) = {
            let state = self.app.state::<LopioState>();
            let cfg = state.config.lock().unwrap();
            let size = match cfg.stt_model_size {
                crate::config::SttModelSize::Tiny => "tiny",
                crate::config::SttModelSize::Base => "base",
                crate::config::SttModelSize::Small => "small",
            };
            (model_path(&state.data_dir, size).to_string_lossy().to_string(), size.to_string())
        };

        if self.ctx.as_ref().map(|(s, _)| *s != size).unwrap_or(true) {
            if !std::path::Path::new(&path).exists() {
                let _ = self.app.emit(
                    "error",
                    json!({ "message": "The speech model isn't downloaded yet — press Download in Settings." }),
                );
                return None;
            }
            match whisper_rs::WhisperContext::new_with_params(
                &path,
                whisper_rs::WhisperContextParameters::default(),
            ) {
                Ok(ctx) => self.ctx = Some((size, ctx)),
                Err(e) => {
                    let _ = self
                        .app
                        .emit("error", json!({ "message": format!("Whisper load failed: {e}") }));
                    return None;
                }
            }
        }
        let ctx = &self.ctx.as_ref()?.1;
        let mut state = ctx.create_state().ok()?;
        let mut params =
            whisper_rs::FullParams::new(whisper_rs::SamplingStrategy::Greedy { best_of: 1 });
        params.set_no_timestamps(true);
        params.set_n_threads(4);
        params.set_suppress_blank(true);
        match language {
            Some(lang) => params.set_language(Some(lang)),
            None => {
                params.set_language(None);
                params.set_detect_language(true);
            }
        }
        state.full(params, pcm).ok()?;
        let n = state.full_n_segments().ok()?;
        let mut text = String::new();
        for i in 0..n {
            if let Ok(seg) = state.full_get_segment_text(i) {
                text.push_str(&seg);
            }
        }
        Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}

// ---------------------------------------------------------------------------
// Capture setup
// ---------------------------------------------------------------------------

fn build_capture(
    app: &AppHandle,
    device: Option<String>,
    sender: mpsc::Sender<Vec<f32>>,
) -> Result<(cpal::Stream, u32), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    let state = app.state::<LopioState>();
    let preferred = device.or_else(|| state.config.lock().unwrap().mic_device_id.clone());

    let host = cpal::default_host();
    let input_device = match &preferred {
        Some(id) => host
            .input_devices()
            .map_err(|e| e.to_string())?
            .find(|d| d.name().map(|n| n == *id).unwrap_or(false))
            .ok_or_else(|| format!("Microphone not found: {id}"))?,
        None => host
            .default_input_device()
            .ok_or_else(|| "No microphone found".to_string())?,
    };

    let supported = input_device.default_input_config().map_err(|e| e.to_string())?;
    let rate = supported.sample_rate().0;
    let channels = supported.channels() as usize;
    let stream_config: cpal::StreamConfig = supported.clone().into();

    macro_rules! mono_cb {
        ($t:ty, $scale:expr) => {
            move |data: &[$t], _: &cpal::InputCallbackInfo| {
                let mono: Vec<f32> = if channels <= 1 {
                    data.iter().map(|&v| $scale(v)).collect()
                } else {
                    data.chunks(channels)
                        .map(|c| c.iter().map(|&v| $scale(v)).sum::<f32>() / c.len() as f32)
                        .collect()
                };
                let _ = sender.send(mono);
            }
        };
    }

    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => input_device.build_input_stream(
            &stream_config,
            mono_cb!(f32, |v: f32| v),
            |err| {
                let _ = err;
            },
            None,
        ),
        cpal::SampleFormat::I16 => input_device.build_input_stream(
            &stream_config,
            mono_cb!(i16, |v: i16| v as f32 / 32768.0),
            |err| {
                let _ = err;
            },
            None,
        ),
        cpal::SampleFormat::U16 => input_device.build_input_stream(
            &stream_config,
            mono_cb!(u16, |v: u16| (v as f32 - 32768.0) / 32768.0),
            |err| {
                let _ = err;
            },
            None,
        ),
        other => return Err(format!("Unsupported microphone format: {other:?}")),
    }
    .map_err(|e| format!("Microphone stream failed: {e}"))?;

    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, rate))
}

/// List microphones for Settings (id = device name).
pub fn list_devices() -> Vec<(String, String)> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::default_host();
    let mut out = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for d in devices {
            if let Ok(name) = d.name() {
                out.push((name.clone(), name));
            }
        }
    }
    out
}
