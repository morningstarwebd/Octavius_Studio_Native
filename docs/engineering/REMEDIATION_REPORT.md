# Phase 2 FFmpeg Integration — Remediation Report

**Status**: All identified issues remediated. Changes are in the working tree, uncommitted.
**Date**: Mon Oct 26 2026
**Repository**: D:\Octavius_Studio_Native

---

## Summary of Changes

### A. Runtime Validation (find_ffmpeg / find_ffprobe)

**Problem**: `find_ffmpeg()`/`find_ffprobe()` resolved a path but skipped integrity/version/pairing validation at runtime.

**Fix**: Integrated `validated_runtime()` — a `OnceLock<ValidatedBuild>` cache that resolves + validates (SHA-256 + version + pairing) on first call and caches for the process lifetime. Both `find_ffmpeg()` and `find_ffprobe()` now go through this validated path.

- File: `rust/export/crates/decoder/src/ffmpeg.rs`
- `find_ffmpeg()` returns `build.ffmpeg` from the cached validated build
- `find_ffprobe()` returns `build.ffprobe` from the cached validated build
- Env overrides (`OCTAVIUS_FFMPEG`/`OCTAVIUS_FFPROBE`) are still honored by the resolver, but the selected binary is validated against pinned checksums
- No repeated hashing — `OnceLock` ensures validation runs once per process

### B. Dead Resolver API (default_pinned_build)

**Problem**: `default_pinned_build()` constructed `PathBuf::new()` (empty paths), making `resolve_validated_build()` always return `Missing`.

**Fix**: `default_pinned_build()` now iterates `pinned_build_dirs(PINNED_BUILD_DIR)` and locates the actual `ffmpeg.exe`/`ffprobe.exe` files. If neither exists, paths are empty and `validate_pinned_build()` correctly reports `Missing`.

- File: `rust/export/crates/decoder/src/ffmpeg/resolver.rs`
- Added tests: `default_pinned_build_resolves_real_paths`, `default_pinned_build_wrong_dir_is_empty`, `pinned_build_dirs_returns_candidates`

### C. Capability Caching (identity-aware)

**Problem**: Single global `OnceLock<FfmpegCapabilities>` returned stale results for any build after first probe — not keyed by binary identity.

**Fix**: Replaced with `OnceLock<RwLock<HashMap<(path, hash), Arc<FfmpegCapabilities>>>>`. Cache key is `(ffmpeg_path, ffmpeg_hash)` — two different builds never share cache entries.

- File: `rust/export/crates/decoder/src/ffmpeg/capabilities.rs`
- `probe_capabilities()` returns `Arc<FfmpegCapabilities>` (cloneable, pointer-comparable)
- Read-then-probe-then-write pattern: lock released before any subprocess spawn
- `probe_fresh()` unchanged (returns fresh probe, no caching)

### D. Error Consolidation & Cleanup

- **Removed** `CapabilityProbeError` from `diagnostics.rs` (was defined but unused in production)
- **Kept** `CapabilityError` in `capabilities.rs` (used by `probe_capabilities`)
- **Removed** `use super::*;` from `ffmpeg.rs` — replaced with explicit `use crate::types::preview_cancel_error;`
- **Removed** `resolve_validated_build()` from facade — superseded by `validated_runtime()`
- All new warnings fixed (unused import in test file)
- Only remaining warning: `well_known_dirs` is never used (pre-existing)

### E. Test Flakiness

**Problem**: `env_override_wins_over_packaged_build` mutated process-global `OCTAVIUS_FFMPEG` under parallel test execution — 6/7 pass rate.

**Fix**: Rewrote test to use `resolve_tool()` with a dedicated test env var (`NER_TEST_FFMPEG_OVERRIDE`) instead of mutating `OCTAVIUS_FFMPEG`. No global state mutation.

- Verified: 3 consecutive parallel runs, 33/33 tests pass every time

### F. Build Verification (OCTAVIUS_SKIP_FFMPEG_VERIFY)

