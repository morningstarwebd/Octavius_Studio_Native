# DEF-UAT-04 — Sequence Width, Height and FPS controls

Evidence basis: UAT-001 reports and preserved project under C:\Users\jishu\Documents\Octavius_Independent_UAT_001; read-only source inspection at c09a460 and pre-install candidate 010c450. The installed executable predates later source changes. No live interaction was performed because editing/export/baking would alter the preserved project or cache.

## 1. Original defect ID

DEF-UAT-04

## 2. Original observed behaviour

Width/Height typing, arrows and chevrons appeared inert; FPS decrement 30→25 worked, increment inert.

## 3. Reproduction procedure

Open Sequence Settings; focus each numeric control; type valid values and use arrows/spinners; accept, save, reopen, inspect canvas/timebase.

## 4. Reproduction result

Historical calibrated UAT attempts only; no live rerun or controlled DOM/IPC event trace.

## 5. Relevant source files and exact function names

`menu-adoption/dialogs.tsx` `NewProjectDialog`, `ProjectSettingsDialog`; `menu-adoption/adoption-dialogs.tsx` `AdoptionDialogs`; `engine/commands/part_02.ts` `setCanvas`, `setFps`; `engine/engine-core/reducer.ts` `SET_CANVAS`, `SET_FPS`; `settings/sequence-settings-dialog.tsx` where current newer route differs.

## 6. Execution flow

Number input `onChange` normalizes immediately → draft → OK → commands → reducer → native mirror → persistence. Which dialog UAT actually exercised must be verified.

## 7. Authoritative state owner

Root sequence canvas and timebase in project state.

## 8. Technical evidence

UAT B07–B10 and UIA unchanged values; source contains immediate numeric clamping and multiple settings dialog implementations. No input events or command acceptance trace exists.

## 9. Exact root cause

INCONCLUSIVE. Immediate clamping is a possible typing issue, but it does not explain every spinner observation, and active dialog/IPC path is unproven.

## 10. Why the root cause produces the observed symptom

Input re-render, focus/automation, validation, and native rejection can all yield the same read-back symptom.

## 11. Proposed minimal correction

Instrument the actual dialog event and command result; repair only the rejected or overwritten transition.

## 12. Potential side effects and dependent modules

Canvas geometry, preview profile, export dimensions, sequence persistence and timeline preservation.

## 13. Required regression tests

Typing, arrow/spinner, invalid values, save/reopen, dimension changes with timeline retained.

## 14. Remaining uncertainties

Active dialog version in installed binary; event sequence; native rejection reason.
