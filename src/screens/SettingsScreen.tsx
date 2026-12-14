import { useEffect, useMemo, useState } from "react";
import { useApp } from "../state/AppState";
import { Logo } from "../components/Logo";
import { Modal, Toggle } from "../components/Ui";
import { api, on } from "../lib/ipc";
import { IconPlay, RingPip } from "../components/icons";
import type { ModelInfo, SttModelSize, VoiceInfo, WebAccess } from "../lib/types";

export type Tab = "general" | "models" | "voice" | "permissions" | "mic" | "actions" | "about";

const fmtContext = (n: number) =>
  n >= 1_000_000 ? `${+(n / 1_000_000).toFixed(1)}M` : `${Math.round(n / 1000)}k`;

const fmtPrice = (v: number) => (Number.isInteger(v) ? `${v}` : v.toFixed(2));

const TABS: { id: Tab; label: string }[] = [
  { id: "general", label: "General" },
  { id: "models", label: "Models" },
  { id: "voice", label: "Voice" },
  { id: "permissions", label: "Permissions" },
  { id: "mic", label: "Microphone" },
  { id: "actions", label: "Action log" },
  { id: "about", label: "About" },
];

export function SettingsScreen({
  onBack,
  initialTab = "general",
}: {
  onBack: () => void;
  initialTab?: Tab;
}) {
  const [tab, setTab] = useState<Tab>(initialTab);
  const app = useApp();

  return (
    <div className="app-shell">
      <header className="topbar">
        <span className="topbar-title">
          <Logo size={20} />
          Settings
        </span>
        <span className="topbar-spacer" />
        <button className="btn" onClick={onBack}>
          Back to chat
        </button>
      </header>
      <div className="settings">
        <nav className="settings-nav">
          {TABS.map((t) => (
            <button
              key={t.id}
              className={tab === t.id ? "active" : ""}
              onClick={() => setTab(t.id)}
            >
              {t.label}
            </button>
          ))}
        </nav>
        <div className="settings-body">
          {tab === "general" && <GeneralTab />}
          {tab === "models" && <ModelsTab />}
          {tab === "voice" && <VoiceTab />}
          {tab === "permissions" && <PermissionsTab />}
          {tab === "mic" && <MicTab />}
          {tab === "actions" && <ActionsTab />}
          {tab === "about" && <AboutTab />}
        </div>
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
        </Modal>
      )}
    </div>
  );
}

function GeneralTab() {
  const { config, patchConfig } = useApp();
  const [name, setName] = useState(config?.name ?? "Lopio");
  const [nameErr, setNameErr] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  const saveName = async () => {
    setNameErr(null);
    setSaved(false);
    const check = await api.checkName(name.trim());
    if (!check.ok) {
      setNameErr(check.message ?? "That name isn't allowed. Try another one.");
      return;
    }
    const err = await patchConfig({ name: name.trim() });
    if (err) setNameErr(err);
    else setSaved(true);
  };

  if (!config) return null;
  return (
    <div className="settings-section">
      <h2>General</h2>

      <div className="field">
        <label className="field-label" htmlFor="s-name">
          Assistant name
        </label>
        <div style={{ display: "flex", gap: 8 }}>
          <input
            id="s-name"
            className="input"
            value={name}
            maxLength={40}
            onChange={(e) => {
              setName(e.target.value);
              setSaved(false);
            }}
            onKeyDown={(e) => e.key === "Enter" && void saveName()}
          />
          <button className="btn btn-primary" onClick={() => void saveName()}>
            Save
          </button>
        </div>
        {nameErr && <span className="error-text">{nameErr}</span>}
        {saved && <span className="success-text">Saved.</span>}
      </div>

      <div className="field">
        <label className="field-label" htmlFor="s-pers">
          Personality — how should Lopio talk to you?
        </label>
        <textarea
          id="s-pers"
          className="textarea"
          value={config.personality}
          maxLength={1500}
          placeholder="Calm British butler. Polite, quick, dry wit."
          onChange={(e) => void patchConfig({ personality: e.target.value })}
        />
        <span className="faint">
          Added inside Lopio's built-in instructions — it can change the tone, never the rules.
        </span>
      </div>

      <div className="row">
        <div className="row-text">
          <span className="row-title">Wake phrase</span>
          <span className="row-desc">Say “hey {config.name}” to start talking — off by default</span>
        </div>
        <Toggle
          on={config.wakePhrase}
          label="Wake phrase"
          onChange={(v) => void patchConfig({ wakePhrase: v })}
        />
      </div>

      <div className="row">
        <div className="row-text">
          <span className="row-title">Hands-free listening</span>
          <span className="row-desc">Keep the microphone open instead of push-to-talk</span>
        </div>
        <Toggle
          on={config.handsFree}
          label="Hands-free"
          onChange={(v) => void patchConfig({ handsFree: v })}
        />
      </div>

      <div className="row">
        <div className="row-text">
          <span className="row-title">Push-to-talk key</span>
          <span className="row-desc">Hold to talk while hands-free is off</span>
        </div>
        <input
          className="input keycap"
          style={{ width: 88 }}
          aria-label="Push-to-talk key"
          value={config.pushToTalkKey}
          maxLength={12}
          onChange={(e) => void patchConfig({ pushToTalkKey: e.target.value.toUpperCase() })}
        />
      </div>
    </div>
  );
}