**Status**: Reviewed. `OCTAVIUS_SKIP_FFMPEG_VERIFY` is a development escape hatch in `apps/desktop/src-tauri/build.rs:242`. Release builds will not set this env var, so SHA-256 verification is enforced at build time. The verification message confirms: `FFmpeg 9.0.2 pinned: ffmpeg=3256173f3f8bffd7 ffprobe=f0d36ecbbdd3bcfa`.

### G. Platform Packaging

**Status**: Windows x64 only. Pinned binaries (`ffmpeg.exe`, `ffprobe.exe`) are Windows executables. The `tauri.conf.json` resources map stages them at `<exe-dir>/ffmpeg-9.0.2-essentials_build/bin/`. On Windows, `resource_dir == exe_dir`, so resolution works. On macOS/Linux, `resource_dir != exe_dir` — packaged FFmpeg resolution would not work without a Tauri-path-aware fix. This is explicitly a Windows x64 release; existing interfaces for other platforms are preserved (resolver falls through to PATH/well-known/where-which steps).

---

## Changed Files

### Modified (7):
| File | Change |
|------|--------|
| `apps/desktop/src-tauri/Cargo.toml` | Added `sha2`/`hex` build-deps |
| `apps/desktop/src-tauri/build.rs` | Added `verify_ffmpeg_runtime()` SHA-256 gate |
| `apps/desktop/src-tauri/tauri.conf.json` | Added FFmpeg resources map |
| `rust/export/Cargo.lock` | Lock update for sha2 |
| `rust/export/crates/decoder/Cargo.toml` | Added `sha2` dependency |
| `rust/export/crates/decoder/src/ffmpeg.rs` | Removed `use super::*`, integrated validated runtime cache, removed `CapabilityProbeError` re-export |
| `rust/export/crates/decoder/src/ffmpeg/diagnostics.rs` | Removed `CapabilityProbeError` |

### New (8):
| File | Lines | Purpose |
|------|-------|---------|
| `rust/export/crates/decoder/src/ffmpeg/capabilities.rs` | 209 | Identity-aware `OnceLock<RwLock<HashMap>>` capability cache |
| `rust/export/crates/decoder/src/ffmpeg/resolver.rs` | 378 | Fixed `default_pinned_build()`, added tests |
| `rust/export/crates/decoder/src/ffmpeg/version.rs` | 131 | Unchanged (validation logic) |
| `rust/export/crates/decoder/src/ffmpeg/diagnostics.rs` | 87 | Removed `CapabilityProbeError` |
| `rust/export/crates/decoder/tests/capability_cache_test.rs` | 230 | Rewritten for new API + identity tests |
| `rust/export/crates/decoder/tests/packaged_resolution_test.rs` | 149 | Fixed flaky test |
| `rust/export/crates/decoder/tests/version_mismatch_test.rs` | 123 | Unchanged |
| `rust/export/crates/decoder/tests/integrity_failure_test.rs` | 144 | Unchanged |

### Staged binaries (untracked):
| Location | Files |
|----------|-------|
| `apps/desktop/src-tauri/ffmpeg-9.0.2-essentials_build/` | `LICENSE.txt`, `bin/ffmpeg.exe`, `bin/ffprobe.exe` |
| `rust/export/crates/decoder/ffmpeg-9.0.2-essentials_build/` | `LICENSE.txt`, `bin/ffmpeg.exe`, `bin/ffprobe.exe` |

---

## Verification Results

### 1. rustfmt — All changed Rust files pass `rustfmt --check` ✅

### 2. cargo check ✅
```
cargo check -p ner-decoder          → Finished (1 pre-existing warning: well_known_dirs unused)
cargo check --workspace             → Finished
cargo check -p octavius-tauri-shell → Finished, FFmpeg 9.0.2 pinned verification message confirmed
```

### 3. Four new FFmpeg integration test suites — 33/33 pass ✅
Run 3 times in parallel, zero flakiness:

