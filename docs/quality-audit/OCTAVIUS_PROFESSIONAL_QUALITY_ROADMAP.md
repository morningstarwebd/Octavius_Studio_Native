# OCTAVIUS PROFESSIONAL QUALITY ROADMAP

Prioritized engineering roadmap for raising every subsystem to a professional standard. Items are ordered by quality impact, severity, breadth, architectural importance, cost, and regression risk.

**Rules:** no implementation begins before this investigation and roadmap are reviewed. Every item must be accepted against its acceptance criteria with before/after measurements from `OCTAVIUS_QUALITY_TEST_MATRIX.md`. No item may regress preview performance, playback stability, or export correctness.

---

# PRIORITY 0 — CRITICAL QUALITY DEFECTS

## R-P0-01 · Restore dropped text features in the default Skia painter

1. **Subsystem:** Typography / text rendering.
2. **Existing implementation:** `skia_paint.rs` paints words with Skia TextBlob; `render_text` selects Skia by default in production (`pipeline.rs:106-127`). The legacy `word_run.rs` painter implements letter/word spacing, synthetic bold/italic, skew, per-word blur, and container/dynamic transforms; the Skia path does not.
3. **Identified limitation:** with the production backend, those authored properties are silently ignored (`T-05`).
4. **Root cause:** incremental port; only a subset of the legacy property set was migrated before Skia became default.
5. **Recommended solution:** implement each property in the Skia painter (spacing folded into glyph advances; faux-bold via stroke/stamp; italic via shear; blur via existing blurred-blob helper; container transform applied to the word matrix), or explicitly route those words to the legacy painter until implemented, with a logged reason. Do not silently drop.
6. **Alternatives considered:** revert default to legacy (rejected: loses correct Devanagari), or keep Skia and accept loss (rejected: silent).
7. **Expected quality improvement:** removes a class of wrong output for common text animation and styling.
8. **Performance impact:** neutral to slightly negative for blur words (already rasterized per layer).
9. **Memory impact:** neutral.
10. **Complexity:** medium.
11. **Dependencies:** none.
12. **Risks:** pixel-parity regressions in shaped text; mitigate with golden images.
13. **Testing:** fixtures for spacing, faux-bold/italic, skew, blur, container animation under `NER_TEXT_BACKEND=skia`.
14. **Acceptance:** every property rendered by legacy is either rendered equivalently by Skia or explicitly routed with a logged reason; golden images pass.

## R-P0-02 · Fix the variable-font typeface cache key

1. **Subsystem:** Typography.
2. **Existing implementation:** `typeface_for` caches by `bytes.as_ptr()` only (`skia_paint.rs:50-56`), applying variation only on a cache miss (`:69-76`).
3. **Identified limitation:** the first weight loaded for a font file is reused for all later weights (`T-02`).
4. **Root cause:** cache key omits variation coordinates.
5. **Recommended solution:** key by `(font pointer, weight, style, variation axes)`.
6. **Alternatives:** no cache for variable fonts (simpler, slower).
7. **Expected quality:** correct variable weights everywhere.
8. **Performance:** negligible.
9. **Memory:** small increase in cached faces.
10. **Complexity:** low.
11. **Dependencies:** none.
12. **Risks:** low.
13. **Testing:** render Inter 400/500/600/700 from one variable file and compare against static references.
14. **Acceptance:** weight sweep produces distinct, correct glyph shapes.

## R-P0-03 · Make the test suite exercise the production text backend

1. **Subsystem:** Typography / verification.
2. **Existing implementation:** `NER_TEXT_BACKEND` defaults to legacy under `cfg(test)` (`pipeline.rs:113`).
3. **Identified limitation:** the main text suite never tests the shipping painter (`T-06`).
4. **Root cause:** test-only default chosen for legacy parity.
5. **Recommended solution:** make tests parameterized over both backends (or run the suite twice in CI with `NER_TEXT_BACKEND=skia`), keeping legacy tests for parity.
6. **Alternatives:** delete legacy (rejected: rollback path is required).
7. **Expected quality:** defects in the default path become detectable.
8. **Performance:** test time roughly doubles for text tests.
9. **Memory:** none.
10. **Complexity:** low-medium.
11. **Dependencies:** CI (R-P1-05).
12. **Risks:** exposes a backlog of failures — that is the point.
13. **Testing:** both backends in CI.
14. **Acceptance:** the Skia suite runs and passes (or has an explicit, tracked skip list) in CI.