function ModelsTab() {
  const { models, config, usage, patchConfig } = useApp();
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const refresh = async () => {
    setBusy(true);
    setErr(null);
    const res = await api.listModels(true);
    setBusy(false);
    if (res.error) setErr(res.error);
    else setNote(`${res.models.filter((m) => !m.hidden).length} models available for your account.`);
  };

  const choose = async (m: ModelInfo) => {
    setBusy(true);
    setErr(null);
    setNote(null);
    const t = await api.testModel(m.id);
    setBusy(false);
    if (t.hidden) {
      setNote(t.reason ?? `${m.displayName} is not available on your account — hidden.`);
      return;
    }
    if (!t.ok) {
      setErr(t.reason ?? "Test request failed.");
      return;
    }
    const e = await patchConfig({ model: m.id });
    if (e) setErr(e);
    else setNote(`${m.displayName} selected and verified.`);
  };

  const visible = useMemo(() => models.filter((m) => !m.hidden), [models]);
  const hidden = useMemo(() => models.filter((m) => m.hidden), [models]);

  return (
    <div className="settings-section">
      <h2>Models</h2>
      {usage && (
        <div className="faint tabular">
          {usage.userEmail ?? "unknown account"} ·{" "}
          {usage.plan
            ? `${usage.plan[0].toUpperCase()}${usage.plan.slice(1)} plan${usage.subscriptionActive ? " (active)" : ""}`
            : "Pay-as-you-go"}
          {" · "}${usage.walletBalanceUsd.toFixed(2)} in wallet
        </div>
      )}
      <div style={{ display: "flex", gap: 8 }}>
        <button className="btn" disabled={busy} onClick={() => void refresh()}>
          {busy ? "Working…" : "Refresh models"}
        </button>
      </div>
      {err && <div className="error-text">{err}</div>}
      {note && <div className="warning-box">{note}</div>}

      <div className="model-list" style={{ maxHeight: "none" }}>
        {visible.map((m) => (
          <button
            key={m.id}
            className={`model-row ${config?.model === m.id ? "selected" : ""}`}
            disabled={busy}
            onClick={() => void choose(m)}
          >
            <div className="grow">
              <div className="model-name">{m.displayName}</div>
              <div className="model-meta">
                {m.id} · {m.accessTier}
                {m.pricing
                  ? ` · $${fmtPrice(m.pricing.input)} in / $${fmtPrice(m.pricing.output)} out per 1M`
                  : ""}
                {m.contextLength ? ` · ${fmtContext(m.contextLength)} context` : ""}
              </div>
            </div>
            {m.capabilities.tools && m.capabilities.vision && (
              <span className="chip chip-accent">Can control PC</span>
            )}
          </button>
        ))}
        {visible.length === 0 && <div className="faint">No models to show — press Refresh models.</div>}
      </div>

      {hidden.length > 0 && (
        <>
          <h3>Hidden on your account</h3>
          {hidden.map((m) => (
            <div key={m.id} className="log-row">
              <span className="log-fail">hidden</span>
              <span>
                {m.displayName} — {m.hiddenReason ?? "not permitted for this account"}
              </span>
            </div>
          ))}
        </>
      )}
    </div>
  );
}

