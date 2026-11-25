# 12. DUPLICATION, GAPS AND ARCHITECTURAL RISKS

**Document ID:** `EXPEDITION-DOC-12`  
**Investigation Type:** Technical Debt, Architectural Risks & Defect Register  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Primary Project:** Octavius Studio Native  
**Reference Project:** FilmCraft  
**Date of Audit:** October 2026  

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical risk register. RISK-07 is corrected inline (loudness now native; ducking still absent; no buses anywhere). The floating-point-accumulation audio-drift narrative (top rows) describes a risk class the engine currently avoids by frame-indexed transport math, but A/V drift has never been measured; the native `AudioSession` has no drift correction of its own (the clock re-seeks only the legacy sink at > 50 ms). **No audio performance, dropout, or telemetry numbers anywhere in this document were measured on recorded hardware.**

---

## 1. Executive Summary of Engineering Risks

The multi-repository audit identified significant duplication, structural fragmentation, and performance bottlenecks resulting from Octavius's migration history. While the current system is functional and achieves high visual polish, the presence of duplicate reducers, competing time representations, subprocess-based decoding, and uncoordinated caches poses architectural risks that must be resolved prior to production consolidation.

---

## 2. In-Depth Defect & Risk Register

### RISK-01: Dual State Authorities & Split-Brain Risk
- **Severity:** **CRITICAL**.
- **What Exists:** Two complete state stores and reducers running concurrently:
  1. TypeScript store: `apps/editor-ui/src/features/editor/engine/engine-core/store.ts` + `reducer.ts`.
  2. Rust store: `rust/engine/crates/octavius-app/src/dispatch.rs` + `octavius-core/src/reducer/mod.rs`.
- **Where It Exists:** `apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts:14-41`.
- **Why It Is Problematic:**
  - Both reducers independently apply edits. If an edit fails on the Rust side due to schema validation or thread timeouts, the UI will display a mutated state while the native engine remains on the old state (split-brain condition).
  - Maintains dual undo/redo histories. While `skipHistory: true` suppresses local TS history in native authority mode, race conditions during rapid scrubbing or typing can cause the UI to desynchronize from the Rust engine.
- **Affected Subsystems:** Core editing, undo/redo, timeline integrity, project persistence.
- **Evidence:** `apps/editor-ui/src/features/editor/bridge/native-authority.ts` contains fallback branches and manual reconciliation logic (`media-reconciliation.ts`).
- **Blocks Consolidation?** **YES**. Rust must become the single, undisputed state authority.

---

### RISK-02: Subprocess-Based Video Decoding Latency
- **Severity:** **CRITICAL**.
- **What Exists:** `ner-decoder` extracts video frames by launching external `ffmpeg.exe` child processes via `tokio::process::Command` (`rust/export/crates/decoder/src/ffmpeg.rs`).
- **Where It Exists:** `rust/export/crates/decoder/src/ffmpeg/` and `apps/desktop/src-tauri/src/preview_render/worker.rs`.
- **Why It Is Problematic:**
  - Operating system process creation on Windows takes 40–100ms per spawn.
  - During rapid timeline scrubbing, dozens of `ffmpeg.exe` processes are spawned and killed (`kill_child_tree`), causing thread pool exhaustion, high CPU context switching, and visible preview stutter.
  - Requires bundling and distributing ~100MB of external FFmpeg binaries (`D:\Octavius_Archives\ffmpeg-9.0.2-essentials`).
- **Affected Subsystems:** Preview playback, timeline scrubbing, memory usage, export startup.
- **Evidence:** `docs/30_PREVIEW_PERFORMANCE/preview-performance/PREVIEW_DIAGNOSTICS.md` and `rust/export/crates/decoder/src/ffmpeg.rs:9-11` document child process throttling and bounded pools.
- **Blocks Consolidation?** **NO**, but severely limits real-time scrubbing performance. Adopting FilmCraft's in-process container readers resolves this immediately.

---

### RISK-03: Timebase Quantization & Floating-Point Drift
- **Severity:** **HIGH**.
- **What Exists:** Octavius models timeline and media time exclusively as 64-bit floating-point milliseconds (`f64`), whereas FilmCraft uses exact integer ticks (`Tick(i64)`, $254,016,000,000 \text{ ticks/sec}$).
- **Where It Exists:** `rust/engine/crates/octavius-core/src/model.rs:179` (`TimeRange { from: f64, to: f64 }`).
- **Why It Is Problematic:**
  - Standard video framerates (e.g. 23.976 fps, 29.97 fps) have non-integer frame durations in milliseconds ($41.708333\dots \text{ ms}$ and $33.366666\dots \text{ ms}$).
  - Accumulation of IEEE-754 floating-point inaccuracies over long timelines (>30 minutes) causes cuts to land between physical frames, resulting in single-frame black flashes or audio drift.
- **Affected Subsystems:** Frame-accurate cuts, multi-track audio sync, broadcast compliance.
- **Evidence:** `verify/parity/scene-cases.json` requires explicit epsilon tolerances when comparing millisecond boundaries.
- **Blocks Consolidation?** **YES**. Engine must adopt integer ticks internally and convert to milliseconds only at the UI display boundary.

---

