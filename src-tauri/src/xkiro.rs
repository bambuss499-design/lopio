//! xKiro API client — every field here follows https://docs.xkiro.com.
//! Base URL https://api.xkiro.com/v1, auth header `Authorization: Bearer <key>`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;

pub const BASE_URL: &str = "https://api.xkiro.com/v1";

// ---------------------------------------------------------------------------
// IPC-facing types (camelCase on the wire)
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UsageInfo {
    pub plan: Option<String>,
    pub subscription_active: bool,
    pub wallet_balance_usd: f64,
    pub wallet_held_usd: f64,
    pub user_name: Option<String>,
    pub user_email: Option<String>,
}

impl UsageInfo {
    /// A paid plan currently in force (status `active` or `grace`).
    pub fn plan_active(&self) -> bool {
        self.subscription_active
    }
    pub fn has_deposited_wallet(&self) -> bool {
        self.wallet_balance_usd > 0.0
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModelPricing {
    pub input: f64,
    pub output: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_read: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModelCapabilities {
    pub vision: bool,
    pub tools: bool,
    pub reasoning: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub display_name: String,
    pub access_tier: String, // free | paid | premium
    pub owned_by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_length: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pricing: Option<ModelPricing>,
    pub capabilities: ModelCapabilities,
    pub hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden_reason: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub locale: Option<String>,
    pub language_key: Option<String>,
    pub gender: Option<String>,
    pub is_vip: bool,
    #[serde(default)]
    pub categories: Vec<String>,
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum ApiError {
    Unauthorized,
    RateLimited {
        retry_after: Option<u64>,
        message: String,
        should_retry: bool,
    },
    PaymentRequired(String),
    PermissionDenied(String),
    NotFound(String),
    InvalidRequest(String),
    Server(String),
    Network(String),
    Stream(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Unauthorized => write!(
                f,
                "Your xKiro API key was rejected (401). Check it in Settings."
            ),
            ApiError::RateLimited { retry_after, message, .. } => {
                if let Some(s) = retry_after {
                    write!(f, "Rate limited — wait {s}s. {message}")
                } else {
                    write!(f, "Rate limited. {message}")
                }
            }
            ApiError::PaymentRequired(m) => write!(f, "Payment required (402): {m}"),
            ApiError::PermissionDenied(m) => write!(f, "Not allowed for this account (403): {m}"),
            ApiError::NotFound(m) => write!(f, "Not found (404): {m}"),
            ApiError::InvalidRequest(m) => write!(f, "Request rejected (400): {m}"),
            ApiError::Server(m) => write!(f, "xKiro server error: {m}"),
            ApiError::Network(m) => write!(f, "Network error: {m}"),
            ApiError::Stream(m) => write!(f, "Stream error: {m}"),
        }
    }
}

fn http_client() -> Result<reqwest::Client, ApiError> {
    // Docs: set the client timeout to at least 600 seconds so the server,
    // not the client, decides when a request has run too long.
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(610))
        .build()
        .map_err(|e| ApiError::Network(e.to_string()))
}

fn auth_header(req: reqwest::RequestBuilder, key: &str) -> reqwest::RequestBuilder {
    req.header("Authorization", format!("Bearer {key}"))
}

fn parse_error_body(status: reqwest::StatusCode, headers: &reqwest::header::HeaderMap, body: &str) -> ApiError {
    let parsed: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let err = parsed.get("error");
    let message = err
        .and_then(|e| e.get("message"))
        .and_then(|m| m.as_str())
        .unwrap_or(body)
        .to_string();
    let code = err
        .and_then(|e| e.get("code"))
        .and_then(|c| c.as_str())
        .unwrap_or("")
        .to_string();

    match status.as_u16() {
        401 => ApiError::Unauthorized,
        402 => ApiError::PaymentRequired(message),
        403 => ApiError::PermissionDenied(message),
        404 => ApiError::NotFound(message),
        400 | 422 => ApiError::InvalidRequest(message),
        429 => {
            let retry_after = headers
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok());
            let should_retry = headers
                .get("x-should-retry")
                .and_then(|v| v.to_str().ok())
                .map(|v| v != "false")
                .unwrap_or(true);
            let _ = code;
            ApiError::RateLimited { retry_after, message, should_retry }
        }
        500..=599 => ApiError::Server(message),
        _ => ApiError::InvalidRequest(message),
    }
}

// ---------------------------------------------------------------------------
// Raw response shapes (tolerant parsing — additive fields are ignored)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct RawUsage {
    plan: Option<String>,
    subscription: Option<RawSubscription>,
    wallet: Option<RawWallet>,
    user: Option<RawUser>,
}

