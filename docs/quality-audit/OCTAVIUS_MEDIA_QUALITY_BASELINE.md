# OCTAVIUS MEDIA QUALITY BASELINE

Current quality and performance baseline derived from the source tree, plus the reproducible methodology needed to measure the rest.

- **Date:** 2026-12-16 · **HEAD:** `838c75a0f`
- **Status of measurements:** this document contains **code-derived baselines only**. No build, benchmark, media fixture, or test suite was executed in this investigation. Every runtime number below is marked `NOT MEASURED` and has a defined procedure.
- Companion documents: `OCTAVIUS_PROFESSIONAL_QUALITY_AUDIT.md`, `OCTAVIUS_QUALITY_TEST_MATRIX.md`.

---

## 1. Code-derived baseline (measured from source, not runtime)

These are facts extracted from code constants and configuration. They are reproducible by reading the cited files.

### 1.1 Frame representation and precision

| Quantity | Current value | Evidence |
|---|---|---|
| Frame pixel type (CPU) | `Vec<u8>` RGBA, 8-bit per channel | `rust/export/crates/renderer/src/types.rs:8` |
| GPU intermediate target format | `Rgba8UnormSrgb` for all effect/composite/transition/transform passes | `rust/export/crates/gpu/src/executor/passes.rs:69,317,433`; `transitions.rs:1760`; `transform.rs:510` |
| GPU matte textures | `R8Unorm`, `R16Float` | `gpu/src/executor/matte_texture.rs:92-93` |
| Decoder output | RGBA 8-bit, system memory (D3D11 path converts to RGBA) | `rust/export/crates/decoder/src/gstreamer_provider.rs:915-978` |
| Preview canvas texture | `rgba8unorm` (presentation), canvas format from `getPreferredCanvasFormat()` | `apps/editor-ui/src/features/editor/player/preview-blit-renderers.ts:183-185,249` |
| Default encoder pixel format (H.264/HEVC delivery) | `yuv420p` (10-bit `yuv420p10le` declared for HEVC/ProRes profiles) | `rust/export/crates/muxer/src/profiles.rs:126-150` |
| Audio sample type | `f32` throughout mixing | `rust/export/crates/audio/src/lib.rs` |

**Derived conclusion:** the entire render pipeline carries 8 bits per channel per intermediate. Declared 10-bit output profiles cannot exceed the 8-bit render source.

### 1.2 Colour

| Quantity | Current value | Evidence |
|---|---|---|
| Colour crate working space | Linear-light, premultiplied RGBA f32, Rec.709 primaries by default | `rust/export/crates/color/src/lib.rs:1-15` |
| Supported matrices | BT.601, BT.709, BT.2020 NCL | `color/src/lib.rs:25-45` |
| Supported transfers | BT.709, sRGB, linear, PQ (ST 2084), HLG | `color/src/lib.rs:48-70` |
| Tone mapping | BT.2390 EETF (Hermite knee in PQ) | `color/src/transform.rs:102-155` |
| Gamut handling | Matrix + ACES-RGC-inspired compression | `transform.rs:155-216` |
| LUT support | 1D/3D `.cube` with interpolation | `color/src/lut.rs` |
| Global grade operating space | u8 sRGB-encoded, clamps at each stage | `rust/export/crates/renderer/src/grading.rs:29+` |
| Source colour metadata into renderer | none found (ColorInfo never constructed outside the colour crate) | repository search |

### 1.3 Audio

| Quantity | Current value | Evidence |
|---|---|---|
| Resampler | `rubato::SincFixedIn<f32>` | `rust/export/crates/audio/src/lib.rs:357` |
| Loudness standard | BS.1770 equation, -0.691 offset, 400 ms blocks / 100 ms hop, absolute gate -70 LUFS, relative gate -10 LU | `audio/src/analysis/loudness.rs:1-12,37-41,136-140` |
| True peak | 4× oversampled windowed-sinc interpolator | `loudness.rs:12,367-475` |
| Mixing | Pure summation × master volume (clamped 0..4), explicitly no soft clip | `audio/src/lib.rs:1722-1734,1967,2041-2047,2559-2560` |
| Delivery limiter | none in the mix/mux path; limiter exists only as an optional rack effect | `audio/src/rack/adopted/mastering.rs:97-158` |
| Decoded-audio cache budget | 128 MB LRU | `audio/src/lib.rs:60-107` |

