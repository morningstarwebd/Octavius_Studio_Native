# TXT-037 — Animation-card visual qualification

Baseline `c05a3457efa4` (ledger 305); slice identity `b85e858b0a56`.
Preserved production build served (`next start` :3100, BUILD_ID
`nWT_lcJBA7sdkj8EZ5D5-`); no rebuild. Qualification only — no
redesign or source changes. Probe: `cdp_txt037_cards.mjs` (Temp) →
`evidence/TXT-037-cards-probe.json`; pixels:
`evidence/TXT-037-pixel-analysis.json` (tile-row crops) +
nearest-colour tight word crops (script `analyze037b.py`, stdout in
slice log); animation sampling `evidence/TXT-037-anim-sampling.json`.

## Fixtures

Canonical `B1` caption, fontSize 80, fill `#FF0000`, Inter 700.
Stroke layers (authored → card CSS at 13px tile font, scale 0.1625):
7px blue, 5.5px yellow, 4px magenta, 2.5px green, 1.2px orange.
Variants L1/L2/L3/L5 + L2+glow (cyan blur 8). Dock reference at 28px
(scale 0.353): copies widest-first, widths 2.47/1.94/1.41/0.88/0.42px
— rings separable at dock size (consistent with TXT-032D pixels).

## Card DOM (all variants)

First tile word (`B1`, 25×20px, fs13) carries widest-first copies:
1.1375px blue, 0.894px yellow, 0.65px magenta, 0.406px green,
0.195px orange, then red fill span. Layers 2–5 are **subpixel**
(<1px) by construction at tile scale. Single-layer L1 uses the
unscaled 7px single slot on the word (wrapper + child both 7px blue).

## Pixel legibility (tight word crop, nearest-colour classification)

| Variant | Non-dark px | blue | yellow | magenta | green | orange* | cyan | red fill |
|---|---|---|---|---|---|---|---|---|
| L1 | 391 | **316** | 0 | 0 | 0 | 0 | 0 | 75 |
| L2 | 191 | 6 | 2 | 0 | 24* | 95* | 0 | 64 |
| L3 | 191 | 6 | 0 | 4 | 3 | 78* | 0 | 100 |
| L5 | 191 | 6 | 0 | 0 | 20* | 84* | 0 | 81 |
| L2glow | 216 | 30 | 13 | 0 | 45* | 21* | **43** | 64 |

\* Orange/green buckets in L2/L5 include anti-alias blends of
red+yellow/blue strokes classified nearest to those hues — they are
**not** evidence of distinct orange/green rings. Pure-colour counts
(tile-row crops, tol 80) corroborate: blue 236px in L1, ≤27px in
all multi-layer variants, magenta/green/cyan 0.

**Verdicts per feature at real tile scale:**
- L1 single ring: **legible** (dominant blue halo).
- L2 widest ring: **marginal** (6 blue-classified px; blended halo visible).
- Inner rings (yellow≤2px, magenta≤4px): **not individually distinguishable**.
- L5 finest authored ring (0.195px): **visually ineffective** as a
  distinct ring; only an aggregate warm halo remains (see L5
  screenshot: tiny orange-red blob, rings indistinguishable).
- Glow (cyan blur 8): **faintly present** (43 cyan-classified px vs
  0 in non-glow variants) but subtle at tile size.

## Animation states

First-tile sampling (all variants): no variation — the first gallery
card is the `None` baseline (screenshot-confirmed). Supplementary
all-cards sampling (L2glow state, 12 cards, 500ms): **5/12 cards
varied** (transform/opacity rotation changes recorded in
`TXT-037-anim-sampling.json`); several cards sit in hold phases
(opacity 0 / offset) within the window. Animation itself is present
and stateful across the gallery; single-card static screenshots
would miss it — method recorded.

## Comparison & proposal (no implementation in this slice)

Dock-scale rendering of the same fixtures separates rings
(TXT-032D + dock copies above); cards trade fidelity for motion
preview density. If card legibility of layered strokes is ever
required, options for a separate correction slice: (a) minimum
rendered stroke clamp at tile scale (distorts authored widths),
(b) enlarged preview on hover/focus, (c) accept motion-only cards
(aggregate halo + colour shift as the signal). No change made here.

## Dimension verdicts

| Dimension | Verdict |
|---|---|
| source | PASS (no changes; identity diff vs baseline = contracts only) |
| unit | RECORDED-carried (QC gate prior suites; no new tests) |
| contract | PASS (gate at close) |
| runtime | PASS (all variants driven: seed/dock/cards/anim sampling executed) |
| visual | PARTIAL (measurement complete: L1 legible, glow faint, multi-ring legibility FAIL at tile scale by subpixel physics) |
