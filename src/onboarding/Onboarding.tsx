import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../lib/ipc";
import { useApp } from "../state/AppState";
import { Logo } from "../components/Logo";
import type { ModelInfo, VoiceInfo } from "../lib/types";
import { IconPlay } from "../components/icons";

const STEPS = ["API key", "Model", "Name", "Personality", "Voice"];

export function Onboarding() {
  const { reload, config, patchConfig } = useApp();
  const [step, setStep] = useState(0);

  const next = () => setStep((s) => Math.min(s + 1, STEPS.length - 1));
  const back = () => setStep((s) => Math.max(s - 1, 0));

  return (
    <div className="onboard">
      <div className="onboard-card">
        <div style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 8 }}>
          <Logo size={56} />
          <h1>Set up Lopio</h1>
          <p className="lead" style={{ textAlign: "center" }}>
            Five quick steps. Everything can be changed later in Settings.
          </p>
        </div>
        <div className="onboard-steps">
          {STEPS.map((s, i) => (
            <span
              key={s}
              className={`onboard-dot ${i === step ? "active" : i < step ? "done" : ""}`}
              title={s}
            />
          ))}
        </div>

        {step === 0 && <StepApiKey onDone={next} />}
        {step === 1 && <StepModel onDone={next} onBack={back} />}
        {step === 2 && (
          <StepName
            initial={config?.name ?? "Lopio"}
            onDone={async (name) => {
              const err = await patchConfig({ name });
              if (!err) next();
              else return err;
            }}
            onBack={back}
          />
        )}
        {step === 3 && (
          <StepPersonality
            initial={config?.personality ?? ""}
            onDone={async (personality) => {
              const err = await patchConfig({ personality });
              if (!err) next();
            }}
            onBack={back}
          />
        )}
        {step === 4 && (
          <StepVoice
            onDone={async () => {
              await patchConfig({ onboarded: true });
              await reload();
            }}
            onBack={back}
          />
        )}
      </div>
    </div>
  );
}

