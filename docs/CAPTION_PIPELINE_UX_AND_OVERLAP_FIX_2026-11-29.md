# Caption pipeline UX and timeline-overlap fix — 2026-11-29

## 1. What changed

Two independent problems in the caption pipeline were fixed.

**UX (model download → generation):** the flow is now one continuous gesture. Completing model setup automatically resumes the generation that triggered it, gate messages are visible outside the generation overlay, and all native state strings are translated into product copy at one boundary.

**Timeline:** caption placement now preserves engine layer boundaries and silence gaps, uses the media clip's timeline position as its origin, enforces a strict non-overlap invariant on captions and words, stores word times in absolute milliseconds, and replaces previously generated captions in the same time span instead of appending duplicates.

## 2. Why

- After a fresh model download, `onReady` only stored the profile; generation never resumed and the user had to redo the whole flow.
- `generationStatus` was rendered only under `isGenerating`, so every pre-generation gate message was invisible.
- `event.message`, `ev.stage`, raw `err.message`, GGUF filenames, hashes and error codes were printed directly in the UI.
- The editor flattened engine layers and re-grouped by fixed word count, crossing speaker turns and pauses; caption times were 0-based rather than offset by the media clip; no overlap check existed anywhere in the reducer, renderer or export validator; per-word times were in seconds while the renderer reads milliseconds.

## 3. Files

New (pure, dependency-free, directly unit-testable):
- `apps/editor-ui/src/features/editor/captions/caption-copy.ts`
- `apps/editor-ui/src/features/editor/captions/caption-timeline.ts`
- `apps/editor-ui/tests/caption-copy-mapping.test.ts`
- `apps/editor-ui/tests/caption-timeline-build.test.ts`

Modified:
- `apps/editor-ui/src/features/editor/captions/model-setup-dialog.tsx`
- `apps/editor-ui/src/features/editor/timeline/header.tsx`
- `apps/editor-ui/src/features/editor/utils/captions.ts`
- `apps/editor-ui/src/features/editor/ai/utils/transcribe.ts`

## 4. Architecture rules affected

- §14 UI ↔ native separation: the native DTO surface stays raw and typed; translation happens in one frontend boundary module. No domain validation was duplicated in the frontend — the engine still owns timing production.
- §8 temporal rules: all caption/word times have one unit (absolute timeline milliseconds); no silent unit conversion.
- §5 data integrity: previously generated clips are replaced within a validated time span; manual caption clips are never removed; a failed native batch is reported rather than announced as success.
- §3 line limits: all new/rewritten files are ≤ 225 lines.

## 5. Tests executed

- `node --import tsx --test tests/caption-timeline-build.test.ts tests/caption-copy-mapping.test.ts tests/native-captions-contract.test.ts tests/caption-text.test.ts tests/per-word-effects.test.ts`
- `npm run typecheck` (`tsc --noEmit`)
- `npm test` (full editor-ui suite, acceptance boundary)

## 6. Exact results

- Targeted suite: **52 tests, 52 pass, 0 fail.**
- `tsc --noEmit`: **clean.**
- Full editor-ui suite: **3841 tests, 3831 pass, 10 fail.** All 10 failures are in files untouched by this change (`agent-x-runtime-drift`, `compare-view-contract`, `creative-look-*`, `editor-dispatch-authority`, `effect-capability-manifest`, `frontend-conventions`, `menu-adoption`, `snapshot-keyframe-ids`, `text-native-dispatch-contract`) and correspond to unrelated pre-existing working-tree modifications. None are in caption files.

## 7. Verification matrix (requirement → code path → test → result)

| Requirement | Code path | Evidence | Result |
|---|---|---|---|
| Auto-resume after download | `model-setup-dialog.tsx` `finish()` → `header.tsx` `onReady` → `handleAutoCaption(config, profile)` | Source trace; independent audit re-check | Implemented, audited (not E2E in a live shell) |
| Gate messages visible | `header.tsx` `notice` portal, gated on `!isGenerating` | Source trace | Implemented |
| No native strings in UI | `caption-copy.ts` used by all live caption call sites | `caption-copy-mapping.test.ts` (5 tests) | Unit-tested, audited |
| Layer/speaker boundaries respected | `splitLayerIntoLines` | `caption-timeline-build.test.ts` (2 tests) | Unit-tested |
| Strict non-overlap | `resolveNonOverlappingRanges` + `fitWordsToRange` | Regression test for the audit's counterexample; 8 build tests | Unit-tested, independently audited |
| Clip timeline origin | `timelineOffsetMs: mediaClip.display.from` | `clip timeline offset is the origin` test | Unit-tested |
| No duplicate caption sets | time-span-based stale-clip replacement in both generation paths | Independent audit re-check | Implemented, audited |
| Word times in ms | absolute ms in `buildCaptionClips` and `generateCaption` | Native renderer contract (`builder.rs:696,720`) traced by audit | Audited |

## 8. Known limitations / remaining work

- **Deferred:** the AI transcription path (`ai/utils/transcribe.ts`) still groups words by width/punctuation from a flattened stream via `utils/captions.ts`; it does not honour engine layer boundaries. It does receive strict non-overlap, correct ms timing, friendly copy and stale-set replacement.
- **Deferred:** `hooks/use-auto-caption.ts` still contains raw native strings, but it has no callers.
- **Deferred:** the TS reducer and Rust reducer disagree on locked-track deletes/adds. The live generation path now refuses a locked subtitle track with a visible notice, so no silent divergence occurs from that path; the underlying reducer asymmetry remains.
- **Not E2E-tested:** no live desktop-shell run with a real model download and real multi-speaker media was performed. Verification is source-level, unit-level and audit-level.
- **Not committed:** no commit was made.

No code outside the files listed in §3 was modified by this task.
