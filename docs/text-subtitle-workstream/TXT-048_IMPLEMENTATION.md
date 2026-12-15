# TXT-048 — Export fixtures and parity qualification

Baseline `677a232b72bc` (ledger 384); freeze identity `9ae41a7178a0`.
Harness-only extension of `txt031-export-probe` with three TXT-039
fixtures; canonical `run_export_job` at 640×360@30, 150 frames each.
All 8 exports OK (manifest in `evidence/txt048-export-out/`).

## Fixture results (frame 75 = 2.5s unless noted)

| Fixture | Export result | vs dock (post-042/043/044) |
|---|---|---|
| txt048-longline (8 words @48, no breaks) | **FAIL D048-01:** single row overflowing canvas — visible `WO THREE FOUR FIVE SIX SEVEN`, ONE/EIGHT clipped at edges; xExtent 0–632 of 640; white 3707px + yellow 576px (FIVE active) | Dock wraps at 600px box (4 rows at dock scale, TXT-043). Export layout does not wrap/clamp to canvas when `details.width` absent — content loss. |
| txt048-emptywords (`HELLO WORLD`, `words=[]`) | **PASS:** both words rendered centered (x 180–461, 1947 white px) | Rust derives tokens from text; now convergent with dock post-TXT-044. |
| txt048-absentstyle (LK, no family/weight/style/align keys) | **PASS (timed semantics):** renders centered fallback font, 341 yellow px (active timed colour #FFD700 default at this t, same as longline's FIVE) | Dock static shows white (TXT-033 N2 semantics); no phantom italic; absence does not drop the clip. |

## D048-01 (new defect, filed not fixed)

Export caption layout with absent `details.width` uses an
unbounded/text-fit box rather than clamping/wrapping to the frame;
long captions clip at both edges instead of wrapping. Dock
(post-TXT-043) wraps at the 600px canonical box. First divergence:
Rust layout box-width default (`typography_eval` builder) vs TS
`calculateTextStyles` maxWidth 600 chain. Proposed correction
(separate slice): clamp/wrap export layout to min(box, canvas)
with the shared breaker semantics; regression: txt048-longline
frame must show all 8 words within 0–640.

## Evidence

- `evidence/txt048-export-out/*.mp4` + snapshots + `manifest.json`
- `evidence/TXT-048-frame-analysis.json` (white px/bands) +
  yellow/extent counts in slice log (`analyze048b.py`)
- Frame PNGs `txt048-*-f10/f75.png` (visually inspected: absentstyle
  LK yellow centered; longline clipped row; emptywords both words)
- Probe extension diff confined to
  `tools/text-subtitle-qc/txt031-export-probe/src/main.rs`
  (3 fixture definitions); no renderer/pipeline changes.
  Golden untouched (hash verified at close).
