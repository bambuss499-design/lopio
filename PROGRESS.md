# Lopio — progress log

Personal AI assistant for Windows (Tauri 2 · React · TypeScript · Rust).
Read this file first when the user says "continue".

## Ground rules (from the user)

- No fake buttons, placeholders or mock responses in the finished app.
- Never claim something works unless it was tested. List what could not be tested.
- Commit after every working step. Keep this file updated (done / next / broken).
- Docs first: https://docs.xkiro.com — never guess API fields.

## Environment constraints (important)

- The sandbox is Linux with **no Rust toolchain and no crates.io access**, so Rust
  code cannot be compiled locally. All Rust verification happens in GitHub
  Actions (`windows-latest`): `cargo test` + `tauri build`. TypeScript is
  verified locally with `tsc --noEmit && vite build`.
- Live xKiro calls need the user's API key (stored in Windows Credential
  Manager at runtime) — endpoints with a key cannot be exercised by the agent.
  Public endpoints (GET /v1/models, GET /v1/audio/voices, Steam APIs) were
  verified against the real services during development.
- CI log blobs are unreachable from the sandbox; the workflow therefore emits
  `::error::` annotations (grep of the cargo log, panic/error context first)
  and writes broader context to the step summary. GitHub caps annotations at
  ~10 per job — keep the failure handler compact.

## Done

- [x] Step 1 — Scaffold: Tauri 2 + React + TS project, official Lopio SVG →
      PNG/ICO icons, GitHub Actions workflow `windows-build.yml`
      (typecheck → cargo test → tauri build → installer artifact → release on
      `v*` tags). First CI run green (5m33s), artifact `lopio-windows-installer`
      produced. Actions bumped to checkout/setup-node/upload-artifact v7.
- [x] Step 2 — Full UI: typed IPC contract (`src/lib/types.ts`, `src/lib/ipc.ts`),
      app state store with event subscriptions, onboarding (5 steps: API key →
      model → name → personality → voice/mic), main screen (orb with 4 states
      reacting to real audio-level events, 3-mode switcher, transcript with
      action lines, composer, confirmation modal, toasts), settings (General,
      Models, Voice, Permissions, Microphone, Action log, About), corner overlay
      UI (drag handle, orb, last reply, input, mute/stop/expand,
      hide-from-capture toggle). `npm run build` (tsc + vite) green.

- [x] Step 3 (part 1) — UNSLOP: cloned heydamir/unslop, read SKILL.md and the
      reference files (signs, tokens, visuals, refs, effects; rtl/cjk not
      applicable), built the dev-only screenshot harness (mock backend,
      `scripts/screenshot.mjs`, headless Chromium via @sparticuz/chromium),
      snapshotted all 15 screens into `unslop-snapshots/`, wrote the audit
      (37 signs) and the five-line direction in `UNSOLOP.md`.
      **STOPPED for the user's OK before editing, per the unslop process.**

- [x] Step 3 (part 2) — user approved ("you do you"); ran all nine passes in
      order across the whole UI, re-shot all 15 snapshots, re-ran the checklist
      (every audit item verified), wrote the per-pass report at the end of
      `UNSOLOP.md`. `npm run build` green.

- [x] Step 4 — xKiro + chat: `xkiro.rs` (SSE streaming, tool-call deltas,
      error shapes, Retry-After/X-Should-Retry handling, `/v1/audio/speech`),
      model list filtered by access_tier + GET /v1/usage (free always; paid =
      active plan or wallet>0; premium = active plan or deposited balance),
      tiny test request before saving a model (403/402 → hidden + reason),
      built-in system prompt template (never stored/spoken/shown), honesty
      loop (`honesty.rs`: discard + retry-once with correction, never repeat a
      succeeded action), name filter (`name_filter.rs`, rustrict + custom list
      + disguise folding, exact error message) with unit tests, API key in
      Windows Credential Manager (`credentials.rs`, CredWriteW/CredReadW),
      `agent.rs` tool loop (web search/fetch first, screenshot-as-image
      message, volatile tools skip dedup), `store.rs` config/action log.

- [x] Step 5 — Voice: local STT (`stt.rs`: cpal capture + VAD + whisper.cpp
      worker, model download with progress, language/size choice, silence
      gating, hands-free + PTT, optional wake phrase, barge-in), TTS
      (`voice.rs`: xKiro speech sentence-by-sentence as the reply streams via
      tokio queue + rodio splitter, RMS envelope → real orb levels, mute/stop,
      default voice `alfred`, Settings preview + speed), mic device picker.

- [x] Step 6 — Corner overlay: native frameless always-on-top window
      bottom-right (`overlay.rs`), drag + remembered position (debounced),
      `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` toggle, wired to the
      React overlay app (`src/overlay/OverlayApp.tsx`).

- [x] Step 7 — PC control: `src-tauri/src/pc/{mod,capture,uia,input,apps}.rs`
      (screenshot per-monitor/DPI, UIA tree read, move/click/drag/scroll/type/
      hotkeys, open apps+URLs, window switching), `control_ui.rs` (soft blue
      edge glow window + custom AI cursor with name tag that pulses on click),
      tool defs + dispatch + permission gates + confirmations in `tools.rs`
      (default scope = apps/browser/user folders; Full system access off by
      default; confirms for delete/overwrite, messages, buys, installs, shell,
      streams), readable action log, Esc poll thread in `lib.rs` stops
      generation/listening/speech/control-UI (400 ms cooldown). Glow/cursor
      hidden at end of every turn and on Esc.

- [x] Step 8 — CI/release: `windows-build.yml` green end-to-end (npm build →
      cargo test → NSIS installer → artifact `lopio-windows-installer` on
      every green run; `gh release create` with the artifact on `v*` tags).
      Verified green on run 49323083582 (with Kokoro integrated).

- [x] Kokoro offline TTS (bm_george): `kokoros` git dep (pinned `ort
      =2.0.0-rc.11`), model + voices (≈310 MB) downloaded on demand from the
      kokoro-onnx releases with progress (`kokoro-progress` events), Settings →
      Voice → "Offline fallback voice" toggle + download button, synthesis per
      sentence into the existing playback queue when offline mode is on.
      CI build fixes this required: CMake policy floor for bundled opus,
      MSVC force-include compat header for espeak-ng `__has_include_next`
      (dash `-FI` + `MSYS2_ENV_CONV_EXCL`, git-bash rewrites `/`-leading env
      values), pre-created `target/release/{,examples,deps,build/...}` dirs +
      placeholder DLLs (ort-sys `copy-dylibs` panics otherwise), dist dir
      cached + real DLLs staged before bundling.

## Next

- User acceptance on a real Windows machine (cannot be run from this sandbox):
  A–D tests (Steam trending trailer + OBS + transparent box; Paint rocket with
  glow + AI cursor; "Open my browser" in all three modes; no-tools model
  explains instead of pretending), voice round-trip (whisper download, xKiro
  TTS, Kokoro offline download + speech), overlay drag/remember/hide-from-
  capture, installer install/uninstall.
- Tag `v0.1.0` when the user wants a public Release (workflow publishes it
  with the installer attached).

## Broken / blocked

- (none known — last CI run green)

## Open questions for the user

- None pending. Unslop direction was approved ("idk you do you").