## R-P0-04 · Make combine-branch operations stale-safe and non-defaulting

1. **Subsystem:** Version control / editor history UI.
2. **Existing implementation:** `combine_branches` supports `expected_head_commit_id` and fails closed on a stale head (`octavius-vcs/src/operations/combine.rs:35-70`); the dialog sends only the target head and resolutions (`combine-dialog.tsx:101-132`), and initializes all conflicts to `"ours"` (`:125-130,222`).
3. **Identified limitation:** a reviewed combine can apply to a moved HEAD, and conflicting edits can be discarded by default (`PJ-05`).
4. **Root cause:** UI does not pass the expected head; conflict resolution defaults to one side.
5. **Recommended solution:** send `expected_head_commit_id` captured when the conflict list was produced; require an explicit choice per conflict (no default); show both sides' diffs; re-open the dialog on `WouldBlock`.
6. **Alternatives:** keep default but require confirmation listing discarded changes (weaker).
7. **Expected quality:** prevents silent loss of user work.
8. **Performance:** none.
9. **Memory:** none.
10. **Complexity:** low-medium.
11. **Dependencies:** none.
12. **Risks:** more user friction; acceptable for a destructive operation.
13. **Testing:** stale-head integration test; conflict-default test; BQ-12.
14. **Acceptance:** no combine can publish with an unacknowledged conflict resolution or a stale head.

## R-P0-05 · Add a master-bus true-peak limiter to export

1. **Subsystem:** Audio engine / export.
2. **Existing implementation:** mix is pure summation × master volume (0..4), explicitly without soft clip (`audio/src/lib.rs:1722-1734,2559-2560`); limiter exists only as an optional rack effect (`rack/adopted/mastering.rs:97-158`); true peak analysis exists (`analysis/loudness.rs:469-475`).
3. **Identified limitation:** summed audio can exceed 0 dBFS and clip in the AAC encoder; master volume can add +12 dB (`AU-01`, `AU-02`).
4. **Root cause:** no delivery-stage ceiling.
5. **Recommended solution:** insert a lookahead true-peak limiter on the master bus in the export mix (default ceiling -1 dBTP, bypassable), reusing the rack limiter DSP plus 4× oversampled peak detection. Also warn when the pre-limiter peak exceeds 0 dBTP.
6. **Alternatives:** rely on AAC's internal clipping (rejected: uncontrolled), or normalize loudness to a target (add as separate optional stage).
7. **Expected quality:** no clipped exports.
8. **Performance:** negligible.
9. **Memory:** lookahead buffer only.
10. **Complexity:** low-medium.
11. **Dependencies:** none.
12. **Risks:** limiter pumping if attack/release are wrong; default only on request? Use a safe default.
13. **Testing:** BQ-04, impulse and sine bursts, true-peak assertion.
14. **Acceptance:** exported true peak ≤ ceiling for hostile sums; bypass reproduces current behaviour exactly.

## R-P0-06 · Prove GPU-only effects are blocked on CPU-only hosts

1. **Subsystem:** Effects / preflight / export.
2. **Existing implementation:** CPU effect routing has "Unsupported effect … Preflight bug" arms (`renderer/src/timeline/effects.rs:1546`); capability registries exist (`preflight`).
3. **Identified limitation:** if preflight does not block every GPU-only kind, a CPU export could fail mid-render or misrender (`FX-03`).
4. **Root cause:** two effect implementations with different coverage; no enumerated cross-check.
5. **Recommended solution:** generate the GPU-only list from the shader dispatcher and assert it against preflight CPU capabilities in a test; add an explicit "requires GPU" error before the first frame.
6. **Alternatives:** implement all effects on CPU (large, slower).
7. **Expected quality:** predictable export on every machine.
8. **Performance:** none.
9. **Memory:** none.
10. **Complexity:** low-medium.
11. **Dependencies:** none.
12. **Risks:** reveals many missing CPU arms.
13. **Testing:** table-driven test over every registered effect kind on a CPU-only capability registry.
14. **Acceptance:** every GPU-only kind is rejected at preflight with its name; no "Preflight bug" arm is reachable in a passed export.

---

# PRIORITY 1 — PROFESSIONAL-GRADE FOUNDATIONS

## R-P1-01 · Float render intermediates (GPU and CPU)

