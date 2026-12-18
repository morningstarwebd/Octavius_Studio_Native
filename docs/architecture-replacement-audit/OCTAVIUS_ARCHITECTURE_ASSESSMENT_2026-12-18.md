# Octavius Studio — architecture and professional-editor assessment

**Date:** 2026-12-18
**Companion to:** `OCTAVIUS_ARCHITECTURE_ELIMINATION_DOSSIER_2026-12-18.md`
**Mode:** assessment only; no source, manifest, test, configuration or control-document change was made by this document
**Status:** sections 1–3 as delivered; sections 4–8 completed in this continuation

> This assessment reviews the dossier's findings against professional NLE workflow
> expectations and against the repository's own evidence. It does not authorise
> removal, replacement or a new architecture phase. Where a claim rests on a
> source read rather than a measurement, it is labelled as such.

---

## 0. Overall position

The dossier identifies several real architectural problems, but its PASS verdict means only that the read-only investigation was completed. It does not mean the architecture is production-ready, that every KEEP/REMOVE recommendation is proven, or that the application has been qualified against professional editing software.

The most important distinction is between a technology being used, a technology being necessary, and a technology being the right long-term choice. The dossier establishes some of the first two. It does not establish all of the third.

Several conclusions are already strong:

- Do not remove GStreamer or FFmpeg as a reaction to their overlapping decode capabilities. The current source assigns them different critical responsibilities.
- Do not remove Skia. It is the production text painter. The real problem is incomplete feature parity and insufficient testing of that production path.
- The 8-bit frame and grading pipeline is a major architectural limitation. This deserves the EO08 → EO12 sequence, not a shortcut.
- The absence of source proxies is a material 4K workflow gap. The preview cache is not a substitute for proxies.
- The CPU/GPU effect and transition asymmetry needs a product-level correction. In particular, silently substituting a cross-dissolve when a GPU-only transition cannot render is not acceptable professional-editor behaviour.
- The dossier does not justify mass deletion yet. Some candidates are promising, but packaging, feature unification, runtime loading, and clean-build evidence are missing.

This assessment separates source-confirmed findings, professional-workflow comparisons, and decisions that still need evidence. It preserves the existing execution order rather than turning this into a new architecture phase.

---

## 1. What professional editors actually establish

The workflow was checked against current Adobe Premiere documentation and the DaVinci Resolve 21.1 reference manual. This comparison is about documented user-facing workflows and quality expectations — not speculation about their private source code.

### Media proxies and original media

Premiere can create and attach lower-resolution proxies, switch between proxy and original media, and use the originals for final export by default.

### Proxies are not render cache

Resolve treats source proxies, optimized media, timeline proxy resolution, and effect render cache as separate performance tools. Its cache can be invalidated when a clip is modified.

### Color-managed processing

Premiere documents an input → working → output color-space workflow. Resolve exposes input, timeline, and output color spaces, with managed and ACES workflows.

### Audio monitoring and loudness

Resolve provides track/bus mixing and configurable loudness metering; Premiere documents input, short-term, integrated, and momentary loudness measurements. A true-peak limiter alone is not a complete loudness-monitoring workflow.

### The hardware tier

Adobe's requirements for Premiere 27.0, updated December 9, 2026, list 8 GB RAM as the minimum for HD editing, but recommend 32 GB or more and 8 GB GPU memory for 4K and higher.

That means Octavius should not promise full-resolution, real-time 4K playback on an 8 GB RAM / GTX 1650 machine as its normal operating mode. It should instead deliver a dependable adaptive workflow: proxies or reduced-resolution playback when needed, clear playback-performance feedback, and full-resolution originals for finishing and export.

This does not excuse the current 4K playback problem. It tells us what the product must do to handle that hardware tier professionally.

---

## 2. Where the dossier is right — and where the verdicts change

