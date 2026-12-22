# Architectural Decision Record

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
Format: decision · context · chosen option · rejected alternatives · evidence · consequences.

## ADR-001 - Rust owns authoritative project state

**Context:** the editor needs one state authority across UI, agent and runtime.
**Chosen:** Rust `Store` (with fenced dispatch, receipts and id mappings) is authoritative; TypeScript keeps a synchronized optimistic projection.
**Rejected:** TS-authoritative state with Rust as a worker; two independent stores.
**Evidence:** `dispatch_fenced.rs:22-210`, `engine-core/reducer.ts:426`, parity harness.
**Consequences:** every TS semantic must be in the parity gate; receipts must carry identity mappings.

## ADR-002 - Keep both CPU and GPU render backends

**Context:** CPU is the fallback and GPU the fast path; they have diverged.
**Chosen:** keep both, require an analytic oracle and explicit CPU routing for unsupported operations.
**Rejected:** GPU-only (loses fallback); CPU-only (loses measured GPU capability).
**Evidence:** `builder.rs` vs `renderer/timeline`, `semantic_oracle_test.rs`.
**Consequences:** per-operation capability declarations must be truthful.

## ADR-003 - VCS remains disabled in the product

**Context:** a substantial VCS library exists but the product switches are off.
**Chosen:** keep it disabled until a deliberate release decision; save and recovery must not depend on it.
**Rejected:** enabling it to make tests pass.
**Evidence:** `state/core.rs:43-46`, `native-vcs-client.ts:29`.
**Consequences:** recovery must have an independent lifecycle.

## ADR-004 - Content duration is not viewport duration

**Context:** an empty project returned 10,000 ms and was treated as playable.
**Chosen:** playable content is the content extent; the UI keeps its working viewport separately.
**Evidence:** `selectors.rs:84-106`, `commands/playback.rs:118`, executed selectors 11/11.
**Consequences:** transport refuses an empty timeline; diagnostics report content.

## ADR-005 - Wire timestamps carry uncertainty

**Context:** f64 millisecond timestamps cannot always identify a frame.
**Chosen:** `FrameResult::{Certain, Ambiguous}`; never silently select a frame.
**Evidence:** `wire_time.rs` 6/6; the C1 derivation (error ≤ 1.7383 µs).
**Consequences:** consumers that need one frame use exact rational time or the lower bound.

## ADR-006 - Extend the existing parity harness, do not replace it

**Context:** the harness drives both reducers but discards receipts and normalizes ids.
**Chosen:** extend `timeline-parity.mjs` + `parity_runner.rs` with fenced mode and receipt assertions.
**Rejected:** a new test framework.
**Evidence:** executed run - identity scenario and 144-op parity pass.
**Consequences:** PA-08/PA-10/PA-12 remain to be completed in the same harness.

## ADR-007 - One persistence authority per purpose

**Context:** five persistence mechanisms coexist.
**Chosen:** project file = document of record; recovery journal = crash; VCS = explicit history; undo = session; LocalStorage = preferences/last resort.
**Evidence:** `format/lib.rs:131-175`, `recovery.rs:161-286`.
**Consequences:** no mechanism may silently overwrite another's authority.

## ADR-008 - Media identity is three-level

**Context:** several media collections can disagree.
**Chosen:** `MediaBlob` (bytes by content hash) / `MediaAsset` (logical identity) / `MediaReference` (usage); deletion requires zero references and zero leases.
**Evidence:** `blob_registry.rs` exists; `MediaAsset` carries `content_hash`, `size_bytes`, `provenance`.
**Consequences:** GC requires a global reference index before destructive deletion.

## ADR-009 - Do not merge crates or split files for appearance

**Context:** architectural simplification requests.
**Chosen:** change crate/module structure only for a measured benefit.
**Rejected:** merging to reduce crate count; splitting to reduce line count.
**Evidence:** `07_SIMPLIFICATION_DECISIONS.md` in the previous package.

## ADR-010 - A timeout is a failure, never a success

**Context:** shutdown and worker joining.
**Chosen:** bounded joins must report survivors and keep their handles for retry.
**Evidence:** `process_lifecycle.rs:259-324` tests.
**Consequences:** exit handlers must not claim success when workers remain.