1. **Subsystem:** GPU effects, compositing, transitions, colour, export.
2. **Existing implementation:** all intermediate targets `Rgba8UnormSrgb` (`gpu/src/executor/passes.rs:69,317,433`); CPU canvas `Vec<u8>` (`renderer/src/types.rs:8`).
3. **Identified limitation:** 8-bit quantization between every pass; alpha and highlights clipped; HDR impossible (`FX-01`, `FX-02`, `CP-03`).
4. **Root cause:** frame contract is 8-bit RGBA.
5. **Recommended solution:** make the executor's intermediate format `Rgba16Float` in linear space with a final explicit encode to the delivery format; define a linear f32 CPU frame type for compositing and convert once at output. Measure GPU support through the existing capability probe.
6. **Alternatives considered:** keep 8-bit and improve individual shaders (rejected: cannot fix quantization), 10-bit integer (better but still clamps and is not linear-precision equivalent).
7. **Expected quality:** removes banding and clipping across effects, blends, transitions, grading.
8. **Performance impact:** more bandwidth; measure on integrated and discrete GPUs.
9. **Memory impact:** ~2× intermediate textures (half float); the pool is byte-accounted.
10. **Complexity:** high.
11. **Dependencies:** none, but it unblocks R-P1-02 and R-P1-03.
12. **Risks:** backend/driver format support; shader precision assumptions; readback conversion.
13. **Testing:** BQ-01, BQ-02, golden frames, PSNR against reference, format-capability matrix.
14. **Acceptance:** gradient test shows no banding; ΔE ≤ 1 between steps; export output unchanged or better at 8-bit delivery; GPU fallback still works.

## R-P1-02 · Make grading linear-light and colour-metadata driven

1. **Subsystem:** Colour management / grading.
2. **Existing implementation:** `apply_global_grading` operates on u8 sRGB with per-stage clamps (`grading.rs:29+`); `ner-color` provides proper transforms but is not used for the primary grade (`pipeline.rs:348`); no source primaries/transfer reach the renderer (`V-04`).
3. **Identified limitation:** mathematically incorrect grading and no HDR handling (`CO-01..04`).
4. **Root cause:** display-referred ported math; missing metadata plumbing.
5. **Recommended solution:** decode source to working linear with its actual `ColorInfo` (primaries/transfer/matrix/range), run all grade controls in linear (or document which are log/display-referred by design and implement them in the correct space), tone-map HDR to SDR with BT.2390 at the output, encode once.
6. **Alternatives:** keep current math and add a LUT (rejected: hides the error); adopt OCIO now (deferred, needs float pipeline).
7. **Expected quality:** accurate exposure/white balance/contrast; HDR media no longer mishandled.
8. **Performance:** transforms are cheap LUTs; slightly more per-pixel work.
9. **Memory:** decode LUTs.
10. **Complexity:** high.
11. **Dependencies:** R-P1-01 (float intermediates) recommended.
12. **Risks:** changes existing look of saved grades; need a compatibility decision (preserve old math as a legacy mode if projects depend on it).
13. **Testing:** BQ-02, ΔE on reference patches, HDR/SDR fixtures, identity grade must be bit-exact.
14. **Acceptance:** identity preserves input; known patch values match a reference transform; HDR PQ source maps correctly to SDR.

## R-P1-03 · Font fallback chain and script itemisation

1. **Subsystem:** Typography.
2. **Existing implementation:** one face shapes an entire word (`skia_paint.rs:96-112,403`); bundled fonts are Latin-only (`bundled_fonts.rs:60-66`).
3. **Identified limitation:** missing glyphs render as `.notdef` unless the exact family was loaded (`T-04`).
4. **Root cause:** no itemisation or fallback.
5. **Recommended solution:** split each word into script runs using Unicode script data, select a font per run from the resolved family plus a bundled fallback set (Noto Sans Devanagari etc.), shape each run, and concatenate advances. Keep deterministic ordering.
6. **Alternatives:** require users to load every font (rejected: unacceptable UX).
7. **Expected quality:** Hindi/Devanagari and mixed scripts render correctly out of the box.
8. **Performance:** negligible (few runs per word).
9. **Memory:** bundled fallback fonts (a few MB).
10. **Complexity:** medium.
11. **Dependencies:** R-P0-02, R-P0-01.
12. **Risks:** fallback font size mismatch; mitigate with per-run metrics.
13. **Testing:** mixed-script golden images; Devanagari conjuncts; CJK fallback.
14. **Acceptance:** "Hello क्षत्रिय" renders all glyphs correctly with only Inter loaded.

