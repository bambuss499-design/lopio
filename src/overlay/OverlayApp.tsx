import { useEffect, useState } from "react";
import { AppProvider, useApp } from "../state/AppState";
import { Orb } from "../components/Orb";
import { api } from "../lib/ipc";
import {
  IconExpand,
  IconEyeOff,
  IconGear,
  IconMic,
  IconStop,
  IconVolume,
  IconVolumeOff,
} from "../components/icons";

/**
 * Corner overlay: small transparent box with the circle, the last reply,
 * a text input, mute / stop / expand controls and a hide-from-capture toggle.
 * The window itself (frameless, always-on-top, draggable, position remembered)
 * is created by Rust; this file is only its contents.
 */
function OverlayApp() {
  const app = useApp();
  const [input, setInput] = useState("");
  const [menu, setMenu] = useState(false);
  const { config } = app;

  const lastReply = [...app.messages].reverse().find((m) => m.role === "assistant");
  const compact = app.messages.length === 0 && !app.streamingText;

  useEffect(() => {
    void api.overlaySetVisible(config?.overlay.visible ?? true).catch(() => undefined);
  }, [config?.overlay.visible]);

  return (
    <div className="overlay-shell" style={{ position: "relative" }}>
      <div
        data-tauri-drag-region
        className="overlay-head"
        style={{ cursor: "grab" }}
      >
        <span className="name">{config?.name ?? "Lopio"}</span>
        <span className="tools">
          <button
            title="Hide from stream / screen capture"
            aria-pressed={config?.overlay.hideFromCapture ?? false}
            className={config?.overlay.hideFromCapture ? "on" : ""}
            onClick={() =>
              void api.overlaySetHideFromCapture(!(config?.overlay.hideFromCapture ?? false))
            }
          >
            <IconEyeOff />
          </button>
          <button title="Expand main window" onClick={() => void api.overlayExpand()}>
            <IconExpand />
          </button>
        </span>
      </div>

      <div className="overlay-body">
        <Orb
          state={app.assistantState}
          micLevel={app.micLevel}
          ttsLevel={app.ttsLevel}
          size={72}
          caption={false}
        />
        <div className="overlay-reply">
          {app.streamingText
            ? app.streamingText
            : compact
              ? `Ask ${config?.name ?? "Lopio"}…`
              : lastReply?.text}
        </div>
      </div>

      <div className="overlay-foot">
        <button
          className={`btn btn-icon ${app.listening || app.assistantState === "listening" ? "mic-btn listening" : ""}`}
          title={app.assistantState === "listening" ? "Stop listening" : "Talk"}
          onClick={() =>
            void (app.listening || app.assistantState === "listening"
              ? app.stopListening()
              : app.startListening(config?.handsFree ? "handsfree" : "ptt"))
          }
        >
          <IconMic />
        </button>
        <input
          className="input"
          placeholder={`Message ${config?.name ?? "Lopio"}…`}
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
          {config?.ttsMuted ? <IconVolumeOff /> : <IconVolume />}
        </button>
        <button className="btn btn-icon" title="Stop" onClick={() => void app.stop()}>
          <IconStop />
        </button>
        <button
          className="btn btn-icon"
          title="Overlay settings"
          onClick={() => setMenu((m) => !m)}
        >
          <IconGear />
        </button>
      </div>

      {menu && (
        <div className="overlay-menu">
          <label>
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