### 1.4 Timing

| Quantity | Current value | Evidence |
|---|---|---|
| Export frame timestamp | Exact rational: `frames * fps_den * 1000 / fps_num` in i128, per frame | `rust/export/crates/runtime/src/pipeline.rs:111-123` |
| Sequence timebase | Rational `SequenceTimebase { num, den }` (VCS/snapshot) | `rust/engine/crates/octavius-vcs` |
| Clip ranges | Milliseconds (`display.from/to`, `trim`) | `rust/export/crates/protocol/src/snapshot.rs` |
| Keyframe times | `f64` milliseconds | `rust/export/crates/evaluation/src/keyframe_eval.rs` |
| Audio slice | Integer sample math `frames * den * rate / num` (u128) | `runtime/src/pipeline.rs:132-169` |
| Playback clock | Monotonic anchor + elapsed × rate, re-anchored per transition | `rust/engine/crates/octavius-playback/src/engine.rs:9-30,330-360` |
| Preview quality while playing | Half raster resolution (`Half`), full when paused | `apps/desktop/src-tauri/src/preview_pipeline/settings.rs:33-45` |

### 1.5 Capability inventory

| Quantity | Current value | Evidence |
|---|---|---|
| Registered Tauri commands | 272 | `apps/desktop/src-tauri/src/app.rs:15-402` (counted) |
| GPU-supported transition kinds | 96 entries in the literal | `rust/export/crates/evaluation/src/types/animation.rs:48` (counted) |
| CPU-only transition kinds | 0 (`&[]`) | `rust/export/crates/evaluation/src/types/transitions.rs:636` |
| Rust crates in engine workspace | 19 dirs (12 real libs + vendor transit + empty stubs) | `rust/engine/Cargo.toml` |
| Export crates in workspace | 20 members referenced | `rust/export/Cargo.toml` |
| Editor UI TS/TSX files | 1,012 (7.4 MB) | measured |
| Rust files > 400 lines | 371 (70 > 1,000; 3 > 3,000) | measured |
| Test files (export) | 111 across crates | measured per crate |
| Test files (engine) | VCS 106, Media 21, Core 14, Playback 9, App 7, Captions 4, … | measured per crate |
| CI workflows | 2 (bridge wiring gate, canonical parity) | `.github/workflows/` |
| Packed git size | 2.58 GiB | `git count-objects -vH` |

---

## 2. Runtime baseline — NOT MEASURED

Every row below requires executing the application. None was executed in this read-only session. Each has a reproducible procedure in §3.

| Metric | Target for professional quality | Current | Status |
|---|---|---|---|
| Export throughput (fps rendered) | ≥ realtime at 1080p on test hardware | unknown | NOT MEASURED |
| Export wall time for a 60 s 1080p30 project | ≤ 2× realtime | unknown | NOT MEASURED |
| Preview dropped frames at 1080p30 | < 1 % | unknown | NOT MEASURED |
| Preview A/V sync error | < 1 frame (33 ms) sustained | unknown | NOT MEASURED |
| Seek latency (scrub to displayed frame) | < 100 ms | unknown | NOT MEASURED |
| Export vs preview PSNR | ≥ 40 dB for identical timeline frame | unknown | NOT MEASURED |
| Export audio/video duration error | 0 frames | unknown | validated by ffprobe at export time (`validate.rs`), not independently measured |
| Clipping on summed audio | 0 samples > 0 dBFS after delivery | unknown; no limiter exists | NOT MEASURED |
| True-peak overshoot | ≤ -1 dBTP when target set | unknown | NOT MEASURED |
| Caption WER (English) | < 12 % (professional) | unknown | NOT MEASURED |
| Caption boundary error | < 100 ms mean | unknown | NOT MEASURED |
| Mask IoU per frame | > 0.90 | unknown | NOT MEASURED |
| Mask temporal flicker | < 1 % mask-area delta | unknown | NOT MEASURED |
| Peak RSS during 4K export | bounded by resource governor | unknown | NOT MEASURED |
| Startup to interactive | < 3 s | unknown | NOT MEASURED |
| Long-session leak (4 h) | RSS growth < 5 % | unknown | NOT MEASURED |

