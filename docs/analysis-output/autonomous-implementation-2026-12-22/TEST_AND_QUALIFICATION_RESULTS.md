# Test and Qualification Results

## 1. Automated Verification Executed After Implementation

| Suite / Command | Result | Notes |
|---|---|---|
| `node scripts/ci/vendored-deps-gate.mjs` (`--self-test` + real) | **PASS** | 9/9 self-test + repo checks |
| `node scripts/generate-capabilities.mjs --check` | **PASS** | Matches `capabilities/effects.json` |
| `node verify/bridge-wiring-gate.mjs` | **PASS** | 118 commands, 274/274 Tauri, 237 callers |
| `node --import tsx verify/timeline-parity.mjs` | **PASS** | 144/144 ops across 8 rates, 0 diffs |
| `pnpm --dir apps/editor-ui typecheck` | **PASS (`exit 0`)** | Zero TS errors |
| `pnpm --dir apps/editor-ui test` | **PASS (`exit 0`)** | **4,153 passed, 0 failed, 0 skipped** (54 suites) |
| `cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-core --lib` | **PASS** | **341 passed, 0 failed, 0 ignored** |
| `cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-media --lib` | **PASS** | **38 passed, 0 failed, 0 ignored** |
| `cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-format --lib` | **PASS** | **24 passed, 0 failed, 0 ignored** |
| `cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-vcs --test three_representation_test` | **PASS** | **4 passed, 0 failed, 0 ignored** |
| `cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-app --lib` | **PASS** | **294 passed, 0 failed, 1 ignored** |
| `cargo test -q --manifest-path rust/export/Cargo.toml -p ner-preflight --lib` | **PASS** | **3 passed, 0 failed, 0 ignored** |
| `cargo test -q --manifest-path rust/export/Cargo.toml -p ner-render-graph --test semantic_oracle_test` | **PASS** | **3 passed, 0 failed, 0 ignored** |
| `cargo test -q --manifest-path rust/export/Cargo.toml -p ner-runtime --lib` | **PASS** | **60 passed, 0 failed, 0 ignored** |
| `cargo test -q --manifest-path rust/export/Cargo.toml -p ner-evaluation --lib` | **PASS** | **436 passed, 0 failed, 0 ignored** |
| `cargo test -q --manifest-path rust/export/Cargo.toml -p ner-gpu --lib` | **PASS** | **38 passed, 0 failed, 0 ignored** |
| `cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-playback --test track_chain_test -- --test-threads=1` | **PASS** | **6 passed, 0 failed** |
| `octavius-playback` 3 fixed `audio_session` tests (`-- --test-threads=1`) | **PASS** | **3 passed, 0 failed** |
| `octavius-tauri-shell` 5 gate subsets (`CARGO_BUILD_JOBS=1`) | **PASS** | `error_envelope` (1/1), `process_lifecycle` (2/2), `media_fetch` (4/4), `path_guard` (4/4), `source_monitor` (9/9) |
| `octavius-tauri-shell --lib prev_n1_oversized_admission_gate` | **PASS** | **1 passed, 0 failed** |

## 2. Timing / Load Observations

- `ner-audio --lib`: passed **125/125** in baseline; hit 1 transient wall-clock flake (`test_decoded_audio_cache_hit_and_eviction`: `1.5786ms` vs `< 0.5ms`) during a heavy combined run.
- `windows-release-gate.ps1`: running all 10 Cargo invocations sequentially in one PowerShell session triggered `STATUS_STACK_BUFFER_OVERRUN (0xc0000409)` when `link.exe` linked `octavius-tauri-shell` on 8 GB RAM; running the 5 shell gate tests with `CARGO_BUILD_JOBS=1` passed **20/20**.
- `ner-gpu --test executor_test`: `media_streaming::cold_start_*` failed under default parallel load (`120.5ms`/`136.5ms`), passed **9/9** at `--test-threads=1`.
