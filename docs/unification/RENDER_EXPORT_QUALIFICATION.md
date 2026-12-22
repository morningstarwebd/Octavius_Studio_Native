# Rendering & Export Qualification (Workstream C)

**Date:** 2026-12-22  
**Tools Verified on Host:** `ffmpeg.exe` (`8.1.2-essentials_build` / `9.0.2-essentials_build`), `ffprobe.exe` (`C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin\`). System GStreamer (`C:\gstreamer`, `gst-launch-1.0`) not installed globally.

---

## 1. Executed Test & Oracle Results

| Area | Command | Result | Notes |
|---|---|---|---|
| Numerical Oracle (Time, Colour, FP16) | `python docs/unification/tests/check_numerics.py` | **54 PASS, 0 FAIL** (exit `0`) | Verifies rational time uncertainty bound (`1.7383 us`), BT.601/709/1886/sRGB, 10/12-bit limited/full range, FP16 ULP tolerance. |
| Render Graph & Semantic Oracle | `cargo test -q --manifest-path rust/export/Cargo.toml -p ner-render-graph --lib` & `--test semantic_oracle_test` | **1 passed** (`--lib`), **3 passed** (`semantic_oracle_test`) | Verifies D-01 compound group composite isolation & REND-N1 single opacity application. |
| Preflight Capability Validator | `cargo test -q --manifest-path rust/export/Cargo.toml -p ner-preflight --lib` | **2 passed, 0 failed** | Verifies generated effect registry & `validate_snapshot_for_profile` (REND-N7). |
| GPU Executor (`ner-gpu`) | `--lib` and `--test executor_test` | **38/38 PASS** (`--lib`); **74 passed, 2 failed, 1 ignored** (`executor_test` parallel); **9/9 PASS** (`media_streaming -- --test-threads=1`) | `cold_start_*` latency assertions (`120.5ms`, `136.5ms`) exceeded budget under parallel CPU contention, passed serialized. |
| Renderer (`ner-renderer`) | `--lib` and `--test pipeline_backend_test` | **471/471 PASS** (`--lib`), **8/8 PASS** (`pipeline_backend_test`) | CPU/GPU pipeline backend parity tests pass. |
| Decoder Color Metadata | `cargo test -q --manifest-path rust/export/Cargo.toml -p ner-decoder --test color_metadata_test` | **9 passed, 0 failed** | Also `--lib`: **148 passed, 0 failed, 2 ignored**. |
| Evaluation (`ner-evaluation`) | `--lib` and `--test evaluation_test` | **87/87 PASS** (`evaluation_test`); **435 passed, 1 failed** (`--lib`) | **Failure:** `text_render_ir::tests::probe_padding_and_effects_diagnostics` (`green starts at 273, fill ends at 276`). |
| Export Runtime (`ner-runtime`) | `--lib` and `--tests` | **60/60 PASS** (`--lib`), **60 + 29 PASS** (`--tests`) | Exercises FFmpeg synthetic 64x64@30fps MP4 (`yuv420p`) and 44.1kHz stereo PCM WAV muxing, `ContainerKind` & `%06d` pattern (D-12/D-13), `[start_ms, end_ms]` guard (EXPORT-N1). |
| Playback Export & Scene Parity | `octavius-playback` `--test export_mp4_audio_validation`, `export_parity`, `scene_parity` | **5/5 + 1/1 + 1/1 PASS** | Validates MP4 audio presence, duration, and scene parity. |
| Live Audio Session & Track Chain | `octavius-playback` `--lib audio_session::` & `--test track_chain_test` | **3 failed** (`audio_session`), **2 failed** (`track_chain_test`) | See `CONFIRMED_DEFECTS_AND_REMEDIATION.md` (`QUAL-05`, `QUAL-06`). |
| Shell Cross-Dissolve Cache Blend | `octavius-tauri-shell` `a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` | **FAILED** | `mean colour \|M - pred\| = 17.539` (`slot_tests.rs:321`). |

---

## 2. Coverage Gaps (Not Independently Decoded via Interactive App)

- Interactive UI-driven 1080p/4K H.264/H.265/ProRes/image-sequence exports could not be triggered via WebView2 (`Workstream B` blocked) and opened in an independent player.
- Fractional frame-rate (`23.976`, `29.97`, `59.94`) and A/V lip-sync drift over long (>60s) real-world exports were verified at the rational-time/unit/runtime-IT level, not via long-form live app export + `ffprobe` packet-PTS audit.
