# Superimposition plan — three comparison layers

The word "superimpose" here means more than blending two screenshots. For a live editor, three
layers must agree before a surface can be called matched.

## Layer 1 — Graph superimposition (structure)

Overlay the React element graph on the GPUI element graph by **logical id**, not by pixel location.
For each React entry (`02_REACT_FRONTEND_MAP/component-registry.json`), find the GPUI counterpart
(`03_GPUI_FRONTEND_MAP/component-inventory.json`) and record:

- same children set? same control count? same exact strings?
- same status? (`present` vs `stub` vs `deferred` vs `approximation`)
- same state owner and backend command path?

A missing child or a count mismatch is a **gap**, even if the pixels look identical.

## Layer 2 — Pixel superimposition (appearance)

Use `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/compare_manual.py` with explicitly recorded rect pairs. Both sides
must be captured with the same logical fixture (`acs_project_v1`) and the same viewport.

- React: `S001..S100` scenarios + `S200/S201/S202` datasets at 1600×900 and 1536×864.
- GPUI: `Gxxx` captures via `OCTAVIUS_GPUI_VERIFY`, one state per run.
- Record MAE, indicative parity %, dominant-colour delta, and the rect pair.

**Honest limit**: GPUI client is 1539×844 for a 1600×900 request. Pixel crops are resampled and
**indicative only**. ≤1 px geometry is proven from `docs/10_UI_PORT_ATLAS/all-about-front-end/measurements/*.json`
rects, never from the crop metric.

## Layer 3 — Behavioural superimposition (live)

Overlay the two dual-bag logs for the same scripted interaction (see `../05_VERIFICATION_SYSTEM/`).
This is the decisive layer: identical pixels with a different command sequence is a failure.
Apply `D01..D12` detectors; classify every divergence; mutation-check each detector used.

## Comparison matrix contract

`compare-matrix.json` rows:

```json
{
  "id": "P01.media-bin",
  "reactId": "react.project-panel",
  "gpuiId": "gpui.media-bin",
  "graphVerdict": "match|gap|deferred",
  "pixelVerdict": { "mae": 9.917, "indicativePercent": 96.11, "rectPair": "..." },
  "behaviourVerdict": "exact|semantic|divergent|pending",
  "overall": "pass|fail|pending",
  "evidence": ["..."]
}
```

`overall` is `pass` only when all three layers pass (or a divergence is an accepted, cited
documented approximation / deferred native surface).

## Surfaces to compare (from the existing atlas)

Shell/navbar/frames (R01–R06), menus and submenus (R03/R04/R24–R26), source monitor (R07),
media bin (R09 + P01), media toolbar (R10), menu rails (R11), Motion/Opacity (R12), text panel
(R13/R14), presets/cards (R15/R16), recording (R17), transitions rows (R18), keyframes (R19),
empty/curve (R20), expansion (R21), timeline (R22), hidden panels (R23), scopes (R27), effects
catalogue (R28), context menus (S011/S015), export popover (S100), shortcuts dialog (S099),
workspaces (workspace-*.json), dialogs and drawers under `docs/10_UI_PORT_ATLAS/all-about-front-end/measurements/`.

## What is explicitly out of comparison

Real frames, waveforms, audio analysis, screen capture, export execution, VCS, browser agent,
AI gateway, connectors, power-word detection — all `deferred` by user scope. Their React presence
is mapped and their GPUI absence is recorded, but neither is a failure.
