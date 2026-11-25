# P03 — Effect Controls (work index)

See `../06_PARITY_LEDGER.md` for the five-stage table and `../03_FOLDER_CATEGORIES.md` for the
folder convention.

## 1. Read (source actually opened)

- `effect-controls-inner.tsx:38-45,53-71,73-88` — `dispatchEdit` / `dispatchTransform` / volume /
  adjustment payloads, RAF throttling, `safeValue = Number.isFinite(v) ? v : 0`.
- `sections/motion-section.tsx:46-142` — six row mappings (details key + transform key).
- `sections/time-opacity-section.tsx:36-57` — opacity normalization and mask editor dispatch.
- `sections/adjustments-crop-section.tsx:24-150` — adjustment/volume/crop keys.
- `sections/applied-effects-section.tsx:124-145,93-122` — bypass via `params.__muted`, remove via
  ordered `appliedEffects` splice.
- `apps/native-gpui/src/ui/panels.rs` — rendered inspector, static (inert) property rows.
- `rust/engine/crates/octavius-core/src/commands.rs` + `reducer/reduce.rs:207-311` — exact
  `UpdateClip` / `ToggleEffect` / `RemoveEffect` shapes and reducer semantics.
- `apps/native-gpui/src/bridge.rs:115-130` — `EngineBridge::dispatch` into the authoritative Store.

## 2. Dataset (before implementation)

- Check card: `../04_CHECK_CARDS/P03_effect_controls_check.json`.
- React: `UI_PARITY_ATLAS/captures/react/S001_base.png` + `measurements/S001_base.json`
  (panel rect `1283.2,56,316.8×844` at 1600×900).
- GPUI baseline: `UI_PARITY_ATLAS/captures/gpui/G018_effect_controls_1600x900.png`.

## 3. Implemented (production call path)

- New `apps/native-gpui/src/ui/effect_controls_patch.rs` (305 lines) — typed `PropertyPatch`
  builder. Every row maps to the exact React details key and optional `TransformPatch`, with
  `NaN → 0`, min/max clamping and percent→fraction conversion. Empty clip/effect ids are **declined**
  (fail-closed), never dispatched. `bypass_command` mirrors React's `params.__muted` toggle in one
  `UPDATE_CLIP`; `toggle_effect_command` and `remove_effect_command` are typed wrappers.
- New `apps/native-gpui/src/ui/effect_controls_rows.rs` (161 lines) — render-only property row.
  GPUI 0.2.2 has no text-input primitive on a plain div, so arrow / Home / End keys on the focused
  numeric field are the equivalent of React's `<Input onChange>`. Geometry is unchanged
  (72/2/52/24/8 px). Caller supplies the edit callback; IDs are never captured stale.
- `panels.rs` is a thin adapter: the edit callback re-reads every id in `ui.selection` from the engine
  at event time and dispatches a typed command per id (React dispatches to all selected clips).
  BYPASS and remove iterate all selected ids; per-effect mute is single-clip like React's
  `applied-effect-row.tsx`, and writes `params.__muted` via `UPDATE_EFFECT` (not `enabled`).
- `panels.rs` went 1314 → 1313 lines (no growth); both new modules are ≤320 lines.

## 4. Verified

- `../verify/P03_effect_controls_test.txt` — two mutation checks: scale `v/100 → v` (RED `2 failed`,
  GREEN `7 passed`) and the audit-found Anchor X clobbering `anchor_y` (RED `2 failed`, GREEN
  `8 passed`). Store contract test proves `UPDATE_CLIP` advances the revision, changes
  `transform.scale_x` + `details.scale`, preserves the opposite anchor axis, and round-trips
  BYPASS/restore.
- Full suite: `91 passed; 0 failed` (was 82). `cargo build`: `Finished dev profile`.

## 5. Compared

- `UI_PARITY_ATLAS/measurements/p03_effect_controls_compare.json` — MAE 11.107, 95.64%
  **indicative**, dominant-colour delta 3.46. GPUI crop resampled (client 1539×844 vs viewport
  1600×900); this is not ≤1 px proof. The change is logic-only: no geometry, colour or string in the
  render path was modified. The decisive proof is the mutation-checked command payload.

## 6. Independent audit

`INDEPENDENT_AUDIT.md` records a fresh-session audit that initially **failed** the panel: a critical
anchor-axis clobber and a major mute-semantics mismatch, plus five minor issues. All seven were
remediated and re-verified; the two critical/major guards now have recorded RED→GREEN mutation
checks.

## 7. Deferred / limitations

- No mouse drag on the slider track (GPUI 0.2.2 exposes no per-element bounds for a click-to-value
  mapping); keyboard stepping is the implemented edit path.
- Applied-effect reorder / copy-paste / context menu (P10); stopwatch keyframe add (P11).
- Static `✓` glyph does not yet reflect `__muted` state; per-effect visual feedback remains a gap.
- Adjustment `syncAdjustmentEffects` applied-effect sync and audio-device `syncAudioClipVolume` are
  native-only/Deferred; the typed details patch is the authority-owning approximation.
- Mask drawing on the preview and Time Remapping speed rows are Deferred.
- No GPUI click-driver E2E yet — detection-rule bag logs remain an open acceptance item.
