# Build Performance Audit — Scope and Measurement Contract

Status: read-only investigation. No source code edits, no dependency changes, no compiler/build-system/architecture changes, and no commits. Only marked audit artifacts under `docs/build-performance-audit/` are created.

## Purpose

Establish where development time is actually spent before proposing any change to compilers, build systems, frameworks, or architecture. The audit distinguishes:

1. Development iteration — fastest feedback; dev server, incremental Rust compilation, `cargo check`, affected crate only.
2. Targeted testing — only tests relevant to the changed subsystem.
3. Integration validation — meaningful milestones; workspace checks, cross-crate integration, playback/render/export validation.
4. Production qualification — infrequent; optimized builds, packaging, complete regression and hardware qualification.

## Rules applied

- No unnecessary full builds for ordinary changes.
- No endless technology research; every measurement has a command, acceptance criterion, and decision.
- No production qualification during ordinary development.
- Failures are not hidden or weakened to make development appear faster.
- Existing evidence is preferred over speculative conclusions.

## Host baseline

Recorded by direct tool output in `baseline/environment-cli.txt` and a dedicated host query:

- CPU: Intel(R) Core(TM) i5-10300H @ 2.50 GHz, 8 logical cores.
- RAM: 7.8 GB total, 0.7 GB free at baseline.
- OS: Windows 11 Home Single Language.
- GPU: NVIDIA GeForce GTX 1650; Intel(R) UHD Graphics.
- Node: v22.23.4; pnpm: 10.30.2.
- Rust: rustc/cargo 1.97.1.
- Git HEAD: `6e531fa136deb312d73296f83cf5c32b2a02ba07`.

The low free RAM is part of the measurement environment. Commands will use bounded parallelism (`CARGO_BUILD_JOBS=2`) to avoid confusing memory contention with intrinsic build cost.

## Measured commands

### Frontend

- Typecheck: `pnpm --dir apps/editor-ui typecheck`
- Production build, warm existing `.next`: `pnpm --dir apps/editor-ui build`
- Production build, fresh `.next` cache: preserve existing `.next` as `.next.before-build-audit`, run the build, restore the original cache.
- Incremental invalidation: timestamp-only `touch` of one compiled UI source file; no content edit; restore original mtime afterward.

### Rust

- Engine workspace check: `cargo check --workspace --manifest-path rust/engine/Cargo.toml`
- Export workspace check: `cargo check --workspace --manifest-path rust/export/Cargo.toml`
- Shell check: `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml`
- Incremental invalidation: timestamp-only `touch` of one crate source file; no content edit; restore original mtime afterward.
- Release compile evidence already gathered: the EO03-TEPA-A smoke profiler spent 600 s in cold release compilation of `rust/export` and was terminated before `run_export_job`; this is valid evidence about build cost, not about export runtime performance.

### Tauri development launch

- Script: `pnpm --dir apps/desktop dev` (`node scripts/dev.mjs`, then `tauri dev`).
- Usable milestone: explicit process/log milestone only. The known WebView2 `window-shown` stall on this host is an environmental blocker, not a target for unrelated fixes.

### Tests

- Targeted: one short editor UI test file plus one focused Rust crate test.
- Full: use previously recorded EO01 full-suite evidence where a rerun would add no new information; record exact source of each number. Full reruns are not part of development iteration.

## Evidence labels

- `[SRC]` direct source/config read.
- `[CMD]` observed command output.
- `[PRIOR]` earlier recorded evidence in this repository.
- `[UNV]` unable to verify on this host.
- `[REC]` recommendation derived from measured evidence.

## Output

The final report will identify:

1. Actual time consumed per step.
2. Repeated or unnecessarily production-grade steps.
3. Steps that can be made incremental or moved to a higher validation level.
4. Concrete process rules without weakening quality.
5. Explicitly unresolved measurements.

VERDICT will be issued only after the measurements are complete.
