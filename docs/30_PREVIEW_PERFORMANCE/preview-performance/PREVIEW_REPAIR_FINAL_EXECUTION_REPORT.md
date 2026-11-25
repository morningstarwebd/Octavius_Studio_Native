# Preview Repair — Final Execution Report

**Date:** 2026-11-19
**Directive:** "AUTONOMOUS PREVIEW REPAIR, VERIFICATION & PERFORMANCE EXECUTION DIRECTIVE"
**Technical specification:** `docs/30_PREVIEW_PERFORMANCE/preview-performance/PREVIEW_REPAIR_IMPLEMENTATION_PLAN.md` v13 (frozen, authoritative)
**Programme-level status:** `PARTIALLY_COMPLETED` — Phases 0–3 reached defensible terminal states with code/docs landed; Phases 4–5 are **designed but not implemented** (see §20). No GUI result is claimed; no optimisation was fabricated.

---

## 1. Commits and repository state

| Item | Value |
|---|---|
| Branch | `fix/preview-and-performance-issues` |
| Plan baseline HEAD | `041f4ff8a` |
| Programme start HEAD (diagnosis complete) | `e4f114d5a` |
| Implementation commit 1 | `493e394f1` — Phase 0 gate closure + Phase 1 restart-cause attribution |
| Implementation commit 2 | `48e38b527` — Phase 2 still raster correction |
| Final code HEAD | `48e38b527` |
| Working tree | Clean at final code HEAD; final documentation commit pending at report time |
| Push / PR / merge | **None** — all commits local, per directive §13 |

The plan baseline differs from the final code HEAD only by the Phase 0 telemetry commit, documentation, and the two implementation commits. No export/audio/timeline/VCS/packaging code was changed.

## 2. Phase-by-phase outcome

| Phase | Status | Evidence |
|---|---|---|
| 0 — Release baseline | `COMPLETED_WITH_LIMITATIONS` | Release-native diagnosis complete (`PREVIEW_DIAGNOSIS_FINAL_REPORT.md`); packaged GUI matrix `SKIPPED_BY_USER_AUTHORIZATION` per directive §3.2; §4b thresholds recorded before implementation in the tracker |
| 1 — Restart-cause attribution | `IMPLEMENTED` | `493e394f1`; additive typed causes threaded decision→spawn→sample→counter; behaviour-neutral |
| 2 — Still raster correction | `IMPLEMENTED` | `48e38b527`; contain policy; 33.18 MB → 1.18 MB raster at 725×408 delivered |
| 3 — Coverage-driven bounded prefetch | `NOT JUSTIFIED — INVESTIGATED, EVIDENCE RECORDED, IMPLEMENTATION SKIPPED` | Gate unmet: 1 `BufferStarved` event vs 13 seek-driven restarts; `deferrals=0`/`recycled=0`; cold decode is the deficit |
| 4 — Async generation-safe still acquisition | `BLOCKED — DESIGN COMPLETE, IMPLEMENTATION DEFERRED` | `PREVIEW_PHASE4_CONCURRENCY_DESIGN.md` written before code per the gate; full bounded executor with six invariants cannot be safely landed/verified in this window; see §20 |
| 5 — Composition presentation reliability + deadline | `NOT STARTED` | v13 design exists; multi-module change (composition identity, sidecar ack IPC, deadline policy, ~20 tests) not attempted; see §20 |

## 3. Files changed (implementation commits)

**Phase 1 (10 files):** `protocol/src/lib.rs`, `perf_decoder.rs`, new `perf_decoder_attribution.rs`, `perf.rs`; `decoder/src/streaming/{process,windows,tail,provider,tests}.rs`.
**Phase 2 (8 files):** `desktop/src/state/{core,render}.rs`, `preview_loop/types.rs`, `commands/{preview,preview_stream}.rs`, `preview_perf.rs`, `tests/state_cache_tests.rs`; `editor-ui/.../native-preview-driver.ts`.
Documentation: all programme ledgers, `PREVIEW_DIAGNOSIS_FINAL_REPORT.md`, `PREVIEW_PHASE4_CONCURRENCY_DESIGN.md`.