function VoiceTab() {
  const { config, patchConfig } = useApp();
  const [voices, setVoices] = useState<VoiceInfo[]>([]);
  const [err, setErr] = useState<string | null>(null);
  const [previewing, setPreviewing] = useState<string | null>(null);
  const [sttNote, setSttNote] = useState<string | null>(null);
  const [progress, setProgress] = useState<{ stage: string; pct: number } | null>(null);
  const [kk, setKk] = useState<{ state: number; percent: number }>({ state: 0, percent: 0 });

  useEffect(() => {
    api.getVoices().then((r) => {
      setVoices(r.voices);
      if (r.error) setErr(r.error);
    });
  }, []);

  useEffect(() => {
    let un: (() => void) | undefined;
    void on("stt_progress", (p) => setProgress(p)).then((f) => (un = f));
    return () => un?.();
  }, []);

  useEffect(() => {
    let un: (() => void) | undefined;
    let dead = false;
    void api
      .kokoroStatus()
      .then((s) => {
        if (!dead) setKk(s);
      })
      .catch(() => {});
    void on("kokoro-progress", (p) => {
      if (!dead) setKk(p);
    }).then((f) => (un = f));
    return () => {
      dead = true;
      un?.();
    };
  }, []);

  const prepareOffline = async () => {
    setKk((k) => ({ ...k, state: 1, percent: 0 }));
    const res = await api.kokoroPrepare();
    if (!res.ok) setKk({ state: 3, percent: 0 });
  };

  const preview = async (id: string) => {
    setPreviewing(id);
    const res = await api.previewVoice(id);
    setPreviewing(null);
    if (!res.ok) setErr(res.error ?? "Preview failed.");
    else {
      const e = await patchConfig({ voiceId: id });
      if (e) setErr(e);
    }
  };

  const download = async () => {
    const size = config?.sttModelSize ?? "base";
    setSttNote(null);
    const res = await api.sttDownload(size);
    if (!res.ok) setSttNote(res.error ?? "Download failed.");
    else setSttNote(`${size} model ready.`);
    setProgress(null);
  };

  if (!config) return null;
  const selected = config.voiceId;

  return (
    <div className="settings-section">
      <h2>Voice</h2>
      {err && <div className="error-text">{err}</div>}

      <div className="field">
        <span className="field-label">Voice ({voices.length} available — click to preview & select)</span>
        <div className="voice-grid">
          {voices.map((v) => (
            <button
              key={v.id}
              className={`voice-card ${selected === v.id ? "selected" : ""}`}
              onClick={() => void preview(v.id)}
            >
              <span className="grow">
                <span style={{ fontWeight: 600, display: "block" }}>{v.name}</span>
                <span className="faint">
                  {v.gender ?? "voice"}
                  {v.isVip ? " · premium" : ""}
                </span>
              </span>
              <span className="play">
                <IconPlay />
              </span>
            </button>
          ))}
          {voices.length === 0 && <div className="faint">Loading voice catalogue…</div>}
        </div>
      </div>

      <div className="row">
        <div className="row-text">
          <span className="row-title">Speech speed</span>
          <span className="row-desc">{config.voiceSpeed.toFixed(2)}×</span>
        </div>
        <input
          type="range"
          min={0.5}
          max={2}
          step={0.05}
          value={config.voiceSpeed}
          onChange={(e) => void patchConfig({ voiceSpeed: Number(e.target.value) })}
          style={{ width: 200 }}
        />
      </div>

      <div className="row">
        <div className="row-text">
          <span className="row-title">Mute replies</span>
          <span className="row-desc">Show text without speaking it</span>
        </div>
        <Toggle on={config.ttsMuted} label="Mute replies" onChange={(v) => void patchConfig({ ttsMuted: v })} />
      </div>

      <div className="row">
        <div className="row-text">
          <span className="row-title">Offline fallback voice</span>
          <span className="row-desc">
            Local Kokoro “bm_george” — replies keep speaking without internet
          </span>
        </div>
        <Toggle
          on={config.voiceOffline}
          label="Offline voice"
          onChange={(v) => void patchConfig({ voiceOffline: v })}
        />
      </div>

      {config.voiceOffline && (
        <div className="field">
          <span className="field-label">Offline voice files</span>
          {kk.state === 2 ? (
            <span className="faint">Ready — Kokoro bm_george is installed.</span>
          ) : kk.state === 1 ? (
            <>
              <div className="progress">
                <div style={{ width: `${kk.percent}%` }} />
              </div>
              <span className="faint tabular">{kk.percent}%</span>
            </>
          ) : (
            <>
              <button className="btn" onClick={() => void prepareOffline()}>
                Download offline voice (310 MB)
              </button>
              {kk.state === 3 && (
                <span className="error-text">Download failed — check your connection and try again.</span>
              )}
            </>
          )}
        </div>
      )}

      <div className="row">
        <div className="row-text">
          <span className="row-title">Transcription language</span>
          <span className="row-desc">Language for speech-to-text</span>
        </div>
        <select
          className="select"
          style={{ width: 200 }}
          value={config.sttLanguage}
          onChange={(e) => void patchConfig({ sttLanguage: e.target.value })}
        >
          <option value="auto">Detect automatically</option>
          <option value="en">English</option>
          <option value="de">German</option>
          <option value="fr">French</option>
          <option value="es">Spanish</option>
          <option value="it">Italian</option>
          <option value="pt">Portuguese</option>
          <option value="nl">Dutch</option>
          <option value="pl">Polish</option>
          <option value="el">Greek</option>
          <option value="ru">Russian</option>
          <option value="ja">Japanese</option>
          <option value="zh">Chinese</option>
        </select>
      </div>

      <div className="row">
        <div className="row-text">
          <span className="row-title">Whisper model size</span>
          <span className="row-desc">Bigger = more accurate, slower — downloads on first use</span>
        </div>
        <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
          <select
            className="select"
            style={{ width: 140 }}
            value={config.sttModelSize}
            onChange={(e) => void patchConfig({ sttModelSize: e.target.value as SttModelSize })}
          >
            <option value="tiny">tiny (~75 MB)</option>
            <option value="base">base (~148 MB)</option>
            <option value="small">small (~466 MB)</option>
          </select>
          <button className="btn" onClick={() => void download()}>
            Download
          </button>
        </div>
      </div>
      {progress && (
        <div className="field">
          <span className="faint">
            {progress.stage} — {progress.pct}%
          </span>
          <div className="progress">
            <div style={{ width: `${progress.pct}%` }} />
          </div>
        </div>
      )}
      {sttNote && <div className="faint">{sttNote}</div>}
    </div>
  );
}

