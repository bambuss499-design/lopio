# Unslop — snapshot, audit and direction

Process from **unslop by Damir Sokolovsky ([@heydamir](https://x.com/heydamir)), CC BY 4.0**
(cloned from https://github.com/heydamir/unslop — `skills/unslop/SKILL.md` plus its
reference files: signs, tokens, visuals, refs, effects). Credit kept as the license asks.

## 1. Snapshot

Rendered the real app code (not a mock-up) through the dev-only harness `mock.html`
+ `scripts/screenshot.mjs` (headless Chromium). 15 screenshots, 1180×780 (overlay at
its real 400×300), in `unslop-snapshots/`:

| File | Screen |
| --- | --- |
| 01–05 | Onboarding: API key, model, name, personality, voice/mic |
| 06–09 | Main: idle, chat, listening, speaking |
| 10–14 | Settings: general, models, voice, permissions, action log |
| 15 | Corner overlay |

Audited with the images plus pixel/ASCII analysis where needed. Harness notes: the
mock backend exists only for design screenshots (not in production builds); fonts in
the sandbox fall back to DejaVu, on Windows the app uses Segoe UI Variable.

**Verdict: heavy slop** — signs across color, type, icons, copy, spacing and
components → full nine-pass process.

## 2. Audit — every sign found

### Surfaces and color
1. Radial blue wash behind content — `.onboard` `radial-gradient(...)` on all onboarding screens → remove, plain surface.
2. Hue-to-hue gradient inside a component — `.progress > div` accent → light-blue gradient → solid accent.
3. Status/meta carried by tinted blue pills — “Can control PC” chips, action lines, “in use” chip (`.chip`, `.action-line`: accent-soft bg + accent border) → quiet neutral surface + hairline; accent only for selection.
4. One extra blue text role — action lines `#a9c4ff`, chips `#bfd6ff`, on top of `--text/--muted/--faint` → three text roles only.
5. Colored (accent) borders on pills — `.chip` `accent-border`, `.action-line` blue border → hairline at 8% of text color.
6. Near-identical panel tints multiplied by inline rgba variants (topbar/rail/composer each `rgba(14,21,48,·)`) → consolidate onto one ramp with defined steps.
7. Contrast failure: white text on `#3B82F6` (`.btn-primary`, `.seg button.active`, `.msg-user`, toast accents) ≈ 3.7:1, needs 4.5:1 at these sizes → darken fill (same hue, `#2563EB`-class) for filled controls.

### Type
8. Headings/labels above weight 600 — `font-weight: 650` (`.topbar-title`, h1 “Set up Lopio”, About “Lopio”), 600s used freely → 400/500, 600 only for rare emphasis.
9. Uppercase tracked labels — `.orb-status` (“READY”, “LISTENING”, `text-transform: uppercase; letter-spacing: .06em`), overlay header “LOPIO” → sentence case, normal tracking.
10. Off-scale sizes — inline `fontSize: 22` (About), `12` (overlay reply), `10` (overlay header, below the 11px floor) → one scale, nothing under 11.
11. Numbers in mixed formats — `$1.25/$10 per 1M` vs `$42.75` vs `400k`/`1000k context` (should be 1M) → one format, tabular figures (`.log-time` already tabular; wallet/prices are not).

### Icons
12. Emoji/text glyphs as icons — voice preview “▶” (renders as an empty circle), overlay `□ 🔇 🔊 ■ ⚙` → one line-icon set (inline SVG, 16px, stroke 1.5).
13. Mixed icon sizes/strokes — rail icons 18/2px, composer mic 16/2px, gear path 2px → one size, stroke 1.5, color of the muted text role.

### Spacing (4px grid)
14. Off-grid values — step-card `gap: 14`, `.msg` padding `10px 14px`, `.log-row` `6px 10px`, `.voice-card`/`.model-row` `10px 14px`, `.input` `9px 12px`, `.btn-lg` 42 → nearest steps (12/16/8/40/44).
15. Rows off the nav scale — rail buttons 38px tall (nav rows are 32–36), settings-nav rows ~38 → 36, gap 2–4.
16. Uneven sibling padding — onboarding step cards use 16 vs 14 gaps, 24 padding inconsistently → one padding (24) and one gap (16) for all steps.
17. Dead empty band — onboarding flow top-aligned, over 300px empty below the card → vertically center the flow.
18. Topbar 52px (header scale is 56–64) → 56.

### Copy
19. Mode labels clunky/risky — “Voice → voice”, “Type → voice”, “Type → type” (arrow glyph + repetition) → “Voice”, “Type + speak”, “Type”.
20. Raw ids in copy — topbar chip “openai/gpt-5.6-sol”, empty state “model openai/gpt-5.6-sol” → display name.
21. Raw plan key — “Plan pro · $42.75 wallet” → “Pro plan · $42.75”.
22. Trailing periods on captions — nearly every `.row-desc` and helper line ends with “.” (captions/labels shouldn’t) → strip from short strings; keep for real paragraphs.
23. Wordy button/hint — “Use this model”, “Enter to send · Shift+Enter for a new line” (fine but heavy); “in use” chip → quiet text.
24. No exclamation marks, no hype words, no greeting headlines found ✓ (keep it that way).

### Components
25. Everything is a pill — `.seg`, `.chip`, `.action-line` all `999px` → radius by size: rows/buttons 8–10, tags 6, only dots/toggles stay round.
26. Glowing status pills — accent-soft bg + accent border on every model row (3× “Can control PC” on one screen) → one quiet treatment, accent reserved for the selected row.
27. Missing keyboard focus states on buttons (inputs have rings, `.btn`/`.rail`/`.model-row` don’t) → visible `:focus-visible` ring inside the palette.
28. Push-to-talk key is a plain text input → small keycap treatment (detail).

### Layout
29. Settings sidebar 216px — below the 240–280 app sidebar range → 240.
30. Overlay internals sized for a big window — orb at default 168px inside a ~360×240 box, header font 10px → orb ≈ 72–80, text ≥ 11.
31. Empty state still shown while listening (logo + “Ask Lopio anything…” under a live transcript) → show only when there is nothing to show.
32. Transcript caption rendered inside the orb circle, overlapping the status label (“LISTENING” + heard words collide) → caption below the circle.

### Visuals
33. App screens correctly have no generated images (settings/apps don’t need them) — the orb is the product’s own moment ✓. Decorative filler limited to sign #1.
34. Template check: dark-blue + blue accent alone could be any AI app → direction below pushes the cockpit/butler world into copy, states and the signature detail.

### Motion
35. Idle orb “breathing” loop (`.breathe`, infinite scale) — looping motion on a non-live element → static idle; listening/speaking stay driven by real audio levels; thinking spin kept (it reports state).
36. `transition` on `width`/`height` — `.level-meter i { transition: height }`, `.progress > div { transition: width }` → transform-based (`scaleY`/`scaleX`).
37. Press feedback `translateY(1px)` on `.btn` → tiny scale (0.98) per tokens; transitions otherwise named and short ✓.

### Functional notes (not slop; fixed in later steps, listed for honesty)
- Mic button highlight comes from local state, not the assistant state (can show “off” while listening).
- “1000k context” formatting bug in the model list.
- Voice-preview glyph fails to render in the sandbox font (becomes an icon in the icon pass anyway).

## 3. Direction (five lines)

- **Product:** Lopio is a personal AI assistant for one Windows PC — you talk or type, it answers and can operate the computer — used at a desk, often hands-free.
- **Character:** composed, exact, a little dry — a British butler at a control desk. Never playful, never corporate.
- **World:** a night cockpit / instrument desk: dark glass panels, hairline seams, one live gauge. The user-fixed colors stay the brand — ink-navy surfaces `#070B17`/`#0E1530`, cobalt `#3B82F6` accent, `#E6ECFF` text — with the ramp, fills and contrast fixed around them.
- **Moments:** (1) **the orb** — the one bright element: a live instrument whose ring and core carry real audio levels in all four states; (2) **the action stream** — real machine activity (action lines, action log) set as quiet instrument rows with mono timestamps.
- **Signature:** **the open ring with a dot** (the logo mark) reused as the state pip — the same ring glyph prefixes action lines and the overlay header, and its fill/rotation mirrors the orb state. One detail, everywhere it belongs.

Type stays **Segoe UI Variable** (native to Windows, fits “exact”), weights 400/500 only, 600 for rare emphasis; figures tabular. Chrome stays neutral ink; cobalt appears only on the primary action, the selection, and the orb.

— Prepared under the unslop process; nine passes (spacing → color → icons → copy → type → layout → details → visuals → motion) run only after your OK.
