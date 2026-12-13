import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { api, on } from "../lib/ipc";
import type { UnlistenFn } from "@tauri-apps/api/event";
import type {
  ActionEntry,
  AppConfig,
  AppState,
  AssistantState,
  ChatMessage,
  ConfirmRequest,
} from "../lib/types";

interface Store {
  ready: boolean;
  listening: boolean;
  startListening: (kind: "handsfree" | "ptt") => Promise<{ ok: boolean; error?: string }>;
  stopListening: () => Promise<void>;
  config: AppState["config"] | null;
  hasApiKey: boolean;
  models: AppState["models"];
  usage: AppState["usage"];
  assistantState: AssistantState;
  micLevel: number;
  ttsLevel: number;
  messages: ChatMessage[];
  streamingText: string;
  actions: ActionEntry[];
  confirm: ConfirmRequest | null;
  error: string | null;
  notice: string | null;
  transcript: string;
  sendMessage: (text: string) => Promise<void>;
  stop: () => Promise<void>;
  answerConfirm: (approved: boolean) => Promise<void>;
  dismissError: () => void;
  dismissNotice: () => void;
  reload: () => Promise<void>;
  patchConfig: (patch: Partial<AppConfig>) => Promise<string | null>;
}

const Ctx = createContext<Store | null>(null);

let idCounter = 0;
const nextId = () => `m${Date.now()}-${idCounter++}`;

export function AppProvider({ children }: { children: ReactNode }) {
  const [ready, setReady] = useState(false);
  const [appState, setAppState] = useState<AppState | null>(null);
  const [assistantState, setAssistantState] = useState<AssistantState>("idle");
  const [micLevel, setMicLevel] = useState(0);
  const [ttsLevel, setTtsLevel] = useState(0);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [streamingText, setStreamingText] = useState("");
  const [actions, setActions] = useState<ActionEntry[]>([]);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [transcript, setTranscript] = useState("");
  const [listening, setListening] = useState(false);
  const unlisteners = useRef<Promise<UnlistenFn[]>>(Promise.resolve([]));
  const listeningRef = useRef(false);
  listeningRef.current = listening;
  const handsFreeRef = useRef(false);
  handsFreeRef.current = appState?.config.handsFree ?? false;

  const reload = useCallback(async () => {
    try {
      const s = await api.getAppState();
      setAppState(s);
      setReady(true);
    } catch (e) {
      setError(String(e));
      setReady(true);
    }
  }, []);

  useEffect(() => {
    const jobs: Promise<UnlistenFn>[] = [];
    jobs.push(
      on("history", (p) => setMessages(p.messages)),
      on("state", (p) => setAssistantState(p.state)),
      on("audio_level", (p) => {
        if (p.source === "mic") setMicLevel(p.level);
        else setTtsLevel(p.level);
      }),
      on("assistant_delta", (p) => setStreamingText((t) => t + p.text)),
      on("assistant_message", (p) => {
        setStreamingText("");
        setMessages((ms) => [
          ...ms,
          { id: p.id || nextId(), role: "assistant", text: p.text, at: Date.now(), actions: p.actions },
        ]);
      }),
      on("action", (a) => setActions((xs) => [a, ...xs].slice(0, 500))),
      on("confirm_request", (c) => setConfirm(c)),
      on("error", (p) => setError(p.message)),
      on("notice", (p) => setNotice(p.text)),
      on("transcript", (p) => {
        setTranscript(p.text);
        if (p.final && listeningRef.current) {
          // Heard a full utterance: submit it (hands-free keeps listening).
          if (!handsFreeRef.current) setListening(false);
          void api.sendMessage(p.text).catch(() => undefined);
          setMessages((ms) => [
            ...ms,
            { id: nextId(), role: "user", text: p.text, at: Date.now() },
          ]);
        }
      }),
      on("config_changed", (p) =>
        setAppState((s) => (s ? { ...s, config: p.config } : s)),
      ),
    );
    unlisteners.current = Promise.all(jobs);
    return () => {
      unlisteners.current.then((fs) => fs.forEach((f) => f()));
    };
  }, []);

  useEffect(() => {
    void reload();
  }, [reload]);

  // Action log is fetched once and kept fresh via the `action` event.
  useEffect(() => {
    api
      .getActionLog()
      .then(setActions)
      .catch(() => undefined);
  }, []);

  const sendMessage = useCallback(async (text: string) => {
    const trimmed = text.trim();
    if (!trimmed) return;
    setTranscript("");
    setMessages((ms) => [
      ...ms,
      { id: nextId(), role: "user", text: trimmed, at: Date.now() },
    ]);
    setStreamingText("");
    try {
      const res = await api.sendMessage(trimmed);
      if (res && !res.ok && res.error) setError(res.error);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  const stop = useCallback(async () => {
    try {
      await api.stopGeneration();
    } catch {
      /* stopping is best-effort */
    }
  }, []);

  const startListening = useCallback(async (kind: "handsfree" | "ptt") => {
    const res = await api.startListening(kind);
    if (res.ok) setListening(true);
    return res;
  }, []);

  const stopListening = useCallback(async () => {
    await api.stopListening().catch(() => undefined);
    setListening(false);
  }, []);

  const answerConfirm = useCallback(async (approved: boolean) => {
    setConfirm((c) => {
      if (c) void api.resolveConfirmation(c.id, approved).catch(() => undefined);
      return null;
    });
  }, []);

  const patchConfig = useCallback(async (patch: Partial<AppConfig>) => {
    try {
      const res = await api.saveConfig(patch);
      if (res.error) return res.error;
      setAppState((s) => (s ? { ...s, config: res.config } : s));
      return null;
    } catch (e) {
      return String(e);
    }
  }, []);

  const value = useMemo<Store>(
    () => ({
      ready,
      listening,
      startListening,
      stopListening,
      config: appState?.config ?? null,
      hasApiKey: appState?.hasApiKey ?? false,
      models: appState?.models ?? [],
      usage: appState?.usage ?? null,
      assistantState,
      micLevel,
      ttsLevel,
      messages,
      streamingText,
      actions,
      confirm,
      error,
      notice,
      transcript,
      sendMessage,
      stop,
      answerConfirm,
      dismissError: () => setError(null),
      dismissNotice: () => setNotice(null),
      reload,
      patchConfig,
    }),
    [
      ready,
      listening,
      startListening,
      stopListening,
      appState,
      assistantState,
      micLevel,
      ttsLevel,
      messages,
      streamingText,
      actions,
      confirm,
      error,
      notice,
      transcript,
      sendMessage,
      stop,
      answerConfirm,
      reload,
      patchConfig,
    ],
  );

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useApp(): Store {
  const v = useContext(Ctx);
  if (!v) throw new Error("useApp outside AppProvider");
  return v;
}
