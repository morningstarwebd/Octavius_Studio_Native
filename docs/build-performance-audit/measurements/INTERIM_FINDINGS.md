# Interim Build-Performance Findings

Status: superseded by `../BUILD_PERFORMANCE_AUDIT_REPORT.md`. This file retains the raw interim notes; the final verdict, complete tables, and recommendations are in the final report.

## Frontend measured on this host [CMD]

| Measurement | Result | Evidence |
|---|---:|---|
| `pnpm --dir apps/editor-ui typecheck` | 13,095 ms, exit 0 | `frontend-typecheck-warm.log` |
| `pnpm --dir apps/editor-ui build`, existing `.next` | 213,654 ms, exit 0 | `frontend-build-warm-existing-next.log` |
| `pnpm --dir apps/editor-ui build`, fresh `.next` backup/restore | 132,837 ms, exit 0 | `frontend-build-cold-next.log` |
| `pnpm --dir apps/editor-ui build` after timestamp-only touch of `src/app/layout.tsx` | 184,960 ms, exit 0; mtime restored | `frontend-incremental-touch.log` |

Stage detail from logs:

- Existing-cache build: compiled in 65 s, TypeScript in 118 s, static generation in 0.949 s.
- Fresh-cache build: compiled in 28.5 s, TypeScript in 90 s, static generation in 0.930 s.
- Timestamp-invalidated build: compiled in 32.6 s, TypeScript in 119 s, static generation in 0.884 s.

The fresh-cache run was faster than the existing-cache run, so cache state alone is not the dominant variable. Memory contention and warm OS/page cache likely affected wall time. The stable conclusion is that **TypeScript checking and production compilation dominate**, while static page generation is under 1 s. [CMD]

## Rust partial result [CMD]

| Measurement | Result | Evidence |
|---|---:|---|
| `cargo check --workspace --manifest-path rust/engine/Cargo.toml`, shared target, `CARGO_BUILD_JOBS=2` | 598,040 ms (9 m 58 s), exit 0 | `rust-engine-check-warm.log` |

Cargo reported `Finished dev profile [unoptimized] target(s) in 9m 57s`. Although this was labelled “warm” in the command plan, the log shows nearly the full dependency graph being checked, so it is effectively a cold check of the shared target's check artifacts. Export/shell checks and the timestamp-invalidation probe are still in progress.

## Prior full-suite evidence [PRIOR]

| Suite | Result | Cost | Evidence |
|---|---|---:|---|
| Editor UI full suite | 4,144 tests / 54 suites / 4,115 pass / 29 pre-existing fail | 309,733 ms before; 269,583 ms clean rerun | `docs/architecture-replacement-audit/baseline/editor_test_*` |
| `octavius-playback` full suite | 253 tests; 242 pass / 10 fail / 1 ignored pre-change | 626.72 s | `engine_playback_test_before.log` |
| `octavius-playback` partitioned after EO01 | 253 unique tests; 244 pass / 8 pre-existing fail / 1 ignored | multiple partition runs; single-process full suite OOM'd on 8 GB | `playback_after_partitioned_summary.txt` |

These are integration/production-qualification costs, not ordinary development-loop costs. They are not being rerun during this audit. [REC]

## Prior shell build evidence [PRIOR]

- `cargo build` dev profile: 14 m 56 s (`shell_build_before_retry.log`) and 13 m 11 s (`shell_build_after.log`).
- Cold start probe reached `event-loop-enter` in 15 ms but never reached `window-shown` within 90 s (`shell_smoke_startup_after.log`). This is an environmental WebView2 blocker, not an EO01 regression and not a target for unrelated fixes.

## Static build-cost facts [SRC]

- `.cargo/config.toml` sets `jobs = 1` because parallel Rust jobs exhausted this host's memory.
- Environment has `CARGO_INCREMENTAL=0`, so incremental compilation is disabled in ordinary commands in this session.
- `rust/export/Cargo.toml` and `rust/engine/Cargo.toml` release profiles use `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
- Dev profiles selectively optimize media/audio crates: `ner-audio`, `octavius-playback`, `ner-gpu`, `ner-renderer`, `ner-decoder`, `ner-evaluation`, `sha2`, `octavius-media`.
- Tauri shell `build.rs` validates browser runtime, FFmpeg runtime, and GStreamer runtime and embeds a Windows test manifest.
- `rnnoise` build script compiles scalar plus SSE4.1/AVX2/RTCD C translation units with `opt_level(3)`.
- `rust/export/crates/runtime/build.rs` runs `git rev-parse`, `git status --porcelain`, and watches `.git/HEAD`.

## Environment

- Shared Cargo target: `D:\octavius-tauri-target`.
- Debug deps: 3,669 files; release deps: 1,123 files at measurement time.
- Host: i5-10300H, 8 logical cores, 7.8 GB RAM, 0.7–1.0 GB free during the audit.
