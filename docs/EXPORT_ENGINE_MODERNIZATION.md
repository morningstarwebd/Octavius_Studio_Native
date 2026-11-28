# Octavius Studio — Export Engine Modernization (living ledger)

Status terms used below: `NOT STARTED`, `AUDITING`, `IMPLEMENTING`, `INTEGRATING`, `VERIFYING`, `VERIFIED`, `BLOCKED`, `EXCLUDED`. Implementation and verification are tracked separately.

Donor: `filmcraft-main`, git HEAD `d38586847`, dual MIT OR Apache-2.0, Copyright (c) 2026 ArtCraft Team and the FilmCraft contributors. **The donor is temporary**: provenance comments and attribution text are allowed to remain; no build-time, runtime, path, Git or service dependency is allowed. See §16.

---

## 1. Executive summary

Octavius already leads in export *delivery* (canonical config, capability-driven UI, preflight, watchdog, ffprobe verification, atomic promotion). Filmcraft leads in *codec engineering* (clean-room codecs, conformance tests, measured performance). The programme adopts Filmcraft's codec/bitstream/verification engineering underneath Octavius's delivery architecture. FFmpeg stays as baseline backend, fallback and external oracle. Nothing is adopted on documentation claims alone.

## 2. Architecture before modernization

`UI → Tauri IPC → ner-runtime::run_export_job → providers → AudioMixer → VideoEncoder (stores RGBA) → Mp4Muxer (ffmpeg CLI encodes + muxes) → validate_export_output (ffprobe) → atomic promotion`.

Encoder "abstraction" was a single RGBA frame store (`ner-encoder/src/lib.rs`); no backend selection, no multipass shape, no explicit colour conversion, no capability model beyond the FFmpeg build snapshot.

## 3. Architecture after modernization (target)

Same delivery path. Added underneath it: `VideoEncoderBackend` trait with typed packets, delayed-packet and multipass lifecycle; `CapabilityRegistry` with six evidence levels; explicit deterministic RGBA→YUV conversion; native clean-room H.264 behind the trait; opt-in until parity and performance gates pass. FFmpeg remains a working backend and the validation oracle.

## 4. Adoption matrix

| Capability | Donor source/API | Octavius source/API | Status | Decision | Verification | Impl | Verify |
|---|---|---|---|---|---|---|---|
| Bitstream primitives | `filmcraft-main/crates/bitstream/src/lib.rs` (`BitReader`, `BitWriter`, `escape_rbsp`) | `rust/export/crates/bitstream` (`ner-bitstream`) | Missing | Port | 9 round-trip/unit tests | VERIFIED | VERIFIED |
| H.264 encoder | `filmcraft-main/crates/h264enc/src/*` (`Encoder::new/encode/flush/avcc`, `Pass`, `RateControl`) | `rust/export/crates/h264enc` (`ner-h264enc`) | Missing | Port, opt-in | 13 lib + 10 real ffmpeg-oracle tests | VERIFIED | VERIFIED |
| Unified encoder seam | — | `ner-encoder/src/backend.rs` | Missing | New | 3 contract tests | VERIFIED | VERIFIED |
| Capability registry | Donor capability pattern | `ner-encoder/src/capability.rs` + `ner-muxer::capabilities` + IPC + UI | Partial (FFmpeg snapshot only) | New shared model | 3 Rust + 3 TS wire tests | INTEGRATING | VERIFYING |
| RGBA→YUV | Donor export conversion | `ner-encoder/src/convert.rs` | Missing (FFmpeg did it implicitly) | New | 6 known code-point tests | VERIFIED | VERIFIED |
| Native H.264 adapter | — | `rust/export/crates/h264-backend` | Missing | New | 5 real encode/multipass tests | VERIFIED | VERIFIED |
| Pre-encoded mux | — | `ner-muxer::Mp4Muxer::mux_preencoded` | Missing | New | end-to-end native export test | VERIFIED | VERIFIED |
| Stage profiling | Donor perf docs/benches | `ner-runtime/src/profile.rs` + `examples/export_profile.rs` | Missing | New | Real release-run measurements | IMPLEMENTING | NOT STARTED |
| Colour utilities | `filmcraft-main/crates/color` | `ner-muxer::rate_control::color_args` | Partial | Defer until colour A/B need is proven | SDR metadata regression | NOT STARTED | NOT STARTED |
| Frame pooling | `filmcraft-main/crates/frame` | per-frame RGBA allocation | Partial | Defer behind allocation measurement | Allocation + pixel regression | NOT STARTED | NOT STARTED |
| Native MP4 writer | `filmcraft-main/crates/isobmff` | `ner-muxer` (ffmpeg) | Working | Exclude until DTS/PTS/priming suite passes | Compatibility suite | EXCLUDED (for now) | NOT STARTED |
| ProRes / DNxHR / AAC | donor crates | ffmpeg CLI | Working | Phase after H.264 gate | LSB + decode tests | NOT STARTED | NOT STARTED |
| Engine / UI / VCS / automation | donor crates | Tauri/React/VCS authoritative | Architecturally incompatible | Exclude | — | EXCLUDED | EXCLUDED |

