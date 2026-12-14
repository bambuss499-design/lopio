// Shared types for the Lopio frontend ↔ Rust IPC contract.
// Rust mirrors these with serde; keep both sides in sync.

export type Mode = "voice" | "text_voice" | "text";
export type AssistantState = "idle" | "listening" | "thinking" | "speaking";
export type PermissionLevel = "standard" | "full";
export type SttModelSize = "tiny" | "base" | "small";
export type WebAccess = "ask" | "allow" | "browser";

export interface UsageInfo {
  plan: string | null;
  subscriptionActive: boolean;
  walletBalanceUsd: number;
  walletHeldUsd: number;
  userName: string | null;
  userEmail: string | null;
}

export interface ModelPricing {
  input: number;
  output: number;
  cacheRead?: number;
}

export interface ModelInfo {
  id: string;
  displayName: string;
  accessTier: "free" | "paid" | "premium";
  ownedBy: string;
  contextLength?: number;
  maxOutputTokens?: number;
  pricing?: ModelPricing;
  capabilities: { vision: boolean; tools: boolean; reasoning: boolean };
  /** True when a test request was refused (403/402) — hidden from pickers. */
  hidden: boolean;
  hiddenReason?: string;
}

export interface VoiceInfo {
  id: string;
  name: string;
  locale: string | null;
  languageKey: string | null;
  gender: string | null;
  isVip: boolean;
  categories: string[];
}

export interface OverlayConfig {
  visible: boolean;
  hideFromCapture: boolean;
  x: number | null;
  y: number | null;
}

export interface AppConfig {
  onboarded: boolean;
  name: string;
  personality: string;
  model: string | null;
  voiceId: string;
  voiceSpeed: number;
  sttLanguage: string;
  sttModelSize: SttModelSize;
  mode: Mode;
  permissionLevel: PermissionLevel;
  fullSystemAccess: boolean;
  wakePhrase: boolean;
  handsFree: boolean;
  pushToTalkKey: string;
  ttsMuted: boolean;
  voiceOffline: boolean;
  webAccess: WebAccess;
  overlay: OverlayConfig;
  micDeviceId: string | null;
  vadSensitivity: number;
}

export interface ActionEntry {
  id: string;
  at: string;
  label: string;
  ok: boolean;
  detail?: string;
}

export type ChatRole = "user" | "assistant" | "action";

export interface ChatMessage {
  id: string;
  role: ChatRole;
  text: string;
  at: number;
  /** Tool-result labels shown as short action lines (never model prose). */
  actions?: string[];
  pending?: boolean;
}

export interface AppState {
  config: AppConfig;
  hasApiKey: boolean;
  usage: UsageInfo | null;
  models: ModelInfo[];
}

export interface ConfirmRequest {
  id: string;
  tool: string;
  description: string;
}

export interface SttStatus {
  downloaded: SttModelSize[];
  downloading: SttModelSize | null;
}

export interface MicDevice {
  id: string;
  label: string;
}

/** Events pushed from Rust (Tauri event names on the right). */
export interface LopioEvents {
  "kokoro-progress": { state: number; percent: number };
  history: { messages: ChatMessage[] };
  state: { state: AssistantState };
  audio_level: { level: number; source: "mic" | "tts" };
  assistant_delta: { text: string };
  assistant_message: { id: string; text: string; actions: string[] };
  action: ActionEntry;
  confirm_request: ConfirmRequest;
  error: { message: string };
  notice: { text: string };
  transcript: { text: string; final: boolean };
  stt_progress: { stage: string; pct: number };
  tts_state: { speaking: boolean };
  config_changed: { config: AppConfig };
}
