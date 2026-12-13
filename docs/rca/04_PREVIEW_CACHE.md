# DEF-UAT-06 — Preview cache consumption and invalidation

Evidence basis: UAT-001 reports and preserved project under C:\Users\jishu\Documents\Octavius_Independent_UAT_001; read-only source inspection at c09a460 and pre-install candidate 010c450. The installed executable predates later source changes. No live interaction was performed because editing/export/baking would alter the preserved project or cache.

## 1. Original defect ID

DEF-UAT-06

## 2. Original observed behaviour

Ready artifacts persisted, but explicit bake after split/effect/duplicate/caption edits added no segments; index access timestamps did not advance.

## 3. Reproduction procedure

Bake a controlled range, verify index/artifact, play, inspect cache-hit telemetry; edit one dependency, regenerate, compare key and pixels.

## 4. Reproduction result

Historical generation and durability confirmed; consumption and invalidation inconclusive. Index inspected read-only here; no new bake or cache mutation.

## 5. Relevant source files and exact function names

`hooks/use-preview-render-status.ts` event handler; `src-tauri/src/preview_render/commands.rs` `octavius_preview_render_generate`; `service.rs` `enqueue_render`, `resolve_cached`; `worker.rs` projection/commit path; `reader.rs` playback reader; `rust/engine/crates/octavius-preview-cache/src/store.rs` `note_access`, `checkpoint_access_times`.

## 6. Execution flow

UI render event → native enqueue → snapshot projection/dependency key → ready lookup or worker encode/commit → playback resolver/reader → in-memory access note → optional index checkpoint.

## 7. Authoritative state owner

Native preview cache store/index owns durable artifacts; preview snapshot revision and projection own validity.

## 8. Technical evidence

UAT `12_PREBAKE_VERIFICATION.md`: 641 ready segments, count frozen after edits, no later `lastAccessedUnixMs`. `note_access` is in-memory; `checkpoint_access_times` is separate, so unchanged disk access time alone cannot prove no hit.

## 9. Exact root cause

INCONCLUSIVE. The access-timestamp inference is invalid without checkpoint evidence; no captured post-edit projection keys, job status, resolver hit/miss, or pixel comparison establishes a key defect.

## 10. Why the root cause produces the observed symptom

A ready lookup may legitimately skip encoding; a stale key could also skip it. Available observation cannot separate these.

## 11. Proposed minimal correction

Add/consume read-only hit/miss and key telemetry, then correct only the mismatched dependency or invalidation transition found.

## 12. Potential side effects and dependent modules

Snapshot revision, cache store, reader, preview scheduler, captions/effects, profile identity, restart.

## 13. Required regression tests

Hit/miss with identical state; each edit type; profile mismatch, corrupt artifact, cancel, restart; compare pixels and durable access checkpoint.

## 14. Remaining uncertainties

Actual cache hit counters, keys before/after edits, checkpoint scheduling, artifact selection.
