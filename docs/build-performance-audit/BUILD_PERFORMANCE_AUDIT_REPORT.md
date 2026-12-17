# Octavius Studio — Build Performance Audit

Status: read-only investigation. No source code edits, dependency changes, compiler/build-system changes, architecture changes, or commits. Audit artifacts are confined to `docs/build-performance-audit/`.

HEAD: `6e531fa136deb312d73296f83cf5c32b2a02ba07`  
Branch: `rename/catalogue-rebrand`  
Date: 2026-12-17

## 1. Executive conclusion

The development loop is slow because ordinary feedback paths are being asked to pay integration/production-grade costs.

The measured evidence shows three dominant costs:

1. **Frontend production build:** 133–214 s per build, dominated by two TypeScript-related passes, not by static page generation.
2. **Rust cold/near-cold checks:** 6–10 minutes per workspace check on this host; a timestamp-only invalidation after the graph was warm cost only 19.7 s.
3. **Full tests and Tauri startup:** full suites cost 4.5–10.5 minutes, while a Tauri dev launch had to start the Next dev server and rebuild a 889-unit debug dependency graph before hitting the known WebView2 startup blocker.

This supports the proposed process change: **development iteration must use dev servers, `cargo check`, affected crates, and targeted tests; integration and production qualification must be explicit milestones.**

No evidence in this audit justifies changing compiler, build system, framework, or architecture. The first actionable improvement is to stop using production builds and full validation as ordinary development feedback.

## 2. Host and environment [CMD]

- CPU: Intel(R) Core(TM) i5-10300H, 8 logical cores.
- RAM: 7.8 GB total; 0.7–1.0 GB free during measurement.
- OS: Windows 11 Home Single Language.
- GPU: NVIDIA GeForce GTX 1650; Intel(R) UHD Graphics.
- Node: v22.23.4; pnpm: 10.30.2.
- Rust: rustc/cargo 1.97.1.
- Shared Cargo target: `D:\octavius-tauri-target`.
- `CARGO_INCREMENTAL=0` in the session environment.
- `.cargo/config.toml` sets `jobs = 1` because parallel Rust jobs previously exhausted this host’s memory.
- Measurement commands used `CARGO_BUILD_JOBS=2` where noted, still below the 8 logical cores available.

The low free RAM is a material confounder. It explains why cold/warm labels do not always order intuitively and why the repository deliberately constrains Cargo parallelism.

## 3. Frontend measurements [CMD]

| Measurement | Wall time | Exit | Evidence |
|---|---:|---:|---|
| `pnpm --dir apps/editor-ui typecheck` | 13,095 ms | 0 | `measurements/frontend-typecheck-warm.log` |
| Production build, existing `.next` | 213,654 ms | 0 | `measurements/frontend-build-warm-existing-next.log` |
| Production build, fresh `.next` with original preserved/restored | 132,837 ms | 0 | `measurements/frontend-build-cold-next.log` |
| Production build after timestamp-only touch of `src/app/layout.tsx` | 184,960 ms | 0; mtime restored | `measurements/frontend-incremental-touch.log` |
| Next dev server readiness inside Tauri dev | Ready in 16.6 s | launch continued | `measurements/tauri-dev-launch-direct.log` |

Stage detail:

- Existing-cache production build: compiled in 65 s, TypeScript in 118 s, static generation in 0.949 s.
- Fresh-cache production build: compiled in 28.5 s, TypeScript in 90 s, static generation in 0.930 s.
- Timestamp-invalidated production build: compiled in 32.6 s, TypeScript in 119 s, static generation in 0.884 s.

### Interpretation

- Static page generation is not a meaningful bottleneck.
- The production build script is `tsc -p ../../connector/tsconfig.json && next build` [SRC], and `next build` itself reports a separate TypeScript phase. This means a connector TypeScript pass plus a Next TypeScript pass are paid on every production build.
- The fresh-cache run was faster than the existing-cache run. Cache state alone is therefore not the main variable; page cache and memory contention affected the runs.
- The Next dev server reached readiness in 16.6 s, which is an order of magnitude faster than any production frontend build [CMD].

## 4. Rust measurements [CMD]

