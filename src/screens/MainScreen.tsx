import { useEffect, useMemo, useRef, useState } from "react";
import { useApp } from "../state/AppState";
import { Orb } from "../components/Orb";
import { Logo } from "../components/Logo";
import { Modal, Toasts } from "../components/Ui";
import { api } from "../lib/ipc";
import {
  IconChat,
  IconGear,
  IconList,
  IconMic,
  RingPip,
} from "../components/icons";
import type { Mode } from "../lib/types";

const MODES: { id: Mode; label: string; hint: string }[] = [
  { id: "voice", label: "Voice", hint: "Voice to voice — talk, Lopio talks back" },
  { id: "text_voice", label: "Type + speak", hint: "Type, Lopio speaks" },
  { id: "text", label: "Type", hint: "Normal chat" },
];

export function MainScreen({ onOpenSettings }: { onOpenSettings: () => void }) {
  const app = useApp();
  const { config, models } = app;
  const [input, setInput] = useState("");
  const [listening, setListening] = useState(false);
  const transcriptEnd = useRef<HTMLDivElement>(null);

  const modelLabel = useMemo(() => {
    if (!config?.model) return "No model";
    return models.find((m) => m.id === config.model)?.displayName ?? config.model;
  }, [config?.model, models]);

  useEffect(() => {
    transcriptEnd.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [app.messages.length, app.streamingText]);

  const send = async () => {
    const text = input;
    setInput("");
    await app.sendMessage(text);
  };

  const micActive = listening || app.assistantState === "listening";
  const toggleListening = async () => {
    if (micActive) {
      await api.stopListening();
      setListening(false);
    } else {
      const res = await api.startListening(app.config?.handsFree ? "handsfree" : "ptt");
      setListening(res.ok);
    }
  };

  const mode = config?.mode ?? "text";
  const modeInfo = MODES.find((m) => m.id === mode) ?? MODES[2];
  const subtitle =
    app.assistantState === "listening"
      ? app.transcript
      : app.assistantState === "speaking"
        ? "Speaking"
        : micActive
          ? "Say something"
          : "";

  const showEmpty =
    app.messages.length === 0 && !app.streamingText && app.assistantState === "idle";

  const planLabel = app.usage
    ? `${app.usage.plan ? `${app.usage.plan[0].toUpperCase()}${app.usage.plan.slice(1)} plan` : "Pay-as-you-go"} · $${app.usage.walletBalanceUsd.toFixed(2)}`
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
        <span className="chip tabular" title={config?.model ?? undefined}>
          {modelLabel}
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
            <IconChat />
          </button>
          <button title="Action log" aria-label="Action log" onClick={onOpenSettings}>
            <IconList />
          </button>
          <span style={{ flex: 1 }} />
          <button title="Settings" aria-label="Settings" onClick={onOpenSettings}>
            <IconGear />
          </button>
        </nav>

        <main className="stage">
          <div className="orb-zone">
            <Orb
              state={app.assistantState}
              micLevel={app.micLevel}
              ttsLevel={app.ttsLevel}
              subtitle={subtitle}
            />
          </div>

          <div className="transcript">
            {showEmpty && (
              <div className="transcript-empty">
                <Logo size={36} />
                <div>
                  Ask <strong>{config?.name ?? "Lopio"}</strong> anything — type below, or use
                  the microphone
                </div>
                <div className="faint">
                  {modeInfo.hint} · {modelLabel}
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
                        <span className="pip">
                          <RingPip size={12} />
                        </span>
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
                className={`btn btn-icon mic-btn ${micActive ? "listening" : ""}`}
                title={micActive ? "Stop listening" : "Push to talk"}
                onClick={() => void toggleListening()}
              >
                <IconMic />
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
                <button
                  className="btn btn-primary btn-lg"
                  disabled={!input.trim()}
                  onClick={() => void send()}
                >
                  Send
                </button>
              )}
            </div>
            <div className="composer-hint">
              <span>Enter to send · Shift+Enter for newline</span>
              <span className="tabular">{planLabel}</span>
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

      <Toasts
        error={app.error}
        notice={app.notice}
        onDismiss={() => {
          app.dismissError();
          app.dismissNotice();
        }}
      />
    </div>
  );
}