### RISK-04: Artificial De-Parallelization of Vendored FilmCraft Kernels
- **Severity:** **HIGH**.
- **What Exists:** 81 effect and transition kernels were ported from FilmCraft into `rust/export/crates/renderer/src/vendor/`, but their multi-threaded `rayon` loops were intentionally replaced with single-threaded sequential loops.
- **Where It Exists:** `rust/export/crates/renderer/src/vendor/VENDOR.md:8` ("`rayon` parallelism -> sequential loops").
- **Why It Is Problematic:**
  - Image processing kernels (blur, turbulent displace, warp, twirl, wipes) run on a single CPU core instead of distributing work across 8–16 cores.
  - Renders take 4x–10x longer than FilmCraft's native implementation, artificially degrading preview framerate and export speed.
- **Affected Subsystems:** Preview rendering, export rendering, CPU utilization.
- **Evidence:** `rust/export/crates/renderer/src/vendor/transitions/grunge.rs` and `lights.rs` contain sequential `for y in 0..h` loops with commented-out `par_iter()`.
- **Blocks Consolidation?** **NO**, but represents an obvious, immediate performance win when restored.

---

### RISK-05: Client-Side Video Scope CPU Bottleneck
- **Severity:** **MEDIUM**.
- **What Exists:** Video scopes (Waveform, Vectorscope, Histogram) are calculated in JavaScript on the browser UI thread via HTML5 Canvas `getImageData` pixel loops.
- **Where It Exists:** `apps/editor-ui/src/features/editor/panels/video-scopes/compute-scopes.ts`.
- **Why It Is Problematic:**
  - Extracting and iterating over 2,073,600 pixels (1080p) in JavaScript on every playhead tick stalls the React main thread, causing dropped UI frames and sluggish slider response.
  - FilmCraft already has `filmcraft-scopes`, which computes identical scopes in native Rust using AVX2/NEON SIMD and GPU compute in <2 milliseconds.
- **Affected Subsystems:** Color grading workspace, UI framerate, scrubbing smoothness.
- **Evidence:** `docs/40_ARCHITECTURE_SURVEYS/system_INFO/issues/WEBGL_EFFECT_PERFORMANCE_ROOT_CAUSE_ANALYSIS.md`.
- **Blocks Consolidation?** **NO**. Migration to `filmcraft-scopes` is a clean drop-in upgrade.

---

### RISK-06: Duplication of Final Cut Pro 7 Interchange Parsers
- **Severity:** **LOW**.
- **What Exists:** Two separate implementations of FCP7 XML (XMEML) import/export:
  1. TypeScript: `connector/src/fcp7/` (`@octavius/connector`).
  2. Rust: `filmcraft-main/filmcraft-main/crates/interchange/src/fcp7.rs`.
- **Where It Exists:** `connector/` vs `filmcraft-interchange`.
- **Why It Is Problematic:**
  - Maintaining two XML interchange parsers creates duplicate testing overhead and format drift.
- **Affected Subsystems:** Interchange, round-tripping with Premiere Pro and DaVinci Resolve.
- **Evidence:** `connector/package.json` vs `filmcraft-interchange/Cargo.toml`.
- **Blocks Consolidation?** **NO**. Retain `connector` for external scripts; adopt `filmcraft-interchange` for native desktop file opening.

---

## 3. Prioritized Consolidation Risk Register

| Risk ID | Subsystem Domain | Description of Architectural Risk | Severity | Consolidation Blocker? | Mitigation Strategy |
|---|---|---|---|---|---|
| **RISK-01** | Core State / Reducer | Dual state stores (TS & Rust) risk split-brain desync during rapid edits | **CRITICAL** | **YES** | Shift TypeScript store to optimistic projection; make Rust sole authority |
| **RISK-02** | Media Decoding | External `ffmpeg.exe` child process spawning introduces 100ms latency | **CRITICAL** | **NO** | Adopt FilmCraft's in-process container demuxers (`isobmff`, `h264`, `prores`) |
| **RISK-03** | Timebase | Floating-point ms accumulation causes sub-frame drift on long timelines | **HIGH** | **YES** | Adopt FilmCraft's integer `Tick(i64)` internally; adapt ms at UI boundary |
| **RISK-04** | Render Performance | Vendored FilmCraft kernels were artificially de-parallelized (no `rayon`) | **HIGH** | **NO** | Restore `rayon` multi-threading across all image processing kernels |
| **RISK-05** | Video Scopes | JavaScript Canvas pixel iteration chokes UI thread during color grading | **MEDIUM** | **NO** | Offload scope calculations to native `filmcraft-scopes` SIMD/GPU engine |
| **RISK-06** | Interchange | Duplicate FCP7 XML parsers in TypeScript (`connector`) and Rust | **LOW** | **NO** | Standardize on `filmcraft-interchange` for native desktop operations |
| **RISK-07** | Audio DSP | Partial audio rack lacks loudness normalization and smart ducking | **MEDIUM** | **PARTIALLY RESOLVED (2026-11-09)** | ~~Adopt `filmcraft-audio-dsp`~~ — loudness normalize exists natively (`LoudnessNormalize` + BS.1770-4 analysis + `__measuredLufs` injection; not adopted from FilmCraft). **Ducking still absent; no buses/sends exist.** |
| **RISK-08** | Screen Recording | Capture subsystem is incomplete and partially coupled to Recordly concepts | **MEDIUM** | **NO** | Complete native Win32 capture commands (`commands/recording.rs`) |