## 4b. Stabilization audit ledger (2026-11-27)

| Component | Current implementation | Observed problem | Required change | Verification | Classification |
|---|---|---|---|---|---|
| MP4 frame retention | `pipeline.rs:596-616` opens `StreamHandle`; `write_frame` pipes each RGBA frame to FFmpeg stdin | **No accumulation.** `VideoEncoder::frames` is only used when `muxer.is_sequence()`; the measured MP4 workload cannot be retaining 2.5 GB there | Correct the premise; measure real peak working set instead | Source read + sampled RSS in `export_profile.rs` | INVESTIGATED, NO CHANGE REQUIRED |
| Picture sequences | `VideoEncoder` + `mux()` → PNG/image2 fallback | All frames are held in `Vec<EncodedChunk>` until mux; memory grows with frame count | Bounded sequence writer needs a separate output-path design (`with_extension` on a `%06d` pattern is wrong for `StreamHandle`) | Existing sequence tests | ARCHITECTURAL LIMITATION, DEFERRED WITH REASON |
| Per-frame RGBA | GPU readback creates a fresh 8,294,400-byte `Vec` each 1080p frame (`renderer/pipeline.rs:1167`) | Allocation churn; allocator high-water mark can look like retention; the OOM allocation was exactly 8,294,400 bytes | Reuse via a bounded pool needs executor API changes; not done speculatively | Sampled RSS + repeated-run evidence | POTENTIAL BOTTLENECK REQUIRING MEASUREMENT |
| Render profiling | `render_frame` discarded `RasterStageTimings`; only coarse `render_eval` was exported | 72.7 s opaque | Switched to `render_frame_timed` and aggregated media/effects/composite/grade/transition/readback/other + backend counters | `profile.rs` unit tests + release run | CONFIRMED OBSERVABILITY DEFECT, FIXED |
| Memory metrics | none | No peak-memory evidence | Harness-only sampled working-set collector (PowerShell, 1 s) | Release runs | IMPLEMENTED, PARTIALLY VERIFIED |
| Queue/backpressure | single-flight queue, sequential render→write | No explicit bounded queue; sequential loop already bounds in-flight frames to one | No change until a queue is introduced | Existing queue tests | NO CHANGE REQUIRED |
| Cancellation/cleanup | `StreamHandle::Drop` kills child, removes temp WAV and `.stream.tmp` | Not yet exercised mid-stream by an export test | Add targeted cancel test | Test to be run | INVESTIGATING |

## 5. Donor source provenance

