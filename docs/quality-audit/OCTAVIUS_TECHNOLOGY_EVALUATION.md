# OCTAVIUS TECHNOLOGY EVALUATION

What Octavius uses today, what credible alternatives exist, and whether each is actually worth adopting. Candidates were evaluated only where a concrete source-level limitation was identified in `OCTAVIUS_PROFESSIONAL_QUALITY_AUDIT.md`.

Decision vocabulary: **KEEP** (already appropriate) · **ADOPT** (justified now) · **PILOT** (needs a measured spike before commitment) · **DEFER** (right idea, wrong time or missing prerequisite) · **REJECT** (not justified).

---

## 1. Existing technology inventory (actual production use)

| Area | Technology | Evidence | Verdict |
|---|---|---|---|
| GPU compute/render | wgpu + WGSL | `rust/export/crates/gpu` | KEEP |
| Preview decode | GStreamer (`decodebin`, `videoconvert`, `appsink`, D3D11 memory) | `decoder/src/gstreamer_provider.rs`, `apps/desktop/src-tauri/src/app.rs:456-480` | KEEP |
| Export decode/encode/mux/validate | FFmpeg CLI + ffprobe, bundled essentials build | `decoder/src/video_provider.rs:507-550`, `muxer/src/lib.rs`, `runtime/src/validate.rs`, `tauri.conf.json` | KEEP with limits |
| Text shaping | rustybuzz (HarfBuzz port) + ttf-parser | `evaluation/src/text_renderer/skia_paint.rs:88-127` | KEEP |
| Text raster | Skia (`skia-safe`), CPU N32 surfaces | same, `:235-249` | KEEP |
| Audio decode | Symphonia | `audio/src/lib.rs` | KEEP |
| Audio resample | rubato `SincFixedIn` | `audio/src/lib.rs:357` | KEEP |
| Audio output | cpal (WASAPI) | `octavius-playback` feature `audio-device` | KEEP |
| Segmentation | SAM 2.1 Tiny Video ONNX + ONNX Runtime DirectML/CPU | `mask-intel/src/sam2_engine.rs`, `ort_sys.rs` | KEEP |
| ASR | whisper.cpp via whisper-rs | `octavius-captions/src/inference/whisper.rs` | KEEP |
| UI | Next.js/React/TypeScript + Tauri 2 | `apps/editor-ui`, `apps/desktop` | KEEP |
| Browser host | Chromium/CEF with CDP | `apps/desktop/src-tauri/src/browser/` | KEEP |
| Persistence | Custom versioned JSON + atomic writes + custom VCS | `octavius-format`, `octavius-vcs` | KEEP |
| Easing | Custom Rust curves + generated TS/WASM twin | `rust/export/crates/curves`, `curves-wasm` | KEEP |

The stack is coherent: native Rust processing, TypeScript UI, Windows-native integrations, offline-first. It is not a random collection of frameworks.

---

## 2. Candidates evaluated

### EV-01 · 16-bit float (or 32-bit float) render intermediates in the wgpu executor

1. **What it does:** stores each intermediate pass as `Rgba16Float` (linear) instead of `Rgba8UnormSrgb`.
2. **Limitation solved:** `FX-01`/`FX-02`/`CP-03`/`CO-02` — banding, highlight clipping, alpha precision, non-linear intermediate quantization.
3. **Comparison:** current targets are 8-bit sRGB everywhere (`gpu/src/executor/passes.rs:69,317,433`). Half float doubles bandwidth per pass but removes 8-bit quantization between passes. Most discrete and integrated GPUs support `Rgba16Float` as a render target in wgpu.
4. **Windows:** yes, native wgpu.
5. **Offline:** yes.
6. **Performance:** more VRAM and bandwidth per pass; the GPU pool already accounts bytes (`pool_accounting`), and wgpu capability checks exist (`capabilities/src/lib.rs:54-58`). Needs measurement.
7. **Memory:** 2× per intermediate texture (8 bytes/px vs 4).
8. **Integration complexity:** medium — change the executor's target format, the composite/transition shaders' precision, the readback conversion, and the CPU path's frame contract.
9. **Licensing:** none (API-level).
10. **Worth it:** **ADOPT (Priority 1)**. This is the single change that raises the ceiling for nearly every visual subsystem. It is a prerequisite for HDR, for professional grading, and for clean multi-layer compositing.