#[derive(Deserialize)]
struct RawSubscription {
    status: Option<String>,
}

#[derive(Deserialize)]
struct RawWallet {
    balance_usd: Option<String>,
    held_usd: Option<String>,
}

#[derive(Deserialize)]
struct RawUser {
    name: Option<String>,
    email: Option<String>,
}

#[derive(Deserialize)]
struct RawModels {
    data: Vec<RawModel>,
}

#[derive(Deserialize)]
struct RawModel {
    id: String,
    display_name: Option<String>,
    access_tier: Option<String>,
    owned_by: Option<String>,
    context_length: Option<u64>,
    max_output_tokens: Option<u64>,
    pricing: Option<RawPricing>,
    capabilities: Option<RawCapabilities>,
}

#[derive(Deserialize)]
struct RawPricing {
    input: Option<f64>,
    output: Option<f64>,
    cache_read: Option<f64>,
}

#[derive(Deserialize)]
struct RawCapabilities {
    vision: Option<bool>,
    tools: Option<bool>,
    reasoning: Option<bool>,
}

#[derive(Deserialize)]
struct RawVoices {
    voices: Vec<RawVoice>,
}

#[derive(Deserialize)]
struct RawVoice {
    id: String,
    name: Option<String>,
    locale: Option<String>,
    language_key: Option<String>,
    #[serde(rename = "languageKey")]
    language_key_camel: Option<String>,
    gender: Option<String>,
    is_vip: Option<bool>,
    categories: Option<Vec<String>>,
}

// ---------------------------------------------------------------------------
// Endpoints
// ---------------------------------------------------------------------------

pub async fn get_usage(key: &str) -> Result<UsageInfo, ApiError> {
    let client = http_client()?;
    let res = auth_header(client.get(format!("{BASE_URL}/usage")), key)
        .send()
        .await
        .map_err(|e| ApiError::Network(e.to_string()))?;
    let status = res.status();
    let headers = res.headers().clone();
    let body = res.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(parse_error_body(status, &headers, &body));
    }
    let raw: RawUsage = serde_json::from_str(&body).map_err(|e| ApiError::Stream(e.to_string()))?;
    let sub_active = raw
        .subscription
        .as_ref()
        .and_then(|s| s.status.as_deref())
        .map(|s| s == "active" || s == "grace")
        .unwrap_or(false);
    let plan_active = raw.plan.is_some() && sub_active;
    Ok(UsageInfo {
        plan: raw.plan,
        subscription_active: plan_active,
        wallet_balance_usd: raw
            .wallet
            .as_ref()
            .and_then(|w| w.balance_usd.as_deref())
            .and_then(|b| b.parse().ok())
            .unwrap_or(0.0),
        wallet_held_usd: raw
            .wallet
            .as_ref()
            .and_then(|w| w.held_usd.as_deref())
            .and_then(|b| b.parse().ok())
            .unwrap_or(0.0),
        user_name: raw.user.as_ref().and_then(|u| u.name.clone()),
        user_email: raw.user.as_ref().and_then(|u| u.email.clone()),
    })
}

/// GET /v1/models — public, NOT filtered by account. We filter it ourselves.
pub async fn get_models() -> Result<Vec<ModelInfo>, ApiError> {
    let client = http_client()?;
    let res = client
        .get(format!("{BASE_URL}/models"))
        .send()
        .await
        .map_err(|e| ApiError::Network(e.to_string()))?;
    let status = res.status();
    let headers = res.headers().clone();
    let body = res.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(parse_error_body(status, &headers, &body));
    }
    let raw: RawModels = serde_json::from_str(&body).map_err(|e| ApiError::Stream(e.to_string()))?;
    Ok(raw
        .data
        .into_iter()
        .map(|m| {
            let short = m.id.split('/').last().unwrap_or(&m.id).to_string();
            ModelInfo {
                display_name: m.display_name.unwrap_or(short),
                access_tier: m.access_tier.unwrap_or_else(|| "free".into()),
                owned_by: m.owned_by.unwrap_or_default(),
                context_length: m.context_length,
                max_output_tokens: m.max_output_tokens,
                pricing: m.pricing.and_then(|p| {
                    Some(ModelPricing {
                        input: p.input?,
                        output: p.output?,
                        cache_read: p.cache_read,
                    })
                }),
                capabilities: ModelCapabilities {
                    vision: m.capabilities.as_ref().and_then(|c| c.vision).unwrap_or(false),
                    tools: m.capabilities.as_ref().and_then(|c| c.tools).unwrap_or(false),
                    reasoning: m.capabilities.as_ref().and_then(|c| c.reasoning).unwrap_or(false),
                },
                id: m.id,
                hidden: false,
                hidden_reason: None,
            }
        })
        .collect())
}

