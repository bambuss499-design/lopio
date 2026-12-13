import { useEffect, useRef, useState } from "react";
import { useApp } from "../state/AppState";
import { Orb } from "../components/Orb";
import { Logo } from "../components/Logo";
import { Modal, Toasts } from "../components/Ui";
import { api } from "../lib/ipc";
import type { Mode } from "../lib/types";

const MODES: { id: Mode; label: string; hint: string }[] = [
  { id: "voice", label: "Voice → voice", hint: "Talk, Lopio talks back" },
  { id: "text_voice", label: "Type → voice", hint: "Type, Lopio speaks" },
  { id: "text", label: "Type → type", hint: "Normal chat" },
];

export function MainScreen({ onOpenSettings }: { onOpenSettings: () => void }) {
  const app = useApp();
  const { config } = app;
  const [input, setInput] = useState("");
  const [listening, setListening] = useState(false);
  const transcriptEnd = useRef<HTMLDivElement>(null);

  useEffect(() => {
    transcriptEnd.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [app.messages.length, app.streamingText]);

  const send = async () => {
    const text = input;
    setInput("");
    await app.sendMessage(text);
  };

  const toggleListening = async () => {
    if (listening) {
      await api.stopListening();
      setListening(false);
    } else {
      const res = await api.startListening(app.config?.handsFree ? "handsfree" : "ptt");
      setListening(res.ok);
    }
  };

  const mode = config?.mode ?? "text";
  const subtitle =
    app.assistantState === "idle"
      ? listening
        ? "Say something"
        : ""
      : app.assistantState === "listening"
        ? app.transcript || "…"
        : app.assistantState === "speaking"
          ? "Speaking"
          : "";

  return (
    <div className="app-shell">
      <header className="topbar">
        <span className="topbar-title">
          <Logo size={20} />
          {config?.name ?? "Lopio"}
        </span>
        <div className="seg" role="tablist" aria-label="Mode">
          {MODES.map((m) => (
            <button
              key={m.id}
              role="tab"
              aria-selected={mode === m.id}
              className={mode === m.id ? "active" : ""}
              title={m.hint}
              onClick={() => void app.patchConfig({ mode: m.id })}
            >
              {m.label}
            </button>
          ))}
        </div>
        <span className="topbar-spacer" />
        <span className="chip chip-muted" title={config?.model ?? undefined}>
          {config?.model ?? "no model"}
        </span>
        <button
          className="btn btn-ghost"
          title="Corner overlay"
          onClick={() => void api.overlaySetVisible(!(config?.overlay.visible ?? false))}
        >
          Overlay
        </button>
        <button className="btn btn-ghost" onClick={onOpenSettings}>
          Settings
        </button>
      </header>

      <div className="main-row">
        <nav className="rail" aria-label="Sections">
          <button className="active" title="Chat" aria-label="Chat">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
              <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" />
            </svg>
          </button>
          <button title="Action log" aria-label="Action log" onClick={onOpenSettings}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
              <path d="M4 6h16M4 12h16M4 18h10" />
            </svg>
          </button>
          <span style={{ flex: 1 }} />
          <button title="Settings" aria-label="Settings" onClick={onOpenSettings}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
              <circle cx="12" cy="12" r="3" />
              <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" />
            </svg>
          </button>
        </nav>

        <main className="stage">
          <div className="orb-zone">
            <Orb state={app.assistantState} micLevel={app.micLevel} ttsLevel={app.ttsLevel} subtitle={subtitle} />
          </div>

          <div className="transcript">
            {app.messages.length === 0 && !app.streamingText && (
              <div className="transcript-empty">
                <Logo size={36} />
                <div>
                  Ask <strong>{config?.name ?? "Lopio"}</strong> anything — type below, or use the
                  microphone.
                </div>
                <div className="faint">
                  {MODES.find((m) => m.id === mode)?.hint} · model {config?.model ?? "not set"}
                </div>
              </div>
            )}
            {app.messages.map((m) => (
              <div key={m.id} style={{ display: "contents" }}>
                <div className={`msg ${m.role === "user" ? "msg-user" : "msg-assistant"}`}>
                  {m.text}
                </div>
                {m.actions && m.actions.length > 0 && (
                  <div className="msg-actions">
                    {m.actions.map((a, i) => (
                      <span className="action-line" key={i}>
                        {a}
                      </span>
                    ))}
                  </div>
                )}
              </div>
            ))}
            {app.streamingText && (
              <div className="msg msg-assistant">{app.streamingText}</div>
            )}
            <div ref={transcriptEnd} />
          </div>

          <div className="composer">
            <div className="composer-row">
              <button
                className={`btn btn-icon mic-btn ${listening ? "listening" : ""}`}
                title={listening ? "Stop listening" : "Push to talk"}
                onClick={() => void toggleListening()}
              >
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
                  <path d="M12 1a3 3 0 0 0-3 3v8a3 3 0 0 0 6 0V4a3 3 0 0 0-3-3z" />
                  <path d="M19 10v2a7 7 0 0 1-14 0v-2M12 19v4M8 23h8" />
                </svg>
              </button>
              <textarea
                className="input composer-input"
                rows={1}
                placeholder={`Message ${config?.name ?? "Lopio"}…`}
                value={input}
                onChange={(e) => setInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey) {
                    e.preventDefault();
                    void send();
                  }
                }}
              />
              {app.assistantState === "thinking" || app.streamingText ? (
                <button className="btn btn-danger btn-lg" onClick={() => void app.stop()}>
                  Stop
                </button>
              ) : (
                <button className="btn btn-primary btn-lg" disabled={!input.trim()} onClick={() => void send()}>
                  Send
                </button>
              )}
            </div>
            <div className="composer-hint">
              <span>Enter to send · Shift+Enter for a new line</span>
              <span>
                {app.usage
                  ? `Plan ${app.usage.plan ?? "pay-as-you-go"} · $${app.usage.walletBalanceUsd.toFixed(2)} wallet`
                  : ""}
              </span>
            </div>
          </div>
        </main>
      </div>

      {app.confirm && (
        <Modal
          title="Allow this action?"
          onClose={() => void app.answerConfirm(false)}
          actions={
            <>
              <button className="btn" onClick={() => void app.answerConfirm(false)}>
                Deny
              </button>
              <button className="btn btn-primary" onClick={() => void app.answerConfirm(true)}>
                Allow
              </button>
            </>
          }
        >
          <p style={{ margin: 0 }}>{app.confirm.description}</p>
          <p className="faint" style={{ margin: 0 }}>
            Tool: {app.confirm.tool}
          </p>
        </Modal>
      )}

      <Toasts error={app.error} notice={app.notice} onDismiss={() => { app.dismissError(); app.dismissNotice(); }} />
    </div>
  );
}
