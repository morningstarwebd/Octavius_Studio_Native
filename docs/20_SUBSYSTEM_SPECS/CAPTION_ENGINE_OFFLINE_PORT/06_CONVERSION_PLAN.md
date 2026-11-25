# 06 — Conversion Plan (Production-Readiness First)

## 1. Planning principles

- **Data before code:** this document set is the contract; implementation starts only after approval.
- **One work package at a time:** each closes against its own gate (`03_VISUALIZATION/plan-graph.json`).
- **Bugs are not silently fixed:** parity first, fixes behind flags with decision records.
- **No unrelated refactors** (repo §11.5). Do not touch the existing GPUI/Tauri work in the tree.
- **Evidence over claims:** every status uses the eight-state vocabulary (repo §16).

## 2. Work packages

### WP-01 — Foundation (P0) → gate G-01
Modules: `M-01 types.rs`, `M-02 config.rs`, `M-22 util/retry.rs`, `M-24 error.rs`.
- Define `Chunk`, `Word`, `Segment`, `PipelineResult`, `PipelineOptions`, `ProgressEvent`, `CaptionError`.
- Mirror every value from `pipeline-config.json`; add `schema_version` and compat flags.
- Register all 156 test ids in the Rust test harness inventory.
- **Exit:** compiles; config serialization byte-stable; T-001…T-005 pass.

### WP-02 — Pure ports (P1) → gate G-02
Modules: `M-04 audio`, `M-05 quality`, `M-08 drift`, `M-09 validate`, `M-10 language`, `M-11 filler`, `M-12 normalize`, `M-13 sentences`, `M-14 merge`, `M-15 hallucination`.
- Port exact math and thresholds; inject a sleeper only in retry tests.
- Audio is in-memory PCM WAV; no ffmpeg, no temp files.
- **Exit:** T-006…T-073 and T-098…T-106 pass; T-130 proves no temp files.

### WP-03 — Engines and scoring (P2) → gate G-03
Modules: `M-06 transcription`, `M-07 alignment`, `M-16 lm_check`, `M-17 dual`, `M-18 confidence`, `M-19 power`, `M-20 llm`.
- whisper.cpp and llama.cpp wrappers with local model paths.
- Power words deterministic, data-driven from `assets/power_words.json`.
- Prompts byte-exact; confidence bug behind compat flag.
- **Exit:** T-078…T-097, T-107…T-125 pass; power flags deterministic on repeat.

### WP-04 — Model Manager (P3) → gate G-04
Module: `M-21 models/manager.rs`.
- Manifest, download, resume, SHA-256 verify, local import, profiles, state machine.
- **Exit:** T-133…T-138 pass; checksum mismatch leaves no partial install.

### WP-05 — Pipeline and public API (P3) → gate G-05
Modules: `M-03 pipeline.rs`, `M-25 lib.rs`.
- Wire the reduced step sequence; progress callback; cancellation; typed errors.
- **Exit:** T-126…T-132 pass; result contains `segments` only; no srt/vtt.

### WP-06 — Observability and optional cache (P4) → gate G-06
Modules: `M-23 observability.rs`, `M-27 cache.rs`.
- **Exit:** T-139…T-146 pass; logging best-effort; cache feature off by default.

### WP-07 — Golden parity (P3, runs alongside WP-05) → gate G-07
- Build `parity-golden-fixtures.json` harness; run Python no-API path once to freeze expected outputs.
- Measure alignment timestamp deltas and Hinglish refine quality on real samples.
- **Exit:** T-151…T-155 pass within agreed tolerance; gap report recorded.

### WP-08 — Editor caption-layer adapter (P4) → gate G-08
Module: `M-26` (editor side).
- Map segments to caption layers; bold from `is_power`; no export.
- **Exit:** T-147…T-150 pass; candidate-project rule honored if writing projects.

### WP-09 — Cross-platform build and installer (P4) → gate G-08
- CI matrix for Windows/Linux/macOS; C++ engines; model download hosting; docs for offline import.
- **Exit:** builds green on all targets; installer + model install flow verified.

### WP-10 — Acceptance and handover (P4) → gate G-08
- Independent audit of production call paths, not just tests.
- Record exact test counts, changed files, line counts, limitations.
- **Exit:** acceptance report; this document set updated with status labels.

## 3. Verification cascade (repo §11.5)

```
cargo check (per edit)
  → targeted test binary for touched behavior
    → affected crate suite at end of work package
      → dependent crate suites at integration boundaries
        → full workspace suite only at acceptance/handover
```

Test commands (engine workspace):
```
cargo check --manifest-path rust/engine/Cargo.toml -p octavius-captions
cargo test  --manifest-path rust/engine/Cargo.toml -p octavius-captions
```
Line-limit checker (when crate is wired into the audited path):
```
python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-captions
```

## 4. Production-readiness checklist

| # | Requirement | Evidence |
|---|---|---|
| 1 | No Python / pip / Node runtime dependency | dependency-map.json + build artifacts |
| 2 | No network call in inference path | source inspection of `M-06/M-07/M-20` |
| 3 | No ffmpeg dependency in core crate | Cargo.toml + source inspection |
| 4 | No SRT/VTT/export code | T-132, T-150 |
| 5 | Typed API, one owner per property | `05_TARGET_ARCHITECTURE.md` §4 |
| 6 | Fail-closed on invalid audio/model | T-105, T-114, T-134, T-137 |
| 7 | Deterministic power output | T-097, T-151 |
| 8 | All 120 logic items accounted for | ledger check in doc §04 |
| 9 | Cancellation and progress verified | T-106, T-126 |
| 10 | Cross-platform build green | CI matrix |
| 11 | Golden parity measured and gap documented | WP-07 report |
| 12 | Independent audit passed | WP-10 report |
| 13 | Docs committed with code | repo §16 |
| 14 | Models updatable without code change | manifest + embedded word-list data |

## 5. Deliberately deferred

- GPU acceleration beyond engine defaults (measure CPU first; add Vulkan/Metal/CUDA configuration after parity).
- Local embedding mode for dual scoring (keyword-only is source-compatible).
- `ContentCache` feature.
- Any language beyond the four source languages (en/hi/bn/hinglish).
- SRT/VTT export — permanently out of scope (D-11), owned by editor.

## 6. Reporting template for each work package

1. What changed
2. Why
3. Which files
4. Which architecture rules were affected
5. Tests executed (exact commands)
6. Exact results (counts that were actually run)
7. Known limitations
8. Remaining work

Status labels must be one of: `Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented`.