## R-P1-04 · Unify text layout and paint advance models

1. **Subsystem:** Typography.
2. **Existing implementation:** layout measures per-char ab_glyph advances (`font_store.rs:390-392`); paint uses shaped advances (`skia_paint.rs:428-432`).
3. **Identified limitation:** boxes, padding, centring and neighbours disagree with glyphs (`T-01`).
4. **Root cause:** measurement never migrated.
5. **Recommended solution:** make `measure_styled` use the same shaping path (a shared `shape_run` helper) as painting; cache shaped runs per word.
6. **Alternatives:** paint with legacy advances (rejected: loses kerning/ligatures).
7. **Expected quality:** correct centring, backgrounds, wrapping, and caption line breaks.
8. **Performance:** shaping already happens twice per word; unify to one.
9. **Memory:** run cache.
10. **Complexity:** medium.
11. **Dependencies:** R-P0-01.
12. **Risks:** layout changes shift existing projects; golden comparison.
13. **Testing:** word box vs glyph bbox assertions; long-line caption wrapping.
14. **Acceptance:** measured advance equals painted advance within 0.01 px for Latin, Devanagari, and mixed text.

## R-P1-05 · Gate quality in CI

1. **Subsystem:** Delivery / maintainability.
2. **Existing implementation:** two workflows only (`.github/workflows/`); no Rust/TS test, build, or lint job.
3. **Identified limitation:** the large test suites are not enforced.
4. **Root cause:** CI was built for two specific gates.
5. **Recommended solution:** add workflows for `cargo test` (engine, export, tauri), `pnpm test`/`typecheck`, and `cargo clippy`/`biome`; cache dependencies; run the canonical parity suite. Keep the existing gates.
6. **Alternatives:** local-only pre-commit (weaker).
7. **Expected quality:** regressions caught before merge.
8. **Performance:** CI time; parallelize by workspace.
9. **Memory:** CI runners.
10. **Complexity:** medium.
11. **Dependencies:** none.
12. **Risks:** flaky tests must be fixed, not muted.
13. **Testing:** the CI itself must fail on a deliberately broken commit.
14. **Acceptance:** a PR that breaks a Rust or TS test cannot merge.

## R-P1-06 · Export decoding pilot (GStreamer vs FFmpeg CLI)

1. **Subsystem:** Decoding / export.
2. **Existing implementation:** preview GStreamer; export FFmpeg CLI per seek (`video_provider.rs:507-550`).
3. **Identified limitation:** process spawns on the render path (`V-01`, `V-02`).
4. **Root cause:** export never migrated to the streaming decoder.
5. **Recommended solution:** spike a GStreamer-backed `FrameProvider` for export behind a flag, using the existing windowed design; compare identical output frames (PSNR must be infinite) and wall time on a 100-frame multi-clip timeline.
6. **Alternatives:** ffmpeg-next (rejected: second FFmpeg integration, licensing).
7. **Expected quality:** identical output, much lower latency.
8. **Performance:** expected large win; measure.
9. **Memory:** bounded by 2 windows × 2 buffers.
10. **Complexity:** high.
11. **Dependencies:** GStreamer already bundled.
12. **Risks:** determinism, seek accuracy, plugin variability, per-clip cursors.
13. **Testing:** frame-identity test across 100 frames and random seeks; VFR; transitions.
14. **Acceptance:** bit-identical frames (or PSNR ≥ 60) and ≥ 2× throughput improvement, otherwise reject.

## R-P1-07 · Caption accuracy measurement harness

1. **Subsystem:** Captions.
2. **Existing implementation:** WER/CER tests are `#[ignore]`d with reference-only fixtures (`eval_real_audio.rs:61-67,167-169`).
3. **Identified limitation:** no known transcription or boundary accuracy (`CA-01`).
4. **Root cause:** no speech fixtures/checkpoints in the repo.
5. **Recommended solution:** curate 10-minute English, Hindi, and Hinglish clips with human transcripts; enable the harness; report WER, CER, word-boundary MAE, and alignment-method distribution.
6. **Alternatives:** synthetic TTS fixtures (weaker, but useful as a smoke test).
7. **Expected quality:** turns assumptions into numbers and directs the next fix (model vs alignment vs layout).
8. **Performance:** offline test only.
9. **Memory:** fixtures.
10. **Complexity:** low-medium.
11. **Dependencies:** model checkpoint availability.
12. **Risks:** licensing of test audio; use own recordings or permissive datasets.
13. **Testing:** the harness itself.
14. **Acceptance:** a published baseline table for all three languages; regression thresholds in CI.

