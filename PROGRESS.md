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

## Next

- Step 4 — xKiro client, text chat streaming, built-in system prompt, honesty
  checks, name filter (+ unit tests in CI).

## Broken / blocked

- (none)

## Open questions for the user

- Unslop direction awaiting OK — see `UNSOLOP.md` (audit + five direction lines).