| Area | Verdict | What to actually do |
|---|---|---|
| GStreamer | **KEEP** | Retain as the current preview decoder. |
| FFmpeg | **KEEP** | Retain for its active media, audio, and export responsibilities. |
| Skia | **KEEP** | Make its production path fully tested before retiring legacy painting. |
| wgpu / WGSL | **KEEP** | Retain the GPU path; fix backend capability and fallback behaviour. |
| CPU renderer | **KEEP** | Preserve it for fallback and CPU-only effects until parity is proven. |
| ner-color | **KEEP** | Keep the colour-science functions, but replace the current 8-bit grading contract in the planned sequence. |
| ner-audio | **KEEP** | Keep one shared DSP/decode core with live and offline execution hosts. |
| craft-audio family | **CONSOLIDATE** | Replace the small WAV-only product usage before removing its large transitive dependency tree. |
| TypeScript reducer | **CONSOLIDATE** | Keep the optimistic UI projection for now; reduce duplicated mutation authority in EO15. |
| Source proxies | **MISSING** | Implement through EO09, after its stated dependencies are satisfied. |
| 8-bit frame contract | **REPLACE** | Execute EO08 before EO12. |
| Manifest-only AI models | **HIDE / DEFER** | Do not expose them as operational models without engines and checkpoints. |
| Duplicate FFmpeg bundles | **CONSOLIDATE** | Package one pinned runtime after verifying every consumer. |
| Three Cargo workspaces | **DO NOT MERGE YET** | Prove a build or dependency problem before consolidating them. |

The GStreamer/FFmpeg decision is particularly clear. The dossier says preview video decoding is GStreamer-exclusive and fails closed, while export selects a persistent FFmpeg streaming provider. FFmpeg also owns multiple other active operations. Removing either now would break real paths.

The correction is to the **reason** for keeping them: keep them now because both have concrete responsibilities — not because we have proved that this is the optimal permanent decoder architecture. A controlled backend comparison remains useful, but it is not a prerequisite for deciding that neither can be deleted today.

There is also a subtle packaging point: GStreamer requires seven core pipeline elements in the reported implementation, but that does not mean only seven plugin binaries are needed. `decodebin` autoplugs demuxers, parsers, and codec decoders. Pruning to seven would break media support. The plugin closure must be determined from a deliberate supported-format test corpus and actual runtime plugin-load evidence. The project's own licensing guidance also says to inspect each plugin's effective `License` field.

The workspace verdict should be softened. Three Cargo workspaces are not, by themselves, an architectural defect. Merging them could increase dependency resolution and build coupling without improving the shipped application. First capture the actual release dependency graph and demonstrate a measurable problem. Do not combine workspaces just to make the repository look simpler.

---

## 3. Detailed subsystem assessment

### 3.A Media decoding, 4K playback, proxies and caching

**What is sound.** The current division between GStreamer and FFmpeg is reasonable. GStreamer owns preview video decoding; FFmpeg's persistent streaming provider owns export decoding. FFmpeg also performs probing, thumbnails, staging, extraction, encoding, muxing and validation. This is not simply two libraries doing the same job.

**What is missing: the source proxy system.**

This is one of the most important findings in the entire investigation. The dossier establishes that the preview cache stores already-rendered preview chunks, not lower-resolution copies of camera originals. The original high-resolution source therefore remains the decoding burden during normal editing.

That distinction is central to professional editing:

- A **source proxy** makes the original footage cheaper to decode and process.
- **Optimized media** provides an alternative representation that can be used for editing.
- A **render cache** stores the results of expensive effects, compositing or grading.
- A **timeline proxy resolution** reduces the working resolution of processing.

These methods solve different bottlenecks. Resolve explicitly treats them as separate mechanisms and supports using them together.

**Decision:** keep GStreamer, FFmpeg and the existing preview cache. Implement source proxies in EO09, respecting the existing dependency sequence.

The proxy subsystem needs to include:

1. A persistent association between each original asset and its proxy files.
2. An edit-friendly proxy profile, with resolution and codec configurable.
3. Accurate frame timestamps, duration, frame rate, rotation, audio synchronisation and colour metadata.
4. A clear choice between original and proxy playback, with automatic fallback when a proxy is unavailable.
5. Relinking and regeneration when a proxy is moved, deleted or becomes invalid.
6. Export that uses original media by default, with an explicit proxy-export option where appropriate.
7. Cache keys that distinguish the original from the proxy and detect changes in either.