## R-P1-08 · Preview/export audio-engine parity

1. **Subsystem:** Audio.
2. **Existing implementation:** live `AudioSession` streaming graph vs offline `AudioMixer` windowed render.
3. **Identified limitation:** the same project may sound different in preview and export (`AU-03`).
4. **Root cause:** two integration layers over one DSP crate.
5. **Recommended solution:** define a shared plan (clip voices, gains, automation, effects) consumed by both; render a fixed project through both and null-test the outputs.
6. **Alternatives:** use the offline mix for preview (latency unacceptable); use the session for export (determinism risk).
7. **Expected quality:** trustworthy preview.
8. **Performance:** neutral.
9. **Memory:** neutral.
10. **Complexity:** high.
11. **Dependencies:** R-P0-05.
12. **Risks:** timing/block-size differences change DSP state.
13. **Testing:** null test with tolerance; A/B across effects and automation.
14. **Acceptance:** preview and export differ by less than -60 dBFS residual on a fixed project.

## R-P1-09 · Delivery loudness and metering gate

1. **Subsystem:** Audio.
2. **Existing implementation:** BS.1770 analysis exists (`loudness.rs`) but the pipeline never calls it.
3. **Identified limitation:** no loudness target, no over-target warning, no true-peak report (`AU-06`).
4. **Root cause:** analysis library not wired to export.
5. **Recommended solution:** after mixing, measure integrated LUFS, LRA, and true peak; report in the export summary; optionally normalize to a target (e.g. -14/-16/-23 LUFS presets) with a peak ceiling.
6. **Alternatives:** leave it to the user (status quo, but invisible).
7. **Expected quality:** delivery-ready audio.
8. **Performance:** one analysis pass.
9. **Memory:** streaming.
10. **Complexity:** low.
11. **Dependencies:** R-P0-05.
12. **Risks:** normalization changes user intent; default off with explicit presets.
13. **Testing:** known-loudness fixtures; assert measurement within 0.1 LU.
14. **Acceptance:** every export reports LUFS/true peak; preset normalization lands within ±0.5 LU.

## R-P1-10 · Preview/export visual parity test suite

1. **Subsystem:** Cross-cutting (renderer).
2. **Existing implementation:** preview and export share `ner-evaluation`/`ner-renderer`, but quality scaling, backend routing and presentation differ.
3. **Identified limitation:** no test compares a paused preview frame with the exported frame (`F` class).
4. **Root cause:** preview frames are consumed through a different host path.
5. **Recommended solution:** a harness that renders a frame through the preview context (Full quality, paused) and through the export pipeline, then compares RGBA with tolerance.
6. **Alternatives:** rely on shared code (rejected: the differences are in configuration).
7. **Expected quality:** catches divergence early.
8. **Performance:** test-only.
9. **Memory:** test-only.
10. **Complexity:** medium.
11. **Dependencies:** none.
12. **Risks:** antialiasing/order differences cause false positives; define tolerance.
13. **Testing:** BQ-06 across text, effects, transitions, masks.
14. **Acceptance:** PSNR ≥ 40 dB or max channel delta ≤ 1 on all fixture frames.

---

# PRIORITY 2 — ADVANCED PROCESSING CAPABILITIES

## R-P2-01 · Proxy generation and switching

1. **Subsystem:** Media assets / playback.
2. **Existing implementation:** none (no proxy module or command).
3. **Identified limitation:** 4K/8K editing performance (`AS-04`).
4. **Root cause:** capability never built.
5. **Recommended solution:** generate intra-frame proxies on import (H.264 all-intra or ProRes Proxy), store content-addressed, switch in preview/playback by policy, and force originals in export unless explicitly requested.
6. **Alternatives:** rely on hardware decode (helps but not enough for scrub).
7. **Expected quality:** professional offline-editing workflow.
8. **Performance:** large playback/scrub improvement.
9. **Memory/disk:** proxy storage, configurable.
10. **Complexity:** medium-high.
11. **Dependencies:** asset store, preview cache.
12. **Risks:** wrong media used in export (must be impossible by construction); stale proxies (content hash invariance).
13. **Testing:** proxy/original visual equivalence at cut points; export always uses originals.
14. **Acceptance:** 4K project plays at full rate with proxies, export output identical to non-proxy run.