| Measurement | Wall time | Result | Evidence |
|---|---:|---|---|
| `cargo check --workspace --manifest-path rust/engine/Cargo.toml` | 598,040 ms | exit 0; effectively cold check | `measurements/rust-engine-check-warm.log` |
| `cargo check --workspace --manifest-path rust/export/Cargo.toml` | 370,362 ms | exit 0 | `measurements/rust-export-check-warm.log` |
| `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml` without libclang config | 270,956 ms | exit 101; `whisper-rs-sys` bindgen missing libclang | `measurements/rust-shell-check-warm.log` |
| Same shell check with normal development `LIBCLANG_PATH` | 461,259 ms | exit 0 | `measurements/rust-shell-check-libclang.log` |
| Engine check after timestamp-only touch of `octavius-core/src/lib.rs` | 19,718 ms | exit 0; mtime restored | `measurements/rust-engine-check-incremental-touch.log` |
| Targeted `ner-protocol --lib` test | 60,234 ms | 57 passed; test body 0.69 s | `measurements/targeted-rust-ner-protocol.log` |

The engine check compiled/check essentially the whole dependency graph despite the “warm” label; it should be treated as a near-cold check of the shared target’s check artifacts.

The raw shell-check failure is not a product failure: `apps/desktop/scripts/dev.mjs` resolves and sets a working `LIBCLANG_PATH`, and the rerun with that path succeeded [SRC]/[CMD].

### Interpretation

- There is a large difference between a near-cold graph check (598 s) and a timestamp-invalidated warm check (19.7 s). Keeping the Cargo target warm is highly valuable.
- `CARGO_INCREMENTAL=0` means the environment is not getting cargo’s incremental compilation benefit even though the target cache still avoids full recompilation.
- Engine, export, and shell checks each reprocess large portions of the shared native stack. This is partly structural: they are separate Cargo workspaces/manifest roots with overlapping path dependencies and different feature sets [SRC].
- The shell check cost is amplified by build scripts and native dependencies: Tauri runtime verification, browser/FFmpeg/GStreamer validation, `whisper-rs-sys`/bindgen, `skia-bindings`, `rnnoise` C compilation with opt-level 3, and the vendored cpal patch [SRC].
- Release profiles are production-grade: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `panic = "abort"`, `strip = true` in both engine and export workspaces [SRC]. These should not be part of ordinary development feedback.

## 5. Tauri development launch [CMD]/[PRIOR]

Current bounded direct launch:

- Started `2026-12-17T05:15:46+05:30`.
- `apps/desktop/scripts/dev.mjs` set libclang correctly.
- Tauri ran `BeforeDevCommand` (`pnpm --dir ../editor-ui dev`).
- Next dev server reached `Ready in 16.6s`.
- Tauri then began a fresh debug build of 889 units.
- No `event-loop-enter` or `window-shown` marker was observed before the bounded run ended after roughly 119 s of log activity.
- No build processes remained afterward.

This is consistent with the EO01 closure evidence: `smoke_startup` reaches `event-loop-enter` in 15 ms but does not reach `window-shown` within 90 s on this host [PRIOR]. Older records show successful `window-shown` timings of 2.3–2.4 s and 20.5 s in different configurations, so the current blocker is environmental rather than a stable product timing [PRIOR].

`Tauri development launch to usable editor`: **UNVERIFIED on this host** because the WebView2 window never appeared. This audit does not attempt another WebView2 fix.

## 6. Test cost [CMD]/[PRIOR]

| Measurement | Wall time | Result | Evidence |
|---|---:|---|---|
| One editor test file (`shallow-equal.test.ts`) | 2,507 ms | 9/9 pass; test body 0.998 s | `measurements/targeted-editor-shallow-equal.log` |
| One Rust crate (`ner-protocol --lib`) | 60,234 ms | 57/57 pass; test body 0.69 s | `measurements/targeted-rust-ner-protocol.log` |
| Full editor suite, before EO01 | 309,733 ms | 4,144 tests; 4,115 pass; 29 pre-existing fail | `docs/architecture-replacement-audit/baseline/editor_test_before.txt` |
| Full editor suite, clean rerun after EO01 | 269,583 ms | identical 4,144 / 4,115 / 29 result | `docs/architecture-replacement-audit/baseline/editor_test_after_rerun.txt` |
| Full `octavius-playback` suite | 626.72 s | 253 tests; 242 pass; 10 pre-existing fail; 1 ignored | `docs/architecture-replacement-audit/baseline/engine_playback_test_before.log` |
| EO01 partitioned playback after change | multiple bounded partitions | 253 unique tests; 244 pass; 8 pre-existing fail; 1 ignored; 0 new | `docs/architecture-replacement-audit/baseline/playback_after_partitioned_summary.txt` |

Full suites were not rerun during this audit. Their numbers are prior observed evidence and belong to integration/production qualification, not development iteration.

## 7. Where the time goes

### Measured hotspots

1. **Frontend production TypeScript work:** 90–119 s per build, plus the separate connector TypeScript pass.
2. **Rust near-cold dependency graph:** 6–10 minutes for workspace checks.
3. **Tauri debug build on launch:** a 889-unit build was still in progress after roughly two minutes.
4. **Full-suite validation:** 4.5–10.5 minutes, with known pre-existing failures.
5. **Memory pressure:** only 0.7–1.0 GB free RAM, forcing conservative Cargo parallelism.

