# TXT-011 — Test Fixtures (rendering fidelity investigation)

Investigation only — no application code changed. Fixtures are existing
presets/goldens from the canonical spec; no preset definitions were invented
or altered. Synthetic secondary fixtures (S-series) are clearly separated:
they come from TXT-003 qualification seeding, not from the preset corpus.

## Investigation starting state

- Recorded identity `428f35f24356` (BUILD_ID `NWrjxs4iF4HplTc5U_sSW`,
  HEAD `1b45ba323787fa8beaf7aa337e97a1b06266a785`).
- At investigation start `.next` was absent (post-cleanup, see
  BASELINE_AUDIT.md §3.2); `verify-build-id` FAILs only on missing BUILD_ID
  with zero covered-source diffs. No rebuild was performed for this
  investigation; GUI/native pixel evidence is therefore NOT TESTED (§5 of
  the discrepancy matrix) and all verdicts rest on code traces, golden
  frames, persisted-state dumps, and prior qualification captures.
- Rust golden gate (`caption_template_suite_resolves`, 62 samples) re-run
  during this investigation as direct export-pipeline evidence — result
  recorded in TXT-011_DISCREPANCY_MATRIX.md §0.

## Corpus facts (all 31 presets, spec `caption-template-suite.json`)

Measured from `details` of every template (deterministic extraction):

- Fonts (7): Bebas Neue, Inter, Libre Bodoni, Lobster, Luckiest Guy,
  Poppins, VT323. Weights used: 300/400/500/600/700.
- `boxOpacity` is `0.8` for **all 31** (no preset declares a different value).
- Effect layers per kind: **maximum 1** for stroke, shadow, and glow;
  **outline is used by zero presets**; `textGradient` by zero presets.
  Multi-layer stroke/shadow/glow, outline, and gradients therefore have
  **no preset fixture coverage** — see S-series below.
- Animations in corpus: fadeIn, karaoke, pulseGlow, scalePop, slideUp,
  slideUpImpact, softFocus, staggeredLineReveal, typeIn, wordReveal.
  Durations 90–400 ms. Stagger > 0 in 5 templates.
- Every template has `wordBehavior` (mostly `plain`-family modes with
  active-word colouring; power-word typography expands only when the
  template declares `activeTypography`).
- Golden samples: 62 (31 templates × t=1000 ms, 1900 ms), each
  `canonicalFrame = {canonicalTypography, canonicalWords[], layout,
  schemaVersion}`. Canvas 1920×1080 @30fps per suite entries.

## Primary fixtures (P-series — existing presets)

Selection rule: Bodoni fixed as baseline; each additional fixture is the
first template in spec order satisfying its coverage criterion.

| ID | Preset | Covers | Key `details` values (from spec) |
|---|---|---|---|
| P1 | `ocx-cap-bodoni-radiance` | A serif typography, C glow×1, D power words, E softFocus | Libre Bodoni 105/400, glow 1 layer, softFocus 400 ms, wordBehavior + activeTypography |
| P2 | `ocx-cap-sovereign-focus` | E stagger | Bebas Neue 88/400, no effects, wordReveal 300 ms, stagger 70 ms (max in corpus) |
| P3 | `ocx-cap-chartreuse-monarch` | C combined stroke+shadow | Bebas Neue 112/400, stroke×1 + shadow×1, scalePop 180 ms |
| P4 | `ocx-cap-imperial-lime` | C glow, E impact | Bebas Neue 104/400, glow×1, slideUpImpact 200 ms |
| P5 | `ocx-cap-pearl-glow` | A sans/weight, C glow | Inter 64/500, glow×1, fadeIn 130 ms |
| P6 | `ocx-cap-obsidian-punch` | A display font, C stroke+shadow | Luckiest Guy 110/400, stroke×1 + shadow×1, scalePop 180 ms |
| P7 | `ocx-cap-twin-crown` | B padding/layout, E stagger | Bebas Neue 88/400, container/box padding 22/12, staggeredLineReveal 260 ms, stagger 50 ms |
| P8 | `ocx-cap-digital-duchess` | A monospace, E shortest duration | VT323 92/400, glow×1, typeIn 90 ms |
| P9 | `ocx-cap-silver-cinema` | A light weight | Inter 60/300, glow×1, fadeIn 250 ms |
| P10 | `ocx-cap-venetian-glass` | C stroke-only | Poppins 64/400, stroke×1 (no shadow), fadeIn 180 ms |

Coverage map: A (typography) P1/P5/P6/P8/P9 · B (background/padding)
P7 + box defaults in all (opacity uniformly 0.8) · C (effects) P3/P4/P6/P10 ·
D (word styling) P1 (activeTypography expansion) + wordBehavior modes across
corpus · E (animation) P2/P4/P7/P8 + animIn variety in corpus.

Known corpus gaps (no preset exists): multi-layer effects, outline kind,
text/box gradients, explicit non-0.8 boxOpacity, left/right alignment
(all corpus templates are `center`), letter-spacing extremes.

## Secondary fixtures (S-series — synthetic, from TXT-003 qualification)

Seeded via persisted project edit in TXT-003 (build `1faca092fc63` captures
in `evidence/`), used only where the preset corpus has no coverage:

| ID | Composition | Source evidence |
|---|---|---|
| S1 | Box enabled `#112233`, padding 24/12, radius 10, boxOpacity unset | TXT-003-Q1 persisted dump + preview capture |
| S2 | Glow `{blur28, intensity1.5, opacity0.7}` + shadow layer | TXT-003-Q2 (glow not discernible at capture scale) |
| S3 | Outline-only `{width3, #00ff00}` | TXT-003-Q3 preview capture (green outline visible) |
| S4 | Per-word colours + per-word blue background box | TXT-003-Q4 preview capture |
| S5 | Multi-layer canonical glow×2 + shadow×2 surviving edits | TXT-002-Q3 persisted dumps (dock path) |

S-series verdicts are limited to what those captures/dumps demonstrated;
they do not extend to native preview or export pixels.

## How to read evidence per fixture

- **Preset column:** spec `details` (generated by
  `buildTemplateDetailsPatch`, `caption-template-apply.ts`) — the applied
  canonical bag, including builder defaults (fontWeight ??400,
  lineHeight ??1.2, letterSpacing `"normal"`/px-string, glow blur ??18 /
  intensity ??1 / spread 0, stroke width <1 treated as fraction of
  fontSize ??120, animDurationMs ??200, perWordStaggerMs ??0,
  boxOpacity ??0.8, boxRadius ??8, boxPadding ??16/8 while
  containerPadding ??0 — dual padding systems, see renderer map).
- **TS preview column:** dock `CaptionPreview`, player resolver
  (`calculateTextStyles`), animation cards, three thumbnail paths —
  formulas traced in TXT-011_RENDERER_MAP.md.
- **Rust preview column:** native preview shares the export evaluation
  pipeline (same `EvaluationEngine` → `render_text`); pixel evidence NOT
  TESTED (no native session in this investigation) — verdicts rest on code
  trace + golden frames.
- **Export column:** golden `canonicalFrame` fields (Rust pipeline output
  at 1000/1900 ms) + gate result; encoded-MP4 pixel evidence NOT TESTED.