## R-P2-02 · Larger/higher-quality mask model mode

1. **Subsystem:** Masking.
2. **Existing implementation:** SAM 2.1 Tiny Video, five ONNX graphs (`sam2_engine.rs`).
3. **Identified limitation:** boundary quality on fine detail is unmeasured and model capacity is minimal (`MK-03`, `MK-04`).
4. **Root cause:** smallest checkpoint chosen for latency.
5. **Recommended solution:** measure IoU on a labelled sequence; if below professional threshold, expose a "High Quality" mode using a larger SAM 2.1 checkpoint through the same interface, plus a matting refinement pass.
6. **Alternatives:** replace with Cutie (rejected: PyTorch/Python), EfficientSAM (image-only, loses temporal memory).
7. **Expected quality:** better edges and fewer flickers.
8. **Performance:** slower inference, user-selectable.
9. **Memory:** larger model.
10. **Complexity:** medium.
11. **Dependencies:** checkpoint download/management.
12. **Risks:** DirectML memory; fallback to CPU.
13. **Testing:** BQ-09.
14. **Acceptance:** IoU improvement measured, no temporal regression.

## R-P2-03 · Hardware-accelerated encoding with a quality gate

1. **Subsystem:** Export.
2. **Existing implementation:** capability registry probes NVENC/QSV/AMF (`capabilities.rs:181-293`); software libx264 is the contract.
3. **Identified limitation:** export speed (`EX-07`).
4. **Root cause:** no measured policy for hardware encoders.
5. **Recommended solution:** expose hardware encoders as an option only when a VMAF/SSIM comparison against libx264 at the same bitrate is within tolerance; keep software as default.
6. **Alternatives:** always hardware (rejected: quality unknown), never (status quo).
7. **Expected quality:** same or better, much faster.
8. **Performance:** large win.
9. **Memory:** VRAM.
10. **Complexity:** medium.
11. **Dependencies:** VMAF tooling.
12. **Risks:** driver differences, parameter incompatibility (`profiles.rs:593` warns).
13. **Testing:** encode the same source on both and compare.
14. **Acceptance:** SSIM delta ≤ 0.005 or VMAF delta ≤ 1 at equal bitrate; otherwise hidden.

## R-P2-04 · Uniform 10-bit/HDR media path

1. **Subsystem:** Decoding / colour / export.
2. **Existing implementation:** RGBA8 everywhere; 10-bit output profiles declared but fed by 8-bit.
3. **Identified limitation:** HDR and 10-bit source quality lost at decode (`V-03`, `EX-06`).
4. **Root cause:** frame representation.
5. **Recommended solution:** after R-P1-01, negotiate P010/10-bit decode (GStreamer caps and FFmpeg `-pix_fmt`), carry 16-bit/channel frames, and write 10-bit output with correct colour metadata.
6. **Alternatives:** keep SDR 8-bit (acceptable for a v1 delivery, not professional HDR).
7. **Expected quality:** HDR/10-bit capable.
8. **Performance:** more bandwidth.
9. **Memory:** 2×.
10. **Complexity:** high.
11. **Dependencies:** R-P1-01, R-P1-02.
12. **Risks:** codec/profile support, display preview SDR mapping.
13. **Testing:** HDR fixture round trip, ΔE and banding.
14. **Acceptance:** PQ source displays correctly in SDR preview and exports 10-bit with correct metadata.

## R-P2-05 · Forced-alignment caption timing

1. **Subsystem:** Captions.
2. **Existing implementation:** string-evidence matching over Whisper token times, interpolation for unmatched words (`alignment/evidence.rs:163-232`).
3. **Identified limitation:** synthetic sentence windows and interpolated words (`CA-02`).
4. **Root cause:** no acoustic aligner.
5. **Recommended solution:** only after R-P1-07 measurement, evaluate an offline ONNX CTC aligner through the existing ORT stack.
6. **Alternatives:** Whisper cross-attention alignment (experimental), DTW on mel (cheaper).
7. **Expected quality:** accurate word boundaries for every word.
8. **Performance:** one extra pass.
9. **Memory:** small model.
10. **Complexity:** medium-high.
11. **Dependencies:** R-P1-07.
12. **Risks:** model licensing, language coverage.
13. **Testing:** boundary MAE before/after.
14. **Acceptance:** ≥ 30 % boundary-error reduction, no WER change.

