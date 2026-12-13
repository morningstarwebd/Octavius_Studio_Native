# Phase 2 — Adjustment Layer Geometry Repair (Issue #3)

Date: 2026-12-12. Implementer: OpenCode.
Baseline: `c8fb0f6d7` (codex/phase2b-color-matte, after Phase 1).
Fix commit: `66f3a393a8c5fd76b12e491f60c213d064c6b570`
(`fix(render): materialize composite accumulator for Adjustment layers`).
This report is committed separately on top of the fix.

## Symptom (user A/B, reproduced live this phase)

Adjustment Layer (V2) + Extract [Rust] effect → Program Monitor shows the effect
applied (B&W) but the video shrunk into the top-left corner (~37% width).
Deleting the adjustment → normal full frame. Same effect directly on the clip →
correct full-frame geometry. Reproduced again at Phase 2 start on the user's
dev instance and on the fixed diag build before the fix (adjustment nodes
absent from GPU execution; see Evidence).

## Confirmed root cause

**GPU executor never resolves the builder's `__composite_accumulator` placeholder.**

- Builder (`render-graph/src/builder.rs:981-1001`): Adjustment node input is
  `Port::new("__composite_accumulator")`, meaning "composite of layers below".
- Nothing in the workspace inserts that key into the executor texture map
  (verified by search: only builder + validator mention the literal).
- Topo order gives the Adjustment node in-degree 0 (placeholder dep ignored),
  so it executes before the Composite exists; `render_adjustment`
  (`gpu/src/executor/composite.rs:615-618`) then fails with
  `Adjustment '<id>' input '__composite_accumulator' not found`.
- Preview maps every GPU error to `GpuRender::Unavailable`
  (`octavius-playback scene/context.rs:337-342,647`) → CPU fallback renders the
  frame, but CPU-path frames presented shrunk in the monitor (user screenshots,
  both old EXE and dev builds; adjustment-relevant code is identical between
  main checkout and this baseline except `recordly: None` lines — verified by diff).
- The originally suspected cause (adjustment clip's Transform node) is refuted:
  builder creates no Transform for adjustment clips; GPU/CPU adjustment paths
  are full-frame by construction once the input resolves.

## Fix (executor-side, narrow)

`rust/export/crates/gpu/src/executor/core.rs` (+163 lines):
- In `execute_to_textures` loop, when an Adjustment node carries the placeholder
  input and the accumulator key is absent, materialize it on demand via new
  `inject_adjustment_accumulator`: composite exactly the layers below that
  adjustment's layer (recursively ensuring their nodes executed), or the scene
  background when nothing is below; publish under `__composite_accumulator`.
- `ensure_node_executed` helper runs missing dependency subtrees (nested
  adjustments resolve recursively, strictly lower layers each time).
- Main loop skips nodes already produced by injection (pure per-frame nodes).
Builder/graph shapes unchanged (golden tests unaffected); executor semantics
for non-adjustment graphs unchanged except the skip-if-produced fast path.

## Regression test (failing before → passing after)

`gpu/tests/executor_test/solids_and_effects.rs`:
`test_adjustment_layer_applies_full_frame_over_accumulator` — builder-shaped
graph (solid red below + Adjustment(brightness) on placeholder + Composite +
Output), 4×4. Before fix: FAILED with
`Adjustment 'adj' input '__composite_accumulator' not found`.
After fix: passes — every pixel carries the effected red (R 100–160, G/B <10,
A=255): full-frame coverage, no shrink.

## Verification results

- New regression test: FAIL → PASS (above).
- `ner-gpu` executor_test full suite: 51 passed, 1 timing flake
  (`cold_start_window_expires_without_blocking_the_worker`) that passes isolated
  on rerun — load-sensitive, unrelated path (no adjustment nodes).
- `ner-render-graph` suites: all pass. Shell `worker_clock`: 49/49 (relinked
  against fixed executor). No frontend changes in this phase.
- Desktop runtime (isolated diag, fixed build, user-driven): user reported
  "checked it and its normal". Logs (`tauri-phase2fix.log`) corroborate:
  Adjustment nodes execute repeatedly `status=OK` (1–3 ms), zero
  "input not found" errors.

## Hash integrity

- Original UAT project: `8814C4F0…` ✅ unchanged throughout.
- Real shared-cache index: changed 22:35:54→`86B53FCD…` (pre-phase, non-diag
  instance, previous report), then again 23:04:54→`AFCA02550C80FCB51CC8843D5D3E74CD5D77EFA0FCD633231DCE27CFFC78F54A`
  by the user's 23:04 bat launch (real profile, before this phase's diag session).
  Diag runs wrote only the diag index (7,185 B at 23:26:33). Current real-cache
  baseline: `AFCA0255…F54A`. UAT project file itself never opened by diag runs.

## Acceptance (per Phase 2 criteria)

| Criterion | Status |
|---|---|
| Reproduce defect | ✅ User A/B + live shrink on dev instance; executor error reproduced in test |
| Exact cause identified | ✅ Placeholder accumulator never materialized (executor) |
| Regression test fails before fix | ✅ Exact error above, then passes after |
| Narrowest correction | ✅ Executor injection only; builder/CPU/export paths untouched |
| Preview/export geometry parity | ✅ Shared builder+executor; GPU adjustment now executes (was CPU fallback); CPU path already full-frame |
| Ordinary clips / nested / multi-track preserved | ✅ Suites green; nested adjustments handled recursively by construction (untested live — noted) |
| Isolated desktop verification | ✅ User-confirmed normal geometry on fixed diag build + log corroboration (status=OK, 0 input-not-found) |

## Remaining risks / limits

- Nested/multiple adjustments and adjustment-over-empty-scene (background
  accumulator synthesis) are code-related but not live-tested this phase.
- Adjustment opacity <1 semantics: main composite blends the effected texture
  over the seed copy at layer opacity — matches CPU mix intent; not pixel-tested.
- Installed-bundle (Gate 3) verification still outstanding programme-wide.

Stop here per programme — Phase 3 (Issue #11 Export) next, on approval.