---

## 3. Reproducible methodology

### 3.1 Build and test commands (from the repository)

```powershell
# Engine workspace tests (per octavius-studio-engineering skill, workspace is rust/engine)
cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format

# Export stack tests (workspace under rust/export)
cargo test --manifest-path rust/export/Cargo.toml

# Tauri shell tests
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml

# Editor UI tests
pnpm --dir apps/editor-ui test
```

Caveat recorded from source: the text renderer's default backend is legacy under `cfg(test)` (`rust/export/crates/evaluation/src/text_renderer/pipeline.rs:113`), so text tests must be run with `NER_TEXT_BACKEND=skia` to exercise the production painter.

### 3.2 Reference test media (must be generated, not downloaded)

Use FFmpeg (bundled) to produce deterministic fixtures:

```bash
# 10 s 1080p30 test pattern with embedded audio, BT.709
ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=30 -f lavfi -i sine=frequency=1000:sample_rate=48000 \
       -t 10 -c:v libx264 -pix_fmt yuv420p -c:a aac fixtures/gradient_1080p30.mp4

# 8-bit gradient for banding measurement
ffmpeg -f lavfi -i "gradients=size=1920x1080:rate=30" -t 3 -c:v libx264 -pix_fmt yuv420p fixtures/gradient.mp4

# 10-bit HDR clip (PQ) to expose colour metadata handling
ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=30 -t 5 -c:v libx265 -pix_fmt yuv420p10le \
       -color_primaries bt2020 -color_trc smpte2084 -colorspace bt2020nc fixtures/hdr_pq.mp4

# Variable frame rate
ffmpeg -i fixtures/gradient_1080p30.mp4 -vf "select='not(mod(n,2))',setpts=N/30/TB" -vsync vfr fixtures/vfr.mp4
```

### 3.3 Objective metrics

| Metric | Tool | Applied to |
|---|---|---|
| PSNR / SSIM | FFmpeg `-lavfi psnr` / `ssim` | export vs preview frame, before/after changes |
| VMAF | `libvmaf` (if bundled) or FFmpeg filter | encoded vs uncompressed reference |
| ΔE2000 | ImageMagick or a small Rust harness over `ner-color` | colour accuracy on reference patches |
| Audio null test | FFmpeg `amix`/`amerge` with inverted copy | resampler and mix parity |
| LUFS / true peak | `ner-audio` analysis (`analysis::loudness`) | delivery loudness |
| IoU / boundary F-score | mask overlay comparison harness | SAM2 masks per frame |
| WER / CER | existing `eval_real_audio` harness (currently `#[ignore]`) with real speech fixtures | captions |

---

## 4. Reproducible test cases (specified, not yet executed)

### BQ-01 · Intermediate precision / banding
- **Setup:** import a smooth 3-stop gradient; apply brightness +0.2, a 30 px blur, and 3 stacked layers at 50 % opacity.
- **Expected:** no visible banding; ΔE between adjacent output steps ≤ 1.
- **Measure:** export PNG, compute band count and ΔE.
- **Root cause it tests:** 8-bit intermediates (`FX-01`, `FX-02`).

### BQ-02 · Colour pipeline accuracy
- **Setup:** render a BT.709 colour-bar frame through the grade; then a BT.2020/PQ frame.
- **Expected:** BT.709 source untouched at identity; HDR source tone-mapped to reference white with no hue shift.
- **Measure:** ΔE per patch; check whether the HDR input is even detected.
- **Tests:** `CO-01..04`, `V-04`.

### BQ-03 · Typography shaping parity
- **Setup:** render "Hello" with Inter 400 and 700; "क्षत्रिय"; mixed "Hello क्षत्रिय"; letter-spacing 2 px; italic with a font that has no italic face.
- **Expected:** correct variable weight (not the first weight), conjuncts joined, spacing applied, synthetic italic present.
- **Measure:** visual diff against HarfBuzz/Skia reference; word box vs glyph extents.
- **Tests:** `T-01..T-05`.