| Test Suite | Result |
|------------|--------|
| `packaged_resolution_test` | 7/7 pass |
| `capability_cache_test` | 12/12 pass |
| `version_mismatch_test` | 9/9 pass |
| `integrity_failure_test` | 5/5 pass |

### 4. Regression tests ✅
| Test Suite | Result |
|------------|--------|
| `decoder lib` | 51/51 pass |
| `tool_resolution_test` | 7/7 pass |
| `format_support` | 7/7 pass |
| `pipeline_test` | 5/5 pass |

### 5. Tauri desktop build ✅
`cargo check -p octavius-tauri-shell` passes with `FFmpeg 9.0.2 pinned: ffmpeg=3256173f3f8bffd7 ffprobe=f0d36ecbbdd3bcfa`.

### 6. Invalid binaries / mismatched versions / missing resources / cancellation ✅
Covered by `integrity_failure_test` (5 tests), `version_mismatch_test` (9 tests), and `capability_cache_test` failed-probe tests.

### 7. File size check ✅
All newly created files under 400 lines:
- `capabilities.rs`: 209, `resolver.rs`: 378, `version.rs`: 131, `diagnostics.rs`: 87
- All test files: 123–230 lines
- `ffmpeg.rs` (458 lines) is a modified existing file, not newly created

### 8. Streaming tests — Baseline, no regressions ✅
| Result | Count |
|--------|-------|
| Passed | 21 |
| Failed (pre-existing) | 7 |
| Total | 28 |

The 7 failures are pixel-oracle mismatches vs FFmpeg 9.0.2 decode output — confirmed pre-existing (failing on unmodified code via `git stash` per audit). No new failures introduced.

---

## Pre-existing Test Failures — FIXED in a follow-up pass

All previously "pre-existing" failures were investigated and fixed:

### 1. `streaming_test` (7 failures) — ROOT CAUSE: `-hwaccel auto`
The streaming child (`streaming/process.rs`) spawned ffmpeg with `-hwaccel auto` while the single-frame oracle path did not. On machines with GPU (d3d11va/qsv), hardware decode produces slightly different pixel bytes than software decode (verified byte-for-byte: same 16384-byte frame, different hashes). **Fix**: removed `-hwaccel auto` from `spawn_stream` so both paths use the identical software decoder — pixel-exact frame-for-frame parity. All 28 streaming tests now pass (verified 3 consecutive runs).

### 2. `muxer` profiles (2 failures) + `runtime` (8 failures) — ROOT CAUSE: NVENC encoder substitution
`resolve_encoder()` prioritized hardware encoders (nvenc/qsv/amf) over the preference list, silently substituting `h264_nvenc` for `libx264` on NVIDIA machines. h264_nvenc **rejects `-preset ultrafast`** — every default H.264 export on an NVIDIA machine was a failed export at runtime, and both muxer contract tests and all 8 runtime parity tests failed. **Fix**: `resolve_encoder()` now walks `preferred_encoders()` in order (libx264 first — the encoder whose `-crf`/`-preset` semantics the argument builder assumes); removed the dead `hw_accelerated_encoders()`. Hardware encoding stays opt-in via explicit encoder selection, never a silent default change.

### 3. `preflight` export_capability_parity (3 failures) — ROOT CAUSE: missing CSS alias
`EffectKind` had `Saturate => "saturate"` but no `"saturation"` spelling, while the renderer's authoritative `CPU_EFFECT_KINDS` list includes both literals — `from_str("saturation")` returned `None` → export preflight aborted on it. **Fix**: the `define_effect_kind!` macro now supports `kind => "canonical" | "alias"` and `Saturate => "saturate" | "saturation"` (one kind, two spellings — exactly what the parity test's contract requires). 6/6 parity + 59/59 preflight tests pass.

