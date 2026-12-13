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
      `v*` tags), first CI run green.

## Next

- Step 2 — Full UI: onboarding (5 steps), main screen (chat, circle visualiser,
  modes), settings, overlay window, glow, AI cursor visuals.

## Broken / blocked

- (none)

## Open questions for the user

- (none)
