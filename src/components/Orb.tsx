import { useEffect, useRef, useState } from "react";
import type { AssistantState } from "../lib/types";

const STATES: Record<AssistantState, string> = {
  idle: "Ready",
  listening: "Listening",
  thinking: "Thinking",
  speaking: "Speaking",
};

/**
 * The central circle. Visualises real audio levels from the microphone and
 * from the TTS playback (events pushed by Rust), with four clearly distinct
 * states: idle, listening, thinking, speaking.
 */
export function Orb({
  state,
  micLevel,
  ttsLevel,
  subtitle,
  size = 168,
}: {
  state: AssistantState;
  micLevel: number;
  ttsLevel: number;
  subtitle?: string;
  size?: number;
}) {
  const [shownMic, setShownMic] = useState(0);
  const [shownTts, setShownTts] = useState(0);
  const raf = useRef(0);
  const targets = useRef({ mic: 0, tts: 0 });

  targets.current.mic = micLevel;
  targets.current.tts = ttsLevel;

  useEffect(() => {
    let cur = { mic: shownMic, tts: shownTts };
    const tick = () => {
      cur = {
        mic: cur.mic + (targets.current.mic - cur.mic) * 0.18,
        tts: cur.tts + (targets.current.tts - cur.tts) * 0.18,
      };
      setShownMic(cur.mic);
      setShownTts(cur.tts);
      raf.current = requestAnimationFrame(tick);
    };
    raf.current = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf.current);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const level = state === "speaking" ? shownTts : shownMic;
  const coreR = 34 + level * 16;
  const ringColor =
    state === "idle" ? "#2b3a6e" : state === "thinking" ? "#7db1ff" : "#3B82F6";

  const bars = Array.from({ length: 16 }, (_, i) => {
    const a = (i / 16) * Math.PI * 2 - Math.PI / 2;
    const base = 78;
    const len = state === "listening" || state === "speaking" ? 6 + level * 26 : 5;
    const x1 = 84 + Math.cos(a) * base;
    const y1 = 84 + Math.sin(a) * base;
    const x2 = 84 + Math.cos(a) * (base + len);
    const y2 = 84 + Math.sin(a) * (base + len);
    return (
      <line
        key={i}
        x1={x1}
        y1={y1}
        x2={x2}
        y2={y2}
        stroke={state === "idle" ? "#22305e" : "#3B82F6"}
        strokeWidth={3}
        strokeLinecap="round"
        opacity={state === "idle" ? 0.5 : 0.4 + level * 0.6}
      />
    );
  });

  return (
    <div className="orb" data-state={state} style={{ width: size, height: size }}>
      <style>{`
        .orb .spin { animation: orb-spin 3.2s linear infinite; transform-origin: 84px 84px; }
        .orb .breathe { animation: orb-breathe 3.6s ease-in-out infinite; transform-origin: 84px 84px; }
        .orb .think-dot { animation: orb-think 1.1s ease-in-out infinite; }
        @keyframes orb-spin { to { transform: rotate(360deg); } }
        @keyframes orb-breathe { 0%,100% { transform: scale(1); } 50% { transform: scale(1.045); } }
        @keyframes orb-think { 0%,100% { opacity: .25; } 50% { opacity: 1; } }
      `}</style>
      <svg viewBox="0 0 168 168">
        <defs>
          <radialGradient id="orbCore" cx="50%" cy="42%" r="65%">
            <stop offset="0%" stopColor="#1d2c66" />
            <stop offset="100%" stopColor="#0a1128" />
          </radialGradient>
          <radialGradient id="orbGlow" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stopColor="rgba(59,130,246,0.55)" />
            <stop offset="100%" stopColor="rgba(59,130,246,0)" />
          </radialGradient>
        </defs>

        {bars}

        <circle cx="84" cy="84" r="66" fill="url(#orbCore)" stroke={ringColor} strokeWidth={state === "idle" ? 2 : 3} className={state === "idle" ? "breathe" : ""} />

        {state === "thinking" && (
          <g className="spin">
            <circle cx="84" cy="26" r="4.5" fill="#7db1ff" />
            <circle cx="134" cy="113" r="4" fill="#3B82F6" className="think-dot" style={{ animationDelay: "0.35s" }} />
            <circle cx="34" cy="113" r="3.5" fill="#93c5fd" className="think-dot" style={{ animationDelay: "0.7s" }} />
          </g>
        )}

        {(state === "listening" || state === "speaking") && (
          <circle cx="84" cy="84" r={66 + level * 8} fill="url(#orbGlow)" opacity={0.5 + level * 0.5} />
        )}

        <circle
          cx="84"
          cy="84"
          r={coreR}
          fill={state === "idle" ? "#16204a" : "#3B82F6"}
          opacity={state === "idle" ? 0.9 : 0.25 + level * 0.55}
          stroke={state === "idle" ? "#2b3a6e" : "#7db1ff"}
          strokeWidth="1.5"
        />

        {state === "idle" && (
          <circle cx="84" cy="84" r="10" fill="#3B82F6" opacity="0.85" />
        )}
      </svg>
      <div style={{ position: "relative", textAlign: "center" }}>
        <div className="orb-status">{STATES[state]}</div>
        {subtitle && <div className="orb-sub">{subtitle}</div>}
      </div>
    </div>
  );
}
