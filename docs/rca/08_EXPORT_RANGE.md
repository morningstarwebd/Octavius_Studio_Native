# DEF-UAT-07 — Export In/Out range

Evidence basis: UAT-001 reports and preserved project under C:\Users\jishu\Documents\Octavius_Independent_UAT_001; read-only source inspection at c09a460 and pre-install candidate 010c450. The installed executable predates later source changes. No live interaction was performed because editing/export/baking would alter the preserved project or cache.

## 1. Original defect ID

DEF-UAT-07

## 2. Original observed behaviour

UAT attempted 0–60 s range with Shift+I/Shift+O, yet export rendered full 40,077 frames.

## 3. Reproduction procedure

With timeline focus, set In at zero and Out at 60 s, verify project marks before export, capture IPC range, inspect output duration.

## 4. Reproduction result

Historical full export confirmed. Preserved saved project has both `ui.markIn` and `ui.markOut` null; their values at export submission were not recorded.

## 5. Relevant source files and exact function names

`timeline/header.tsx` `handleMarkIn`, `handleMarkOut`, keydown handler; `menu-bar.tsx` `onMarkIn`, `onMarkOut`; `render/export/snapshot.ts` `createExportSnapshot`; `render/tauri-export-adapter.ts` `runNativeExport`; `src-tauri/src/commands/export.rs` `queue_native_export`, export worker.

## 6. Execution flow

Shortcut (surface-gated) → mark commands → project UI state → snapshot frame window → IPC `rangeInMs/rangeOutMs` → native clamped window → render/audio trim.

## 7. Authoritative state owner

Project UI marks at submission; frozen native export job owns its range thereafter.

## 8. Technical evidence

UAT full export; saved project marks null; source snapshot defaults to natural end when marks null, and pre-install adapter sends explicit full range. Menu label advertises Shift+I/O, while timeline key handler is gated to Program surface; exact UAT focus unknown.

## 9. Exact root cause

INCONCLUSIVE. If marks were null at submission, full export follows code exactly; evidence does not show whether shortcut failed, marks were later cleared, or native ignored valid marks.

## 10. Why the root cause produces the observed symptom

A null mark pair produces full-range snapshot and explicit full-range native request.

## 11. Proposed minimal correction

First verify mark acceptance and submission payload; repair the failing shortcut/range boundary only after observing it.

## 12. Potential side effects and dependent modules

Timeline shortcuts, playback work area, export audio/video bounds, frame-rate conversion.

## 13. Required regression tests

Full, zero-start, short, end-bound, split/caption/audio, reversed range; assert marks, IPC and ffprobe boundaries.

## 14. Remaining uncertainties

Mark values at export time; actual key target; installed IPC arguments.
