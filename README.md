# Lopio

A personal AI assistant for Windows that you can **talk or type to** — and
that can **control your PC** for you: read the screen, move the mouse, click,
type, open apps and windows, with a soft blue glow and an AI cursor while it
works.

Built with **Tauri 2 · React · TypeScript · Rust**.

---

## Download

| What | Where |
| --- | --- |
| **Installer (recommended)** | GitHub **Releases** — every tag `v*` publishes `Lopio_…_x64-setup.exe` automatically ([Releases page](../../releases)) |
| **Latest build (every green CI run)** | GitHub **Actions → Windows build → run → Artifacts → `lopio-windows-installer`** ([Actions page](../../actions/workflows/windows-build.yml)) |

Requirements: Windows 10/11 x64, an [xKiro](https://docs.xkiro.com) API key
(the only AI backend), internet for model/voice downloads.

---

## What it does

- **Three modes, one conversation** — *Voice* (hands-free or push-to-talk),
  *Type + speak*, *Type*. A central circle reacts to real microphone levels
  with idle / listening / thinking / speaking states.
- **Talk like a person** — local **whisper.cpp** speech-to-text with voice
  activity detection, transcript shown as it hears you, language and model
  size choice, model download with progress, optional “hey Lopio” wake phrase
  (off by default), and you can interrupt it while it speaks.
- **Replies that sound right** — calm British-butler-style stock voice
  (xKiro `xkiro-voice`, default voice *alfred*, no actor cloning), spoken
  sentence-by-sentence while the answer streams. **Offline fallback**: a local
  Kokoro model (*bm_george*) you can download once (≈310 MB, Settings →
  Voice) so replies keep speaking without internet.
- **Actually controls the PC** — screenshot, UI Automation screen reading,
  smooth mouse strokes (move/click/double/right/drag/scroll), typing and
  hotkeys, opening apps/URLs, switching windows. Look → act → look again.
  While it controls the screen you get a **soft blue edge glow** and a
  **custom AI cursor with a name tag** that glides in curves and pulses on
  click. **Esc or Stop halts everything instantly** (generation, speech,
  control).
- **Permissions by default** — limited to opening apps/browser and user
  folders; “Full system access” is off by default behind a Settings warning.
  Destructive/sensitive actions (delete/overwrite files, sending messages,
  buying, installing, running shell, starting a stream) ask for confirmation
  first. Everything it does lands in a readable **Action log**.
- **Corner overlay** — transparent, frameless, always-on-top panel in the
  bottom-right: orb, last reply, input, mute, stop, expand. Draggable and
  remembered, voice-invokable, with a *hide from capture* toggle (excluded
  from screenshots/screen-share).
- **Web lookup** — search + page fetch through xKiro `/v1/search` and
  `/v1/fetch` (asks first if your plan doesn’t include them).
- **Honest by construction** — the assistant only claims abilities backed by
  the tools actually enabled for the selected model, and the UI action lines
  only ever show real tool results. If it denies without need or claims a
  success that never happened, the reply is discarded and retried once with a
  correction; if that fails too, it tells you and suggests trying another
  model.
- **Models done honestly** — the model list is filtered by your account
  (access tier + live usage), only models that pass a tiny real test request
  can be saved (403/402 hides them with an explanation), 401/429 show clear
  messages (429 honours `Retry-After`), and there’s a **Refresh models**
  button. “Can control PC” appears only when the model really has
  `tools` + `vision`.
- **Names are filtered** — hateful slurs and identity×insult combos are
  blocked (including disguises: caps, spaces, dots, numbers, symbols,
  repeated letters, look-alike Unicode) with the exact message
  *“That name isn't allowed. Try another one.”* while everyday names like
  Fuck, ShitBot, Nigel, Raccoon stay allowed.
- **Your key stays yours** — the xKiro key is stored in the **Windows
  Credential Manager**, never in plaintext, never in the repo, and the
  built-in system prompt is never saved to history, shown, or spoken.

---

## Honest status (please read)

Everything below was verified by **CI on `windows-latest`** (frontend
typecheck + `cargo test` + full NSIS installer build) and by local TypeScript
builds. This sandbox is Linux without Rust and without your API key, so
**nothing that needs a running Windows session or your key has been executed
here**.

**Verified working (automated):**

- Frontend compiles (`tsc` + Vite); all screens/settings/overlay wired to the
  typed IPC contract.
- All Rust code compiles on MSVC; unit tests pass in CI — name filter cases
  (allowed/blocked/disguises/look-alikes), system-prompt template, honesty
  classification, plus existing suites.
- The installer builds and uploads as an artifact on every green run; the
  release step runs on `v*` tags.
- Public xKiro endpoints (model list, voices catalogue) were exercised live
  during development.

**Not tested here (needs your Windows machine — do these first):**

1. Acceptance tests **A–D**: (A) “find the Steam trending trailer, play it in
   OBS, make a transparent box” (B) “draw a rocket in Paint with glow”
   (C) “open my browser” in all three modes (D) a tools-less model explaining
   why it can’t control the PC instead of pretending.
2. Voice round trip: whisper model download, microphone/VAD/PTT/wake, xKiro
   TTS playback and barge-in, **Kokoro offline download + speech** (the
   offline model download and espeak runtime data paths have never run).
3. PC control feel: DPI/multi-monitor screenshots, UIA reads, glow/cursor,
   Esc/Stop timing, permission prompts, action log contents.
4. Overlay: drag, position memory, hide-from-capture, voice invocation.
5. Installer: install, first-run onboarding, uninstall.

**Known limitations / not included:**

- **xKiro is the only backend** (by design: one key, one credential store).
- Whisper and Kokoro model downloads need internet the first time; after that
  both run fully offline.
- Kokoro is the *offline* voice only; online replies use the xKiro voice.
- Windows-only (Win32/UIA APIs); no macOS/Linux builds.
- No auto-update yet — grab new builds from Releases/Actions.

---

## Development

```bash
npm install
npm run dev        # Vite dev server + tauri (needs Rust + Windows for full app)
npm run build      # typecheck + production bundle
```

- Rust side: `src-tauri/src/` — `xkiro.rs` (API), `agent.rs`/`tools.rs`
  (tool loop), `prompt.rs` (built-in system prompt), `honesty.rs`,
  `name_filter.rs`, `credentials.rs` (Windows Credential Manager),
  `voice.rs`/`stt.rs` (TTS/STT), `pc/` (screenshot, UIA, input, apps),
  `control_ui.rs` (glow + AI cursor), `overlay.rs`, `commands.rs`.
- UI: `src/` — `screens/`, `overlay/`, `components/`, `state/`, `lib/`.
- Design harness (dev only, not shipped): `mock.html`, `src/mock/`,
  `scripts/screenshot.mjs` → `unslop-snapshots/`.
- CI: `.github/workflows/windows-build.yml`.
- Progress log: [`PROGRESS.md`](PROGRESS.md). Design audit:
  [`UNSOLOP.md`](UNSOLOP.md).

## Credits

- UI de-slop process and reference material: **[unslop by Damir
  Sokolovsky](https://github.com/heydamir/unslop)**, CC BY 4.0.
- Offline voice: [kokoros](https://github.com/lucasjinreal/Kokoros)
  (Kokoro-82M ONNX), [espeak-ng](https://github.com/espeak-ng/espeak-ng).
- Speech recognition: [whisper.cpp](https://github.com/ggml-org/whisper.cpp).
- Desktop shell: [Tauri](https://tauri.app), React, Vite.