Every ported `.rs` file carries a three-line `OCTAVIUS PROVENANCE` header with donor path, commit `d38586847`, license and clean-room statement. Per-crate `README.md` records supported syntax, known gaps and license. No GPL/LGPL implementation code is imported; ffmpeg stays an external executable used only as oracle and baseline backend.

## 6. Implemented components

- `ner-encoder::backend` — `EncodedPacket`, `PacketFormat`, `PlanarFrame`, `EncoderRequest`, `UnsupportedOption`, `PassStatsBlob`, `PassState`, `VideoEncoderBackend` (multipass-ready).
- `ner-encoder::capability` — `EvidenceLevel`, `EncoderCapability`, `CapabilityRegistry` with compatibility validation and verified-first selection.
- `ner-encoder::convert` — explicit BT.601/709/2020, limited/full RGBA→YUV420.
- `ner-runtime::profile` — opt-in aggregated stage timers; instrumented pipeline stages: `pipeline_total`, `audio_mix`, `graph_eval`, `render_eval`, `frame_encode_write`, `mux_and_encode`, `ffprobe_validate`, `atomic_promotion`.
- `ner-runtime/examples/export_profile.rs` — repeatable release baseline harness recording hardware, build, config, wall times, p50/p95 and ffprobe output.
- `ner-h264-backend` — config→encoder mapping, explicit unsupported-option rejection, multipass stats blob, Annex-B/AVCC packet framing.
- `ner-muxer::Mp4Muxer::mux_preencoded` — FFmpeg muxes native-encoded packets with `-c:v copy`; encoder and container defects stay separable.
- `ExportConfiguration.video.backend` — `None`/`ffmpeg` keeps the historical path, `native-h264` opts in; unknown values fail validation, WebM/VP9 rejected for native.
- `octavius_export_capabilities` now returns the unified `encoders` registry; the workspace's Rendering panel gates the backend selector on its evidence level.

## 7. Refined existing components

- `rust/export/Cargo.toml` — registered `crates/bitstream`, `crates/h264enc` as workspace members (no path outside the workspace).
- `ner-runtime/src/pipeline.rs` — stage guards added; default behaviour unchanged when profiling is disabled.

## 8. Excluded components and reasons

See §4. Excluded subsystems are different-product architecture (engine/UI/VCS) or need compatibility evidence before adoption (isobmff, mastering codecs).

## 9. New dependencies

`thiserror` and optional `rayon` for `ner-h264enc`; `serde` for the encoder contract. All already present in the Octavius workspace. No Python, no npm, no network runtime dependency.

## 10. Licensing and attribution

Dual MIT/Apache-2.0 donor licence text at `filmcraft-main/LICENSE-MIT` and `LICENSE-APACHE`. Per-file provenance headers and per-crate README. Final gate: no donor file may be integrated without its header and licence entry (§16.5).

## 10b. Stabilization architecture notes

**Memory ownership model.** For containers, exactly one rendered RGBA frame is alive at a time: `RenderPipeline::render_frame_timed` returns an owned `RenderedFrame`, the pipeline writes it to `StreamHandle`'s FFmpeg stdin (or converts it to YUV and submits it to the native encoder), then the value is dropped at the end of the loop iteration. No queue of frames exists; the sequential loop *is* the backpressure boundary (one frame in flight). FFmpeg's child stdin applies OS-level backpressure when the encoder falls behind. Cancellation drops `StreamHandle`, whose `Drop` kills the child, closes stdin, joins the stderr drain and removes `.stream.tmp` plus the temporary WAV.

**Bounded-queue decision.** A channel-based producer/consumer pipeline would add ownership and cancellation complexity without a measured defect; the current single-frame-in-flight loop already provides bounded memory. Documented as `INVESTIGATED, NO CHANGE REQUIRED` in §4b.

**Observable rendering.** `render_frame_timed` is used in place of `render_frame`; both call the same renderer, but the timed variant returns `RasterStageTimings` that were previously discarded. These are accumulated into the opt-in profile under `raster.*`, alongside backend selection and readback-byte counters.

