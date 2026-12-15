# TXT-017 — D3 Glow Correction (implementation)

Implements the TXT-014 evidence verdict. Canonical glow is per rendering
domain (the distinction is intentional and preserved):

| Domain | Radius | Passes | Where |
|---|---|---|---|
| Caption | `min(blur,14)*intensity + spread` | r, r×0.4 | dock (already), Rust IR (already), **player resolver (fixed)** |
| Plain text | `blur*intensity + spread` | r, r×0.5 | Rust IR (already), **player resolver (fixed)** |

## Changes

- `player/styles/part_01.ts`: `calculateTextStyles(details, isCaptionClip?)`
  gains the domain branch for modern layers and for the legacy single glow
  (caption clamp+intensity+spread; plain raw blur). Domain resolution:
  explicit caller hint, else `wordBehavior` presence (mirrors Rust
  `is_caption`). Default blur `??18` added (was `NaN` when absent).
- Callers: `CaptionPreview` passes `true`; subtitle animation gallery
  cards pass `true` via `buildAnimPreviewTextStyle(details, isCaptionClip?)`;
  text-section cards derive from `wordBehavior`.
- `animation-preview-style.ts`: **scale-aware tile rule** — shadow-stack
  lengths (text-shadow and gradient drop-shadow filter) scale by
  `tileFont/clipFont` (same ratio as the tile font scaling). Rationale:
  a tile is a proportionally scaled rendering of clip space; blur radii
  scale linearly under image scaling, preserving glow-to-glyph proportion
  at every text size. No visibility floor or minimum-radius hack.

## Regression coverage

- TS `tests/glow-canonical.test.ts` (7 tests): F-G1/F-G2 computed stacks
  in both domains (34/13.6, 8/3.2 caption; 66/33, 8/4 plain), hint-only
  factory captions, legacy branch, `enabled:false` exclusion, tile-scaled
  radii (13/80).
- Rust `txt017_*` (3 tests): IR radii/amounts F-G1/F-G2 caption+plain,
  `wordBehavior` domain signal. Rust formulas unchanged (already canonical).

## Post-fix pixel verification (1600×1000, DSF1, headless Edge CDP)

Computed stacks observed in DOM: dock FG1 34/13.6 (unchanged), dock FG2
8/3.2 (unchanged); cards FG1 **5.53/2.21** (=34/13.6 ×13/80), cards FG2
**1.3/0.52** (=8/3.2 ×13/80).

| Surface | Peak red | d50 | d10 | vs TXT-014 |
|---|---|---|---|---|
| FG1 dock | +22 | 5px | 20px | identical capture (same SHA-256) — no regression |
| FG2 dock | +47 | 4px | 6px | tail unchanged |
| FG1 cards settled | **+15** | 4px | 5px | was **+1 (invisible)** — now paints, d10 ≈ computed 5.53px radius |
| FG2 cards settled | ~+1 (bg) | — | — | proportional 1.3px radius is sub-pixel at 13px; stack-confirmed, pixel-unresolvable (expected under the proportional rule; pre-fix unscaled 8px measured peak +28 but misrepresented clip proportion) |

Captures: `D3fix-FG1-dock.png` `21FB350D…D854D` (byte-identical to
TXT-014), `D3fix-FG2-dock.png` `8E2DD5DB…C86A006BD406EC6E2BCA413C5`,
`D3fix-FG1-cards-settled.png` `07D2384074D431F280CAC3F22DB24396BC2F436E6F5D2D879B5D241A65460F95`,
`D3fix-FG2-cards-settled.png` `762106CFD08936718121C7044B46B9E239B7B0CEB5894C35B31F85702AB8E69F`.

Native preview/export pixels remain **NOT TESTED** (Rust radii are
unit-pinned predictions mirrored by TS; no native session). Goldens
unchanged (62/62) — Rust glow formulas did not move.

Preset-gallery canvas tiles (D12) and Rust gallery glow shorthand remain
separate defects, untouched here.
