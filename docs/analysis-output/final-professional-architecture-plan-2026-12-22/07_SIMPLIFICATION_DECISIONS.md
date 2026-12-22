# 07 - Simplification Decisions

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Verdict vocabulary:** ACCEPT · MODIFY · DEFER · REJECT · ALREADY RESOLVED.
A decision is only ACCEPT when the measurable benefit and the compatibility risk are both stated.

| # | Proposal | Decision | Benefit | Risk / condition |
|---|---|---|---|---|
| 1 | One canonical media registry | **ACCEPT** | One asset identity; ends save-time repair; enables safe deletion/GC | Migration of existing project media; must keep blob dedupe |
| 2 | Collapse the five persistence mechanisms | **MODIFY** | Undo, recovery, VCS and the project file serve different purposes and must not be merged into one engine | Declare authority per purpose; remove only unwired mechanisms |
| 3 | One effect/transition capability table | **ACCEPT** | Ends five disagreeing allowlists and mid-export failures | Must preserve per-backend, per-context, per-profile differences; generated outputs checked in CI |
| 4 | One keyframe numeric core | **ACCEPT after golden tests** | Ends confirmed sampler drift | UI-specific tooling stays; the golden corpus must pass first |
| 5 | One Rust/TS reducer | **MODIFY** | Removing the optimistic mirror would hurt responsiveness; two authorities are not required | Keep the mirror; expand the parity gate; reconcile ids |
| 6 | One CPU/GPU render backend | **REJECT as stated; ACCEPT the oracle** | Removing a backend would lose CPU fallback | Keep both; require the analytic oracle and explicit routing |
| 7 | One preview/export audio implementation | **MODIFY** | Sharing primitives removes semantic drift | Adapters stay separate; must be specified before changing DSP |
| 8 | One VCS switch | **ACCEPT** | Removes contradictory configuration | Keep VCS disabled until a product release decision |
| 9 | Simplify `AppState`'s 72 fields | **DEFER** | Real but not a current failure | Improve ownership at boundaries first; avoid structural churn |
| 10 | Split `audio_session.rs` | **DEFER** | Large file, but size is not a defect | Golden tests before partitioning |
| 11 | One canonical project representation | **ACCEPT** | Stable save/recovery/VCS hashing | Loader keeps accepting legacy shapes |
| 12 | Historical performance bottlenecks | **DEFER** | Unproven at current source | Measure first (`PERF-01`) |
| 13 | Worker lifecycle consolidation | **ACCEPT (verify existing)** | Ownership gaps are real | The supervisor and exit wiring already exist - qualify at runtime, do not build a second framework |
| 14 | Preview cache double reconcile | **ALREADY RESOLVED (verify)** | Startup cost halved | The second `reconcile(` call is no longer in `service.rs`; assert with a test |
| 15 | Main-thread IPC | **DEFER** | Plausible, unmeasured | Measure command latency first |
| 16 | Base64 frame readback | **DEFER** | Plausible, unmeasured | Measure copy cost |
| 17 | Export whole-buffer memory | **ACCEPT for sequences** | Required for long image sequences | Streaming must not change encoded output |
| 18 | ONNX main-thread inference | **DEFER** | Plausible, unmeasured | Measure before moving threads |

## Rules carried by these decisions

- Never merge crates only to reduce crate count.
- Never split a file only to reduce line count.
- Never remove a useful subsystem before its consumers and capabilities are mapped.
- Do not enable VCS to make tests pass.
- Do not weaken tests to make the build green.

## What is explicitly rejected

- A wholesale rewrite.
- Removing working effects, transitions, codecs or DSP.
- GPU-only execution without CPU fallback.
- Mandatory cloud services.
- Any simplification that reduces editing capability without measured justification.