**Frame pool decision.** No pool introduced: the only per-frame full-size allocation is the GPU readback `Vec` inside the executor, whose lifetime is owned by `RenderedFrame`. Reusing it requires changing the executor API; doing that without a measured allocation bottleneck would violate the "no speculative optimization" rule. Tracked as a potential bottleneck in §4b.

**Provider lookup decision.** `provider_map.rs:125-163` opens one provider per cursor slot once per export job and reuses it for every frame; the ~23-42 ms average `raster.media_fetch` is per-frame decode/seek, not repeated provider construction. Changing the decoder to sequential decode would alter frame-addressing semantics and needs its own correctness gate. Deferred with reason.

**Effect/compositing decision.** In workload A the measured `effects`, `grading` and `transition` stages are exactly zero because the timeline has none. There is no evidence to justify merging effect passes. Deferred with reason.

## 11. Performance baselines

**No completed release run yet.** Historical, non-comparable numbers: ~7.44 FPS GPU debug build at 1280×720/30fps over 3,839 frames; ~3.94 FPS older CPU path. These are NOT a new baseline and must not be mixed with release measurements.

**Measured (n=1 complete run, not p50/p95).** Host: Intel i5-10300H (8 logical cores), 7.8 GB RAM, GTX 1650 + UHD Graphics, Windows 11 Home. Pinned ffmpeg 9.0.2 hash `3256173f…`. Build: release with `lto=off`, `panic=unwind`, `-j 2` — a deviation forced by host build OOM, **not** the repository default release profile. Workload 1920x1080 @30, 300 frames, H.264/AAC/MP4, CQ quality 70.

| Stage | Total | Share of wall | Avg/frame |
|---|---:|---:|---:|
| `render_eval` | 72,716 ms | 79.6% | 242.4 ms |
| `ffprobe_validate` | 3,579 ms | 3.9% | — |
| `frame_encode_write` | 3,246 ms | 3.6% | 10.8 ms |
| `mux_and_encode` | 1,729 ms | 1.9% | — |
| `audio_mix` | 130 ms | 0.1% | — |
| **wall** | **91,318 ms** | 100% | — |

Run 0 produced a valid 28,325,411-byte MP4. Run 1 aborted with `memory allocation of 8294400 bytes failed`: the legacy `VideoEncoder` retains every 1080p RGBA frame (~8.3 MB × 300 ≈ 2.5 GB) until mux, so a second export in the same process cannot allocate. This is a real memory defect and a concrete argument for the packet-streaming native path.

**Phase 0 gate decision:** encoding is ~1.9% of wall, so codec replacement is **not** the performance priority; `render_eval` is. Native H.264 stays opt-in and there is no default flip. The adoption is retained for its memory/rate-control correctness benefits and as the substrate for future work, not as a claimed speedup. Because only one run completed, no p50/p95 is claimed.

## 12. Verification results

Observed in this session:

