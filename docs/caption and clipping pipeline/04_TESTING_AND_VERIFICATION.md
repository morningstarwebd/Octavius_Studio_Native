# 04 — Testing and verification evidence

## 1. Commands actually executed (2026-11-27)

All commands were run from `D:\Octavius_Studio_Native` unless noted. Results are verbatim counts.

### 1.1 Rust engine suites

```
cargo test --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping
```

| Test binary | Result |
|---|---|
| `octavius_captions` unittests (`src/lib.rs`) | **142 passed**, 0 failed, 0 ignored, 0 measured (0.06 s) |
| `integration.rs` | **10 passed**, 0 failed (0.12 s) |
| `model_manager.rs` | **9 passed**, 0 failed (0.03 s) |
| `octavius_clipping` unittests (`src/lib.rs`) | **25 passed**, 0 failed (0.12 s) |
| `ranking.rs` | **5 passed**, 0 failed (0.03 s) |
| `render_ffmpeg.rs` | **1 passed**, 0 failed (2.87 s) — real MP4 + ffprobe |
| `segment.rs` | **7 passed**, 0 failed (0.00 s) |
| Doc-tests (both crates) | 0 tests |

**Total: 199 passed, 0 failed, 0 ignored.**

A re-run with `--quiet` returned `LASTEXITCODE=0`. Note: the first invocation's shell reported exit code 1 because PowerShell treated an initial "Blocking waiting for file lock on build directory" *stderr warning* as an error record; all cargo test binaries themselves passed. Do not mistake that for a test failure.

Observed compile warning (pre-existing): `field 'filename' is never read` — `octavius-captions/src/observability.rs:22`. This is directly related to finding F-05 (success-path logging bug).

### 1.2 Frontend contract tests

```
cd apps/editor-ui
node --import tsx --test tests/native-captions-contract.test.ts tests/native-clipping-contract.test.ts
```

```
✔ every native caption command has a literal bridge caller
✔ generation call sites use whisper.cpp, not the Python backend
✔ the Rust shell defines and registers every caption command
✔ the model manifest pins real SHA-256 hashes
✔ every native clipping command has a literal bridge caller
✔ the Rust shell defines and registers every clipping command
✔ the timeline context menu opens the clipping panel
✔ the bridge never touches a Python/FastAPI surface

tests 8 | suites 0 | pass 8 | fail 0 | cancelled 0 | skipped 0 | todo 0
duration_ms 327.2101
```

**These are static literal assertions**, not runtime UI tests. They check that strings appear in the right files. They do not prove the commands work at runtime.

### 1.3 Bridge-wiring gate

```
node verify/bridge-wiring-gate.mjs
```

Result: **FAIL — 56 problems**, all pre-existing and unrelated (audio session, matte, scopes, export status, preview stream, stale allow-list entries). **No caption or clipping surface appears in the failure list.** This matches the clipping implementation report's claim (`:68`).

### 1.4 Environment checks

| Check | Result |
|---|---|
| `cargo --version` / `rustc --version` | 1.97.1 |
| `ffmpeg` / `ffprobe` | 8.1.2 (gyan.dev essentials build) |
| GGUF models anywhere in `APPDATA`, `LOCALAPPDATA`, repo | **none found** |
| Windows Defender real-time protection | **True** |
| CPU / RAM | Intel i5-10300H, 4 cores / 8 logical, 7.84 GB |

The absence of a GGUF model is why no real-speech E2E was possible.

---

## 2. What each test actually proves

### 2.1 Caption engine

| Area | Tests | Proves | Does **not** prove |
|---|---|---|---|
| Config/types/errors | `t001-t005`, `t081-t083`, error JSON tests | Defaults, round-trip, contract shapes | That config is actually used by all stages (it is not — see `02_… §2.3`) |
| Text transforms | `t013-t042` | Filler/normalize/split/merge/hallucination logic with exact values | That the hallucination repeat check is called in production (it is not) |
| Quality/adaptive thresholds | `t068-t073`, `t155` | Arithmetic port, clamps, fallbacks | Acoustic equivalence to librosa HPSS |
| Language/power words | `t006-t012`, `t078-t097`, `t151-t153` | Deterministic language detection and power-word heuristic | Semantic quality of LLM-based power words from the parent |
| Scoring | `t053-t067` | Jaccard, confidence thresholds, LM ratios | That the gate ever rejects anything in production (it cannot with `IdentityRefiner` + similarity 1.0) |
| Alignment | `t043-t052`, `t110-t114` | Drift clamp, even distribution, validator rules | Real word-level timing accuracy; validator effectiveness |
| Pipeline integration | `t126-t132`, `t152`, `t156` | Progress order, cancellation, no temp files, empty-chunk skip, no SRT fields, supplied-transcript flow | Real ASR, real LLM refinement, real alignment |
| Model manager | `t115-t117`, `t133-t138` | State machine, SHA-256 rejection, local import, resume arithmetic, no downgrade | Actual HTTP download (`download.rs` has zero tests) |
| Observability | `t139-t146` | Summary math and JSONL writer **when called manually** | That a successful pipeline writes any log (it does not — `end_run` missing) |

