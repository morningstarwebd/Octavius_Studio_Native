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

## 2026-11-19 — Dev-server session capture

- **Decision:** preserve the user's dev-server session as debug-only evidence in `PREVIEW_DEV_SESSION_CAPTURE_2026-11-19.md` with verbatim raw logs under `docs/evidence/`, and keep Phase 0 blocked.
- **Evidence:** 709-line frontend log, 4K import of `303976.mp4`, 0.8–1.2 s still ages, 55 s total long-task blocked time in 34 windows, ORPV `arrived` frozen at 8 for ~41 s, 233 render requests / 23 completions, 0 ERROR lines. Native metrics were not captured to a file by `tauri dev`.
- **Rejected:** treating this debug session as the release baseline; deriving numeric targets from it; starting Phase 1.
- **Outcome:** evidence recorded; no behaviour change; packaged GUI matrix still required.

## 2026-11-19 — 720p dev-server session capture

- **Decision:** record the user's 720p normal/expanded-panel session as debug-only evidence in `PREVIEW_DEV_SESSION_720P_2026-11-19.md`; keep Phase 0 blocked.
- **Evidence:** 720×1280@29.97 source, panel 252×449 (zoom 0.280) and 421×749 (zoom 0.468), 720p frame ages 119–649 ms, 40 long-task windows totalling 27,943 ms with worst 4,068 ms, ORPV arrivals frozen at 18 during the heaviest cluster, two ffmpeg children scaled to 252×448, callback-id warnings clustered at resize, 0 ERROR-level lines and no decode error path.
- **Rejected:** treating this debug session as the release baseline or deriving numeric targets from it; starting Phase 1.
- **Outcome:** evidence recorded; no behaviour change; packaged GUI matrix still required.

## 2026-11-19 — Packaged-release 4K root-cause diagnosis (completion directive)

- **Decision:** treat the packaged-release native evidence as the release truth for the decoder path, and classify RC-1 (decoder window coverage failure → 202 media-not-ready, `hits=0`, misses 1→202, restarts 0→13, 34 held-underrun) and RC-2 (cold 4K seek/spawn/decode 0.74–2.5 s vs warm 737 µs) as confirmed root causes. CF-1 (4K Media texture upload 58 ms p50) is a contributing factor. Compositor, ORPV transport, readback, decoder errors, capacity deferral and supersession are rejected as causes.
- **Evidence:** `docs/evidence/RELEASE_CDP_4K_2026-11-19.log` (packaged PID 7256, `profile=release`, 43 s 4K playback); `AB4K_COLD_2026-11-19.out/.err` release harness (5×20 frames, exit 0, 100/100 delivered); 3 fresh-process cold samples (1,974,919 / 849,278 / 734,984 µs); 12 packaged `prime_us` values (15 ms–2,504 ms). Exact source: `decoder/src/streaming/windows.rs:241-320,483-497`, `process.rs:173-187`, `gpu/src/executor/media.rs:194-212`, `streaming.rs:14-45`.
- **Rejected:** promoting the debug-only 720p/4K long-task clusters to release root causes; concluding "switch to NVDEC" (no 4K A/B timing — explicitly NOT MEASURED); claiming the interactive GUI matrix passed.
- **CDP investigation:** `WEBVIEW2_ADDITIONAL_BROWSER_ARGS` probed twice (second time with a unique `--user-data-dir`) — no CDP endpoint exposed in the packaged binary; no AutoHotkey/nircmd/xdotool/UIAutomation installed; native file picker cannot be driven by CDP in any case. Interactive matrix remains a documented human-only gap, not a skipped test.
- **Outcome:** `PREVIEW_DIAGNOSIS_FINAL_REPORT.md` written; no source change; no optimisation; Phase 1 remains blocked.

## Sequence decision (standing)

Phase 0 release baseline precedes all implementation phases. Phase 1 is behavior-neutral instrumentation but does not start early. Conditional phases may close as `NOT JUSTIFIED — INVESTIGATED, EVIDENCE RECORDED, IMPLEMENTATION SKIPPED`. No GUI result is recorded unless a human actually performed the step.
