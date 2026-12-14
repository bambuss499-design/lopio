// DEV-ONLY design harness. Rendered through mock.html by the screenshot
// script (scripts/screenshot.mjs). Never referenced by index.html or
// overlay.html, so it is not part of production builds.
import type { Backend } from "../lib/ipc";
import type {
  ActionEntry,
  AppConfig,
  AppState,
  ChatMessage,
  LopioEvents,
  ModelInfo,
  VoiceInfo,
} from "../lib/types";

export type MockParams = {
  screen: "onboarding" | "main" | "settings" | "overlay";
  step: number;
  tab: string;
  scene: "idle" | "chat" | "listening" | "thinking" | "speaking";
};

const MODELS: ModelInfo[] = [
  {
    id: "openai/gpt-5.6-sol",
    displayName: "GPT-5.6 Sol",
    accessTier: "paid",
    ownedBy: "openai",
    contextLength: 400000,
    maxOutputTokens: 128000,
    pricing: { input: 1.25, output: 10 },
    capabilities: { vision: true, tools: true, reasoning: true },
    hidden: false,
  },
  {
    id: "anthropic/claude-sonnet-5",
    displayName: "Claude Sonnet 5",
    accessTier: "paid",
    ownedBy: "anthropic",
    contextLength: 200000,
    maxOutputTokens: 64000,
    pricing: { input: 3, output: 15 },
    capabilities: { vision: true, tools: true, reasoning: true },
    hidden: false,
  },
  {
    id: "z-ai/glm-5.3",
    displayName: "GLM-5.3",
    accessTier: "paid",
    ownedBy: "glm",
    contextLength: 1000000,
    maxOutputTokens: 65536,
    pricing: { input: 1.4, output: 4.4, cacheRead: 0.26 },
    capabilities: { vision: true, tools: true, reasoning: true },
    hidden: false,
  },
  {
    id: "deepseek/deepseek-v4",
    displayName: "DeepSeek V4",
    accessTier: "premium",
    ownedBy: "deepseek",
    contextLength: 256000,
    pricing: { input: 0.55, output: 2.19 },
    capabilities: { vision: false, tools: true, reasoning: true },
    hidden: false,
  },
  {
    id: "meta/llama-4-70b",
    displayName: "Llama 4 70B",
    accessTier: "free",
    ownedBy: "meta",
    contextLength: 128000,
    capabilities: { vision: false, tools: false, reasoning: false },
    hidden: false,
  },
  {
    id: "qwen/qwen3-vl-32b",
    displayName: "Qwen3 VL 32B",
    accessTier: "free",
    ownedBy: "qwen",
    contextLength: 131072,
    capabilities: { vision: true, tools: false, reasoning: false },
    hidden: true,
    hiddenReason: "Test request refused: 403 permission_denied — not included in your plan",
  },
];

const VOICES: VoiceInfo[] = [
  { id: "alfred", name: "Alfred", locale: "en", languageKey: "english", gender: "male", isVip: false, categories: ["english", "male_voice"] },
  { id: "nigel", name: "Nigel", locale: "en", languageKey: "english", gender: "male", isVip: true, categories: ["trend", "english", "male_voice"] },
  { id: "mentor", name: "Mentor", locale: "en", languageKey: "english", gender: "male", isVip: true, categories: ["trend", "english", "male_voice"] },
  { id: "serious-male", name: "Serious Male", locale: "en", languageKey: "english", gender: "male", isVip: false, categories: ["english", "male_voice"] },
  { id: "male-storyteller", name: "Male Storyteller", locale: "en", languageKey: "english", gender: "male", isVip: false, categories: ["english", "male_voice"] },
  { id: "peaceful-male", name: "Peaceful Male", locale: "en", languageKey: "english", gender: "male", isVip: false, categories: ["english", "male_voice"] },
  { id: "american-male", name: "American Male", locale: "en", languageKey: "english", gender: "male", isVip: false, categories: ["english", "male_voice"] },
  { id: "confident-male", name: "Confident Male", locale: "en", languageKey: "english", gender: "male", isVip: false, categories: ["english", "male_voice"] },
];

const HISTORY: ChatMessage[] = [
  { id: "m1", role: "user", text: "Open Paint and draw a rocket", at: Date.now() - 90000 },
  {
    id: "m2",
    role: "assistant",
    text: "Paint is open and the rocket is drawn — body, nose, fins, window and flame, all verified on screen.",
    at: Date.now() - 74000,
    actions: ["Opened Paint", "Drew rocket body", "Verified on screen"],
  },
  { id: "m3", role: "user", text: "Thanks. What's the weather like?", at: Date.now() - 40000 },
  {
    id: "m4",
    role: "assistant",
    text: "I don't have a weather tool in this build, so I won't guess. I can look it up in the browser instead — say the word.",
    at: Date.now() - 36000,
    actions: [],
  },
];

const LOG: ActionEntry[] = [
  { id: "a1", at: new Date(Date.now() - 78000).toISOString(), label: "Opened Paint", ok: true, detail: "mspaint.exe" },
  { id: "a2", at: new Date(Date.now() - 76000).toISOString(), label: "Drew rocket body", ok: true, detail: "14 stroke points" },
  { id: "a3", at: new Date(Date.now() - 75000).toISOString(), label: "Drew rocket fins", ok: true, detail: "2 strokes" },
  { id: "a4", at: new Date(Date.now() - 74000).toISOString(), label: "Screenshot verify", ok: true },
  { id: "a5", at: new Date(Date.now() - 30000).toISOString(), label: "Web search: Thessaloniki weather", ok: false, detail: "cancelled by user" },
];

