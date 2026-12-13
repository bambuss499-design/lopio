
---

## 4. Report — nine passes (run in order, whole screen each)

**1. Spacing** — Everything moved onto the 4px grid: message/log/model/voice-card
padding, input padding, button heights (40/36), step-card gaps unified at 16 with
24 padding. Navigation rows are now 36 tall with 4px gaps (rail and settings
sidebar); the settings sidebar widened 216 → 240; topbar 52 → 56; onboarding
vertically centered so the dead band under the card is gone.

**2. Color** — One ink ramp from the user's brand (`#070B17` / `#0E1530` /
`#121A3A` / `#0A1128`), hairlines at 8% of text color, three text roles
(`#E6ECFF` / `#93A4D4` / `#7581A8`). Removed the onboarding radial wash, the
progress-bar hue gradient, the translucent panel variants (solid steps now) and
the extra blue text roles. Filled controls that carry white text moved to
`#2563EB` for 4.5:1+ contrast (buttons, active mode, user bubbles, live mic).
Semantic colors toned to the palette (`#4CC38A` / `#E5484D`).

**3. Icons** — One set, inline SVG, 16px, stroke 1.5, `currentColor`: chat, list,
gear, mic, send, play, stop, volume, volume-off, expand, eye-off, refresh, check.
Every emoji/text glyph is gone (▶ □ 🔇 ■ ⚙ “…” chips), including the overlay.

**4. Copy** — Modes are “Voice / Type + speak / Type” with explanatory titles;
the topbar and empty state show the model's display name, not the raw id;
“Plan pro · $42.75 wallet” → “Pro plan · $42.75”; captions lost their trailing
periods; “in use” badge removed (the selection state says it); keyboard hint
shortened. No exclamation marks, no hype words anywhere.

**5. Type** — Weights capped at 500 (600 only on the wordmark); uppercase +
tracked labels removed (“READY” → “Ready”, “LOPIO” → “Lopio”); off-scale inline
sizes replaced with the scale; figures now tabular and consistent
(`1000k` → `1M`, `$1.25 in / $10 out per 1M`); the push-to-talk key is a mono
keycap.

**6. Layout** — Settings sidebar 240; empty state only appears when there is
nothing to show (hidden while listening); the orb's status/transcript caption
moved below the circle (it used to overlap the ring); the overlay was resized for
its real window — 72px orb, 11–12px text, reply clamped to five lines.

**7. Details** — Radius by size (tags 6, controls 8, cards 12, panels 16 — no
more all-pill everything); quiet tag treatment on chips with hairlines; visible
`:focus-visible` ring on every control; nested radii check out (modal 16 with 8px
buttons); tabular mono timestamps in the log; **signature applied**: the open
ring-with-dot pip prefixes every action line and every action-log row.

**8. Visuals** — App screens don't need generated images (settings and dashboards
almost never do); no image tool was used and none was needed — the orb is the
product's own moment and the empty state carries the real mark. No image prompts
to report. Decorative filler (the radial wash) removed; nothing replaced it with
new decoration.

**9. Motion** — Idle breathing loop removed (idle is static); listening/speaking
motion remains because it is driven by real audio-level data; thinking's orbit
stays because it reports state; layout-property animations switched to
transform (`level-meter` scaleY, progress scaleX); press feedback is a 0.98
scale; one easing curve (`cubic-bezier(0.22, 1, 0.36, 1)`) with 140/180ms
durations everywhere.

**Checklist re-run:** all audit items verified against fresh snapshots
(`unslop-snapshots/`, re-shot after the passes). RTL/CJK rules not applicable
(English, LTR). Template check: the screen now says cockpit-instrument through
the copy (“Voice to voice — talk, Lopio talks back”), the ring pip and the orb.

Credit: unslop process and references by **Damir Sokolovsky (@heydamir), CC BY 4.0**.
