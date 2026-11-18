# Preview Repair — Engineering Decision Log

Append-only. Every autonomous technical decision records the problem, evidence, alternatives and outcome.

## 2026-11-19 — Phase 0 resource telemetry

**Decision:** implement resource telemetry as a separate, opt-in sampler with a bounded ring and a minimal raw `pdh.dll` FFI, rather than adding a crate dependency or merging resource data into `PerfReport`.

- **Problem:** v13 Phase 0 requires CPU, GPU-engine, RAM and FFmpeg-child measurements to distinguish "preview slow" from "machine busy"; existing `preview_perf.rs` had memory-only GPU telemetry and cumulative CPU time, no percentages, no sampling loop and no child tracking.
- **Evidence:** `preview_perf.rs:53-129,307-556`; `Cargo.toml:127-133` (windows 0.61.3 features lack `Win32_System_Pdh`); PDH counter paths confirmed on this machine via `Get-Counter -ListSet`.
- **Alternatives rejected:** new `sysinfo`/WMI crate (unnecessary dependency); adding fields to `PerfReport` (v13 explicitly keeps the artifacts separate); sampling in the render loop (per-frame hot-path work).
- **Compatibility:** additive Tauri commands only; no changes to existing telemetry schemas, export, audio, timeline, VCS or preview behaviour.
- **Outcome:** implemented; 6 targeted tests pass; live capture observed 451 GPU engine instances and 9 per-core counters; full shell suite 1107 passed.
- **Regression risk:** low; sampler is opt-in via `OCTAVIUS_RESOURCE_TELEMETRY`, bounded (2048 samples), and off the render thread.

**Decision:** keep process reaping ownership with the decoder; telemetry uses short-lived query-only handles.

- **Problem:** v13 requires exit-time CPU/peak memory for short-lived FFmpeg children without introducing a second `wait()` owner.
- **Evidence:** decoder owns `Stream.child` (`decoder/src/streaming/types.rs:181-202`) and `kill_child_tree` does `kill()` + `wait()` (`decoder/src/ffmpeg.rs:68-72`).
- **Outcome:** telemetry enumerates `ffmpeg*` processes, opens `PROCESS_QUERY_LIMITED_INFORMATION` handles, reads CPU/memory and closes them; exit records use the last observed cumulative values. No competing reaper.

**Decision:** report unsupported GPU values as unavailable.

- **Problem:** GPU Engine PDH counters may be absent or driver-specific.
- **Outcome:** per-engine values are `Option<f64>`; GPU section carries `unavailable_reason`; no VRAM occupancy is substituted for busy time; engine percentages are never summed.

## Sequence decision (standing)

Phase 0 release baseline precedes all implementation phases. Phase 1 is behavior-neutral instrumentation but does not start early. Conditional phases may close as `NOT JUSTIFIED — INVESTIGATED, EVIDENCE RECORDED, IMPLEMENTATION SKIPPED`. No GUI result is recorded unless a human actually performed the step.