### EV-02 · OpenColorIO (OCIO) for colour management

1. **What it does:** industry-standard config-driven colour transforms (`config.ocio`), used by Resolve/Nuke/Blender.
2. **Limitation solved:** `CO-04`, `CO-05`, `V-04`.
3. **Comparison:** Octavius has a solid in-house colour crate with BT.2390 tone mapping and gamut compression, but a fixed enum of spaces and no config. OCIO adds ACES configs and per-production pipelines.
4. **Windows:** yes (C++ library, can be built with vcpkg/CMake; Rust bindings exist but are thin).
5. **Offline:** yes.
6. **Performance:** LUT-based transforms are cheap; the CPU transform per pixel already exists.
7. **Memory:** negligible.
8. **Integration:** high — C++ build dependency in a Rust/Tauri project, plus the need for a float pipeline first.
9. **Licensing:** BSD-3-Clause.
10. **Worth it:** **DEFER**. Correct idea, but it cannot help while the pipeline is 8-bit and the grade is not linear. Re-evaluate after EV-01 and the linear-grade fix. Adopting it now would be technology collecting.

### EV-03 · GStreamer for export decoding (unify on the preview decoder)

1. **What it does:** reuses the already-integrated GStreamer stack for frame-accurate export reads instead of spawning FFmpeg per seek.
2. **Limitation solved:** `V-01`, `V-02`, `EX-07` (export throughput).
3. **Comparison:** preview already has a sophisticated two-window, seek-epoch, bounded-buffer pipeline. Export uses an FFmpeg CLI subprocess per frame request with caches. GStreamer can do frame-accurate flushing seeks, but export requires deterministic frame identity and per-clip independent cursors, which the preview provider already models.
4. **Windows:** yes; runtime is already bundled.
5. **Offline:** yes.
6. **Performance:** expected large improvement for multi-clip timelines; must be measured. GStreamer has per-pipeline overhead but no process spawn per frame.
7. **Memory:** the bounded window design caps it (2 buffers × 2 windows).
8. **Integration:** medium-high; must preserve the existing tail/EOS semantics and determinism.
9. **Licensing:** GStreamer LGPL; plugins vary.
10. **Worth it:** **PILOT**. Build a spike that renders a 100-frame 1080p timeline with both decoders and compares output PSNR (must be identical) and wall time. Adopt only on measured win without frame mismatch.

### EV-04 · In-process FFmpeg bindings (`ffmpeg-next`) instead of the FFmpeg CLI

1. **What it does:** links libav* and decodes in-process.
2. **Limitation solved:** subprocess overhead.
3. **Comparison:** FFmpeg CLI is already bundled, pinned, and hash-verified (`decoder/src/ffmpeg.rs:47`); in-process bindings remove spawn cost but add ABI/linking risk and a second decoder integration.
4. **Windows:** yes, but painful cross-compilation.
5. **Offline:** yes.
6. **Performance:** good.
7. **Memory:** in-process.
8. **Integration:** high.
9. **Licensing:** LGPL/GPL inherited from the FFmpeg build; static linking obligations.
10. **Worth it:** **REJECT** for now. EV-03 gives the same benefit by reusing a stack already integrated and bundled, without a second FFmpeg integration.

### EV-05 · Hardware video decode/encode (NVENC/QSV/AMF/D3D11VA)