## R-P2-06 · OCIO-style configurable colour management

1. **Subsystem:** Colour.
2. **Existing implementation:** fixed `ColorSpace` enum + good transform math.
3. **Identified limitation:** no ACES/camera configs (`CO-05`).
4. **Root cause:** bespoke enum model.
5. **Recommended solution:** after float + linear grade, add a config layer (either OCIO or an in-house config file) that maps named spaces to the existing transform primitives.
6. **Alternatives:** full OCIO C++ dependency (deferred).
7. **Expected quality:** professional colour workflows.
8. **Performance:** LUT-based.
9. **Memory:** config LUTs.
10. **Complexity:** high.
11. **Dependencies:** R-P1-01/R-P1-02.
12. **Risks:** over-engineering before the basics are right.
13. **Testing:** ACES test images with reference transforms.
14. **Acceptance:** a config-defined input/output transform matches reference ΔE.

---

# PRIORITY 3 — REFINEMENT

## R-P3-01 · Decompose oversized modules
- Files > 400 lines: 371 Rust files (>1,000: 70; >3,000: 3), led by `audio_session.rs` (10,289), `audio/src/lib.rs` (3,398), `transitions_registry.rs` (3,394), `gstreamer_provider.rs` (2,709), `runtime/pipeline.rs` (2,063), `engine-core/reducer.ts` (90 KB).
- Solution: extract by responsibility with preserved public interfaces; document grandfathered exceptions.
- Acceptance: no new file over 400 lines; each extraction keeps tests green.

## R-P3-02 · Repository hygiene
- 2.58 GiB pack, 1,634 tracked `verify/` files, ~933 MB packaging artifacts.
- Solution: move large verification artifacts to external storage or Git LFS; keep only reproducible evidence; `.gitignore` packaging outputs.
- Acceptance: repository size reduced without losing tracked evidence needed for audits.

## R-P3-03 · Accessibility conformance pass
- 390 `aria-*`, 78 `role=`, 15 `tabIndex`, 50 `onKeyDown`, 51 dialog-like components.
- Solution: keyboard traps, focus management, names, and contrast on a per-dialog basis (visual styling excluded; semantics and focus are in scope).
- Acceptance: a documented pass over every dialog with a screen reader.

## R-P3-4 · Scalers and sampling quality
- FFmpeg `scale=` default and bilinear GPU sampling.
- Solution: measure aliasing on a zone plate; use Lanczos or a good bicubic for downscale if justified.
- Acceptance: measurable reduction in aliasing with acceptable cost.

## R-P3-05 · OpenTimelineIO interchange
- Only if the current connector loses data in round trip.
- Acceptance: AAF/XML/OTIO round-trip diff report.

## R-P3-06 · Resampler quality comparison
- Run BQ-05; adopt libsoxr only if rubato fails a professional threshold (and accept LGPL implications).

---

# Implementation sequence

| Wave | Items | Rationale |
|---|---|---|
| 0 | R-P0-01, R-P0-02, R-P0-03, R-P0-04, R-P0-05, R-P0-06 | Correctness and data integrity; small, independently shippable |
| 1 | R-P1-05 (CI), R-P1-07 (caption harness), R-P1-10 (parity harness) | Measurement infrastructure before big changes |
| 2 | R-P1-01 (float), R-P1-02 (linear colour), R-P1-04 (layout) | The representation and colour foundation |
| 3 | R-P1-03 (fallback), R-P1-08 (audio parity), R-P1-09 (loudness) | Quality completion |
| 4 | R-P1-06 (export decode pilot) | Throughput with a hard equality gate |
| 5 | R-P2-01 (proxies), R-P2-03 (HW encode), R-P2-02 (mask quality) | Capability expansion |
| 6 | R-P2-04 (10-bit/HDR), R-P2-05 (alignment), R-P2-06 (OCIO) | Advanced processing |
| 7 | R-P3-* | Refinement and delivery |

Each wave must pass its acceptance criteria before the next starts. Any item that fails its measured acceptance target is rejected, not shipped on optimism.
