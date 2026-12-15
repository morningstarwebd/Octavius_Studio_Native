# TLPB-001 — Timeline playback follow correction (implementation)

Isolated slice. No TXT-042–048 evidence, GPUI, track, audio-extraction, or
playback-architecture changes. TXT ledger/report hashes preserved (see
identity file); this workstream keeps its own append-only `ledger.jsonl`.

## Root cause (Phase 1+2, accepted)

`timeline-scroll-sync-hook.ts` follow effect scrolled on every store wake
while playing whenever the playhead passed 75% of the viewport — jumping on
the first tick after Play, overriding manual scrolling within 100 ms, and
computing pixels from a private `ui.zoom ?? 0.1` fallback that disagreed
with `selectZoom` (`?? 1/300`) used by rendering.

## Contract (Phase 3, authorized)

1. No repositioning on the first playback tick; follow engages only after a
   genuine threshold crossing by a previously visible playhead.
2. Manual navigation suspends follow; resumes on pause/reset or when
   playback progression takes the playhead completely outside the viewport.
   User-scroll off-screen must not immediately reactivate.
3. Zoom resolves exclusively through `selectZoom`.
4. Existing 75% → 25% paging retained once engaged.

## Implementation

- New pure controller `apps/editor-ui/src/features/editor/timeline/timeline-follow.ts`
  (145 lines): baseline-on-first-tick, progression bounded by
  `|rate| × elapsed × ppm` (×3 slack, 250 ms floor — a seek cannot pass),
  suspension on non-programmatic `scrollLeft`, resume only on
  progression-caused viewport exit or pause.
- `timeline-scroll-sync-hook.ts` (169 lines): store subscription delegates
  to the controller with `selectZoom`-derived ppm; zoom-anchor writes and
  follow paging record programmatic writes; the native scroll listener
  routes manual navigation into suspension. Legacy inline predicate and
  private zoom fallback removed.

## Verification

- `tests/timeline-playback-follow.test.ts`: 11/11 pass (red-first: module
  missing → green). Covers Play start, pause, seek, web-tick progression,
  native-anchor progression, manual suspend/non-reactivation, progression
  resume, pause reset, unset-zoom legacy project, zoom-anchor write.
- Related timeline tests: 27 pass; 1 pre-existing failure in
  `timeline-native-authority-contract.test.ts` (stale regex vs drag-session
  injected `deps.router.batchBegin`; file untouched by this slice).
- `tsc --noEmit`: no errors in touched files.
- Runtime trace `evidence/TLPB-001-runtime-trace.json`: production
  controller through the real EngineStore — Play at playheadPx 1000 (past
  the 900px trigger) writes no scroll; exactly one programmatic page at the
  genuine 90100 ms crossing; user scroll suspends and holds; pause resets
  with no scroll write.
- GPUI: no follow writer exists in `apps/native-gpui` (grep: no
  scroll-to-playhead path) — no GPUI change necessary or made.