1. **What it does:** GPU decode and encode.
2. **Limitation solved:** `V-02`, `EX-07`.
3. **Comparison:** the muxer capability registry already probes hardware encoders (`muxer/src/capabilities.rs:181-293`); export decode accepts `-hwaccel`. GStreamer preview has a D3D11 path. So the hooks exist; the question is quality/consistency.
4. **Windows:** yes.
5. **Offline:** yes.
6. **Performance:** large.
7. **Memory:** VRAM.
8. **Integration:** medium.
9. **Licensing:** vendor SDKs (NVENC requires NVIDIA's licence terms; QSV/AMF similar). Check redistribution.
10. **Worth it:** **PILOT** for encode speed only, with a quality gate (VMAF/SSIM vs libx264). Decode hardware remains a runtime-policy decision. Never silently substitute a hardware encoder for a different CRF/preset contract (`profiles.rs:593` notes exactly this).

### EV-06 · libvmaf for objective quality measurement

1. **What it does:** perceptual video quality metric.
2. **Limitation:** no objective quality gate exists anywhere.
3. **Comparison:** none currently.
4. **Windows:** FFmpeg essentials build may or may not include `libvmaf`; verify at build time.
5. **Offline:** yes.
6. **Performance:** test-time only.
7. **Memory:** test-time.
8. **Integration:** low (test harness).
9. **Licensing:** BSD-2-Clause.
10. **Worth it:** **ADOPT (test tooling only)**. Do not put it in the shipping path.

### EV-07 · Master-bus true-peak limiter

1. **What it does:** lookahead limiter with true-peak ceiling on the mix bus.
2. **Limitation:** `AU-01`, `AU-02`.
3. **Comparison:** the audio crate already has a limiter effect (`rack/builder.rs:441-446`, `dynamics_rack.rs`), so the DSP primitive exists; what is missing is a mandatory delivery stage with oversampling-aware true peak.
4. **Windows:** n/a (pure Rust).
5. **Offline:** yes.
6. **Performance:** negligible vs export.
7. **Memory:** lookahead window only.
8. **Integration:** low.
9. **Licensing:** own code.
10. **Worth it:** **ADOPT (Priority 1)**. Wire a master ceiling (e.g. -1 dBTP) into the export mix and expose a bypass. Reuse `true_peak` from `analysis/loudness.rs:469-475`.

### EV-08 · Remove the 8-bit ceiling on the CPU compositor (f32 or u16 canvas)

1. **What it does:** keeps frames as linear f32 (or half) across layers.
2. **Limitation:** `FX-02`, `CP-03`.
3. **Comparison:** the CPU path is the fallback and the transition path; the GPU path already does per-pass linear blending. A float CPU canvas aligns both.
4. **Windows:** n/a.
5. **Offline:** yes.
6. **Performance:** more memory bandwidth; CPU path is already slower.
7. **Memory:** 4× (f32) or 2× (f16).
8. **Integration:** high (frame contract touches renderer, text, export readback).
9. **Licensing:** none.
10. **Worth it:** **PILOT**, coupled to EV-01. If the GPU path becomes float and the CPU path remains u8, the two backends diverge further (class F). At minimum define an explicit linear-f32 internal frame for compositing and convert once at output.

### EV-09 · HarfBuzz itself (instead of rustybuzz)

1. **What it does:** reference shaping engine.
2. **Limitation:** `T-04` (fallback) is not a shaping limitation.
3. **Comparison:** rustybuzz is a faithful Rust port; shaping quality is already demonstrated for Devanagari.
4. **Windows:** yes.
5. **Offline:** yes.
6. **Performance:** comparable.
7. **Memory:** comparable.
8. **Integration:** medium (C++).
9. **Licensing:** MIT.
10. **Worth it:** **REJECT**. The gap is script itemisation and font fallback, not shaping correctness. Adding HarfBuzz would not fix it.

### EV-10 · Skia GPU surface for text

1. **What it does:** rasterizes text directly on the GPU.
2. **Limitation:** `T-09` (per-word blur/readback cost).
3. **Comparison:** the executor contract is CPU-raster-then-upload (`gpu/src/executor/text.rs:128-135`); Skia GPU is only used in a bench binary.
4. **Windows:** yes.
5. **Offline:** yes.
6. **Performance:** potentially better, but readback is required anyway to composite into the u8 canvas.
7. **Memory:** extra GPU surfaces.
8. **Integration:** medium-high.
9. **Licensing:** BSD-3.
10. **Worth it:** **DEFER** until a measured profile shows text is the bottleneck. The audit found no such measurement.

### EV-11 · Font fallback chain + script itemisation

1. **What it does:** splits text into script/font runs, falls back per run.
2. **Limitation:** `T-04`, missing glyphs → `.notdef`.
3. **Technology:** rustybuzz already exposes script guessing; the work is itemisation using unicode script data plus a bundled fallback family set (e.g. include Noto Sans Devanagari alongside Inter).
4. **Windows:** n/a.
5. **Offline:** yes (fonts bundled).
6. **Performance:** negligible.
7. **Memory:** a few MB of fonts.
8. **Integration:** medium.
9. **Licensing:** Noto is OFL; Inter is OFL.
10. **Worth it:** **ADOPT (Priority 1)**. This is the largest text-correctness gap after the cache bug.

### EV-12 · Forced-alignment model for captions

1. **What it does:** aligns a transcript to audio with a dedicated acoustic model (e.g. CTC aligner), instead of relying on Whisper token timestamps.
2. **Limitation:** `CA-02`, `CA-04`.
3. **Comparison:** current alignment is string-evidence matching with interpolation. A forced aligner gives every word an acoustic boundary.
4. **Windows:** would need an ONNX model runnable through the existing ORT stack (DirectML/CPU) to stay offline and Python-free.
5. **Offline:** yes, if the model is bundled/downloadable.
6. **Performance:** one extra pass over audio.
7. **Memory:** model size (tens of MB for a small aligner).
8. **Integration:** medium.
9. **Licensing:** depends on the chosen model (must be permissive and offline).
10. **Worth it:** **PILOT after CA-01 is measured.** Do not add a model before knowing the actual boundary error.

### EV-13 · Whisper beam search / larger model

1. **What it does:** better transcription at higher cost.
2. **Limitation:** `CA-04`.
3. **Comparison:** current decode is greedy `best_of: 1` (`whisper.rs:55-64`).
4. **Windows:** yes.
5. **Offline:** yes.
6. **Performance:** ~2-4× slower.
7. **Memory:** larger.
8. **Integration:** low (option).
9. **Licensing:** MIT.
10. **Worth it:** **PILOT** with WER measurement; expose as a quality mode rather than changing the default.

### EV-14 · SAM 2.1 Tiny vs larger SAM 2.1 / EfficientSAM / MobileSAM

1. **What they do:** promptable segmentation models of different size/quality.
2. **Limitation:** mask boundary quality and speed (`MK-03`, `MK-04`).
3. **Comparison:** the current integration is SAM 2.1 Tiny Video with memory; EfficientSAM/MobileSAM are image-only and would lose temporal propagation unless paired with a tracker. Larger SAM 2.1 checkpoints exist under the same ONNX pipeline.
4. **Windows:** yes via ORT.
5. **Offline:** yes (checkpoints local).
6. **Performance:** larger = slower; DirectML helps.
7. **Memory:** larger.
8. **Integration:** low-medium (same five-graph interface if exported).
9. **Licensing:** SAM 2 is Apache-2.0 (verify checkpoint licence).
10. **Worth it:** **PILOT** larger SAM2 checkpoint for quality mode; do not replace the temporal architecture (memory attention) that already exists.

### EV-15 · Cutie-style long-term VOS

1. **What it does:** long-term video object segmentation with a memory bank.
2. **Limitation:** drift/occlusion (`MK-03`).
3. **Comparison:** Octavius already has VOS memory + pointer/propagation; Cutie adds stronger memory management.
4. **Windows:** research code, typically PyTorch (violates the no-Python pipeline rule unless reimplemented).
5. **Offline:** yes.
6. **Performance:** heavy.
7. **Memory:** heavy.
8. **Integration:** high.
9. **Licensing:** verify.
10. **Worth it:** **REJECT for the pipeline** (PyTorch/Python); the algorithm idea can be borrowed into the existing ORT graph only with evidence.

### EV-16 · OpenTimelineIO for interchange

1. **What it does:** standard timeline interchange model.
2. **Limitation:** `SUP-01` connector is custom XMEML; round-trip fidelity unknown.
3. **Comparison:** existing connector writes Premiere/Resolve XML directly.
4. **Windows:** yes (Python/C++ library; a Rust reader would be needed to avoid Python in the pipeline).
5. **Offline:** yes.
6. **Performance:** n/a.
7. **Memory:** n/a.
8. **Integration:** medium.
9. **Licensing:** Apache-2.0.
10. **Worth it:** **DEFER**. Interchange is a supporting system, not a pipeline bottleneck; only adopt if round-trip tests show current interchange loses data.

### EV-17 · Proxy generation (implement, not a library choice)

1. **What it does:** low-resolution/intra-frame stand-ins for originals, switched at playback and export.
2. **Limitation:** `AS-04`; no proxy subsystem exists.
3. **Comparison:** professional NLEs generate proxies on import and switch automatically.
4. **Windows:** n/a.
5. **Offline:** yes.
6. **Performance:** large improvement for 4K/8K editing.
7. **Memory:** disk cost, configurable.
8. **Integration:** medium-high (asset model, cache, switching policy, export must always use originals unless asked).
9. **Licensing:** none.
10. **Worth it:** **ADOPT (Priority 2)** as an application capability, not a technology swap.

### EV-18 · libsoxr as an alternative resampler

1. **What it does:** very high quality resampling.
2. **Limitation:** `AU-04` (unmeasured quality).
3. **Comparison:** rubato sinc is already good and MIT-licensed.
4. **Windows:** yes (C library).
5. **Offline:** yes.
6. **Performance:** comparable.
7. **Memory:** comparable.
8. **Integration:** medium (FFI).
9. **Licensing:** LGPL.
10. **Worth it:** **REJECT** unless a measured THD+N/aliasing test shows rubato below professional threshold. Measure first (BQ-05).

### EV-19 · Keep wgpu (vs raw D3D12/Vulkan)

1. **What it does:** cross-platform GPU abstraction.
2. **Limitation:** none identified; wgpu is not the reason for any finding.
3. **Windows:** yes.
4. **Worth it:** **KEEP**. Switching to raw D3D12 would add work without a demonstrated quality gain.

### EV-20 · Keep Tauri + Next.js + React

1. **Limitation:** none identified; the dual-authority migration is a state-design issue, not a framework issue.
2. **Worth it:** **KEEP**.

---

## 3. Decision summary

| ID | Candidate | Decision | Priority |
|---|---|---|---|
| EV-01 | Float render intermediates | **ADOPT** | P1 |
| EV-02 | OpenColorIO | DEFER (after float + linear grade) | P2 |
| EV-03 | GStreamer for export decode | **PILOT** (measured spike) | P1 |
| EV-04 | ffmpeg-next in-process | REJECT | — |
| EV-05 | Hardware encode | **PILOT** with quality gate | P2 |
| EV-06 | libvmaf | **ADOPT** (test tooling) | P1 |
| EV-07 | Master true-peak limiter | **ADOPT** | P1 |
| EV-08 | Float CPU compositor | **PILOT** (coupled to EV-01) | P1 |
| EV-09 | HarfBuzz | REJECT | — |
| EV-10 | Skia GPU text | DEFER (measure first) | P3 |
| EV-11 | Font fallback chain | **ADOPT** | P1 |
| EV-12 | Forced-alignment model | PILOT after CA-01 measurement | P2 |
| EV-13 | Whisper beam/quality mode | PILOT | P2 |
| EV-14 | Larger SAM2 checkpoint | PILOT | P2 |
| EV-15 | Cutie-style VOS | REJECT (Python/PyTorch) | — |
| EV-16 | OpenTimelineIO | DEFER | P3 |
| EV-17 | Proxy generation | **ADOPT** (capability) | P2 |
| EV-18 | libsoxr | REJECT unless measured | P3 |
| EV-19 | wgpu | KEEP | — |
| EV-20 | Tauri/Next/React | KEEP | — |

---

## 4. What this evaluation deliberately does not do

- It does not propose replacing the architecture wholesale. Most subsystems are already sound; the dominant problems are a representation ceiling (8-bit), two parallel implementations (parity risk), and unmeasured quality.
- It does not adopt a library for a problem the existing implementation already solves (e.g. HarfBuzz for shaping, OCIO before a float pipeline).
- It does not treat "newer" as "better": each ADOPT/PILOT has a named limitation it must close and an acceptance measurement.
