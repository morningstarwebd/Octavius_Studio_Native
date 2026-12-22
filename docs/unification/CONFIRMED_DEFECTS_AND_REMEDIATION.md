# Confirmed Defects and Remediation Register

This register records every defect discovered or confirmed during Post-Unification Integrated Product Qualification (`HEAD 0402ce46d`, branch `production-readiness`).

---

## 1. Defects Fixed During Qualification

| ID | Suite / File | Reproduction / Error | Root Cause | Fix Applied | Verification |
|---|---|---|---|---|---|
| **QUAL-01** | `rust/engine/crates/octavius-core/src/time_convert.rs:149` | `windows-release-gate.ps1` failed (`exit 101`, `E0425: cannot find FrameIndex in this scope`) | `mod tests` omitted `use crate::temporal::FrameIndex;` | Added `use crate::temporal::FrameIndex;` in `mod tests` | `octavius-core --lib`: **339/339 PASS**; `windows-release-gate.ps1` **PASS** |
| **QUAL-02** | `rust/engine/crates/octavius-app/src/persistence_ops.rs:506` | `saved_file_is_a_bare_ts_shaped_project` panicked (`bare project must expose clips`) | Test asserted pre-D-29 bare-JSON save format while `save_project_atomic` now calls `octavius_format::encode_project_file` (versioned envelope) | Updated test to `saved_file_uses_d29_versioned_envelope` asserting `format == "octavius.project"`, `schema_version == 1`, and `project` fields | `octavius-app --lib`: **293/293 PASS** (1 pre-existing ignored) |
| **QUAL-03** | `apps/editor-ui/src/features/editor/navbar.tsx:166` | `pnpm --dir apps/editor-ui typecheck` failed (`TS2448`/`TS2454`: `handleSave` used before declaration) | Duplicate `handleSaveRef.current = handleSave;` placed before `const handleSave = useCallback(...)` | Removed duplicate line 166 (kept line 195) | `pnpm --dir apps/editor-ui typecheck`: **PASS (exit 0)** |
| **QUAL-04** | `rust/export/crates/bootstrap/Cargo.toml:1` | Standalone `cargo test --manifest-path rust/export/crates/bootstrap/Cargo.toml` previously failed walking up to root `Cargo.toml` | Excluded crate lacked `[workspace]` table | Added empty `[workspace]` table | `cargo test --manifest-path rust/export/crates/bootstrap/Cargo.toml`: **exit 0** (0 tests defined) |

---

## 2. Unresolved Confirmed Defects

### **QUAL-05** — `apps/editor-ui` Bridge Null `env.fence` Dereference & Stale Mocks (5 TS Test Failures)
- **Classification:** Confirmed Defect (2 production null-safety bugs + 3 stale test mocks)
- **Reproduction:** `pnpm --dir apps/editor-ui test` -> **4,144 passed, 5 failed, 0 skipped** (exit `1`)
- **Failing Tests:**
  - `tests/integrated-four-panel-workflow.test.ts` (2 tests): `TypeError: Cannot read properties of null (reading 'fence')` at `native-content-driver.ts:429`
  - `tests/native-command-snapshot.test.ts` (1 test): `Error: native declined SET_SELECTION (reducer returned noOp)` at `native-content-driver.ts:530`
  - `tests/native-content-driver-contract.test.ts` (2 tests): `native declined ADD_TRACK` / `Cannot read properties of null (reading 'fence')` at `native-content-driver.ts:510,530`
- **Root Cause:** `native-content-driver.ts:429,510` dereferences `env.fence` without checking `if (!env)` when `octavius_project_envelope` returns `null`, and the 3 TS test files still mock `octavius_dispatch` instead of `octavius_project_envelope` + `octavius_dispatch_fenced`.
- **Owning Files:** `apps/editor-ui/src/features/editor/bridge/native-content-driver.ts`, `apps/editor-ui/tests/{integrated-four-panel-workflow,native-command-snapshot,native-content-driver-contract}.test.ts`.
- **Disposition:** Unresolved.

### **QUAL-06** — `octavius-playback` Audio Session & Track Chain Failures (5 Rust Test Failures)
- **Classification:** Confirmed Defect
- **Reproduction:** `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-playback --lib audio_session:: -- --test-threads=1` and `--test track_chain_test -- --test-threads=1`
- **Failing Tests:**
  1. `audio_session::tests::deterministic_batch_7_preview_and_export_acceptance` (`audio_session.rs:8125`): `animated compressor threshold down to -24 dB must compress and dynamically shape audio energy (0.33257407 -> 0.22709937)` — `(early - late).abs() > 0.5` failed.
  2. `audio_session::tests::lane_b_fallback_swap_crossfade_max_delta` (`audio_session.rs:9704`): `the drained window must contain the full 64-frame crossfade (rel 8576, drained 8448)`.
  3. `audio_session::tests::stage_e_structural_replacement_preserves_live_mode_and_position` (`audio_session.rs:10884`): `structural swap must adopt the prepared replacement in the worker`.
  4. `track_chain_test::track_chain_applies_in_live_playback` (`track_chain_test.rs:119`): `track chain must boost live output, got peak 0.8890228`.
  5. `track_chain_test::track_chain_automation_ramps_live` (`track_chain_test.rs:252`): `track-chain automation must ramp the live gain (early 0.4388, late 0.6367)`.