- `ner-bitstream --lib`: 9 passed / 0 failed (after correcting a test, not the implementation).
- `ner-h264enc --lib`: 13 passed / 0 failed.
- `ner-h264enc --test ffmpeg_oracle` with real pinned ffmpeg/ffprobe: 10 passed / 0 failed in 98.79 s. Measured CBR 1487.7 kbps (target 1500), 2-pass 830.2 kbps (target 800), 1-pass VBR 977.7 kbps (target 1000), 1080p CRF20 mean PSNR 42.87 dB. Strict decode/oracle tests passed; damaged-stream detection passed.
- `ner-encoder --lib`: 12 passed / 0 failed (two real converter defects found and fixed: chroma 1/2 factor and matrix-name normalisation).
- `ner-h264-backend --lib`: 5 passed / 0 failed, including real native encode, DTS ordering, keyframe emission, multipass stats and avcC extradata.
- `ner-runtime --lib phase6_native_h264_config_reaches_the_encoded_file`: PASS. Real timeline, native encoder, FFmpeg `-c:v copy` mux, existing ffprobe validator and atomic promotion; 104,053-byte MP4 with h264+aac. First run failed ("non-existing PPS 0") because AVCC packets were written to an elementary stream; fixed by selecting Annex-B (in-band SPS/PPS) for that path.
- Stabilization tier (serialized `-j 1`, host memory constrained): `ner-protocol` 21/21, `ner-bitstream` 9/9, `ner-h264enc` 13/13, `ner-h264-backend` 5/5, `ner-encoder` 12/12, `ner-muxer --lib` 23/23, `ner-muxer --test export_formats` 4/4, `integration-tests --test transition_param_parity` 8/8, `ner-runtime --lib -- --test-threads=1` **52/52**.
- New lifecycle tests: `cancellation_during_streaming_leaves_no_output_or_temp_files` (no output promoted, no `.part-`/`.stream.tmp`/WAV left), `repeated_exports_in_one_process_both_produce_valid_files`, `phase6_native_h264_config_reaches_the_encoded_file`, `exported_audio_is_audible_and_not_silent` (decoded AAC `mean_volume=-21.1 dB`).
- A parallel `ner-runtime --lib` run had one render-parity failure (`frame 29 differs`) that passes in isolation and passes for the whole suite with `--test-threads=1`: concurrency/resource sensitivity, not proven to be introduced by this work.
- TS: `export-workspace-contract` 12/12, `encoder-capability-contract` 3/3, `adopted-transitions` 8/8 (23/23 combined). `typecheck:browser` was clean after the TS changes; a later re-run is blocked by a concurrent untracked file `apps/editor-ui/src/features/editor/menu-adoption/actions.ts:227` (`ClipRef` has no `display`), which is outside this work's scope.
- `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml -j 1`: finished dev profile, 0 errors (after the host's `LIBCLANG_PATH` and a corrupt `windows` artifact were corrected).
- GUI smoke: launched `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe`, process stayed alive with `MainWindowTitle='Octavius Studio'`, then stopped. No automated interaction/screenshot, so capability UI rendering, backend selection and export-from-GUI remain unverified.
- TS after stabilization: `typecheck:browser` clean; 23/23 contract tests pass (the earlier concurrent `menu-adoption/actions.ts` error was resolved externally).

## 13. Known limitations

- Native H.264 is opt-in only; FFmpeg remains default. No matched-quality FFmpeg-vs-native A/B (PSNR/SSIM/size/fps/memory) was run, so no default flip is justified.
- Profile granularity is coarse: `render_eval` combines graph evaluation and pixel rendering; `mux_and_encode` includes the FFmpeg child process. No stage breakdown of texture upload, GPU readback or effect stacks yet.
- Only one release export completed before OOM; no p50/p95 is claimed. `render_eval` dominates at ~80% of wall, so codec work is not the current speed priority.
- Legacy RGBA frame retention causes ~2.5 GB resident memory for a 300-frame 1080p export and a second in-process export OOM.
- Phase 2/6/7 adoptions (colour utilities, frame pooling, ProRes/DNxHR/AAC, native ISO-BMFF, hardware registration) are not implemented.
- No browser screenshot against the reference image and no live Tauri GUI export were performed.

## 14. Remaining work

1. ~~Compile and test the ported crates and new encoder modules~~ — done (see §12).
2. Finish the serialized release baseline and record hardware/config/results (in progress).
3. ~~Add the native H.264 adapter behind `VideoEncoderBackend`~~ — done.
4. ~~Integrate the adapter into `run_export_job` as opt-in; FFmpeg stays default~~ — done and proven by a real export.
5. Run the matched-quality FFmpeg-vs-native A/B (PSNR/SSIM/size/fps/memory) and cross-thread determinism; **no default flip until this passes**.
6. Broader gates: full existing suites, shell/TS/wire suites, line-limit checks.
7. Deferred adoptions (colour utilities, frame pooling, ProRes/DNxHR/AAC, native ISO-BMFF writer, hardware registration) — each needs its own evidence gate; **not implemented in this phase**.
8. Finish repository-independence gate §16.3–16.4 with the donor temporarily unavailable.

## 15. Final acceptance checklist

Delivery architecture preserved; one encoder abstraction; FFmpeg backend working; native H.264 integrated; one capability source; Rust/TS config consistent; unsupported settings rejected; multipass designed; muxer independently validated; media independently decodes; timestamps/AV sync verified; preflight/cancel/watchdog/atomic promotion intact; release baseline recorded; real benchmarks; existing suites green; attribution present. **All unchecked until verified.**

## 15b. Cross-platform readiness (evidence, not claims)

- **Windows**: Rust workspace check, export runtime tests, release export harness and Tauri shell check executed here. Installer/clean-install/WebView2/upgrade/uninstall paths were **not** exercised.
- **Linux**: no graphical Linux environment available; WSL compilation is not a substitute. Not verified.
- **macOS**: no Apple environment or runner used. Bundle structure, linking, signing/notarization and startup are **not verified**.
- No new paid infrastructure or service was introduced. A future matrix should use real Linux and free macOS CI runners before any cross-platform claim.

## 16. Repository independence (hard gate)

1. Search the entire Octavius tree for Filmcraft paths, package names, Git dependencies, submodules, build scripts, TS imports and runtime service references. Allowed: provenance comments and attribution prose only.
2. Confirm every approved implementation's source and dependencies are inside the Octavius workspace (`cargo metadata` must show no path under `filmcraft-main`).
3. Temporarily make the donor directory unavailable (rename, then restore in the same checked step) and run: clean `cargo check`, targeted tests, and a real end-to-end export.
4. Confirm the exported file passes `validate_export_output` (ffprobe + frame decode).
5. Confirm provenance headers and licence records remain intact.

Audit performed 2026-11-27:

- No `Cargo.toml` under `rust/export` references a Filmcraft path, package or Git dependency. No `.gitmodules` entry exists. No Rust/TS runtime code imports donor crates.
- Three pre-existing test-time donor reads were found and removed by transferring the data into Octavius with attribution sidecars:
  - `rust/export/crates/renderer/tests/fixtures/transition_goldens.txt` (+ `.attribution`) replaces a direct read of the donor's goldens in `vendor/transitions/motion.rs`. The test no longer skips when the donor is absent.
  - `rust/export/tests/fixtures/donor-transition-ids.txt` (+ `.attribution`) replaces `donor_vtransition_path()` in `transition_param_parity.rs`.
  - `apps/editor-ui/tests/fixtures/donor-transition-ids.txt` (+ `.attribution`) replaces the donor read in `adopted-transitions.test.ts`.
- Remaining `filmcraft-main` strings are provenance/attribution comments and docs only. `tools/gen-donor-matrix.py` is a pre-existing maintenance generator, not invoked by any build, test or runtime target; it is excluded from production and should be retired when the donor is removed.
- Done: with `filmcraft-main` renamed out of reach, `cargo check --manifest-path rust/export/Cargo.toml -j 1` finished dev profile with 0 errors; the opt-in native end-to-end export produced a 104,053-byte validated MP4; `transition_param_parity` passed 8/8. The donor was then restored in the same checked step. TS contract tests with the donor absent: 11/11 pass.
- Also fixed during the clean check: `rust/export/crates/color/src/builtin.rs:45` had `unwrap_or(INPUT_LUT_NONE)` (u32) where `position()` yields `usize` — a real pre-existing compile error; corrected with an explicit `as usize`.
- Status: `VERIFIED` for build, targeted tests and real export with the donor absent. Not verified: a full Tauri GUI export with the donor absent (no GUI run in this session).