Premiere's documented workflow explicitly supports attaching externally created proxies, switching between proxy and original media, and using the original media for final export by default.

For the 8 GB system tier, benchmark 1080p and 720p proxies against original 4K media. Do not choose the final codec by preference. Test decode time, seek latency, memory, quality, file size and frame accuracy on the actual GTX 1650 machine.

The decoder comparison still has value, but it needs a narrower objective. Do not ask simply whether GStreamer or FFmpeg is faster. Compare their output on identical source material and requested frame timestamps. Record:

- Timestamp accuracy and frame count.
- Pixel differences and colour interpretation.
- Seek accuracy and recovery from decoder stalls.
- P50, P95 and maximum decode latency.
- Decoder restarts, queue underruns and frame drops.
- Process count, system memory and GPU memory.

This establishes whether the current division is producing any preview/export inconsistency. It does not justify removing either one by itself.

**Packaging.** The 1.14 GB GStreamer bundle and two byte-identical 210 MB FFmpeg trees are legitimate packaging concerns. But the report does not establish a safe reduced plugin set. It establishes only that the current package is large and that the two FFmpeg directories are identical in size and content.

Exact recommendation:

- Deduplicate the packaged FFmpeg runtime after mapping all runtime paths to one pinned binary.
- Generate an actual GStreamer plugin-load inventory from the release application and representative source media.
- Test the supported codec/container corpus against a reduced package before removing any plugin.
- Measure installer size and clean-machine startup after packaging changes.

Do not touch this packaging work before that evidence exists.

### 3.B GPU and CPU rendering

The architecture has a good foundation: preview and export use a shared evaluation and rendering stack, with GPU execution preferred and CPU execution available as fallback. This is substantially better than maintaining two completely independent render pipelines.

There are two serious issues.

**First: backend capability asymmetry.** The report counts 128 CPU effects versus 106 GPU effects, with 22 CPU-only effects. It also reports 121 CPU transitions versus 48 GPU transitions, with 85 CPU-only transitions and 12 GPU-only transitions. Those figures must be maintained in one capability registry rather than allowed to drift between separate lists.

**Second: the GPU-only transition fallback.** The report says that when GPU execution is unavailable, 12 GPU-only transitions can degrade to cross-dissolve.

This is not acceptable as an invisible fallback.

Suppose an editor chooses a page peel transition. The system cannot silently export a cross-dissolve instead. That changes the creative result.

The proper behaviour is one of these:

- Render the requested transition through a compatible CPU implementation.
- Make the required GPU capability mandatory for that operation and explain why it cannot proceed.
- Present an explicit, user-approved alternative.

The editor must never silently change a creative effect.

**Decision:** keep both CPU and GPU execution. But do not designate the GPU implementation as universally authoritative for every effect yet.

Instead, establish one authoritative description of each effect and transition, with backend-specific implementations and declared capabilities. Test CPU/GPU parity for every effect implemented in both backends. Test that unsupported effects never silently change.

This is an EO10 / EO13-FX responsibility, not a reason to start a separate renderer rewrite.

### 3.C Skia and text rendering

The dossier is correct to keep Skia. It is the production-default text painter, while the legacy painter still contains properties that Skia does not fully implement.

There is an important weakness in the current test arrangement:

- Production outside tests defaults to Skia.
- Test builds default to the legacy painter unless `NER_TEXT_BACKEND=skia` is specified.
- Consequently, a successful ordinary text test run does not necessarily prove that production text rendering works correctly.

This is a real test-coverage defect.

**Decision:** Skia stays; the legacy painter stays temporarily; production-backend testing becomes mandatory.

Implementation order:

1. Execute the main text-renderer test suite explicitly with `NER_TEXT_BACKEND=skia`.
2. Create golden-image tests for the properties the editor actually exposes.
3. Verify the same preset and style data through UI preview, project serialization, native evaluation, preview rendering and final export.
4. Port missing supported properties into Skia.
5. Remove the legacy painter only after the supported feature matrix passes on Skia.

