# 08 — Phase 1 remediation report (2026-11-27)

**Assignment:** "Caption and clipping — critical correctness remediation" (P0). Remove critical blockers; no user-facing redesign.

## 1. What changed, why, and where

| Item | Change | Files |
|---|---|---|
| **1.1 Model resolution** | Added one canonical resolver (`models_dir`, `installed_model_path`, `is_profile_installed`, `resolve_profile`) that verifies the pinned manifest SHA-256 before calling a profile installed. Caption generation resolves the editor's chosen profile through it; clipping resolves the actually installed profile (no forced `Profile::Lite`) through the same module and the same `<app-data>` root. | `rust/engine/crates/octavius-captions/src/models/resolver.rs` (new), `models/mod.rs`, `apps/desktop/src-tauri/src/commands/captions.rs`, `clipping.rs`, `clipping_worker.rs`, `state/core.rs` |
| **1.2 Source timebase** | Added typed `TimelineTimeMs`, `SourceMediaTimeMs`, `RenderedClipTimeMs` and `SourceMapping`. Clipping now probes the **media duration**, builds a validated mapping from `clip.trim` and `clip.display`, transcribes the whole source, drops candidates outside the visible source window, and re-validates every source range again at import. | `rust/engine/crates/octavius-clipping/src/timebase.rs` (new), `lib.rs`, `Cargo.toml`, `apps/desktop/src-tauri/src/commands/clipping.rs`, `clipping_worker.rs`, `clipping_import.rs` |
| **1.3 Job lifecycle** | Per-job cancellation tokens for caption generation and download; guaranteed token cleanup; guaranteed temp-WAV cleanup; reserved `role: "llm"` now returns a typed error; `end_run()` called on caption success; clipping progress is monotonic at producer, in native state, and in the UI; the panel ignores events until it owns a job; terminal clipping jobs are retained (bounded to 64) so `status` works after dialog close/reload. | `captions.rs`, `captions_dto.rs`, `manifest.rs`, `manager.rs`, `download.rs`, `pipeline.rs`, `tests/integration.rs`, `clipping.rs`, `clipping_worker.rs`, `native-captions-client.ts`, `clip-this-video-panel.tsx` |
| **1.4 Python pathway** | Removed the `Captions` legacy menu route, removed the `/api/transcribe` call site (now a typed "retired" error), corrected stale AI tool/capability descriptions. | `menu-item.tsx`, `menu-item/captions.tsx`, `ai/tools/ai-tools.ts`, `ai/capability-map/categories/timeline.ts` |
| **Tests** | Added 9 Rust tests and 2 contract assertions covering resolver fail-closed behaviour, shared roots, typed time windows, out-of-range candidates, success-path duration, reserved roles, per-job cancellation and resolver usage. | `resolver.rs`, `timebase.rs`, `tests/integration.rs`, `captions_dto.rs`, `captions.rs`, `native-captions-contract.test.ts` |

**Why:** the two subsystems could not reliably locate the same verified model; clipping could generate clips outside the visible source range; progress/cancellation/cleanup were shared or lossy; a stale Python call site and stale documentation remained. These are correctness blockers, not polish.

## 2. Architecture rules affected

- §5 fail-closed data integrity — invalid trim/time/candidate ranges are rejected, never clamped silently.
- §6 deterministic/rational time discipline — explicit typed time domains, no plain-f64 mixing at the shell boundary.
- §7 capability accuracy — reserved `llm` role no longer advertised or reachable.
- §8 temporal/timeline — visible source range is authoritative for generated clips.
- §10 error/recovery — typed errors, guaranteed cleanup, per-job cancellation.
- §14 UI↔native separation — UI only presents/controls; native still mutates project state.
- §3 line limits — all modified Rust files remain ≤320 lines (largest: `clipping.rs` 316).

## 3. Tests executed and exact results

| Command | Result |
|---|---|
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping --quiet` | **208 passed, 0 failed, 0 ignored** (146 caption unit / 11 caption integration / 9 model manager / 29 clipping unit / 5 ranking / 1 real ffmpeg / 7 segment), `LASTEXITCODE=0` |
| `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --lib --quiet` | `LASTEXITCODE=0` (one pre-existing `filename` warning) |
| `cargo check --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping --examples` | `LASTEXITCODE=0` |
| `pnpm --dir apps/editor-ui typecheck` | clean, `LASTEXITCODE=0` |
| `node --import tsx --test tests/native-captions-contract.test.ts tests/native-clipping-contract.test.ts` | **10 passed, 0 failed** |
| `node verify/bridge-wiring-gate.mjs` | **FAIL — 56 pre-existing problems**, none caption/clipping-related (unchanged by this work) |

Baseline before Phase 1 was 199 Rust + 8 frontend tests. **+9 Rust tests and +2 contract assertions** were added.

## 4. Eight-state status after Phase 1

- **Implemented · Unit-tested:** canonical model resolver, typed source mapping, per-job tokens, reserved-role rejection, success logging, monotonic progress at producer.
- **Contract-tested:** bridge command names/args, resolver usage, no `/api/transcribe` call site (static tests).
- **Compile-verified:** Tauri shell and both example harnesses.
- **Not E2E-tested:** no `.gguf` model installed; no real speech/video run, no import→delete→fresh-reopen check.
- **Deferred:** real job-state persistence across app restart (Phase 4), results dock (Phase 3), genuine alignment/quality (Phase 2), real-media acceptance (Phase 5).

## 5. Known limitations / traps

1. `resolve_profile(None)` prefers Quality when both are installed; this is documented in the resolver and is not a silent downgrade. An explicit profile is honoured only if verified.
2. The clipping worker still imports `std::os::windows::process::CommandExt` unconditionally (`clipping_worker.rs`), so non-Windows builds remain broken. Deferred to Phase 4 unless it blocks earlier work.
3. Cancellation is checked at stage boundaries, not during ffmpeg; a mid-ffmpeg cancel still waits for the process.
4. Terminal clipping jobs are kept in memory (bounded 64), not persisted to disk; a full app restart loses them. Phase 4 addresses this.
5. The legacy `menu-item/captions.tsx` file still exists (unrouted) with its old UI; it no longer performs any network call. The parent repositories were left untouched.
6. `PipelineLogger.filename` is still unused — the warning remains, but success logging now actually runs and duration is recorded.
7. The requested "install through caption manager, discover through clipping" test is proven here at the **path/resolver** level (`canonical_root_is_app_data_models`, `installed_path_matches_manifest_filename`, `clipping_and_captions_share_one_model_root`) and at the fail-closed level (`a_present_but_corrupt_file_is_not_installed`). A test with a real verified GGUF is deferred until a model is available; no fake model bytes were fabricated.

## 6. Remaining work (Phase 2 onward)

1. Genuine whisper token timestamps with timing provenance and evidence-based scores (Phase 2.1).
2. Quality validation that can actually reject bad results (Phase 2.2).
3. Meaningful clipping ranking, MMR ordering, honest semantic naming (Phase 2.3–2.5).
4. Unified results dock with accept/reject/minimize/persistence (Phase 3).
5. Full native job/result lifecycle and event recovery (Phase 4).
6. Real speech and real video acceptance testing (Phase 5).

**Phase 1 acceptance criteria:** both engines can locate the same verified model; clipping uses a single source-media timebase and rejects out-of-range candidates; job state/cancellation is per-job and reliable. These are now true at the code/test level; real-media confirmation is explicitly outstanding.

Nothing was committed, per the project's working-tree rule.