function PermissionsTab() {
  const { config, patchConfig } = useApp();
  const [confirmFull, setConfirmFull] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  if (!config) return null;
  const isFull = config.permissionLevel === "full" && config.fullSystemAccess;

  return (
    <div className="settings-section">
      <h2>Permissions</h2>
      <div className="row">
        <div className="row-text">
          <span className="row-title">Current level: {isFull ? "Full system access" : "Standard"}</span>
          <span className="row-desc">
            Standard covers apps, the browser and your user folders — no system files,
            registry or admin
          </span>
        </div>
      </div>

      <div className="row">
        <div className="row-text">
          <span className="row-title">Full system access</span>
          <span className="row-desc">
            Also allows system files, the registry and elevated actions — off by default
          </span>
        </div>
        <Toggle
          on={isFull}
          label="Full system access"
          onChange={(v) => {
            if (v) setConfirmFull(true);
            else {
              void (async () => {
                const r = await api.setFullAccess(false);
                if (!r.ok) setErr(r.error ?? "Could not change the permission level.");
                else {
                  setErr(null);
                  await patchConfig({ fullSystemAccess: false, permissionLevel: "standard" });
                }
              })();
            }
          }}
        />
      </div>

      <div className="warning-box">
        Full system access lets {config.name} touch system files, the registry and
        administrator-level actions. Dangerous operations still ask for confirmation every time.
      </div>
      {err && <div className="error-text">{err}</div>}

      <div className="row">
        <div className="row-text">
          <span className="row-title">Web lookups (search & page reads)</span>
          <span className="row-desc">
            Search and fetch can charge your wallet past your plan's daily allowance
          </span>
        </div>
        <select
          className="select"
          style={{ width: 230 }}
          value={config.webAccess}
          onChange={(e) => void patchConfig({ webAccess: e.target.value as WebAccess })}
        >
          <option value="ask">Ask me first</option>
          <option value="allow">Allow without asking</option>
          <option value="browser">Read results in my browser instead</option>
        </select>
      </div>

      <div className="row">
        <div className="row-text">
          <span className="row-title">Always confirmed</span>
          <span className="row-desc">
            Deleting or overwriting files, sending messages, buying, installing, shell
            commands and starting a stream ask first, at every level
          </span>
        </div>
        <span className="chip">always on</span>
      </div>

      {confirmFull && (
        <Modal
          title="Turn on full system access?"
          onClose={() => setConfirmFull(false)}
          actions={
            <>
              <button className="btn" onClick={() => setConfirmFull(false)}>
                Cancel
              </button>
              <button
                className="btn btn-danger"
                onClick={async () => {
                  const r = await api.setFullAccess(true);
                  if (!r.ok) setErr(r.error ?? "Could not change the permission level.");
                  else {
                    setErr(null);
                    await patchConfig({ fullSystemAccess: true, permissionLevel: "full" });
                    setConfirmFull(false);
                  }
                }}
              >
                Turn it on
              </button>
            </>
          }
        >
          <p style={{ marginTop: 0 }}>
            {config.name} will be able to read and modify system files, registry keys and run
            elevated actions. Every dangerous operation still asks you first, and everything is
            written to the action log.
          </p>
        </Modal>
      )}
    </div>
  );
}