The properties requiring explicit verification include letter and word spacing, weight and italic behaviour, skew, per-word blur, dynamic transforms, scale, rotation and opacity.

One additional test requirement: **Hindi and mixed-script rendering**. Octavius supports Hindi, English and Hinglish caption workflows. Test Devanagari conjuncts, vowel marks, punctuation, numerals, mixed Latin/Devanagari lines, and font fallback. The presence of `rustybuzz` does not by itself prove correct shaping across every supported script and font.

The reported typography changes — shared shaping and the weight-aware cache key — are good implementation work. However, they are not a reason to remove the legacy path until the missing feature matrix is resolved.

**The caption preset defect.** The white background behind white caption text, and the unwanted box on the supposedly background-free preset, are real visual symptoms from earlier manual testing. But the dossier does not prove the exact underlying cause. The stale-style-field explanation is plausible, not yet a confirmed root cause.

Require one trace of a preset application through the complete data path:

`Preset data → UI state → editor command → serialized project → native snapshot → text style evaluation → rendered frame`

Test switching from a preset with a box to one without a box, and then back again. Verify that properties not present in the new preset are explicitly cleared rather than inherited.

Also, any style control that the active renderer cannot support must either be implemented or excluded from that renderer's UI. It must not appear to work in the editor while being ignored in the actual output.

### 3.D Colour architecture

This is one of the largest long-term technical limitations. The dossier establishes:

- `RenderedFrame` uses `Vec<u8>`.
- The GPU intermediate is `Rgba8UnormSrgb`.
- Global grading has CPU and WGSL implementations operating on 8-bit values.
- The pipeline does not propagate `ColorInfo` from media decoding through the frame and render stages into encoding.
- HDR export is currently refused rather than falsely advertised as supported.

This is a fundamental data-contract problem, not just a missing colour slider.

Professional colour workflows rely on consistent interpretation of source colour, working colour and output colour spaces. Adobe describes the input → working → output transformation model, while Resolve supports managed and ACES workflows with separate input, timeline and output colour-space choices.

Resolve's current manual also documents 16-bit floating-point optimized media as a way of retaining data that lower-precision formats can clip, particularly for HDR grading.

**Decision:** EO08 must establish the frame contract; EO12 must implement the new grading pipeline after that.

The frame contract should carry, at minimum:

- Pixel format and bit depth.
- Colour primaries.
- Transfer function.
- Matrix coefficients.
- Full or limited range.
- Alpha presence and association mode.
- Relevant HDR metadata and source information.

The processing architecture should preserve precision through decoding, effects, compositing and grading. An FP16 GPU working surface is a reasonable candidate, with higher-precision CPU processing where required, but the final choice needs measurement on the supported GPU tier.

The important point is not simply to replace u8 with f16. It is to define the meaning of the pixels at every stage.

Acceptance must cover:

- Standard Rec.709 SDR.
- Log and wide-gamut source media.
- 10-bit sources.
- PQ and HLG material.
- Alpha and premultiplied-alpha compositing.
- Super-white and out-of-range data.
- CPU/GPU parity.
- Correct output conversion and export metadata.

Do not claim 10-bit or HDR support just because an export setting can generate a 10-bit file. If the input and rendering stages have already discarded the extra precision, the final file cannot restore it.

Also, do not start OpenColorIO integration merely to make the architecture appear more professional. First establish the frame contract and the required colour science. The dossier is correct to defer OCIO.

### 3.E Audio architecture

The report's explanation of `AudioSession` and `AudioMixer` is convincing: they are two execution hosts over a shared audio-processing core, not two unrelated mixers. The SoundCraft DSP system serves Audio Lab, rather than duplicating the timeline mixer.

Keep:

- `ner-audio`.
- `AudioMixer`.
- `AudioSession`.
- The active CPAL/WASAPI device path.
- `soundcraft-dsp` for Audio Lab.
- RNNoise.
- Symphonia 0.5.5 and `rubato`, subject to the existing dependency decisions.