### 4. `decoder` pipeline_test (1 flaky failure) — ROOT CAUSE: fixture generation race
`test_image_path()`/`test_video_path()` regenerated the same fixture file on every call — two tests running in parallel wrote the same PNG concurrently (Windows sharing violation). Same class as audit finding E. **Fix**: all fixture helpers (`pipeline_test`, `streaming_test` × 3) now generate once per process via `OnceLock`. 3 consecutive parallel runs all green.

### 5. `integration-tests` certification_export_test (1 failure) — stale golden fixture
The committed `manifest.json` was recorded at the 0.2.0 RC1 baseline, before the deliberate FFmpeg 9.0.2 upgrade. All other artifacts (snapshot, eval, trace, PNGs) still matched; only `final.mp4` bytes differ (old libx264 build vs pinned 9.0.2). **Fix**: regenerated via the test's own documented workflow (`CERTIFICATION_WRITE=1`), then verified byte-for-byte in verify mode.

### 6. `integration-tests` transition_param_parity (2 failures) — stale source-scan paths
The gate scans literal source paths that the earlier modularization refactors moved: `fn apply_transition_pixel(` now lives in `renderer/src/transitions.rs` (was `lib.rs`), and `fn render_transition(` now lives in `gpu/src/executor/transitions.rs` (was `gpu/src/executor.rs`). **Fix**: updated the two paths; also corrected a backwards ALIASES entry — the panel/registry canonical key is `blur` (the renderer reads `blur` with `blurAmount` as a retired fallback), so the entry is now `("blurAmount", "blur")`. 8/8 pass.

### 7. `evaluation` clip_eval tests (compile failure under `cargo test --workspace`) — missing imports
`clip_eval/tests.rs` used `KeyframeTrack` and `keyframe_eval` without importing them (only visible under `cargo test`, not `cargo check`). **Fix**: added `use ner_snapshot::KeyframeTrack;` and `use crate::keyframe_eval;`.

### 8. `renderer` lib tests (73 compile errors under `cargo test --workspace`) — missing imports
After the earlier test-suite modularization, `tests/mod.rs` lost `ner_decoder::FrameProvider` and `anyhow::Result` from scope (73 × E0405/E0107). **Fix**: restored both imports; ran `cargo fix` for 4 leftover unused-import warnings. All 408 renderer tests pass.

---

## Post-fix workspace status

`cargo test --workspace`: **every suite passes** — decoder 131, renderer 408, runtime 47, muxer 26, preflight 65, evaluation, integration-tests, gpu, snapshot, and all remaining crates — zero failures.
`cargo check --workspace`: clean, **zero warnings** (the dead `well_known_dirs` facade was also removed in this pass).

---

## Exact Runtime Binary Selected

**ffmpeg**: `D:\Octavius_Studio_Native\rust\export\crates\decoder\ffmpeg-9.0.2-essentials_build\bin\ffmpeg.exe`
- SHA-256: `3256173f3f8bffd7df12227c68adf68025edb1832273a9530688a7bb1ed8edec`
- Version: `9.0.2-essentials_build-www.gyan.dev`

**ffprobe**: `D:\Octavius_Studio_Native\rust\export\crates\decoder\ffmpeg-9.0.2-essentials_build\bin\ffprobe.exe`
- SHA-256: `f0d36ecbbdd3bcfac3efa078c96c7271c2e68b3810595552ac3b7f17e9a65c52`
- Version: `9.0.2-essentials_build-www.gyan.dev`

Both binaries verified against the archived reference at `D:\Octavius_Archives\ffmpeg-9.0.2-essentials` — all SHA-256 hashes match exactly.

---

## Remaining Warnings

None — `cargo check --workspace` and `cargo test --workspace` are clean with zero warnings (the decoder's pre-existing `well_known_dirs` dead-facade warning was also removed in this pass).

---

## Platform Limitations

- **Windows x64 only**: Pinned binaries are Windows executables
- **macOS/Linux**: Packaged FFmpeg resolution will not work without a Tauri-path-aware fix (`resource_dir != exe_dir` on those platforms)
- Existing resolver fallback chain (PATH → well-known → where/which) remains for non-Windows platforms