function StepApiKey({ onDone }: { onDone: () => void }) {
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);

  const submit = async () => {
    setBusy(true);
    setError(null);
    setInfo(null);
    const res = await api.validateApiKey(key.trim());
    setBusy(false);
    if (!res.ok) {
      setError(res.error ?? "That key was rejected.");
      return;
    }
    const saved = await api.setApiKey(key.trim());
    if (!saved.ok) {
      setError(saved.error ?? "Could not save the key.");
      return;
    }
    const u = res.usage;
    if (u) {
      setInfo(
        `Signed in${u.userEmail ? ` as ${u.userEmail}` : ""}. Plan: ${u.plan ?? "pay-as-you-go"}, wallet: $${u.walletBalanceUsd.toFixed(2)}.`,
      );
    }
    window.setTimeout(onDone, 450);
  };

  return (
    <div className="card" style={{ padding: 24, display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="field">
        <label className="field-label" htmlFor="apikey">
          Your xKiro API key
        </label>
        <input
          id="apikey"
          className="input"
          type="password"
          placeholder="sk-xt-…"
          value={key}
          autoComplete="off"
          onChange={(e) => setKey(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && key && !busy && void submit()}
        />
        <span className="faint">
          Checked against GET /v1/usage, then stored in Windows Credential Manager — never in
          plain text or the repo
        </span>
      </div>
      {error && <div className="error-text">{error}</div>}
      {info && <div className="success-text">{info}</div>}
      <div className="onboard-actions">
        <span />
        <button className="btn btn-primary btn-lg" disabled={!key.trim() || busy} onClick={() => void submit()}>
          {busy ? "Checking…" : "Continue"}
        </button>
      </div>
    </div>
  );
}

function StepModel({ onDone, onBack }: { onDone: () => void; onBack: () => void }) {
  const { models, patchConfig, reload } = useApp();
  const [list, setList] = useState<ModelInfo[]>(models);
  const [selected, setSelected] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);

  const load = async (refresh: boolean) => {
    setBusy(true);
    setError(null);
    const res = await api.listModels(refresh);
    setBusy(false);
    if (res.error) setError(res.error);
    setList(res.models);
    if (!selected) {
      const first = res.models.find((m) => !m.hidden && m.capabilities.tools);
      setSelected(first?.id ?? res.models.find((m) => !m.hidden)?.id ?? null);
    }
  };

  useEffect(() => {
    void load(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const pick = async (id: string) => {
    setBusy(true);
    setNote(null);
    setError(null);
    const t = await api.testModel(id);
    setBusy(false);
    if (t.hidden) {
      setNote(t.reason ?? "That model is not available on your account — it was hidden.");
      setList((xs) => xs.map((m) => (m.id === id ? { ...m, hidden: true, hiddenReason: t.reason } : m)));
      return;
    }
    if (!t.ok) {
      setError(t.reason ?? "The test request failed.");
      return;
    }
    const err = await patchConfig({ model: id });
    if (err) setError(err);
    else onDone();
  };

  const visible = useMemo(() => list.filter((m) => !m.hidden), [list]);

  return (
    <div className="card" style={{ padding: 24, display: "flex", flexDirection: "column", gap: 16 }}>
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
        <div>
          <h3 style={{ margin: 0 }}>Choose a model</h3>
          <div className="faint">Filtered for what your account can actually use</div>
        </div>
        <button className="btn" disabled={busy} onClick={() => void load(true)}>
          {busy ? "Refreshing…" : "Refresh models"}
        </button>
      </div>
      {error && <div className="error-text">{error}</div>}
      {note && <div className="warning-box">{note}</div>}
      <div className="model-list">
        {visible.map((m) => (
          <button
            key={m.id}
            className={`model-row ${selected === m.id ? "selected" : ""}`}
            onClick={() => setSelected(m.id)}
          >
            <div className="grow">
              <div className="model-name">{m.displayName}</div>
              <div className="model-meta">
                {m.id} · {m.accessTier}
                {m.pricing ? ` · $${m.pricing.input}/$${m.pricing.output} per 1M` : ""}
              </div>
            </div>
            {m.capabilities.tools && m.capabilities.vision && (
              <span className="chip">Can control PC</span>
            )}
          </button>
        ))}
        {visible.length === 0 && !busy && (
          <div className="faint" style={{ padding: 12 }}>
            No models available. Check your key or press “Refresh models”.
          </div>
        )}
      </div>
      <div className="onboard-actions">
        <button className="btn" onClick={onBack}>
          Back
        </button>
        <button
          className="btn btn-primary btn-lg"
          disabled={!selected || busy}
          onClick={() => selected && void pick(selected)}
        >
          {busy ? "Testing…" : "Use this model"}
        </button>
      </div>
    </div>
  );
}

function StepName({
  initial,
  onDone,
  onBack,
}: {
  initial: string;
  onDone: (name: string) => Promise<string | null | void>;
  onBack: () => void;
}) {
  const [name, setName] = useState(initial);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const submit = async () => {
    setBusy(true);
    setError(null);
    const check = await api.checkName(name);
    if (!check.ok) {
      setBusy(false);
      setError(check.message ?? "That name isn't allowed. Try another one.");
      return;
    }
    const err = await onDone(name.trim());
    setBusy(false);
    if (typeof err === "string" && err) setError(err);
  };

  return (
    <div className="card" style={{ padding: 24, display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="field">
        <label className="field-label" htmlFor="name">
          What should Lopio be called?
        </label>
        <input
          id="name"
          className="input"
          value={name}
          maxLength={40}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && name.trim() && void submit()}
        />
        <span className="faint">Used everywhere — voice, overlay and replies. Default: Lopio</span>
      </div>
      {error && <div className="error-text">{error}</div>}
      <div className="onboard-actions">
        <button className="btn" onClick={onBack}>
          Back
        </button>
        <button
          className="btn btn-primary btn-lg"
          disabled={!name.trim() || busy}
          onClick={() => void submit()}
        >
          Continue
        </button>
      </div>
    </div>
  );
}

function StepPersonality({
  initial,
  onDone,
  onBack,
}: {
  initial: string;
  onDone: (text: string) => Promise<string | null | void>;
  onBack: () => void;
}) {
  const [text, setText] = useState(initial);
  const [busy, setBusy] = useState(false);

  return (
    <div className="card" style={{ padding: 24, display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="field">
        <label className="field-label" htmlFor="pers">
          How should Lopio talk to you? (optional)
        </label>
        <textarea
          id="pers"
          className="textarea"
          placeholder="Calm British butler. Polite, quick, dry wit. Short answers when I'm busy."
          value={text}
          maxLength={1500}
          onChange={(e) => setText(e.target.value)}
        />
        <span className="faint">
          Added inside Lopio's built-in instructions — it can change the tone, never the rules.
        </span>
      </div>
      <div className="onboard-actions">
        <button className="btn" onClick={onBack}>
          Back
        </button>
        <button
          className="btn btn-primary btn-lg"
          disabled={busy}
          onClick={async () => {
            setBusy(true);
            const err = await onDone(text);
            setBusy(false);
            void err;
          }}
        >
          Continue
        </button>
      </div>
    </div>
  );
}

function StepVoice({ onDone, onBack }: { onDone: () => Promise<void>; onBack: () => void }) {
  const { patchConfig, config, micLevel } = useApp();
  const [voices, setVoices] = useState<VoiceInfo[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [previewing, setPreviewing] = useState<string | null>(null);
  const [micBusy, setMicBusy] = useState(false);
  const [heard, setHeard] = useState<string | null>(null);
  const [sttNote, setSttNote] = useState<string | null>(null);

  useEffect(() => {
    api
      .getVoices()
      .then((r) => {
        setVoices(r.voices);
        if (r.error) setError(r.error);
      })
      .catch((e) => setError(String(e)));
  }, []);

  const selected = config?.voiceId ?? "alfred";

  const preview = async (id: string) => {
    setPreviewing(id);
    const res = await api.previewVoice(id);
    setPreviewing(null);
    if (!res.ok) setError(res.error ?? "Preview failed.");
    else {
      const err = await patchConfig({ voiceId: id });
      if (err) setError(err);
    }
  };

  const micTest = async () => {
    if (micBusy) {
      setMicBusy(false);
      const res = await api.micTestStop();
      setHeard(res.transcript ?? (res.error ? `Error: ${res.error}` : "…"));
      return;
    }
    setHeard(null);
    const start = await api.micTestStart();
    if (!start.ok) {
      setError(start.error ?? "Could not open the microphone.");
      return;
    }
    setMicBusy(true);
  };

  const download = async () => {
    const size = config?.sttModelSize ?? "base";
    setSttNote(`Downloading the ${size} speech model…`);
    const res = await api.sttDownload(size);
    if (!res.ok) setSttNote(res.error ?? "Download failed.");
    else setSttNote("Speech model ready.");
  };

  return (
    <div className="card" style={{ padding: 24, display: "flex", flexDirection: "column", gap: 16 }}>
      <div>
        <h3 style={{ margin: 0 }}>Voice & microphone</h3>
        <div className="faint">
          Default voice: calm British butler in the style of JARVIS — stock voice, no actor
          cloning
        </div>
      </div>
      {error && <div className="error-text">{error}</div>}

      <div className="field">
        <span className="field-label">Preview voices</span>
        <div className="voice-grid">
          {voices.slice(0, 12).map((v) => (
            <button
              key={v.id}
              className={`voice-card ${selected === v.id ? "selected" : ""}`}
              onClick={() => void preview(v.id)}
            >
              <span className="grow">
                <span style={{ fontWeight: 600, display: "block" }}>{v.name}</span>
                <span className="faint">{v.isVip ? "premium voice" : "included"}</span>
              </span>
              <span className="play">
                <IconPlay />
              </span>
            </button>
          ))}
          {voices.length === 0 && !error && <div className="faint">Loading voices…</div>}
        </div>
      </div>

      <div className="row" style={{ borderTop: "1px solid var(--line)" }}>
        <div className="row-text">
          <span className="row-title">Microphone test</span>
          <span className="row-desc">Speak a sentence — Lopio shows what it heard</span>
        </div>
        <button className={`btn mic-btn ${micBusy ? "listening" : ""}`} onClick={() => void micTest()}>
          {micBusy ? "Stop" : "Test mic"}
        </button>
      </div>
      <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
        <div className="level-meter">
          {Array.from({ length: 16 }, (_, i) => (
            <i
              key={i}
              style={{
                height: `${Math.max(3, micLevel * 28 * (0.4 + 0.6 * Math.abs(Math.sin(i))))}px`,
                opacity: micLevel > 0.02 ? 1 : 0.35,
              }}
            />
          ))}
        </div>
        <span className="faint">{heard ?? (micBusy ? "listening…" : "")}</span>
      </div>

      <div className="row" style={{ borderTop: "1px solid var(--line)" }}>
        <div className="row-text">
          <span className="row-title">Offline speech model</span>
          <span className="row-desc">
            Local Whisper ({config?.sttModelSize ?? "base"}) — downloads once, on first use
          </span>
        </div>
        <button className="btn" onClick={() => void download()}>
          {sttNote?.startsWith("Downloading") ? "Downloading…" : "Download"}
        </button>
      </div>
      {sttNote && <div className="faint">{sttNote}</div>}

      <div className="onboard-actions">
        <button className="btn" onClick={onBack}>
          Back
        </button>
        <button className="btn btn-primary btn-lg" onClick={() => void onDone()}>
          Finish
        </button>
      </div>
    </div>
  );
}