function makeConfig(p: MockParams): AppConfig {
  return {
    onboarded: p.screen !== "onboarding",
    name: "Lopio",
    personality:
      "Calm British butler. Polite, quick, dry wit. Short answers when I'm busy.",
    model: "openai/gpt-5.6-sol",
    voiceId: "alfred",
    voiceSpeed: 1,
    sttLanguage: "auto",
    sttModelSize: "base",
    mode: "voice",
    permissionLevel: "standard",
    fullSystemAccess: false,
    wakePhrase: false,
    handsFree: false,
    pushToTalkKey: "F9",
    ttsMuted: false,
    voiceOffline: false,
    webAccess: "ask",
    overlay: { visible: true, hideFromCapture: false, x: null, y: null },
    micDeviceId: null,
    vadSensitivity: 0.45,
  };
}

export function createMockBackend(p: MockParams): Backend & { dispose: () => void } {
  const listeners = new Map<string, Set<(payload: unknown) => void>>();
  const timers: number[] = [];
  const emit = (event: string, payload: unknown) => {
    listeners.get(event)?.forEach((cb) => cb(payload));
  };

  // Scene playback for screenshots.
  window.setTimeout(() => {
    if (p.screen === "main") {
      if (p.scene === "chat") {
        emit("history", { messages: HISTORY });
        emit("state", { state: "idle" });
        LOG.forEach((a, i) => window.setTimeout(() => emit("action", a), 30 * i));
      } else if (p.scene === "listening") {
        emit("state", { state: "listening" });
        emit("transcript", { text: "put a trending Steam game's trailer on my screen", final: false });
        let t = 0;
        timers.push(
          window.setInterval(() => {
            t += 1;
            emit("audio_level", { level: 0.25 + 0.55 * Math.abs(Math.sin(t / 3)), source: "mic" });
          }, 90),
        );
      } else if (p.scene === "thinking") {
        emit("state", { state: "thinking" });
      } else if (p.scene === "speaking") {
        emit("history", { messages: HISTORY.slice(0, 2) });
        emit("state", { state: "speaking" });
        let t = 0;
        timers.push(
          window.setInterval(() => {
            t += 1;
            emit("audio_level", { level: 0.2 + 0.5 * Math.abs(Math.cos(t / 4)), source: "tts" });
          }, 90),
        );
      } else {
        emit("state", { state: "idle" });
      }
    } else if (p.screen === "onboarding") {
      let t = 0;
      timers.push(
        window.setInterval(() => {
          t += 1;
          emit("audio_level", { level: 0.3 + 0.4 * Math.abs(Math.sin(t / 3)), source: "mic" });
        }, 90),
      );
    }
  }, 60);

  const config = makeConfig(p);

  return {
    async invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
      switch (cmd) {
        case "get_app_state": {
          const s: AppState = {
            config,
            hasApiKey: true,
            usage: {
              plan: "pro",
              subscriptionActive: true,
              walletBalanceUsd: 42.75,
              walletHeldUsd: 0,
              userName: "Ada Lovelace",
              userEmail: "ada@example.com",
            },
            models: MODELS,
          };
          return s as T;
        }
        case "check_name":
          return { ok: true } as T;
        case "validate_api_key":
          return {
            ok: true,
            usage: {
              plan: "pro",
              subscriptionActive: true,
              walletBalanceUsd: 42.75,
              walletHeldUsd: 0,
              userName: "Ada Lovelace",
              userEmail: "ada@example.com",
            },
          } as T;
        case "set_api_key":
          return { ok: true } as T;
        case "save_config":
          return { config } as T;
        case "list_models":
          return { models: MODELS } as T;
        case "test_model":
          return { ok: true, hidden: false } as T;
        case "get_voices":
          return { voices: VOICES } as T;
        case "preview_voice":
        case "mic_test_start":
        case "stt_download":
        case "start_listening":
        case "stop_listening":
        case "stop_generation":
        case "send_message":
          return { ok: true } as T;
        case "mic_test_stop":
          return { ok: true, transcript: "open Paint and draw a rocket" } as T;
        case "get_action_log":
          return LOG as T;
        case "get_mic_devices":
          return [
            { id: "", label: "Microphone Array (Realtek)" },
            { id: "2", label: "Headset Microphone" },
          ] as T;
        case "stt_status":
          return { downloaded: ["base"], downloading: null } as T;
        case "get_usage":
          return {
            usage: {
              plan: "pro",
              subscriptionActive: true,
              walletBalanceUsd: 42.75,
              walletHeldUsd: 0,
              userName: "Ada Lovelace",
              userEmail: "ada@example.com",
            },
          } as T;
        case "overlay_set_visible":
        case "overlay_set_hide_from_capture":
        case "overlay_expand":
        case "set_full_access":
        case "clear_action_log":
        case "resolve_confirmation":
          return { ok: true } as T;
        default:
          return { ok: true } as T;
      }
    },
    async listen<K extends keyof LopioEvents & string>(
      event: K,
      cb: (payload: LopioEvents[K]) => void,
    ) {
      if (!listeners.has(event)) listeners.set(event, new Set());
      const set = listeners.get(event)!;
      const fn = cb as (payload: unknown) => void;
      set.add(fn);
      return () => set.delete(fn);
    },
    dispose() {
      timers.forEach((t) => window.clearInterval(t));
    },
  };
}
