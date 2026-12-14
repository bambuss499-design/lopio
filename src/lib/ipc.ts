// Backend access layer. The default implementation talks to Rust over Tauri
// invoke/events; the dev harness (src/mock) injects an in-browser backend so
// screens can be designed and screenshotted without a Windows session.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import type {
  ActionEntry,
  AppConfig,
  AppState,
  LopioEvents,
  MicDevice,
  ModelInfo,
  SttStatus,
  UsageInfo,
  VoiceInfo,
} from "./types";

export interface Backend {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
  listen<K extends keyof LopioEvents & string>(
    event: K,
    cb: (payload: LopioEvents[K]) => void,
  ): Promise<UnlistenFn>;
}

let backend: Backend = {
  invoke: (cmd, args) => invoke(cmd, args),
  listen: (event, cb) =>
    listen(event, (e) => cb(e.payload as LopioEvents[typeof event])),
};

export function setBackend(b: Backend) {
  backend = b;
}

export function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return backend.invoke<T>(cmd, args);
}

export function on<K extends keyof LopioEvents & string>(
  event: K,
  cb: (payload: LopioEvents[K]) => void,
): Promise<UnlistenFn> {
  return backend.listen(event, cb);
}

// ---- Typed command wrappers -------------------------------------------------

export const api = {
  getAppState: () => call<AppState>("get_app_state"),
  saveConfig: (patch: Partial<AppConfig>) =>
    call<{ config: AppConfig; error?: string }>("save_config", { patch }),
  checkName: (name: string) =>
    call<{ ok: boolean; message?: string }>("check_name", { name }),
  validateApiKey: (key: string) =>
    call<{ ok: boolean; usage?: UsageInfo; error?: string }>("validate_api_key", { key }),
  setApiKey: (key: string) => call<{ ok: boolean; error?: string }>("set_api_key", { key }),
  hasApiKey: () => call<boolean>("has_api_key"),
  listModels: (refresh: boolean) =>
    call<{ models: ModelInfo[]; error?: string }>("list_models", { refresh }),
  testModel: (id: string) =>
    call<{ ok: boolean; hidden: boolean; reason?: string }>("test_model", { id }),
  sendMessage: (text: string) => call<{ ok: boolean; error?: string }>("send_message", { text }),
  stopGeneration: () => call<{ ok: boolean }>("stop_generation"),
  resolveConfirmation: (id: string, approved: boolean) =>
    call<{ ok: boolean }>("resolve_confirmation", { id, approved }),
  getActionLog: () => call<ActionEntry[]>("get_action_log"),
  clearActionLog: () => call<{ ok: boolean }>("clear_action_log"),
  getVoices: () => call<{ voices: VoiceInfo[]; error?: string }>("get_voices"),
  previewVoice: (voiceId: string) =>
    call<{ ok: boolean; error?: string }>("preview_voice", { voiceId }),
  kokoroStatus: () => call<{ state: number; percent: number }>("kokoro_status"),
  kokoroPrepare: () => call<{ ok: boolean; error?: string }>("kokoro_prepare"),
  getMicDevices: () => call<MicDevice[]>("get_mic_devices"),
  micTestStart: () => call<{ ok: boolean; error?: string }>("mic_test_start"),
  micTestStop: () => call<{ ok: boolean; transcript?: string; error?: string }>("mic_test_stop"),
  sttStatus: () => call<SttStatus>("stt_status"),
  sttDownload: (size: "tiny" | "base" | "small") =>
    call<{ ok: boolean; error?: string }>("stt_download", { size }),
  startListening: (kind: "handsfree" | "ptt") =>
    call<{ ok: boolean; error?: string }>("start_listening", { kind }),
  stopListening: () => call<{ ok: boolean }>("stop_listening"),
  setFullAccess: (enabled: boolean) =>
    call<{ ok: boolean; error?: string }>("set_full_access", { enabled }),
  overlaySetVisible: (visible: boolean) =>
    call<{ ok: boolean }>("overlay_set_visible", { visible }),
  overlaySetHideFromCapture: (hide: boolean) =>
    call<{ ok: boolean }>("overlay_set_hide_from_capture", { hide }),
  overlayExpand: () => call<{ ok: boolean }>("overlay_expand"),
  getUsage: () => call<{ usage: UsageInfo | null; error?: string }>("get_usage"),
};