- **Owning Files:** `rust/engine/crates/octavius-playback/src/audio_session.rs`, `rust/engine/crates/octavius-playback/tests/track_chain_test.rs`.
- **Disposition:** Unresolved.

### **QUAL-07** — `octavius-tauri-shell --lib` Full-Suite Failures (8 Rust Test Failures)
- **Classification:** Confirmed Defect
- **Reproduction:** `cargo test -q --manifest-path apps/desktop/src-tauri/Cargo.toml --lib -- --test-threads=2` -> **1,348 passed, 8 failed, 2 ignored** (exit `101`)
- **Failing Tests:**
  1. `media_providers::tests::slot_tests::a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` (`slot_tests.rs:321`): `mean colour |M - pred| = 17.539`
  2. `preview_pipeline::tests::scene_fps_is_the_projects_scene_fps_not_the_transport_fps` (`preview_pipeline/tests.rs:688`): `root fps 0 is exactly where the two readers diverge (left: 30.0, right: 30.0)`
  3. `tests::decoder_instrumentation_tests::decoder_hooks_exist_at_the_real_sites` (`decoder_instrumentation_tests.rs:14`): `assertion failed: process.contains("max_edge: decode_config.max_edge")`
  4. `tests::project_io_capability_tests::save_copy_keeps_working_path_and_later_save_targets_original_nav01` (`project_io_capability_tests.rs:224`): `panicked at id`
  5. `tests::project_io_capability_tests::save_copy_overwrites_existing_destination_nav01` (`project_io_capability_tests.rs:224`): `panicked at id`
  6. `tests::worker_clock_tests::preview_diagnostics_explain_an_empty_native_timeline` (`worker_clock_tests.rs:174`): `left: 0.0, right: 10000.0`
  7. `tests::worker_clock_tests::transport_play_checked_refuses_empty_timeline_pra06fu11` (`worker_clock_tests.rs:689`): `left: Err("play-refused-empty-timeline"), right: Ok(...)`
  8. `tests::worker_clock_tests::transport_play_refuses_an_empty_timeline` (`worker_clock_tests.rs:154`): `left: 0.0, right: 10000.0`
- **Disposition:** Unresolved.

### **QUAL-08** — `ner-evaluation` Text Render IR Shadow Offset Failure (1 Rust Test Failure)
- **Classification:** Confirmed Defect
- **Reproduction:** `cargo test -q --manifest-path rust/export/Cargo.toml -p ner-evaluation --lib` -> **435 passed, 1 failed** (exit `101`)
- **Failure:** `text_render_ir::tests::probe_padding_and_effects_diagnostics` (`crates/evaluation/src/text_render_ir/tests.rs:832`): `a +30px shadow on a ~14px word must lie right of the fill (green starts at 273, fill ends at 276)`.
- **Disposition:** Unresolved.

### **QUAL-09** — `PreviewRenderService::shutdown()` Missing from `RunEvent::Exit` & Live Debug Shell Stall
- **Classification:** Confirmed Defect (Shutdown Audit)
- **Evidence:** `apps/desktop/src-tauri/src/app.rs:658-726` never calls `PreviewRenderService::shutdown()` (`preview_render/service.rs:189,567`) on `CloseRequested` or `RunEvent::Exit`, and has no active export cancellation/join hook. Additionally, standalone `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe` stalled at `HWND=0` (`4.8 MB` WS, 4 threads) and timed out `CloseMainWindow()`.
- **Disposition:** Unresolved.

### **QUAL-10** — `trimora-bootstrap` Lacks Unit Tests for `verify_archive_bytes`
- **Classification:** Coverage Gap
- **Evidence:** `cargo test --manifest-path rust/export/crates/bootstrap/Cargo.toml` exits `0` with `0 passed; 0 failed`. `rust/export/crates/bootstrap/src/install.rs` has no `#[cfg(test)]` tests covering SHA-256 mismatch, oversized archive, or Zip-Slip rejection.
- **Disposition:** Unresolved.

---

## 3. Environment Blockers & Timing-Sensitive Observations

- **`ner-gpu --test executor_test` (`media_streaming::cold_start_*`):** Failed under default parallel test load (`120.5ms`, `136.5ms`), **passed 9/9** when serialized (`-- --test-threads=1`).
- **Workstream B (Live WebView2 Scenarios A–F):** Blocked by debug shell startup stall (`HWND=0`) and absence of Windows UI-automation harness.
- **Workstream E (Clean-VM MSI Qualification):** Blocked by absence of Windows VM hypervisor on Windows 11 Home, stale `2026-12-15` MSI, and skipped production build.
