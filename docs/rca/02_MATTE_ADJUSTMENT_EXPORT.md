# DEF-UAT-02 — Color Matte and Adjustment Layer export

Evidence basis: UAT-001 reports and preserved project under C:\Users\jishu\Documents\Octavius_Independent_UAT_001; read-only source inspection at c09a460 and pre-install candidate 010c450. The installed executable predates later source changes. No live interaction was performed because editing/export/baking would alter the preserved project or cache.

## 1. Original defect ID

DEF-UAT-02

## 2. Original observed behaviour

Color Matte selected as #3B82F6 produced RGB (0,0,0) at 1332 s; standalone Adjustment Layer also black at 1327 s.

## 3. Reproduction procedure

Create a colored matte and standalone adjustment, place sequentially, export, sample both segment frames. Separately test adjustment above actual footage with an effect.

## 4. Reproduction result

Historical export frames B50 are black. Read-only inspection of saved `UAT001_Baseline.octavius` shows `colormatte` clip lacks `details.color`; standalone adjustment has zero effects. No new export run.

## 5. Relevant source files and exact function names

`panels/project-panel.tsx` `handleCreateColorMatte`; `timeline/timeline.tsx` `handleDrop`; `timeline/timeline-media-drop.ts` `prepareMediaDrop`; `src/store/upload-store.ts` `addFileToTimeline`; `rust/export/crates/snapshot/src/project_state.rs` `ProjectState::from_snapshot`, `parse_hex_color`; `rust/export/crates/render-graph/src/builder.rs` source-node construction.

## 6. Execution flow

Picker color → `UploadedFile.color` → drag payload → `prepareMediaDrop` creates `mockUpload` without `color` → `addFileToTimeline` writes `details.color: upload.color` (undefined) → persisted clip omits color → native snapshot cannot parse color → export does not produce requested matte color.

## 7. Authoritative state owner

Project clip `details.color` is authoritative for native export; the uploaded media row is only the drag source.

## 8. Technical evidence

Saved clip type `colormatte` has detail keys `height,name,playbackRate,src,volume,width`, no `color`; `prepareMediaDrop` omits color while `addFileToTimeline` expects it; native parser reads `details.color`. UAT pixel samples are all black.

## 9. Exact root cause

CONFIRMED for matte color loss: `prepareMediaDrop` discards the color field from the drag payload when constructing `mockUpload`. Adjustment behavior is INCONCLUSIVE as a defect: tested alone, no underlying footage and no effect.

## 10. Why the root cause produces the observed symptom

The native matte builder receives no parsed RGB value, so it cannot render #3B82F6; standalone adjustment has no image content to modify and black can be the expected result.

## 11. Proposed minimal correction

Carry validated matte RGBA into the timeline clip's canonical details across drag and persistence. Define adjustment standalone contract before any change.

## 12. Potential side effects and dependent modules

Project panel drag payload, timeline placement, native snapshot parser, preview/export parity, alpha handling, old projects missing color.

## 13. Required regression tests

Matte alone/over footage at opaque and partial alpha; save/reopen; preview vs export pixels; adjustment above footage with effect; standalone contract test.

## 14. Remaining uncertainties

Exact native fallback when color is absent; whether preview displayed intended color during original run; adjustment compositing contract.
