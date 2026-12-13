# SEQ-FPS — Sequence FPS versus export FPS

Evidence basis: UAT-001 reports and preserved project under C:\Users\jishu\Documents\Octavius_Independent_UAT_001; read-only source inspection at c09a460 and pre-install candidate 010c450. The installed executable predates later source changes. No live interaction was performed because editing/export/baking would alter the preserved project or cache.

## 1. Original defect ID

SEQ-FPS

## 2. Original observed behaviour

Saved sequence was 25 fps; UAT exported 30/1 fps, 40,077 frames over 1335.9 seconds.

## 3. Reproduction procedure

Set 25 fps, save, export through the exact UAT popover, inspect request arguments and ffprobe output.

## 4. Reproduction result

Historical ffprobe and saved JSON confirm mismatch; no new export. Current export adapter/native handler changed after the installed build, so their behavior cannot be attributed to that binary.

## 5. Relevant source files and exact function names

`render/export/snapshot.ts` `createExportSnapshot`; `store/use-download-state.ts` `startExport`; `render/tauri-export-adapter.ts` `runNativeExport`; `src-tauri/src/commands/export.rs` `octavius_export_start`, `queue_native_export`, `spawn_export_worker`.

## 6. Execution flow

Sequence timebase → frontend snapshot → IPC fps/config → native job request → render state/settings → muxer metadata. A separate Export Workspace config can override rate; UAT used simple popover.

## 7. Authoritative state owner

Root sequence timebase is project authority; explicit export configuration may override only by documented user choice.

## 8. Technical evidence

Saved project root sequence `fps=25`; UAT `08_EXPORT_AND_MEDIA_VALIDATION.md` ffprobe `30/1`. Pre-install candidate adapter passes `snapshot.fps`; native request accepts caller fps and optional config. There is no captured UAT IPC payload.

## 9. Exact root cause

INCONCLUSIVE. The observed 30 cannot be reconciled with the inspected candidate popover path without runtime request/config and build provenance.

## 10. Why the root cause produces the observed symptom

A 30 fps value must enter before encoder settings, but available evidence does not identify which boundary supplied it.

## 11. Proposed minimal correction

Once the offending boundary is observed, propagate the authoritative rational timebase through request, frame count, timestamps and muxer.

## 12. Potential side effects and dependent modules

Audio sync, range bounds, cache profile, frame count, fractional-rate projects.

## 13. Required regression tests

24/25/30/29.97 fps through popover and workspace; assert IPC args, frames, timestamps, ffprobe and AV sync.

## 14. Remaining uncertainties

Installed frontend bundle revision; actual export IPC payload; hidden config or stale project projection.