function MicTab() {
  const { config, micLevel, patchConfig } = useApp();
  const [devices, setDevices] = useState<{ id: string; label: string }[]>([]);
  const [busy, setBusy] = useState(false);
  const [heard, setHeard] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    api.getMicDevices().then(setDevices).catch(() => undefined);
  }, []);

  const test = async () => {
    if (busy) {
      setBusy(false);
      const res = await api.micTestStop();
      if (res.error) setErr(res.error);
      else setHeard(res.transcript ?? "…");
      return;
    }
    setHeard(null);
    setErr(null);
    const res = await api.micTestStart();
    if (!res.ok) setErr(res.error ?? "Could not open the microphone.");
    else setBusy(true);
  };

  if (!config) return null;
  return (
    <div className="settings-section">
      <h2>Microphone</h2>
      {err && <div className="error-text">{err}</div>}

      <div className="row">
        <div className="row-text">
          <span className="row-title">Input device</span>
          <span className="row-desc">Microphone used for voice modes</span>
        </div>
        <select
          className="select"
          style={{ width: 260 }}
          value={config.micDeviceId ?? ""}
          onChange={(e) => void patchConfig({ micDeviceId: e.target.value || null })}
        >
          <option value="">System default</option>
          {devices.map((d) => (
            <option key={d.id} value={d.id}>
              {d.label}
            </option>
          ))}
        </select>
      </div>

      <div className="row">
        <div className="row-text">
          <span className="row-title">Noise sensitivity</span>
          <span className="row-desc tabular">
            Higher ignores more background noise so Whisper doesn't invent words —{" "}
            {(config.vadSensitivity * 100).toFixed(0)}%
          </span>
        </div>
        <input
          type="range"
          min={0.1}
          max={0.9}
          step={0.05}
          value={config.vadSensitivity}
          onChange={(e) => void patchConfig({ vadSensitivity: Number(e.target.value) })}
          style={{ width: 200 }}
        />
      </div>

      <div className="row">
        <div className="row-text">
          <span className="row-title">Mic test</span>
          <span className="row-desc">Live level + what Lopio heard</span>
        </div>
        <button className={`btn ${busy ? "btn-primary" : ""}`} onClick={() => void test()}>
          {busy ? "Stop" : "Start test"}
        </button>
      </div>

      <div style={{ display: "flex", gap: 12, alignItems: "center" }}>
        <div className="level-meter">
          {Array.from({ length: 20 }, (_, i) => (
            <i
              key={i}
              style={{
                height: `${Math.max(3, micLevel * 28 * (0.35 + 0.65 * Math.abs(Math.sin(i * 0.9))))}px`,
                opacity: micLevel > 0.02 ? 1 : 0.35,
              }}
            />
          ))}
        </div>
        <span className="faint">{heard ?? (busy ? "listening…" : "")}</span>
      </div>
    </div>
  );
}