Remove later: the old `legacy-audio-sink` feature and `CpalSink` implementation once a final reference check establishes that no production or test configuration needs it. The report says the shell enables `audio-device`, not `legacy-audio-sink`, and that the current legacy sink resolves to a null sink in production.

Consolidate: the `craft-audio` usage. Product use is limited to WAV encode/decode, the `AudioBuffer` type alias and WAV-based true-peak measurement, while `craft-media` and `craft-xml` are reachable only through that dependency family. That makes it a strong candidate for reducing dependency weight.

But do not delete the family immediately. First determine the exact required WAV behaviour — including float32 data, channel layout, sample rate, BWF metadata if relied upon, and malformed-file handling. Replace those operations with a narrow implementation or existing `ner-audio` facilities, then verify the Audio Lab and export paths.

The master limiter is worthwhile. But a limiter is not the same thing as a complete professional audio-monitoring workflow.

The limiter protects the output from excessive true peaks. The user still needs meaningful monitoring, including peak and loudness measurements. Premiere documents input, short-term, integrated and momentary loudness measurements, while Resolve documents configurable loudness metering.

Next audio acceptance requirements should therefore include:

- Real WASAPI playback and device-reconnect tests.
- True-peak measurement on rendered output.
- Integrated and short-term loudness measurement.
- Silence, clipping, channel-linking and tail-flush tests.
- Preview/export sample parity.

The limiter implementation and its seek-parity testing are valuable, but the dossier correctly notes that real-device and independent measurement evidence are still missing.

### 3.F State, autosave and version control

The architecture currently has one Rust writer of record, with TypeScript acting as an optimistic local projection. That is a sensible pattern for a responsive desktop editor.

The risk is that TypeScript still implements a large parallel reducer and some paths bypass the intended dispatch boundary.

**Decision:** keep Rust authoritative. Do not remove the TypeScript reducer immediately.

The EO15 objective should be to reduce the TypeScript side to an optimistic patch/projection layer, not to create a second independent mutation authority. All actual editor mutations should use the same command boundary. This reduces the chance that the UI appears to apply an edit which the Rust project state does not retain.

For version control, keep the `octavius-vcs` library. It is not the same thing as Git source control. It is part of the editor's project-history functionality. Replacing it with Git would be a different product and data-model decision, not a routine dependency cleanup.

However, the dossier says `VCS_ENABLED=false` in the production shell. The library existing in the repository is not evidence that the product's version-control functionality is operational.

Before enabling it, qualify the actual user-facing operations:

- Create and inspect a version.
- Restore a prior version.
- Create and switch branches.
- Clone a branch or version.
- Merge with explicitly resolved conflicts.
- Reject stale-head updates.
- Recover safely after interruption.
- Preserve project bytes and history during failed operations.

Do not change JSON persistence to SQLite merely because SQLite may be more familiar, and do not replace the VCS engine with Git without a documented decision. Neither is justified by this report.

### 3.G ONNX and AI masking

This verdict needs particularly careful language.

The typed `ort` integration is a positive engineering improvement over raw FFI. But the report establishes that there are no ONNX checkpoints in the repository, SAM 2.1 cannot be tested against the actual neural model, and EfficientSAM, MobileSAM and Cutie are currently manifest-only entries.

So the accurate description is:

- The typed ONNX runtime foundation is implemented.
- The SAM 2.1 execution path is present in code.
- Neural segmentation is not qualified in the current checkout.
- The additional model entries are not complete operational features.

Keep the typed runtime integration, but do not expose the unimplemented models as available product choices.

The runtime DLL also needs attention. Finding a compatible DLL under `C:\Windows\System32` on this development machine does not guarantee that the application will work on a clean customer machine. Package or otherwise explicitly manage the supported ONNX Runtime version, then test DirectML and CPU fallback on clean Windows environments.

Before claiming masking quality, obtain approved model weights and verify their distribution terms, then run labelled segmentation tests measuring IoU, boundary quality and temporal stability. Do not invent quality results from the analytical fallback tests.

---

## 4. The other concrete problems that must not be lost