### 2.2 Clipping engine

| Area | Tests | Proves | Does **not** prove |
|---|---|---|---|
| Segmentation | `tests/segment.rs` (7) | Chunk plan values, punctuation split, hook/ending detection, interpolation, merge, dedup | That chunking affects production (plan/ranges are discarded) |
| Candidates | `src/candidates.rs` (5) | Chronology/non-overlap, reuse, cap 20, gap rejection, determinism | Quality of selected clips in real media |
| Ranking | `tests/ranking.rs` (5) | Hard constraints, span-duration semantics, determinism, novelty non-elimination, top-K | MMR in production (unreachable at ≤20 candidates); DTO explainability |
| Embedding/features | `src/embed.rs` (4), `src/features.rs` (3) | Byte-exact MD5 fallback buckets, determinism | That embeddings influence production topic blocks (blocks discarded) |
| Pipeline | `src/pipeline.rs` (4) | Full synthetic run produces candidates + progress; cancellation; fail-closed; finalize alignment | Real speech, real story semantics, V10.1 content |
| Store | `src/store.rs` (4) | Atomic round-trip, traversal rejection, path-name validation, corrupt JSON rejection | Tauri command-level persistence/delete guards |
| V10.1 | `src/v101.rs` (3) | Dedup, top-K, bounded objectives | That portfolio/evaluations reach the UI or disk (they do not) |
| Real ffmpeg | `tests/render_ffmpeg.rs` (1) | Real 3-range concat MP4, ffprobe duration ≈3 s | Full job: ASR → analysis → render → import; also **silently skips if ffmpeg absent** (`tests/render_ffmpeg.rs:52-56`) |

### 2.3 Shell / UI

Only static contract assertions exist. There are **no Rust tests** for the caption/clipping Tauri commands, events, or DTO path construction (the sole shell-side clipping test is the pure `paths_reference_set` helper at `clipping.rs:263-275`). There are no React component tests for the dialogs, no E2E tests, and no crash/reopen integrity test for imported clips.

---

## 3. Verification matrix (requirement → evidence → result)

| Requirement | Code path | Evidence | Result |
|---|---|---|---|
| Offline inference, no network in caption engine | `inference/mod.rs`, `whisper.rs`, `models/manager.rs` | Source read; only `download.rs` uses reqwest, feature-gated, user-triggered | **Verified** |
| Model download verified before publish | `models/download.rs:54-95`, `manager.rs:95-162` | `t134` checksum rejection, `t138` resume | **Unit-tested** (HTTP path untested) |
| Caption result → subtitle track | `header.tsx:327-389`, `dispatch-facade.ts:251-349` | Source read | **Implemented**, no E2E |
| Progress events emitted | `pipeline.rs:45-61`, `captions.rs:212-217`, `clipping_worker.rs:75-84` | `t126`, `t156`, static contract test | **Unit/contract-tested** |
| Up to 20 short clips | `config.rs:11-12`, `candidates.rs:182-184`, `pipeline.rs:166-173` | Benchmark produced exactly 20 for 600 s input | **Verified** (no minimum 15) |
| Clips rendered with correct concat recipe | `render.rs:27-55` | Byte-level arg test + real ffmpeg/ffprobe test | **Integration/E2E-tested (render leg only)** |
| Results persist until explicit delete | `store.rs:76-135`, `clipping.rs:236-261` | `store.rs` unit tests + source read | **Unit-tested** at crate level; not UI E2E |
| Import is authoritative + revision-guarded | `clipping_import.rs:17-146` | Source read | **Implemented**, not integration-tested at shell level |
| Full publication gate on import | — | Only `validate_project_relationships` runs (`clipping_import.rs:103-109`) | **Deferred** |
| Minimize/maximize results panel | — | No code | **Not implemented** |
| Per-candidate reject | — | No code | **Not implemented** |
| Real speech → results → timeline | — | No GGUF model installed | **Not tested / Deferred** |

---

## 4. What still must be tested before acceptance

1. **Fix the model path mismatch**, then install a Lite GGUF through the caption model setup and run one real caption job with speech.
2. Run one real clipping job end-to-end: right-click video → analyze → progress → results → import one clip → save → reopen in a fresh process → verify imported clip still plays.
3. Critical sequence from the clipping audit: import clips → delete results → verify imported clips still play → save → fresh-process reopen. The guard exists (`clipping.rs:277-292`) but has only a pure helper unit test.
4. Add Tauri command-level tests for `captions`/`clipping` commands, DTO path construction, and event payloads.
5. Add React tests for the results panel (selection, reject, minimize, close-without-delete).
6. Add a crash test (actual subprocess termination) for a job mid-render and verify staging publish/recovery — the current suite has no crash test for these subsystems.
7. Re-run the second independent audit of the remediated clipping code (explicitly listed as remaining work at `INDEPENDENT_AUDIT.md:30-35`).