### BQ-04 · Audio mix headroom and true peak
- **Setup:** 8 full-scale 1 kHz tones on 8 tracks, master volume 100 %; export.
- **Expected:** summed signal is 8× full scale in float; delivered AAC must not clip; a master limiter/true-peak ceiling should hold ≤ -1 dBTP.
- **Measure:** decode the export, measure sample peak and true peak.
- **Tests:** `AU-01`, `AU-02`.

### BQ-05 · Resampler quality
- **Setup:** 44.1 kHz sine sweep resampled to 48 kHz through the clip voice path.
- **Expected:** THD+N below the professional threshold, no aliasing above Nyquist.
- **Measure:** THD+N and alias products via FFT.
- **Tests:** `AU-04`.

### BQ-06 · Preview/export parity
- **Setup:** pause on frame N; capture the preview PNG; export the single frame; compare.
- **Expected:** identical geometry, colour within 1 code value (or ≥ 40 dB PSNR).
- **Tests:** `F` class across text, effects, transitions.

### BQ-07 · Export completeness (historical regression probes)
- **Setup:** timeline with a video clip, a colour effect, a caption, a transition, and audio.
- **Expected:** all present in the output; no raw-footage frames.
- **Measure:** frame inspection + audio null test.
- **Tests:** `EX-01..EX-04`; confirms the historical raw-footage/caption-loss class is gone.

### BQ-08 · A/V sync
- **Setup:** 1 kHz click at t=0 in audio, flash frame at t=0 in video; play 60 s; export 60 s.
- **Expected:** |audio offset - video offset| < 1 frame in preview and 0 samples in export.
- **Tests:** `PB-05`, `AU-03`.

### BQ-09 · Mask temporal consistency
- **Setup:** a moving object across 120 frames; prompt on frame 0; propagate.
- **Expected:** IoU > 0.9 per frame, mask area delta < 1 %, no flicker.
- **Tests:** `MK-03`.

### BQ-10 · Caption accuracy
- **Setup:** 10 minutes of English speech with a human transcript; 10 minutes Hindi; Hinglish.
- **Expected:** WER < 12 % English; word boundaries within 100 ms where matched.
- **Tests:** `CA-01..03`.

### BQ-11 · Undo/redo round trip on a large project
- **Setup:** 20,000-clip project; perform 120 edits; undo all; redo all.
- **Expected:** byte-identical project at each end; peak history memory ≤ 64 MiB budget.
- **Tests:** `TL-05`; the crate documents this contract.

### BQ-12 · Combine-branch data integrity
- **Setup:** branch A and B modify the same clip differently; open the combine dialog, then move HEAD in another window, then apply with all conflicts defaulted.
- **Expected:** the stale operation must be rejected (`expected_head_commit_id`), and no side's edits may be silently discarded by a default.
- **Tests:** `PJ-05`.

---

## 5. Missing measurements and how to close them

| Gap | Blocking resource | Procedure |
|---|---|---|
| Runtime performance (export, preview, seek) | a built release binary + test media | run BQ-06..08 with the profile output (`profile::log_summary_if_enabled`) |
| Caption accuracy | real speech audio + reference transcripts | enable the ignored `eval_real_audio` tests with fixtures |
| Mask accuracy | SAM2 checkpoint + a labelled sequence | run BQ-09 and compute IoU |
| HDR behaviour | HDR fixtures | run BQ-02 |
| Accessibility | a running UI + screen reader | manual conformance pass over the 51 dialog surfaces |
| Long-session stability | multi-hour run | monitor `resource_telemetry` summaries |
| Effect preflight coverage | CPU-only host | enumerate GPU-only effect kinds and verify preflight blocks each |

---

## 6. Honest baseline statement

The code baseline shows a **well-instrumented, failure-aware application** with genuinely native processing, but an **8-bit SDR render pipeline**, a **primary grade that is not colour-managed**, an **audio mix without a delivery limiter**, and **no measured evidence yet for caption, mask, or performance quality**. The baseline constants above are reproducible today; the runtime numbers are not, and this document does not claim them.