function ActionsTab() {
  const { actions } = useApp();
  return (
    <div className="settings-section">
      <h2>Action log</h2>
      <p className="faint" style={{ margin: 0 }}>
        Every action Lopio actually performed, in order — never model prose, only real tool
        results
      </p>
      <div style={{ display: "flex", gap: 8 }}>
        <button className="btn" onClick={() => void api.clearActionLog()}>
          Clear log
        </button>
        <button className="btn" onClick={() => void api.getActionLog()}>
          Reload
        </button>
      </div>
      <div className="log-list">
        {actions.map((a) => (
          <div className="log-row" key={a.id}>
            <span className="log-time">
              {new Date(a.at).toLocaleTimeString(undefined, { hour12: false })}
            </span>
            <span className={a.ok ? "log-ok" : "log-fail"}>{a.ok ? "ok" : "failed"}</span>
            <span style={{ flex: 1, display: "inline-flex", alignItems: "center", gap: 8 }}>
              <span
                style={{ color: a.ok ? "var(--success)" : "var(--danger)", display: "inline-flex" }}
              >
                <RingPip size={12} />
              </span>
              {a.label}
            </span>
            {a.detail && <span className="faint">{a.detail}</span>}
          </div>
        ))}
        {actions.length === 0 && <div className="faint">No actions yet.</div>}
      </div>
    </div>
  );
}

function AboutTab() {
  const { config, usage } = useApp();
  return (
    <div className="settings-section">
      <h2>About</h2>
      <div style={{ display: "flex", gap: 16, alignItems: "center" }}>
        <Logo size={64} />
        <div>
          <div style={{ fontSize: "var(--fs-lg)", fontWeight: 500 }}>Lopio</div>
          <div className="faint">Personal AI assistant for Windows · version 0.1.0</div>
        </div>
      </div>
      <div className="row">
        <div className="row-text">
          <span className="row-title">Assistant</span>
          <span className="row-desc">{config?.name}</span>
        </div>
      </div>
      <div className="row">
        <div className="row-text">
          <span className="row-title">Model</span>
          <span className="row-desc">{config?.model ?? "not set"}</span>
        </div>
      </div>
      <div className="row">
        <div className="row-text">
          <span className="row-title">Account</span>
          <span className="row-desc">
            {usage?.userEmail ?? "—"} · {usage?.plan ?? "pay-as-you-go"}
          </span>
        </div>
      </div>
      <p className="faint">
        The API key lives in Windows Credential Manager. Built-in instructions always run —
        only the name and personality box are user-editable.
      </p>
    </div>
  );
}
