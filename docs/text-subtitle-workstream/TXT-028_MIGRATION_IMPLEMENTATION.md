# TXT-028 — Saved-shorthand migration implementation (D1–D4 rulings)

## Source verification before code (contradiction check — none found)
- Panel stroke Thickness slider: min 0, step 0.5 (`part_02.tsx:356-366`) →
  canonical sub-1 widths CAN be panel-authored ⇒ D1 fraction rule scoped to
  shorthand-sourced widths + TXT-020 signature (canonical `width===0.06` with
  `generatedCaptionFor`), panel-authored canonical <1 untouched (pinned).
- EffectsSection never neutralises borderWidth (both-present arises ordinarily).
- No existing load-migration for details effects (word-id harness is test-simulated).

## Implementation
- **New `layout/legacy-effects-migration.ts`** — pure merge fn
  `migrateLegacyClipDetails(details, {clipType, generatedCaption})`:
  never replaces whole effects object; unknown fields/layer order/enabled
  preserved; consumed shorthand keys removed at kind level only.
  Stroke: canonical (signature-convert + D3 neutralise when carrier
  present) / shorthand (→layer, fraction×current fontSize D1) /
  legacy-only (→layer px + neutralise; transparent colour → neutralise only).
  Glow: canonical (top-level legacy → null) / shorthand (radius→blur layer) /
  legacy top-level (domain-aware: plain normalises intensity/spread to 1/0).
  Blur amount → `details.blur` (only when absent). F4 boxShadow, per-word
  maps (D2), animation keys: untouched. Marker `__effectsMigratedV1` set
  only when changed; unchanged returns same reference (idempotent).
- **`editor-storage.ts`**: applied per clip in `loadProjectFromStorage`
  (clipType + generatedCaptionFor from clip metadata).
- **Writers**: `auto-caption-effects` stroke width 0.06→**1.92**
  (0.06×32 generation constant, D4); factory + transcribe emit canonical
  stroke layer, no legacy carriers.

## Red→green evidence
- RED: legacy-migration suite absent-module + header writer expectations
  (4 pass characterization / failures recorded `TXT-028-red.log`).
- Post-fix: **40/40 focused** (legacy-migration 15 + header-shorthand 6 +
  canonical-writers 8 + clip-compat-layers 11 — the latter two unchanged
  semantics), related **88/88**, `tsc --noEmit` exit 0.
- Golden spec untouched (hash-verified); no Rust change.
- Browser (prod build BUILD_ID `pV_xUTIB_ZIUWzPg3GrrM`): seeded F1
  shorthand clip → reload → autosaved storage shows canonical glow
  (blur 18), stroke width 1.92, `details.blur` 2, legacy neutralised,
  marker set (`TXT-028-load-probe.json`). Attempt 1 lost the known
  editor seed/autosave race; attempt 2 succeeded (recorded honestly).

## Dimension states
Source PASS · Unit PASS · Contract PASS (golden untouched) · Integration
PARTIAL (load wiring browser-proven; native load path NOT TESTED —
Rust consumers receive migrated details via TS snapshot) · Browser
PARTIAL (load migration + persistence proven; editing migrated clips in
dock not exercised) · Native/visual/export-fidelity/performance NOT TESTED.
N9 untouched (certification evidence preserved).