/// Tier gate from the product spec:
/// free always; paid needs an active paid plan or wallet balance > 0;
/// premium needs an active paid plan or a deposited wallet balance.
pub fn tier_allowed(tier: &str, usage: Option<&UsageInfo>) -> bool {
    match tier {
        "paid" => match usage {
            Some(u) => u.plan_active() || u.has_deposited_wallet(),
            None => false,
        },
        "premium" => match usage {
            Some(u) => u.plan_active() || u.has_deposited_wallet(),
            None => false,
        },
        _ => true, // free
    }
}

/// GET /v1/audio/voices — public.
pub async fn get_voices() -> Result<Vec<VoiceInfo>, ApiError> {
    let client = http_client()?;
    let res = client
        .get(format!("{BASE_URL}/audio/voices"))
        .send()
        .await
        .map_err(|e| ApiError::Network(e.to_string()))?;
    let status = res.status();
    let headers = res.headers().clone();
    let body = res.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(parse_error_body(status, &headers, &body));
    }
    let raw: RawVoices = serde_json::from_str(&body).map_err(|e| ApiError::Stream(e.to_string()))?;
    Ok(raw
        .voices
        .into_iter()
        .map(|v| VoiceInfo {
            name: v.name.unwrap_or_else(|| v.id.clone()),
            locale: v.locale,
            language_key: v.language_key.or(v.language_key_camel),
            gender: v.gender,
            is_vip: v.is_vip.unwrap_or(false),
            categories: v.categories.unwrap_or_default(),
            id: v.id,
        })
        .collect())
}

/// Tiny test request sent before a model is saved.
pub async fn test_model(key: &str, model: &str) -> Result<(), ApiError> {
    let client = http_client()?;
    let body = json!({
        "model": model,
        "messages": [{ "role": "user", "content": "ping" }],
        "max_tokens": 16,
        "stream": false
    });
    let res = auth_header(client.post(format!("{BASE_URL}/chat/completions")), key)
        .json(&body)
        .send()
        .await
        .map_err(|e| ApiError::Network(e.to_string()))?;
    let status = res.status();
    let headers = res.headers().clone();
    let text = res.text().await.unwrap_or_default();
    if status.is_success() {
        // The body may carry a late `error` in a 200 (see docs timeouts).
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            if let Some(e) = v.get("error") {
                if !e.is_null() {
                    return Err(ApiError::Stream(
                        e.get("message").and_then(|m| m.as_str()).unwrap_or("unknown error").into(),
                    ));
                }
            }
        }
        return Ok(());
    }
    Err(parse_error_body(status, &headers, &text))
}

// ---------------------------------------------------------------------------
// Streaming chat completions (SSE)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Default)]
pub struct ChatOutcome {
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    Text(String),
    Done,
}

