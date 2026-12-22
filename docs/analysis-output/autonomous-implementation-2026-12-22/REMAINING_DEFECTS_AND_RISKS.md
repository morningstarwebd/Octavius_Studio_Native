# Remaining Defects, Dispositions, and Risks

## 1. Disposition of All 19 Qualification Failures (+ 2 GPU Timing Tests)

| Group | Count | Disposition | Evidence |
|---|---|---|---|
| **TS Bridge / Workflow (`QUAL-05`)** | 5 | **RESOLVED** | Fixed stale `octavius_dispatch` test mocks + `reconcileReceipt`; `editor-ui` now **4,153 passed, 0 failed**. |
| **Playback Audio (`QUAL-06`)** | 5 | **RESOLVED** | Fixed Lane B settle drain (`pump_until_adoption`) & `-1.0 dBTP` master limiter fixture headroom; `track_chain_test` **6/6**, 3 `audio_session` tests **3/3**. |
| **Evaluation Text Shadow (`QUAL-08`)** | 1 | **RESOLVED** | Fixed `"Hi"` vs `"I"` narrow-glyph width fixture; `ner-evaluation --lib` now **436 passed, 0 failed**. |
| **GPU Cold-Start Timing** | 2 | **ENVIRONMENT / PARALLEL LOAD** | Fails under default parallel test threads; passes **9/9** serialized (`-- --test-threads=1`). |
| **Tauri Shell Full Suite (`QUAL-07`)** | 8 | **REMAINING (Pre-existing)** | Not modified in this programme (outside G1–G6 targeted fixes): `a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` (`mean \|M-pred\| = 17.539`), `scene_fps_is_the_projects_scene_fps_not_the_transport_fps`, `decoder_hooks_exist_at_the_real_sites` (stale source-text test), `save_copy_*_nav01` (2 tests), `worker_clock_tests` empty-timeline refusal/diag (3 tests). |

## 2. Blocked / Deferred Items

1. **Live WebView2 Interactive Scenarios (A–G in live window):** **BLOCKED** — standalone debug `octavius-tauri-shell.exe` stalled at `HWND=0` without `tauri dev` / bundled `resources`, and no UI automation driver is present.
2. **Clean-Machine Windows MSI Qualification:** **BLOCKED / SKIPPED** — no Windows VM hypervisor on Windows 11 Home, `packaging/output.msi` is stale (`2026-12-15`), and production packaging was excluded by mandate.
3. **D-22 (`commands/media.rs:1128`, `audio_lab.rs:310`) & `upload-store.ts` mirror merge:** **DEFERRED** — `MediaAsset.duration` is stored in seconds by producers (`duration * 1000.0` converts to ms); no change applied without full media-probe audit.
4. **`trimora-bootstrap` (`install.rs`) unit tests (`QUAL-10`):** **NOT IMPLEMENTED** — crate compiles standalone (`[workspace]` added), `0` unit tests defined.
