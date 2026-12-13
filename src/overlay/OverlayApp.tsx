import { useEffect, useState } from "react";
import { AppProvider, useApp } from "../state/AppState";
import { Orb } from "../components/Orb";
import { api } from "../lib/ipc";

/**
 * Corner overlay: small transparent box with the circle, the last reply,
 * a text input, mute / stop / expand controls and a hide-from-capture toggle.
 * The window itself (frameless, always-on-top, draggable) is created by Rust;
 * position persistence happens on the Rust side too.
 */
function OverlayApp() {
  const app = useApp();
  const [input, setInput] = useState("");
  const [menu, setMenu] = useState(false);
  const { config } = app;

  const lastReply = [...app.messages].reverse().find((m) => m.role === "assistant");
  const compact = app.messages.length === 0 && !app.streamingText;

  useEffect(() => {
    // Ask Rust to apply the persisted position once mounted.
    void api.overlaySetVisible(config?.overlay.visible ?? true).catch(() => undefined);
  }, [config?.overlay.visible]);

  return (
    <div
      style={{
        width: "100vw",
        height: "100vh",
        display: "flex",
        flexDirection: "column",
        background: "rgba(7, 11, 23, 0.82)",
        border: "1px solid rgba(230,236,255,0.14)",
        borderRadius: 14,
        overflow: "hidden",
        backdropFilter: "blur(10px)",
      }}
    >
      {/* drag handle */}
      <div
        data-tauri-drag-region
        style={{
          height: 26,
          flex: "none",
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          padding: "0 8px",
          cursor: "grab",
          background: "rgba(14,21,48,0.85)",
        }}
      >
        <span style={{ fontSize: 10, letterSpacing: "0.08em", color: "#93a4d4" }}>
          {(config?.name ?? "LOPIO").toUpperCase()}
        </span>
        <span style={{ display: "flex", gap: 4 }}>
          <button
            title="Hide from stream / screen capture"
            onClick={() =>
              void api.overlaySetHideFromCapture(!(config?.overlay.hideFromCapture ?? false))
            }
            style={{
              width: 16,
              height: 16,
              borderRadius: 4,
              background: config?.overlay.hideFromCapture ? "#3B82F6" : "rgba(230,236,255,0.15)",
            }}
          />
          <button
            title="Expand main window"
            onClick={() => void api.overlayExpand()}
            style={{ color: "#93a4d4", fontSize: 11, lineHeight: 1 }}
          >
            □
          </button>
        </span>
      </div>

      <div style={{ display: "flex", gap: 8, padding: "8px 10px 4px", alignItems: "center" }}>
        <Orb
          state={app.assistantState}
          micLevel={app.micLevel}
          ttsLevel={app.ttsLevel}
        />
        <div style={{ flex: 1, minWidth: 0, fontSize: 12, lineHeight: 1.45 }}>
          {app.streamingText
            ? app.streamingText.slice(-260)
            : compact
              ? <span style={{ color: "#66749e" }}>Ask {config?.name ?? "Lopio"}…</span>
              : lastReply?.text.slice(-260)}
        </div>
      </div>

      <div style={{ marginTop: "auto", padding: 8, display: "flex", gap: 6, alignItems: "center" }}>
        <button
          className={`btn btn-icon ${app.assistantState === "listening" ? "mic-btn listening" : ""}`}
          title="Talk"
          onClick={() =>
            void (app.assistantState === "listening"
              ? api.stopListening()
              : api.startListening(config?.handsFree ? "handsfree" : "ptt"))
          }
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
            <path d="M12 1a3 3 0 0 0-3 3v8a3 3 0 0 0 6 0V4a3 3 0 0 0-3-3z" />
            <path d="M19 10v2a7 7 0 0 1-14 0v-2M12 19v4M8 23h8" />
          </svg>
        </button>
        <input
          className="input"
          style={{ flex: 1, height: 32, padding: "4px 10px" }}
          placeholder="Message…"
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && input.trim()) {
              void app.sendMessage(input);
              setInput("");
            }
          }}
        />
        <button
          className="btn btn-icon"
          title={config?.ttsMuted ? "Unmute replies" : "Mute replies"}
          onClick={() => void app.patchConfig({ ttsMuted: !config?.ttsMuted })}
        >
          {config?.ttsMuted ? "🔇" : "🔊"}
        </button>
        <button className="btn btn-icon" title="Stop" onClick={() => void app.stop()}>
          ■
        </button>
        <button className="btn btn-icon" title="Overlay settings" onClick={() => setMenu((m) => !m)}>
          ⚙
        </button>
      </div>

      {menu && (
        <div
          style={{
            position: "absolute",
            right: 8,
            bottom: 48,
            background: "#0e1530",
            border: "1px solid rgba(230,236,255,0.14)",
            borderRadius: 10,
            padding: 10,
            width: 210,
            fontSize: 12,
            display: "flex",
            flexDirection: "column",
            gap: 8,
          }}
        >
          <label style={{ display: "flex", justifyContent: "space-between", gap: 8 }}>
            Hide from capture
            <input
              type="checkbox"
              checked={config?.overlay.hideFromCapture ?? false}
              onChange={(e) => void api.overlaySetHideFromCapture(e.target.checked)}
            />
          </label>
          <button className="btn" onClick={() => void api.overlayExpand()}>
            Open full window
          </button>
        </div>
      )}
    </div>
  );
}

export default function OverlayRoot() {
  return (
    <AppProvider>
      <OverlayApp />
    </AppProvider>
  );
}
