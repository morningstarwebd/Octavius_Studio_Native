# Minimal Fix Plan

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Rule:** the smallest correction for the actual cause. No broad refactors, no new abstraction layers, no unrelated files.
**Implementation state:** none of these fixes was applied in this assignment. The working tree is concurrently owned by external changes (49 tracked files modified), so editing now would violate the single-active-owner rule. Each item is ready to execute once ownership is assigned.

| # | Sev | Finding | Exact files / functions | Root cause | Smallest modification | Regression test | Depends on | Risk | Implemented | Test result |
|---|---|---|---|---|---|---|---|---|---|---|
| F1 | P0 | Hidden tracks render (D-02) | `rust/export/crates/evaluation/src/clip_eval.rs` `evaluate_clip` after `:152-154` | Track resolved but `hidden` never consulted for visual clips | Gate visual clips on `track.hidden`; leave audio mute/solo | Hidden-over-visible two-track fixture on CPU and GPU | Analytic oracle (S1) | Medium - must not mute audio | No | Not run |
| F2 | P0 | Compound clips blank on GPU (D-01) | `render-graph/src/builder.rs:1134-1147`; evaluation expansion | `Merged` shares the transparent-solid arm; no group boundary | Nested group subgraph with parent transform/mask/opacity applied once | Two-child group fixture with parent opacity/transform/mask | Group contract (C3) | High - snapshot contract | No | Not run |
| F3 | P1 | Double opacity (REND-N1) | `builder.rs:324,343,791`; `gpu/src/shaders/composite.rs:174` | Opacity applied at source, node and layer | Apply once at the composite layer | Mean-alpha fixture per clip type | F2 | Medium | No | Not run |
| F4 | P1 | 4 MiB frame gate (PREV-N1) | `apps/desktop/src-tauri/src/preview_loop/delivery.rs:10,326` | Gate compares in-flight + frame size | Explicit oversized policy: admit one when idle, ack before the next, absolute budget, normal limit otherwise | 1080p delivery; second oversized rejected; disconnect while oversized | - | Medium | No | Not run |
| F5 | P1 | Ripple delete wipes flags (D-05) | `octavius-core/src/ripple_delete/planner.rs:509-517` | Struct update overrides `solo`/`applied_effects` | Delete the two override lines | Soloed track with effects unchanged | - | Low | No | Not run |
| F6 | P1 | Batch undo corruption (D-04) | `octavius-app/src/dispatch.rs:423-431,570-578` | No batch guard in undo/redo | Decline undo/redo while `batch_depth > 0` | Batch → edit → undo → end; redo not wedged | - | Low | No | Not run |
| F7 | P1 | Ripple trim ignores locks (D-03) | `octavius-core/src/reducer/trim.rs:206-232`; `locks.rs:115-147` | Mutation set wider than guard set | Validate the complete move set before applying | Three-track locked-middle fixture | - | Medium | No | Not run |
| F8 | P2 | History wedge (D-06) | `octavius-core/src/history.rs:728-730` | Failing entry never popped | Quarantine the entry with a diagnostic after a failed apply | Failing delta over three entries | - | Low | No | Not run |
| F9 | P1 | Id divergence (TL-N01) | `dispatch_fenced.rs` receipt; `native-content-driver.ts`; `engine-core/reducer.ts` | Two minting implementations, no reconciliation | Return `IdMapping { temporary, authoritative }`; unknown-id delete declines | Split → delete → hydrate | F6 | Medium | No | Not run |
| F10 | P2 | Null envelope crash (QUAL-05) | `native-content-driver.ts:425-429` | Awaited envelope dereferenced without a null check | `if (!env) return { status: "offShell" }` | Null envelope returns offShell, never throws | - | Low | No | Not run |
| F11 | P2 | Lifecycle unwired (QUAL-09) | `app.rs:702-724`; `process_lifecycle.rs:175`; `preview_render/service.rs:189,567`; `commands/export.rs:587` | Coordinator and shutdown calls not connected | On exit: request shutdown, stop preview, cancel export tokens, bounded join, visible timeout | Repeated start/stop leaves no orphans | - | Medium | No | Not run |
| F12 | P2 | Recovery/VCS gates (D-27/31) | `state/core.rs:43-46,569`; `native-vcs-client.ts:29`; `recovery.rs:254,275`; `commands/vcs.rs` | Two switches; session never closed | One switch source; `mark_clean` on save and `shutdown` on close | Project switch + crash recovery E2E | F11 | Medium | No | Not run |
| F13 | P1 | Sequence export (D-12) | `runtime/src/native_config.rs:40-42`; `muxer/src/lib.rs:444-459`; `commands/export.rs` | Output path always `.mp4` | Container-derived path with `%06d`; stream frames | PNG sequence produces N files | F14 | Medium | No | Not run |
| F14 | P1 | Delivery validation (D-15) | `runtime/src/validate.rs:70-150` | Container-level checks only | Compare against the render specification with codec tolerance; audio samples/timing/layout | Negative fixtures: wrong content/codec/container/short audio | S6 oracle | High | No | Not run |
| F15 | P1 | Missing-source time domain (EXPORT-N1) | `runtime/src/pipeline.rs:682-710`; helper `snapshot/src/validate.rs:307-315` | Window length used as absolute time | Intersect with `start_frame`/`end_frame` | Range export with missing source inside/outside | - | Medium | No | Not run |
| F16 | S2 | Bootstrap verification (D-36) | `rust/export/crates/bootstrap/src/install.rs:17-48` | No digest/signature/size check before extraction | Verify a pinned SHA-256 or signed manifest; size bound; abort before writing | Tampered archive aborts with no files | - | Low | No | Not run |
| F17 | P2 | Double reconcile (D-34) | `preview-cache/src/store.rs:145-160`; `preview_render/service.rs:247-259` | `open()` reconciles, service reconciles again | Remove the second reconcile or move it off-thread behind a readiness boundary | Single-reconcile assertion | F11 | Low | No | Not run |
| F18 | P1 | Three representations (VCS-N2) | `octavius-vcs/tests/three_representation_test.rs:40`; `octavius-vcs/src`; `octavius-format` | Canonicalization differs between writer, snapshot and test | One canonicalization; instrumentation after each publication step | The four invariant tests pass | F12 | Medium | No | Not run |

## Ordering (dependency-aware)

1. **Gates first:** analytic oracle (S1) and capability table (S2) - they make F1-F3 checkable.
2. **Trivial, isolated:** F5, F6, F8, F10.
3. **Render truth:** F1 → F2 → F3.
4. **Timeline integrity:** F7 → F9.
5. **Lifecycle:** F11 → F12 → F17 → F18.
6. **Delivery:** F14 → F13 → F15 → F16.

## Notes

- F15 (D-29 envelope) is **not** listed because the current working tree already contains the versioned envelope (`format/lib.rs:133-135`); it needs tests, not another implementation.
- No fix in this plan requires a rewrite. The largest (F2, F14) are two-file semantic changes with fixtures.