### Repeated or unnecessarily production-grade work

- Using `next build` as a development feedback loop.
- Running release-profile Rust builds for ordinary iteration.
- Treating full-workspace checks as a per-change action.
- Running full editor/playback suites for changes that a targeted test can establish.
- Rebuilding the native stack for Tauri dev after unrelated frontend-only changes, because dev launch owns both frontend and Rust processes.

### What is already incremental or can stay incremental

- Warm Cargo target plus single-crate invalidation: 19.7 s versus 598 s near-cold [CMD].
- Next webpack dev server with filesystem cache: ready in 16.6 s [CMD]/[SRC].
- Targeted test selection: 2.5 s frontend and 60 s Rust including first test-binary compilation [CMD].

## 8. Process model

### Level 1 — Development iteration

- Next dev server, not production build.
- `cargo check`, not release build.
- Compile/check the affected crate where possible.
- Keep the shared Cargo target warm.
- Do not run broad workspace checks for a single-subsystem edit.

### Level 2 — Targeted testing

- Run the test file or crate relevant to the change.
- Add a focused integration test only when the change crosses a boundary.
- Do not run the full editor suite or playback suite for ordinary changes.

### Level 3 — Integration validation

- At meaningful milestones: editor typecheck, workspace checks, cross-crate integration, playback/render/export smoke.
- Expect minute-scale cost; schedule it, do not treat it as an edit loop.

### Level 4 — Production qualification

- Optimized release build, packaging, full regression, hardware qualification.
- Infrequent and controlled.
- EO01 baseline and closure work belong here.

### Three rules

1. **No unnecessary full builds.**
2. **No endless technology research.**
3. **No production qualification during ordinary development.**

These rules do not weaken tests. They move the same quality standards to the level where they provide value.

## 9. Recommendations strictly derived from evidence [REC]

1. Adopt the four-level pipeline as the working process; this requires no code change.
2. For frontend work, use `pnpm --dir apps/editor-ui dev` and targeted tests; reserve `pnpm build` for integration/production.
3. For Rust work, use `cargo check` on the affected crate, then targeted tests; reserve workspace checks for milestones.
4. Preserve the shared Cargo target directory and treat a cold target as a measurable event.
5. Do not enable new frameworks, compilers, linkers, or architecture changes until this process change has been exercised and remaining bottlenecks are remeasured.
6. Keep EO03-CRAFT paused and EO03-TEPA-A paused until their respective gates are reopened.
7. Keep the WebView2 startup issue as an explicit environmental blocker; do not spend development cycles on randomized same-machine fixes.

## 10. Unresolved / not verified [UNV]

- Tauri dev launch to `window-shown` on this host: not reached.
- Full interactive editor playback session: still blocked by the same WebView2 issue.
- True Rust release build completion: the interrupted EO03-TEPA-A profiler spent 600 s in cold release compilation and was terminated before running; no runtime performance conclusion may be drawn.
- Frontend cold-versus-warm build comparison is noisy due low free RAM and OS cache effects.
- Full test suites were not rerun; prior results are used explicitly as `[PRIOR]`.
- GitHub Actions result for the EO01 workflow remains externally unverifiable from this host.

## 11. Scope compliance

- No source code was edited.
- No Cargo manifest, package manifest, lockfile, config, or CI workflow was changed.
- No compiler, build system, framework, or architecture was changed.
- No commits were made.
- Timestamp-only touches were restored to their exact original mtimes.
- The `.next` directory was preserved/restored around the cold-build probe.
- Audit artifacts are limited to `docs/build-performance-audit/` plus the already-paused EO03-TEPA-A evidence directory.

### Concurrent working-tree changes detected at final verification [CMD]

The audit baseline recorded a working tree containing only untracked audit/report files and `packaging/output.msi`. At final verification, the working tree additionally contained:

- 2 modified source files: `rust/engine/crates/octavius-core/src/transitions.rs` and `rust/export/crates/audio/src/rack/fft_filter.rs`.
- 1,345 deleted tracked files under `verify/` (mostly PNG screenshots).
- 8 untracked paths.

These changes were not made by this audit: no source edits, file deletions, or repository writes outside `docs/` were performed here. Their origin is not established by this evidence. They are recorded here so they are not mistaken for audit output. No reversion or commit was performed.

VERDICT: PASS — the build-performance audit identifies where time is consumed and establishes a four-level development process without speculative technology changes. The Tauri usable-launch milestone and full runtime qualification remain unresolved for documented environmental reasons.