The dossier is an architecture inventory, not a complete record of user-facing defects. The following items are already documented in `docs/NEW_FINDINGS.md` and are **not** resolved by any of the consolidation decisions above. They are listed here so that the architecture work does not absorb or bury them.

### 4.1 In/Out, loop and export range are three different things

The earlier assessment traced a definite export-range defect. The defect is still present in the working tree:

- `apps/editor-ui/src/features/editor/export-workspace/export-client.ts:161-162` sends `rangeInMs: 0` and `rangeOutMs: Math.max(0, source.durationMs ?? 0)` — explicit full-source values.
- `apps/desktop/src-tauri/src/commands/export.rs:640-641` applies `range_in_ms.or(project.ui.mark_in)` and `range_out_ms.or(project.ui.mark_out)` only when the request leaves the fields absent. Because the workspace sends actual numbers, the saved marks are never consulted.
- The quick-export path (`tauri-export-adapter.ts:153`) computes the range from `snapshot.startFrame` instead. So the same timeline exports two different ranges depending on which route the user chose.

The uncommitted work in `use-timeline-events.ts`, `source-monitor-store.ts`, `reducer.ts`, `timeline/header.tsx` and the untracked `timeline-in-out-reliability.test.ts` addresses mark inversion, clamping and undo/redo. That is necessary, but it does not fix the export-range contract.

Required:

1. Replace `Option<f64>` millisecond pairs with an explicit `ExportRange` selection (`EntireSequence`, `SequenceInOut`, `WorkArea { start, end }`, `Custom { start, end }`) resolved once to integer frame indices and the sequence's rational frame rate.
2. Route every export entry point through that one resolver.
3. Keep loop/playback-range behaviour explicit (a Play In-to-Out mode), not silently coupled to mark placement.

Acceptance: In = frame 15, Out = frame 135 → exactly 120 frames beginning at frame 15, confirmed by `ffprobe`, identical across all export routes.

### 4.2 Pre-bake cache: the bar and the invalidation key

Two separate defects, neither caused by the absence of proxies:

- **Bar crosses the markers.** Fixed canonical chunks are drawn without clipping to the selected range. Keep whole-chunk caching; clip only the displayed progress to the In/Out intersection.
- **"Dependency hash moved during bake".** The invalidation identity is broader than the pixels in the chunk. Playhead movement, zoom, selection, panel visibility and unrelated edits outside the dependency interval must not invalidate a baked chunk; content changes that affect the chunk must.

A chunk may display Ready only when the artifact exists, validates, matches the canonical interval, its dependency hash is current, and the commit completed. This is a cache-contract problem, independent of the preview-cache/proxy distinction in §3.A.

### 4.3 4K playback and the honesty of its telemetry

The dossier's own AB 4K preview evidence must not be reported as "4K plays fine":

- 20 frames × 5 runs, 100/100 delivered, p50 render 7.395 ms, **mean 326.9 ms**, decode p50 0.737 ms but **p95 1.917 s**.

At 25 fps the frame budget is 40 ms. A mean of 326.9 ms is roughly eight budgets. The p50 describes the easy frames, not the experience. Any future playback claim must report P50, P95 and maximum together, plus decoder restarts, underruns and overruns.

Also:

- Do not label the difference between published and streamed frames as "dropped frames" without frame IDs — latest-wins coalescing is legitimate.
- `OCTAVIUS_HWACCEL=none` was in effect for the measured run. That run does not prove the GTX 1650 hardware path is inadequate; the hardware path is unqualified. Note that `decoder_policy.rs` demotes hardware decoders after an abnormal session, so hardware qualification is a gate, not a switch.
- The 8 GB host was near critical memory pressure (roughly 475–520 MiB available). Adding queue depth makes this worse, not better.

### 4.4 Import latency and audio conform

- Import: 5.47 s cold vs 2.51 s warm; probe 4.26 s cold vs 0.43 s warm; copy+hash stable at ~1.1–1.2 s. Cold probe cost dominates; do not remove content hashing to make import look faster.
- WAV extraction completed 5.55 s after import, ~8 MB for 43 s. At 48 kHz stereo 16-bit that size is normal (≈192 kB/s). The problem is the workflow: a serialized native extraction lane, plus a browser fallback that can fetch an entire video for `decodeAudioData`.