/// POST /v1/chat/completions with `stream: true`.
/// `on_text` is called for every content delta so the UI can render live.
pub async fn chat_stream(
    key: &str,
    body: &Value,
    mut on_text: impl FnMut(&str),
    mut should_stop: impl FnMut() -> bool,
) -> Result<ChatOutcome, ApiError> {
    let client = http_client()?;
    let res = auth_header(client.post(format!("{BASE_URL}/chat/completions")), key)
        .json(body)
        .send()
        .await
        .map_err(|e| ApiError::Network(e.to_string()))?;

    let status = res.status();
    if !status.is_success() {
        let headers = res.headers().clone();
        let text = res.text().await.unwrap_or_default();
        return Err(parse_error_body(status, &headers, &text));
    }

    use futures_util::StreamExt;
    let mut stream = res.bytes_stream();
    let mut buffer = String::new();
    let mut outcome = ChatOutcome::default();
    // Tool calls arrive as deltas keyed by index.
    let mut tc: HashMap<u32, ToolCall> = HashMap::new();
    let mut tc_order: Vec<u32> = Vec::new();

    'outer: while let Some(chunk) = stream.next().await {
        if should_stop() {
            // Dropping the response closes the connection; xKiro aborts the
            // upstream request and stops the bill (see docs: cancelling).
            break 'outer;
        }
        let bytes = chunk.map_err(|e| ApiError::Network(e.to_string()))?;
        buffer.push_str(&String::from_utf8_lossy(&bytes));
        // Events are separated by a blank line; keep the tail (a boundary can
        // land mid-event).
        let events: Vec<String> = buffer.split("\n\n").map(|s| s.to_string()).collect();
        buffer = events.last().cloned().unwrap_or_default();
        for event in &events[..events.len().saturating_sub(1)] {
            let line = event
                .lines()
                .find(|l| l.starts_with("data:"))
                .map(|l| l[5..].trim().to_string());
            let Some(payload) = line else { continue };
            if payload == "[DONE]" {
                break 'outer;
            }
            let Ok(json) = serde_json::from_str::<Value>(&payload) else {
                continue;
            };
            if let Some(err) = json.get("error") {
                if !err.is_null() {
                    return Err(ApiError::Stream(
                        err.get("message")
                            .and_then(|m| m.as_str())
                            .unwrap_or("stream error")
                            .to_string(),
                    ));
                }
            }
            // Usage frames carry an empty `choices` array.
            let Some(choice) = json.get("choices").and_then(|c| c.get(0)) else {
                continue;
            };
            if let Some(delta) = choice.get("delta") {
                if let Some(content) = delta.get("content").and_then(|c| c.as_str()) {
                    if !content.is_empty() {
                        on_text(content);
                        outcome.text.push_str(content);
                    }
                }
                if let Some(tcs) = delta.get("tool_calls").and_then(|t| t.as_array()) {
                    for t in tcs {
                        let idx = t.get("index").and_then(|i| i.as_u64()).unwrap_or(0) as u32;
                        if !tc.contains_key(&idx) {
                            tc.insert(
                                idx,
                                ToolCall { id: String::new(), name: String::new(), arguments: String::new() },
                            );
                            tc_order.push(idx);
                        }
                        let entry = tc.get_mut(&idx).unwrap();
                        if let Some(id) = t.get("id").and_then(|i| i.as_str()) {
                            if !id.is_empty() {
                                entry.id = id.to_string();
                            }
                        }
                        if let Some(f) = t.get("function") {
                            if let Some(n) = f.get("name").and_then(|n| n.as_str()) {
                                entry.name.push_str(n);
                            }
                            if let Some(a) = f.get("arguments").and_then(|a| a.as_str()) {
                                entry.arguments.push_str(a);
                            }
                        }
                    }
                }
            }
            if let Some(fr) = choice.get("finish_reason").and_then(|f| f.as_str()) {
                outcome.finish_reason = Some(fr.to_string());
            }
        }
    }

    tc_order.sort();
    for idx in tc_order {
        if let Some(mut call) = tc.remove(&idx) {
            if call.id.is_empty() {
                call.id = format!("call_{idx}");
            }
            outcome.tool_calls.push(call);
        }
    }
    Ok(outcome)
}

/// POST /v1/audio/speech — raw audio bytes (docs: response body is the audio).
pub async fn tts(
    key: &str,
    text: &str,
    voice: &str,
    speed: f64,
) -> Result<Vec<u8>, ApiError> {
    let client = http_client()?;
    let body = json!({
        "model": "xkiro-voice",
        "input": text,
        "voice": voice,
        "speed": speed,
        "response_format": "mp3"
    });
    let res = auth_header(client.post(format!("{BASE_URL}/audio/speech")), key)
        .json(&body)
        .send()
        .await
        .map_err(|e| ApiError::Network(e.to_string()))?;
    let status = res.status();
    if !status.is_success() {
        let headers = res.headers().clone();
        let text = res.text().await.unwrap_or_default();
        return Err(parse_error_body(status, &headers, &text));
    }
    res.bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|e| ApiError::Network(e.to_string()))
}

/// Non-streaming helper for small requests (search/fetch/test).
pub async fn post_json(key: &str, path: &str, body: &Value) -> Result<Value, ApiError> {
    let client = http_client()?;
    let res = auth_header(client.post(format!("{BASE_URL}{path}")), key)
        .json(body)
        .send()
        .await
        .map_err(|e| ApiError::Network(e.to_string()))?;
    let status = res.status();
    let headers = res.headers().clone();
    let text = res.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(parse_error_body(status, &headers, &text));
    }
    serde_json::from_str(&text).map_err(|e| ApiError::Stream(e.to_string()))
}
