# PRG-03 — F-05 Color Tool Card Parameter Propagation Fix

| Field | Value |
|---|---|
| Scope | Six horizontal color tool cards discarding `params`/`onUpdate` into local state (wheels, curves, qualifier, mask, lens, tracker) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 19:38:35 +05:30 (IST) |
| Status | **Source-fixed · Unit-tested (executed, structural contract) · Not runtime-qualified** |
| Next step | Awaiting review. Export-completion qualification remains separate/outstanding. |

## Root cause

`HorizontalToolStrip` passes the shared lumetri bridge `params` (flattened,
`grading-bridge.ts:104-157`) and `onUpdate` (path → `PATH_MAP` translation
→ nested patch into the clip's Lumetri effect, `:197-226`) to all seven
cards. BasicCorrectionCard consumes them; the other six destructured
`{ params: _params, onUpdate: _onUpdate }` and kept every control in
`useState` — edits died on unmount, never reached effect params, preview,
or export. Verified current at PRG-01 (6 files) and again at PRG-03 start.

## Fix per card (canonical bridge paths; working sibling panels as contract)

| Card | Reads (now from bridge params) | Writes (now via onUpdate) |
|---|---|---|
| Color wheels | `colorWheelsAndMatch.{shadows,midtones,highlights}.{r,g,b}` → position via canonical `biasToWheelPosition`; Lift/Gamma/Gain readouts from `*Amount` | Drag: `wheelPositionToBias(nx,ny)` → `colorWheelsAndMatch.<name>.{r,g,b}`; Reset: `onUpdate("colorWheelsAndMatch", {})` |
| Curves | `rgbCurves.<master\|red\|green\|blue>` points (array or `{points}` shape); path drawn from points | Reset: `rgbCurves.<channel>` = identity `[{0,0},{255,255}]` |
| Qualifier | `qualifier.refine.{blur,feather}` (fallback top-level `refine`), `correction.showMask` | `qualifier.refine.blur`, `qualifier.refine.feather`, `qualifier.correction.showMask`; Reset writes defaults (0 / 2) |
| Mask | `mask.{feather,opacity,inverted}` (LumetriMaskParams shape) | `mask.feather`, `mask.opacity`, `mask.inverted`; Reset writes model defaults (0/100/false) |
| Lens & Transform | `lens.{enabled,distortion,vertical,horizontal}`, `chromaticAberration.{enabled,amount,redCyan,blueYellow}` (defaults = prior local defaults) | Same paths on every toggle/slider/reset |
| Tracker | `tracker.{mode,motion}` | `tracker.mode`, `tracker.motion` on selection change |

No parent/bridge changes. No `_params`/`_onUpdate` remain in `tools/` (grep-verified).

## Honest residuals (inert-by-contract, documented in code)

- **Lens + tracker:** no downstream lumetri/native contract exists for
  these namespaces today (searched model/panels: none). Values now persist
  in effect params via the bridge instead of vanishing, but no renderer
  consumes them yet. This closes the discard defect; it does not claim
  lens/tracker rendering.
- **Mask shape** (rect/ellipse/pen): no field in `LumetriMaskParams`;
  stays a local preview selection. Mask geometry editing is a separate
  system, untouched.
- **Curves card** has no point-drag interaction (none existed); wiring
  covers read/display-from-params + reset-write. Point editing remains
  the full curves panel's job.
- **Wheels Lift/Gamma/Gain** are readouts fed by `*Amount` params (amount
  sliders live in the full panel, not this strip).
- Wheel drag remains click-to-set (pre-existing interaction model);
  canonical conversion helpers reused from `color-controls/part_01`.

## Files changed

| File | Change |
|---|---|
| `tools/color-wheels-card.tsx` | Params-derived positions, canonical bias conversion, bridge writes/reset |
| `tools/curves-card.tsx` | Params-driven points/path, bridge reset per channel |
| `tools/qualifier-card.tsx` | Bridge reads/writes for blur/feather/showMatte + working reset |
| `tools/mask-card.tsx` | Bridge reads/writes feather/opacity/inverted + working reset |
| `tools/lens-transform-card.tsx` | Bridge reads/writes lens/chromatic namespaces |
| `tools/tracker-card.tsx` | Bridge reads/writes mode/motion; tracking toggle stays local transport state |
| `tests/color-tool-cards-f05.test.ts` (new) | 6 structural contract tests (no discarded props; canonical paths per card) |

## Tests and execution

| Attempt | Result |
|---|---|
| `node --import tsx --test tests/color-tool-cards-f05.test.ts` | **6/6 executed pass** |
| `tsc --noEmit` (editor-ui) | Clean (no errors) |
| Biome check on touched files | Only pre-existing `useButtonType` a11y warnings (unchanged patterns); no new lint from this change |
| Live UI drive of cards | Not performed (dev-server instability per PRG-02; needs packaged-app run) |

## Qualification

| Label | Status |
|---|---|
| Source-fixed | **Yes** — all six cards consume bridge contract |
| Unit-tested | **Executed** (structural contract tests + typecheck) |
| Runtime-qualified | **No** — no live card interaction in packaged app yet |
| Release-qualified | **No** |

**Outstanding (unchanged):** export-completion qualification (PRG-02 gap)
and the full golden workflow. **Stopping here.**