Required: hash-keyed probe metadata reuse, a native background conform with waveform peaks generated separately and cached by content hash and format, progress that does not block placement or playback, and the original source audio kept authoritative. This is EO09/EO14 work, not a reason to replace the extractor library.

### 4.5 Text style state, preview parity and slider latency

- Preset application must be a **complete replacement**, including explicit `false`/zero for disabled properties, with a stated precedence order (base preset → clip override → word override → animation at frame).
- Preset cards are DOM/CSS; the Program Monitor is the Rust renderer. That structural gap is why a card can look correct while the video differs. Preset thumbnails should be produced by the same renderer that produces the frame.
- Slider drags currently travel `UPDATE_CLIP → snapshot rebuild → full render → transfer`. During a drag, use a transient draft, a bounded refresh rate and cached shaping; commit one command and one undo step on release.
- A control the active renderer cannot honour must not be presented as working.

### 4.6 Keyframes and vector masks: engine exists, interaction does not

- The keyframe engine (typed tracks, binary-search segments, Bézier handles, easing, typed values) exists. The reported problem is navigation: basic keyframing requires switching between Effect Controls and Keyframes/Curve tabs. Inline per-property keyframe controls plus the existing curve view for advanced work is the target. The older note that keyframe time is float milliseconds while sequence time is rational should be checked during snapping work.
- Pen Mask is a geometry editor and must not depend on the neural model: on-canvas anchors and handles, add/delete point, path selection, feather, invert/add/subtract, and frame-based shape animation. Store paths in normalized source-frame coordinates and hit-test through the same source→monitor transform used to draw them.
- Neither of these is unlocked by the typed `ort` work in EO13-Mask. They are separate acceptance items.

---

## 5. What would count as proof

The existing Octavius quality matrix already names PSNR, ΔE2000, WER, IoU, temporal flicker, audio null tests and frame-exact export verification. Those tests must be connected to real desktop measurements, not treated as a substitute for them.

| Subsystem | Required measured result |
|---|---|
| 1080p30 preview | Less than 1% genuine dropped frames |
| 4K original playback | Decode mode, cadence, drops, restarts and RAM pressure reported |
| 4K proxy playback | Stable target-frame delivery without recurring decoder starvation |
| Seeking | P50/P95/max seek-to-present latency, cold and warm |
| Audio/video sync | Click-and-flash measurement, sustained drift below one frame |
| Export range | Exact start frame and frame count confirmed by `ffprobe`, same on every route |
| Preview render cache | Valid chunks reused; unrelated edits do not invalidate them |
| Text rendering | Same output from preset renderer, Program Monitor and exported frame |
| Colour | Reference patches, ΔE2000, preview/export PSNR |
| Caption recognition | WER/CER and word-boundary timing against human transcripts |
| AI masks | Labelled-sequence IoU, boundary F-score, temporal flicker |
| Long-session stability | Memory and resource telemetry over a multi-hour session |

These are proposed Octavius acceptance targets where appropriate, not claimed to be Adobe or Blackmagic official pass/fail specifications.

Protocol: record build, commit, machine configuration, source media, frame rate, codecs, active decoder, proxy mode, effects and preview resolution. Run at least five comparable trials. Report P50, P95 and maximum. Keep cold and warm runs separate.

The most important process change is to stop treating a successful test command as proof that the user workflow is good. A feature needs three separate results: code correctness, operational reliability and actual desktop interaction quality.

This also exposes a CI gap: only `bridge-wiring-gate.yml`, `canonical-parity.yml` and `engine-workspace-gate.yml` exist. The suites that would catch the known defects — production-backend text, GStreamer integration, live model tests, WebView2 interaction — are opt-in or absent. Adding a gate is not an architecture change; it is the cheapest way to stop the same defects returning.

---

## 6. Decisions that still need evidence

None of the following is decided by the dossier, and none should be settled by preference:

| Decision | Missing evidence |
|---|---|
| GStreamer vs FFmpeg export decode | Controlled A/B on identical media and frame requests: timestamps, pixel differences, seek accuracy, P50/P95/max, restarts, memory, process count |
| Proxy codec and profile | 1080p and 720p proxy benchmark against 4K originals on the GTX 1650 host: decode, seek, memory, quality, size |
| GStreamer plugin closure | Runtime plugin-load trace against a supported-format corpus, plus per-plugin `License` audit |
| FFmpeg distribution | Legal decision on shipping a GPLv3 build, or a replacement build/policy |
| ONNX Runtime and model weights | Bundling strategy, clean-machine test of DirectML and CPU fallback, checkpoint licence verification |
| Hardware decode | Qualification with acceleration enabled; behaviour after `decoder_policy` demotion |
| Three Cargo workspaces | Measured build/dependency cost of the current split before any merge |
| `craft-audio` removal | Exact WAV/BWF behaviour required, replacement, Audio Lab and export verification |
| TypeScript reducer narrowing | Measured IPC latency and a full Rust/TS parity suite |
| VCS product status | User-facing operation tests, or an explicit decision to enable, replace or retire |
| OCIO | Deferred until EO08/EO12 establish the frame contract; not a prerequisite |
| SQLite persistence | No evidence it solves a current defect; deferred |

---

## 7. Recommended next actions, in the existing order

1. **Do not start a new architecture phase.** EO03-TEPA-A remains the active gate and its owner closes it.
2. **Coordinator reconciles the control documents** with the tree: branch and HEAD, 43 modified / 1 deleted / 20 untracked entries, the uncommitted EO13/EO14/EO16 work, and KI-18 (master limiter) which the dossier shows is stale. This assessment does not edit them. Note that the phase files for EO04–EO18 exist but are placeholder stubs carrying unapproved provisional topics; that is consistent with `NOT DEFINED`, not evidence of scope.
3. **Then resume EO03-CRAFT**, subject to the TEPA/EO03B gate.
4. **Sequence the architectural work as already written:** EO08 frame contract → EO12 colour; EO09 proxies; EO10/EO13-FX capability registry and no silent fallback; EO11 Skia parity and production-backend tests; EO14 audio device and loudness evidence; EO15 reducer narrowing; EO16 live E2E; EO17/EO18 acceptance criteria.
5. **Items that are independent, low-risk and contract-level** and could be authorised separately without waiting for an architecture phase: the export-range type and resolver; clipping the pre-bake bar to the selection and narrowing the invalidation key; running the text suite under `NER_TEXT_BACKEND=skia` in CI; preset style replacement with an explicit disabled state; the dead-code removals only after a clean build proves they are unused.
6. **Do not do yet:** remove GStreamer, FFmpeg, Skia, the CPU renderer, `ner-color`, `ner-audio`, `soundcraft-dsp` or RNNoise; merge the Cargo workspaces; prune GStreamer plugins to the seven required elements; adopt OCIO; expose manifest-only AI models; claim 10-bit/HDR from a 10-bit export setting; treat line count as proof of removability.

---

## 8. Final verdict

The dossier is a competent source inventory and a useful map of what is load-bearing. Its PASS means the investigation was completed.

The architecture is **not** the cause of every important defect. Three of the most visible problems — the Export Workspace ignoring In/Out, the pre-bake bar and invalidation key, and preset style properties surviving replacement — are contract and state bugs. They need no framework change, no new dependency and no removal decision. They are cheaper and more valuable than any replacement.

The genuinely architectural items are narrower and deserve the gates already assigned:

- the 8-bit frame and grading contract (EO08 → EO12);
- the absence of source proxies (EO09);
- the CPU/GPU capability asymmetry and the silent cross-dissolve fallback (EO10 / EO13-FX);
- production-path test coverage, especially Skia and the desktop interaction layer;
- packaging size and licence compliance for GStreamer and FFmpeg;
- unqualified claims: 4K playback, AI masking quality, 10-bit/HDR output, loudness.

The correct stance is: keep everything that is load-bearing, fix the contracts first, measure before consolidating, and adopt no new framework. Compilation is not completion, and a passing test suite is not a qualified editor.
