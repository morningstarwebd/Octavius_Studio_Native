# DEF-UAT-09 — Drag-and-drop timeline positioning

Evidence basis: UAT-001 reports and preserved project under C:\Users\jishu\Documents\Octavius_Independent_UAT_001; read-only source inspection at c09a460 and pre-install candidate 010c450. The installed executable predates later source changes. No live interaction was performed because editing/export/baking would alter the preserved project or cache.

## 1. Original defect ID

DEF-UAT-09

## 2. Original observed behaviour

Three UAT drops appeared to append to track end regardless of apparent drop X.

## 3. Reproduction procedure

Drag onto empty lane, before clip, inside occupied span, between clips and after clip; record clientX, computed dropTimeMs, chosen lane and final clip start.

## 4. Reproduction result

Historical 3/3 append observations. Source deterministically appends if a gap-fit drop is inside an occupied span; no UAT coordinate logs to classify each drop.

## 5. Relevant source files and exact function names

`timeline/timeline.tsx` `handleDrop`; `timeline/timeline-media-drop.ts` `prepareMediaDrop`; `src/store/upload-store.ts` `placeMediaDrop`, `addFileToTimeline`, `resolveGapFitStartMs`.

## 6. Execution flow

Pointer X → content-relative `dropTimeMs` → `placeMediaDrop` default `gapFit` → chosen track's intervals → `resolveGapFitStartMs` returns drop time if it fits a gap, otherwise last clip end → `ADD_CLIP` dispatch.

## 7. Authoritative state owner

Frontend placement resolver chooses start; engine/native project clip display range owns committed position.

## 8. Technical evidence

Source `resolveGapFitStartMs` returns `lastClip.display.to` when drop lies in occupied span or insufficient gap; UAT B16/B41/B42 show append but do not record hit coordinates/track intervals.

## 9. Exact root cause

CONFIRMED mechanism for overlap drops: gap-fit intentionally appends when there is no fitting gap at the drop point. Classification as a defect remains INCONCLUSIVE pending intended overwrite/insert contract and exact UAT coordinates.

## 10. Why the root cause produces the observed symptom

The requested visual X is not an exact-placement command; default gap-fit changes start to track end on collision.

## 11. Proposed minimal correction

Clarify product contract. If exact drop intended, expose collision choice or route to explicit overwrite/insert; preserve gap-fit for append gestures.

## 12. Potential side effects and dependent modules

Track placement, linked audio, snapping, drag preview, overlaps, source Insert/Overwrite.

## 13. Required regression tests

Empty/before/between/occupied/after, zoom/scroll, snap, video+audio link, explicit collision behavior.

## 14. Remaining uncertainties

UAT clientX/dropTimeMs/track; intended collision policy.