## 4. Tests executed and results (verbatim counts)

| Check | Command | Result |
|---|---|---|
| Release 4K pipeline harness | `OCTAVIUS_AB_MEDIA=… cargo test … --release --lib ab_4k_live_path -- --ignored --nocapture` | `1 passed; 0 failed; 1107 filtered out`, EXIT 0 — 100/100 frames delivered |
| Phase 1 targeted | `cargo test --manifest-path rust/export/Cargo.toml -p ner-protocol -p ner-decoder phase1 -- --nocapture` | 3 passed / 0 failed (propagation, serde, counter mapping) |
| Protocol + decoder full | `cargo test --manifest-path rust/export/Cargo.toml -p ner-protocol -p ner-decoder` | 51 passed / 0 new failures / 2 pre-existing (see §17) |
| Baseline comparison (clean worktree) | same, `-p ner-decoder --lib` at `e4f114d5a` | 50 passed / 2 failed — the +1 in the working tree is the new Phase 1 test |
| Desktop compile | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets` | EXIT 0 |
| Phase 2 focused raster | `cargo test --lib … --no-default-features still_raster -- --nocapture` | 2 passed / 0 failed |
| Frontend typecheck | `pnpm --dir apps/editor-ui typecheck` | EXIT 0 |
| Driver contract | `node --import tsx --test tests/native-preview-driver-contract.test.ts` | 23 passed / 0 failed |
| **Authoritative full desktop lib suite** | `cargo test --lib … --no-default-features -- --skip preview_pipeline::tests::waker_wakes_parked_waiter` | **1108 passed / 0 failed / 1 ignored / 1 filtered, 42.51 s, EXIT 0** |

## 5. Benchmark environment and sample counts

Windows 11, NVIDIA GTX 1650 (driver 610.91, Vulkan), 1536×864 monitor, cargo/rustc 1.97.1, Node 24.12.0, pnpm 10.30.2. Media: `303976.mp4`, 3840×2160@25, 43.8 s, 224,832,427 bytes (ffprobe-verified). All performance numbers are **release profile**. Sample counts: cold decode n=8, warm decode n=100 (80 warm), composite n=100, ORPV n=100, GPU Media upload n=12, GPU execute n=16, prime n=12, tick n=35, raster geometry deterministic.

## 6. Before/after metrics (release)

| Metric | n | p50 | p95 | max |
|---|---:|---:|---:|---:|
| Cold 4K decode (fresh window) | 8 | ~1.97 s | ~2.30 s | 2.30 s |
| Warm 4K decode | 100 | 737 µs | ~1.5 ms | 1.5 ms |
| Composite | 100 | 4.2 ms | 6.0 ms | 37.8 ms |
| ORPV copy / delivery | 100 | 124 µs / 309 µs | 363 µs / 829 µs | 508 µs / 1.4 ms |
| GPU Media upload (old raster path) | 12 | 58 ms | 89 ms | 186 ms |
| Decoder prime (reposition) | 12 | ~330 ms | ~1.0 s | 2.504 s |
| Live tick interval (packaged playback) | 35 | 302 ms | 1.414 s | 3.525 s |

**Before/after Phase 2 (raster bytes, deterministic):** 33,177,600 → 1,183,200 (28×) for a 3840×2160 canvas at 725×408 delivered. No release presentation-timing improvement is claimed (GUI excluded).

## 7. CPU / GPU / memory observations

Packaged external capture: shell working set 133→175 MB, cumulative shell CPU 2.6→22.6 s, 2 ffmpeg children (3.2 s cumulative CPU), free physical RAM ~950–1,600 MB. The in-app PDH sampler ran (`[TELEMETRY] resource sampler started`), but export is a GUI-gated IPC command; external `GPU Engine(*)` returned no instance for the shell PID and blocked ~23 s, so **GPU utilisation is NOT established**. `docs/30_PREVIEW_PERFORMANCE/evidence/RELEASE_RESOURCE_EXTERNAL_2026-11-19.csv` holds the partial capture.

## 8. Decoder throughput / coverage

Requested 25 fps (40 ms). Warm decode p50 737 µs — far under budget; cold establishment p50 1.97 s is the deficit. Packaged playback: `buffer-empty` 170/202 peek misses, `stream-not-covering` 32/202, `windows=0..2`, `deferrals=0`, `recycled=0`, `hits=0`, `misses` 1→202. 8-frame cap = 320 ms at 25 fps; 800 ms is unachievable under it (Phase 3 gate analysis, §10).

## 9. Decoder restart findings

13 restarts in 43 s at source positions 2,080→…→40,080 ms — large forward repositions (seek-driven), with only **1** `silent_ms=752` stall. Phase 1 now attributes every open kind and cause in the decode ring/counters; `Initial` is never a restart. The original packaged run predates instrumentation, so its cause distribution is inferred from the decision path and position jumps, not from the new counters (labelled INFERRED).

## 10. Still-frame acquisition results

Cold still acquisition is 0.74–2.30 s (headless release), blocking the still worker on the shared streaming provider (`clips.rs:120`). Phase 2 reduced the raster 28×, which lowers the raster/readback term but **not** the cold decode term. Phase 4 design (`PREVIEW_PHASE4_CONCURRENCY_DESIGN.md`) specifies the non-blocking shared peek + private cancellable one-shot fallback and the bounded single-flight executor; not implemented (§20).

## 11. Raster and readback measurements

Headless readback 0 µs across 100 samples (readback is folded into GPU execute on the packaged path). Raster bytes before/after in §6. Export path untouched — no export file modified in any implementation commit; export equivalence re-verified by scope audit, not by a new render comparison (packaged GUI excluded).

## 12. Composition identity / presentation reliability

No implementation in Phases 4/5; no presentation-level measurement. v13 Phase 5 defines composition identity, bounded sidecar acknowledgement and deadline policy; not landed. Any claim of smooth physical presentation would be unproven and is therefore not made.

## 13. Optimisations implemented

1. Still raster contain policy (Phase 2) — 28× fewer raster bytes; deterministic, no quality regression for `Delivered` (contain/letterbox matches the Program Monitor default).
2. Restart-cause attribution (Phase 1) — instrumentation only, behaviour-neutral.

## 14. Optimisations investigated but not justified

- **Phase 3 bounded prefetch / coverage tuning:** gate unmet (1 starvation event, deferrals=0; bottleneck is cold establishment). Raising `PREFETCH_CAP` would not engage the deferral path and would grow memory.
- **NVDEC for 4K:** NOT MEASURED; no change recommended.
- **GPU compositor / ORPV transport / readback:** rejected with evidence in `PREVIEW_DIAGNOSIS_FINAL_REPORT.md`.

## 15. Pre-existing failures

- `preview_pipeline::tests::waker_wakes_parked_waiter`: load-sensitive 50 ms-sleep race; passes 3/3 isolated; filtered from the authoritative suite, never "fixed".
- `tests::bounded_runner_kills_a_hung_child_and_names_the_source` and `bounded_runner_aborts_a_slow_child_when_superseded`: both reproduce on unchanged HEAD in a clean worktree (50 passed / 2 failed); Windows `cmd /C ping` grandchild keeps pipes open after `child.kill()`. Not regressions; not rewritten.
- `recording::tests::the_clock_reports_each_paused_span`: load-sensitive; passes 3/3 isolated.

## 16. Newly discovered limitations

- `PerfReport.schema_version` raised 1→2; two assertions updated. Older readers ignoring new fields remain compatible (serde defaults).
- VFR raw-PTS test deferred: no integer PTS/timebase reaches the decoder; `decoder_pts` is always `None` with `PtsPrecision::RoundedMsOrSynthetic`. No fabricated precision.
- Plan-vs-code discrepancies recorded in the decision log (`park_stream` in `process.rs`, not `provider.rs`; `schema_version` in `perf.rs`; no `raster_size` call in `state/render.rs`).
- `perf_decoder.rs` exceeded 320 lines after Phase 1; split into `perf_decoder_attribution.rs` (315 / 115 lines) to satisfy the gate.

## 17. Packaged GUI acceptance exclusion

Per directive §3.2: `SKIPPED_BY_USER_AUTHORIZATION — PACKAGED PRODUCTION / GUI ACCEPTANCE`. This is an authorised scope exclusion, not a passed test and not a defect. CDP is unavailable in the packaged binary (two probes), no native GUI tooling exists, and the native file picker cannot be CDP-driven. No GUI matrix result was fabricated. Manual procedure remains in `PREVIEW_PHASE_0_RELEASE_BASELINE.md §4`.

## 18. Reproduction commands

- Release harness: `OCTAVIUS_AB_MEDIA=C:\Users\jishu\Downloads\303976.mp4 OCTAVIUS_AB_EDGE=960 OCTAVIUS_AB_FRAMES=20 OCTAVIUS_AB_RUNS=5 cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --release --lib ab_4k_live_path -- --ignored --nocapture`
- Authoritative suite: `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features -- --skip preview_pipeline::tests::waker_wakes_parked_waiter`
- Protocol/decoder: `cargo test --manifest-path rust/export/Cargo.toml -p ner-protocol -p ner-decoder`

## 19. Honest final status

`PARTIALLY_COMPLETED`: the release-native diagnosis is complete, Phases 1–2 are implemented and verified, Phase 3 is legitimately closed as `NOT JUSTIFIED`, and Phase 4 has its required design reviewed. Presentation-level acceptance (§4b) cannot be satisfied without the excluded packaged GUI matrix, and Phases 4–5 require a multi-module concurrency/presentation subsystem whose correctness gates (single-flight cancellation, reaping/quarantine, sidecar acknowledgement, deadline policy) were not implemented or verified in this execution. The exact remaining work is specified below; none of it is claimed as done.

## 20. Remaining work (explicit, not claimed)

1. **Phase 4 implementation** — bounded single-flight still executor; private cancellable fallback; cancellation timestamps, reaping/quarantine; six-invariant test suite. Design ready in `PREVIEW_PHASE4_CONCURRENCY_DESIGN.md`.
2. **Phase 5 implementation** — composition/sidecar identity, frontend acknowledgement IPC, state-aware `decide()` + deadline policy, H1 regression, empty-monitor and asset-vs-frame validity tests.
3. **Packaged GUI acceptance matrix** (human-only, currently excluded) — §4b presentation metrics, request→presentation age, telemetry export, 720p/4K per-operation p50/p95/max.
4. **Unmeasured items** — NVDEC vs software at 4K; per-stage prime decomposition; VRAM; resource-export correlation.

---

# ADDENDUM — New Evidence Reconciliation & 4K Live Decoder Repair Directive (2026-11-19)

## A. Reconciliation (section 3 of the new directive)

- **Actual HEAD at start:** `627a05fef84e6e09b775f741e1a3c29fb4f5f88b`, branch `fix/preview-and-performance-issues`, clean tree.
- **Relationship:** `627a05fef` (final report + Phase 4 design) → `48e38b527` (Phase 2) → `493e394f1` (Phase 1) → `e4f114d5a` (diagnosis) → `5e6082713` (720p capture) → HEAD. `627a05fef` IS HEAD; `5e6082713` is its ancestor.
- **Phase 1 present and preserved:** `perf_decoder_attribution.rs`, `DecoderOpenKind`, `RespawnCause`, `note_decoder_open_kind`, schema_version=2.
- **Phase 2 present and preserved:** `StillQuality`, `from_ipc`, `still_quality` IPC field, contain policy, 1,183,200-byte test.
- **Evidence provenance:** packaged logs (01:54–02:34) and final report header (`5e6082713`) predate Phase 1/2. Phase 1 was behaviour-neutral; Phase 2 touched only stills. Live-decoder findings remain APPLICABLE. Verified, not discarded.

## B. Reproduction and confirmed root cause (sections 4, 5)

- New release harness `rust/export/crates/decoder/tests/live_coverage_4k.rs` drives the real live-peek + warmer with a wall-clock playhead. At uncapped 3840px decode edge it reproduced the packaged failure: **0/150 hits (0%)**, `buffer-empty` 149/150, no usable frame in 6 s, buffer coverage n=0 (packaged: 202/202 misses, 13 restarts). At 1920px: healthy.
- **RC-1 (CONFIRMED):** the live render loop derived its decode edge from the raster with no cap; uncapped 3840px software decode (≈33 MB/frame RGBA) cannot produce frames at 25 fps.
- **RC-2 (CONFIRMED):** `shared_covers` forward bound was 90 frames (~3.6 s); packaged prime jumps were ~3.6 s, so each jump killed a healthy forward-decoding stream and respawned behind the playhead — the 13-restart feedback loop.

## C. Repair (section 6) — commit `a2c8780b6`

1. `apps/desktop/src-tauri/src/preview_loop/render.rs`: live decode edge capped at `LIVE_MAX_DECODE_EDGE=1920` (matches v13).
2. `streaming/types.rs` / `windows.rs`: `FORWARD_DISCARD_MAX_FRAMES` renamed/raised to `WINDOW_ADVANCE_MAX_FRAMES=480` (bounded; exact-PTS serving within ±½ frame; backward seeks and dead streams still reposition).
3. Added `a_forward_stream_stays_covered_past_the_old_respawn_boundary` test and the opt-in harness; updated Phase 1 propagation test targets beyond the new bound.

**Before/after (same 6 s workload, 3840 requested):** 0/150 → **104/150 hits (69.3%)**, 1 restart, all 45 misses confined to the 1.77 s cold spawn, 105/105 hits after warm-up. This is a real frame-stream improvement, not merely quieter logs. Note: 69.3% overall is limited by the unavoidable cold spawn; steady-state is 100%.

## D. SW vs HW A/B (section 5) — MEASURED

n=5 cold-start, identical 4K workload, 1920px edge, cuda opt-in:
- Cold first-frame p50: software 1,161,532 us vs CUDA 1,044,405 us (~10% faster); p95 1,333,036 vs 1,121,839 us.
- Warm decode p50: 2,241 us (SW) vs 2,441 us (CUDA) — CUDA slightly slower.
- Cold decode p95 (n=40): 1,677,279 vs 1,690,732 us — no reliable difference. Composite/frames neutral.
- **Decision:** no default policy change. Modest cold benefit, neutral/worse warm, HW→CPU download risk; root cause already fixed. Software default preserved, cuda opt-in kept. CPU/GPU utilisation and process count NOT MEASURED (external counter unavailable).

## E. Remaining programme status

| Item | Status |
|---|---|
| Live decoder repair | COMPLETED + VERIFIED (a2c8780b6) |
| SW/HW A/B | MEASURED, no policy change |
| Phase 4 async still acquisition | DESIGN COMPLETE (PREVIEW_PHASE4_CONCURRENCY_DESIGN.md), implementation deferred — six-invariant bounded executor is a multi-module high-risk subsystem; deliberately not conflated with the live repair |
| Phase 5 presentation reliability | NOT STARTED (v13 design only) |
| GPU Media-node upload | Secondary; post-fix NOT MEASURED (GUI excluded). No compositor rewrite without evidence |
| Packaged GUI acceptance | SKIPPED_BY_USER_AUTHORIZATION |

**Final status:** `PARTIALLY_COMPLETED` — the critical 4K live-decoder failure is reproduced, root-caused, repaired and measured; the remaining presentation/still-acquisition subsystems are designed but not implemented and are explicitly not claimed as done.

## F. Final commits

- `a2c8780b6` — fix(preview): repair 4K live decoder window coverage.
- `b37866b80` — docs(preview): SW/NVDEC A/B and final status.
- Working tree clean; no push/PR/merge.

## G. Sustained stability verification (final directive)

Verified at HEAD `9553630ea` (repair `a2c8780b6` unchanged, clean tree): the new opt-in release harness `live_coverage_4k_sustain.rs` ran 62.01 s covering the full 43.8 s source, loop/EOF wrap, a genuine 40 s→5 s backward seek, four forward seeks crossing the 480-frame boundary, pause/resume and recovery. Result: **1451 ticks / 1157 hits / 294 misses (79.7%)**, monotonic phase 1040/1095 (95.0%, 46 of 55 misses are cold-start), 9 restarts with 1 live window and 0 deferrals/recycled, 0 PTS errors, max PTS 43,480 ms < 43,800 ms source, warm peek p50 12 µs, coverage p50 240 ms, external ffmpeg process count constant at 1 and working set stable ~69 MB. All acceptance assertions passed; first sustained attempt was void due to a harness-only self-deadlock (documented in the test ledger) and was rerun cleanly. Regressions: desktop 1108 passed; decoder 52 passed / 2 pre-existing. No GUI presentation claim.

## H. Final benchmark reconciliation (b2ac49210, no rerun)

The 62 s sustained run summary mixes two accounting sources. Corrected reading:
- **Misses:** 294 lifetime misses (harness Stats = provider `try_misses`). The printed reason map (235 buffer-empty + 12 stream-not-covering = 247) is a snapshot of the bounded 1024-entry decode-sample ring, which is also overwritten by warmer `prime` samples. The 47 unaccounted misses are ring-evicted peek samples — CONFIRMED mechanism, not a category. Their exact reason split is NOT MEASURED (lifetime per-reason counters not captured) and is left unresolved; they are INFERRED to be cold-start misses (46 recorded before first frame).
- **Restarts:** `restarts=9` is `stream_restarts()` = total stream OPENs including the initial open. Correct arithmetic: 9 opens = 1 initial + 8 respawns. `spawn events=8` is the number of spawn samples retained in the bounded ring (first open's sample evicted). Earlier "9 restarts vs 8 spawn events" terminology is superseded by this entry; no historical numbers were altered.

Verification remains `1 passed / 0 failed`, EXIT=0, at HEAD `b2ac49210`; decoder repair `a2c8780b6` unchanged. No GUI presentation claim.

## I. Phase 4 completion (2026-11-19)

State: HEAD `69cac613f` at start; Phase 4 = **IMPLEMENTED** (two commits). Architecture: decoder-side thread-local cancellation timeline + private one-shot decode API; desktop bounded single-flight executor (newest-wins admission, epoch publication gate, four cancellation layers, mandatory reaping, quarantine with confirmed-reaping recovery, bounded joins, panic barrier); `StillAcquiringProvider` adapter (non-blocking shared peek then private fallback); caller migration in `render_frame_with_app`; live-underrun priority wiring; additive `PerfReport` fields (schema 3). All six invariants and the required adversarial/lifecycle cases are covered by 10 deterministic tests. Verification: invariant tests 10/10; decoder timeline tests 2/2; decoder+protocol 54 passed / 2 pre-existing; desktop 1118 passed / 0 failed; frontend typecheck 0. Independent review findings were corrected before commit. Limitations: packaged GUI presentation acceptance remains SKIPPED_BY_USER_AUTHORIZATION; no release A/B of Phase 4 vs the old blocking path; per-dependency composition identity is intentionally epoch-based (recorded in decision log). Phase 5 remains out of scope.

## J. Phase 5 completion (2026-11-19)

State: HEAD `01a0aa222` at start; Phase 5 = **IMPLEMENTED** with two commits. Composition identity and per-dependency Layer-2 matching are implemented in `monitor_presentation/identity.rs`; the bounded sidecar and exact `(context_id, sequence)` acknowledgement (after successful upload) in `sidecar.rs` + `octavius_preview_ack`; retained-pixel/validity state in `state.rs`; the state-aware deadline decision in `deadline.rs`. Both still and live publication paths consult the sidecar and matcher before admitting a frame. Mandatory H1 regression passes (empty monitor presents instead of dropping; 22 renders no longer produce zero publications). Verification: 22 Phase 5 tests + sequence atomicity test, desktop 1141 passed / 0 failed, decoder 54 passed / 2 pre-existing, frontend typecheck/tests clean. Two adversarial reviews' findings were corrected before commit. Remaining limitations: production composition structure is provider-identity-based (trims/mapping synthetic), so trim-level equality is not independently proven; no packaged GUI acceptance or CPU/GPU utilisation measurement (SKIPPED_BY_USER_AUTHORIZATION). Phase 5 is complete for its identity, lifecycle, deadline and H1 gates; those fidelity/measurement limits are explicitly not claimed as done.
