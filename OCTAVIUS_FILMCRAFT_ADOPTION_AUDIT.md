# Octavius Studio × FilmCraft — Adoption, Compatibility, and Integration Plan

**Review date:** 9 October 2026  
**Scope:** Supplied Octavius React/Tauri/Rust context bundles, the FilmCraft Rust workspace bundle, and the previous Octavius system-analysis handbook.  
**Purpose:** Selectively adopt working implementation from FilmCraft into Octavius without rewriting the editor or changing its UI.

> **Evidence boundary.** This is a source-bundle architecture review, not a checkout build. I did not run Cargo, the Tauri app, the React application, or real-media renders in this session. “Exists in source” is not the same as “passes through the production UI end to end”. All integration recommendations below are proposals to verify against a working checkout.

---

## 1. Executive decision

### Recommendation

**Adopt FilmCraft as a donor of lower-level native capabilities, not as a second editor and not as a wholesale replacement for Octavius’s project/runtime.** Keep the current Octavius interface, timeline, command/store model, Slint/Tauri shell and existing user workflow. Introduce narrow adapters between Octavius’s project/evaluation/render contracts and the FilmCraft components selected for reuse.

The highest-value sequence is:

1. **Make asset identity and import deterministic.** Confirm that every ingested file becomes one durable native asset and that its path/ID is shared by preview, thumbnails, audio and export.
2. **Make preview decode the same assets the importer registered.** Add a decoder-provider boundary and verify seek, pause, scrub, playback, source eviction and error reporting.
3. **Make export use the same source resolver and frame semantics as preview.** Preflight all assets and codecs, render all required frames, mix audio, encode/mux, validate the result and only then mark the job complete.
4. **Adopt FilmCraft’s codecs/containers and encoder pieces behind adapters.** Prefer those crates over a new one-off decoder/muxer implementation if their licenses, build constraints and interfaces fit the Windows/Tauri target.
5. **Port high-value effect/transition algorithms one at a time.** Start with Ultra Key and the missing transition kernels; map IDs/parameters into Octavius’s current registry and prove preview/export parity before exposing the controls.
6. **Bring in masks, tracking, advanced colour and audio DSP after the frame and asset paths are stable.** Those features need more than an algorithm copy: their data models, time evaluation, UI editing and export paths all have to agree.

### Why not copy FilmCraft wholesale?

The two projects have different authorities for project state, time, effects, media identity, rendering and audio. FilmCraft’s workspace is layered and UI-independent beneath the front ends, which is excellent for selective adoption, but its project model and renderer are still not binary-compatible with Octavius’s `octavius-core`, `ner-*`, Tauri IPC and web UI.

A wholesale replacement would implicitly change the editor’s timeline semantics, serialization, undo/redo, effect parameter IDs, text layout, audio model and preview UI. That violates the stated requirement to adopt implementation **without breaking the editor or changing its UI**.

### Short compatibility verdict

| Area | Reuse value | Compatibility | Recommendation |
|---|---:|---|---|
| Media decode + container parsing | Very high | Adaptable; source/frame interfaces differ | **First FilmCraft code candidate** after inlet contracts are audited |
| Import UI / Project panel | Low | Not compatible with Octavius UI | Keep Octavius UI and ingest commands |
| Media probing + asset metadata | High | Some existing Octavius code overlaps | Keep current single ingest/asset authority; compare metadata coverage with FilmCraft |
| Preview frame scheduling | Medium | Different playback/session APIs | Keep Octavius transport/UI; reuse algorithms or decoder source only |
| Export encoders/muxers | Very high | Adaptable; output frame/audio contracts differ | **Second FilmCraft code candidate** after reliable native-source resolution |
| Whole FilmCraft export job/project exporter | Medium | Strong schema/session mismatch | Do not call it directly on an Octavius project; reuse its lower-level export components |
| Effects (pixel algorithms) | High | Requires parameter, pixel-format and ordering adapters | Port selected effects incrementally |
| Transitions | Very high | Timing and parameter mapping required; CPU-only source path | Port missing kernels and easing with image-based tests |
| Ultra Key / colour/luma key | Very high | Algorithm is useful; CPU and pixel semantics need adapters | Strong early feature candidate after export/preview stabilisation |
| Masks + mask tracking | High | Model and coordinate-system mismatch | Later phase; adopt model/algorithms in slices |
| Audio DSP | High | Audio graph, block processing and parameter IDs differ | Later phase after audio asset identity and export parity are stable |
| FilmCraft UI, engine/session, project schema | Low for current goal | Would replace current architecture | **Do not adopt** |

---

## 2. What the supplied material represents

There are three relevant layers, and they must not be conflated.

### A. Octavius web/editor layer

The supplied `apps` bundle includes the React editor and its native bridge. The UI has its own canonical TypeScript project/store, panels, media library, effects/transition controls, player chrome, caption/text controls and export controls. The current Program Monitor path is designed to keep the existing React/HTML UI while using a native rendered frame surface in the desktop shell.

Useful current files include:

- `editor-ui/src/store/upload-store.ts`
- `editor-ui/src/features/editor/bridge/native-ingest.ts`
- `editor-ui/src/features/editor/bridge/native-media-client.ts`
- `editor-ui/src/features/editor/bridge/native-asset-url.ts`
- `editor-ui/src/features/editor/player/native-preview-driver.ts`
- `editor-ui/src/features/editor/player/native-preview-scrub.ts`
- `editor-ui/src/features/editor/player/native-preview-driver.ts`
- `editor-ui/src/features/editor/render/tauri-export-adapter.ts`
- `editor-ui/src/features/editor/store/use-download-state.ts`
- `editor-ui/src/features/editor/panels/project-panel.tsx`

The UI layer should remain the presentation and interaction authority. Import or export adoption should be behind the existing bridge rather than implemented by changing the Project panel.

### B. Octavius native runtime

The supplied `rust` bundle contains Octavius-specific crates, including:

- `octavius-core`: project model, registries, commands, history, masks, keyframes, transitions, audio and colour state.
- `octavius-media`: file-kind registry, media probe, content hashing, thumbnail extraction, asset registry and source resolution.
- `octavius-playback`: scene evaluation, effect/transition/text/colour chains, media provider use, preview and export frame flow.
- `octavius-app`: native shell operations for media, timeline, keyframes, text, audio, persistence and export state.
- `ner-decoder`, `ner-renderer`, `ner-evaluation`, `ner-audio`, `ner-encoder` and `ner-muxer` runtime dependencies referenced by the Octavius crates.
- The native export runtime under `export/`, including content-addressed asset staging and export jobs.

This layer currently owns Octavius’s media-source contract and frame rendering path. It is the integration surface for FilmCraft code.

### C. FilmCraft donor workspace

The supplied `filmcraft-main` bundle contains a separate Cargo workspace. Its valuable code is below the UI layer:

- `crates/time`, `geom`, `color`, `frame`, `media`, `project`, `text`, `audio-dsp`
- `crates/codecs` and the individual codec/container crates
- `crates/render`, `crates/gpu`, `crates/export`
- `crates/engine`, `crates/ui-egui`, desktop/CLI/web front ends

FilmCraft says that its core codecs/containers are implemented in Rust against public specifications, with FFmpeg used as an external test oracle rather than shipped as the runtime implementation. The repo describes the code as dual-licensed MIT or Apache-2.0, while fonts, icons, images and brand assets retain their own terms. This makes code reuse possible in principle, subject to preserving notices and checking each dependency/asset license.

### D. Additional supplied files

- The previous Octavius analysis report is useful as a source map and contains the older N0–N13 fidelity findings. The new bundles include further import/preview wiring, so earlier findings must be checked against the newer snapshot rather than copied forward as if nothing changed.
- Two power-word-detection bundles describe a separate caption-analysis service. It is not a media decoder or video renderer. Keep it outside the low-level input/render/export runtime; connect its output later through the existing caption/transcript interfaces.
- The typed `native/cef-host` context lists CEF host files, but the bundle says each source file was skipped/unsupported and contains no implementation bodies. It cannot establish a viable import/export or render integration API. CEF is not a prerequisite for the media pipeline described here.

---

## 3. Current Octavius inlet: what exists and what must be proven

### 3.1 Native import is already present in the latest supplied UI bundle

The newer `upload-store.ts` source describes a **native-only import path**:

1. The webview receives the chosen `File`/`Blob`.
2. `native-ingest.ts` divides it into 1 MiB chunks instead of sending one huge IPC payload.
3. The chunks pass through `octavius_ingest_blob_*` IPC endpoints.
4. The native shell stages bytes to a temporary file and finishes the transaction only when all chunks arrive.
5. The shell moves the complete asset into project-owned, content-addressed storage, probes actual metadata and registers the media row.
6. The UI receives the imported identity/path and uses a native asset-protocol URL, not the original `blob:` URL.

That is the right shape for a desktop editor. It avoids two competing copies and avoids making the native renderer depend on a webview-only object URL.

**However, the existence of this code does not yet prove every media creation path follows it.** The review must enumerate direct file import, drag-and-drop, URL/Pexels downloads, extracted audio, image/audio stills, proxies and relink/reconnect. Any code path that creates a `blob:` clip without also ingesting it natively can still render black or make export fail.

### 3.2 The shared source resolver is an architectural strength

`octavius-media::resolve_media_source` is documented as the common interpretation for `details.src`. It supports Tauri asset protocol URLs, `file://`, `runtime://sha256:` and plain paths/relative paths. It rejects `blob:` intentionally because a blob URL refers to data inside the webview, not a file the native decoder can open.

Keep this as the single authority. Do **not** add independent path-parsing logic inside the preview decoder, audio mixer, thumbnail code and export code. Each of those should call the resolver or consume the same resolved asset descriptor.

The resolver should make source failures explicit. A missing file should become a media error associated with an asset ID, not a fabricated path, silent black frame or misleading “export succeeded” status.

### 3.3 The remaining import risks

#### Risk 1 — ingress paths are not uniformly native

The UI source explicitly notes that failed native ingestion of extracted audio can leave the companion audio clip as a blob and make native playback silent. This is especially dangerous because the video clip may be muted while the extracted-audio companion is the only audible clip. The same rule applies to remote media and other generated files.

**Required change:** introduce or enforce one `ensureNativeAsset(File/Blob, sourceName)` call used by every clip-producing path. It should return a typed result containing the stable asset ID, native path/reference, original display name, size, media kind, probe metadata and any warnings. Do not let `addFileToTimeline` create a native clip from a blob-only record.

#### Risk 2 — the extension/MIME list can disagree with the decoder

The source includes a central format registry through `ner_decoder::formats`, which is the right place to unify recognized file kinds. Import acceptance, decoder routing, audio routing and export availability should all derive from that same list. An extension is a hint; probe/container sniffing decides what the file actually contains.

#### Risk 3 — metadata defaults can make bad edits

The current timeline insertion code has sanitization for missing duration/FPS/dimensions. That may keep UI geometry finite, but fallback values such as 30 fps or 1920×1080 must not be mistaken for measured source metadata. An unknown fps/duration should stay explicitly unknown until a reliable value is obtained, while any provisional UI size remains marked as a UI fallback.

#### Risk 4 — imports must survive reload

A successful import should survive a full application restart. The project must refer to a durable native asset identity/path, not a page-session blob URL or an incidental temporary file. Test path relocation and missing media recovery separately from same-session playback.

#### Risk 5 — expensive operations must not hold project locks

The native preview provider source explains that decoder opening can spawn processes and should happen outside store/project locks. Preserve that rule regardless of whether the decoder is FilmCraft or `ner_decoder`.

### 3.4 Import recommendation

**Do not replace Octavius’s import panel or its native ingest transaction. First complete the path contract and tests. Then put FilmCraft’s decoder/container stack behind the native source/provider boundary.**

This is the lowest-risk path because FilmCraft is a reader/decoder capability donor; the Octavius library, clip model, UI and source IDs remain unchanged.

---

## 4. Current Octavius preview and playback path

### 4.1 Keep the current monitor UI

The current `NativePreviewSurface` is a rendering surface within the existing monitor UI. The surrounding React chrome—zoom, guides, grid, drawing overlay, transport and interactions—remains in place. Do not replace it with FilmCraft’s egui monitors or workspace UI.

### 4.2 Preview has two distinct delivery modes

The source separates:

- **Streaming frames during playback**, delivered by the native preview stream.
- **On-demand render at a specific timestamp** for paused seek/scrub/step-frame.

`native-preview-scrub.ts` coalesces requests: at most one native render is in flight and only the latest target time is retained while waiting. Preserve this. A scrub UI that queues every intermediate frame request will feel unreliable even when the underlying renderer is correct.

### 4.3 Native source/provider cache

The `media_providers.rs` source describes a cache that:

- Collects media source strings referenced by the current project.
- Resolves them through `octavius_media::resolve_media_source`.
- Opens decoders outside store locks.
- Remembers failures so a broken source is not reopened every frame.
- Evicts providers for assets no longer referenced by the project.

This is exactly the boundary where FilmCraft’s decoder can be integrated. The adapter should convert a FilmCraft source/provider into Octavius’s frame-provider interface and preserve seeking/cache semantics. It should not own editor state, timeline edits or monitor chrome.

### 4.4 Frame correctness is more important than simply returning a frame

A native preview is correct only if it renders the requested timestamp and includes all expected media layers. The app already has a useful pattern of reporting which source clips were skipped because they could not resolve. Keep that diagnostic and make it structured enough to say:

- source/asset ID;
- the stored locator type;
- resolver outcome;
- decoder opener selected;
- open/decode failure class;
- timestamp/frame requested;
- whether retry is possible.

This will help distinguish a decoding issue from an unresolved path, missing provider, stale preview frame, or an evaluation/render bug.

### 4.5 What can be adopted from FilmCraft for preview

**Adopt selectively:** codec/container openers and a path/source-backed reader, then adapt FilmCraft video/audio samples to Octavius frames/audio sources. Consider the FilmCraft hardware decode abstraction on Windows only after a reliable CPU decode path is proven; the source documents Media Foundation/D3D11 H.264/HEVC on Windows and VideoToolbox on macOS, with fallback to FilmCraft’s decoders.

**Do not adopt initially:** the FilmCraft timeline evaluator, FilmCraft `Session`, its playback clock, its complete render plan, egui UI, WebAssembly worker scheduling, or its project store. Those would make two systems compete to answer “what frame should be shown now?”.

---

## 5. FilmCraft’s media ingest and decoder capabilities

### 5.1 Why its codec layer is a strong donor

FilmCraft’s `filmcraft-codecs` crate is described as a hub over independent container and codec crates. The source bundle lists built-in support including:

- **Video decoding:** H.264/AVC, HEVC/H.265 (Main/Main 10), VP9, AV1 (Main), ProRes, DNxHD/DNxHR, MJPEG and MPEG-2/MPEG-1 video.
- **Audio decoding:** AAC-LC, Opus, AC-3, MP2 and additional MP3/FLAC/ALAC/Vorbis/PCM paths, with some audio formats provided through the unmodified Symphonia dependency.
- **Containers and source types:** MP4/MOV, Matroska/WebM, MXF OP1a/OP-Atom, MPEG transport/program streams, Ogg and image sequences; still image support includes PNG/JPEG/GIF/WebP/TIFF/BMP.
- **Seeking and reading:** container indexes and sample-level reads for large MP4/MOV and Matroska sources; it is not designed to load every multi-gigabyte video into memory in one operation.

FilmCraft’s browser `BlobReader` path is asynchronous and has a 384 MiB LRU cache with 1 MiB chunks and read-ahead. The source says large Matroska/WebM files can take longer to open because the format path scans cluster headers. That browser strategy is useful reference material but is **not** the correct transport for Octavius’s native file path; Octavius already stages the source to disk and should use file-backed range reads.

### 5.2 Reuse the lower layer, not `file.import`

FilmCraft’s `file.import` command adds an item to the FilmCraft project model. Calling that command cannot register the source in Octavius’s `MediaAsset`, because IDs, item ownership, persistence and project structure differ.

The appropriate reuse boundary is one of these, in descending preference:

1. `filmcraft-codecs` openers/readers/decoder factories behind an Octavius `FrameProvider` adapter;
2. lower-level individual codec/container crates if `filmcraft-codecs` imposes too much unrelated coupling;
3. selected format parsers or decoder paths copied into an Octavius-owned crate only if direct Cargo dependency use is blocked by platform/build/API constraints.

Prefer a Cargo dependency/workspace integration over source copy when feasible, so upstream fixes and attribution are easier to track. Before selecting it, verify target OS support, `Send`/`Sync` requirements, memory ownership, random-access seeking, cancellation, and licensing of all transitive dependencies.

### 5.3 Hardware decoding: phase two, not the first fix

The FilmCraft source documents a `platform` abstraction for macOS VideoToolbox and Windows Media Foundation/D3D11 H.264/HEVC hardware decode, with transparent fallback to software decoders. That is a potential performance improvement for long clips and high-resolution preview.

Do not start here. Hardware decode cannot repair a `blob:` path, stale frame scheduling, incorrect time mapping or a missing provider. First establish source resolution and the CPU reference path. Then add hardware decode behind the same interface and compare output with software decode.

### 5.4 Known limitations to retain in the risk register

The FilmCraft documentation itself calls out that real-world camera and phone files are less tested than conformance streams and that Windows/Linux get less testing than macOS. It also says camera RAW and E-AC-3 are not implemented in the supplied snapshot. Do not advertise broad codec support solely because a codec name exists in the registry; create a format/corpus matrix and test actual examples from the intended user base.

---

## 6. The export outlet: what should move and what should stay

### 6.1 Current Octavius export architecture

The current UI adapter has both a Tauri IPC path and a legacy WebSocket transport. `resolveExportTransport()` still defaults to `legacy-ws` unless the `octavius.exportBackend` flag selects `tauri-ipc`. The Tauri adapter says the Rust shell resolves media paths itself and returns a filesystem path for the rendered output. The current native project is the source of truth for the export job; the UI snapshot supplies some settings such as size/fps.

The prior Octavius analysis also records that the native export pipeline renders per-frame through the shared native monitor renderer and mixes audio before encoding/muxing, but the clean-environment audit found an external FFmpeg resolution dependency in the current native MP4 muxing path. Treat that as a packaging/reproducibility defect until proven otherwise in the current checkout.

### 6.2 FilmCraft’s export capabilities

FilmCraft describes a headless export engine with background jobs, progress, cancellation and an export queue. The general path is:

1. Resolve preset/settings/range into export settings.
2. Render every output frame at the requested output frame rate.
3. Fit/composite overlays and apply any output limiter.
4. Mix audio at the output rate and appropriate channel count.
5. Encode sequentially and mux video/audio.
6. Expose job status/result and allow cancellation.

The supplied bundle documents these output families:

- H.264 + AAC in MP4/QuickTime;
- ProRes, DNxHR and MJPEG in MOV;
- MXF OP1a and OP-Atom variants;
- PNG/TIFF/BMP image sequences;
- animated GIF, WAV and AIFF.

Its documentation also says HEVC and AV1 export are not available in the snapshot; hardware H.265 is a platform-specific exception in the platform layer. Check the actual format registry/build and do not rely only on README descriptions.

### 6.3 What to adopt from export

Do **not** hand FilmCraft an Octavius project and expect `filmcraft_export::Exporter` to work. It expects FilmCraft `Project` / `Sequence` data, its own exact tick time base, its own track/item representation, effect instances and render-plan contracts.

Adopt at lower levels:

- a built-in H.264 encoder and AAC encoder if they meet quality/performance goals;
- MP4/MOV muxing and packet timestamp handling;
- ProRes/DNxHR/MJPEG/image-sequence writers if those formats are desired;
- proven export-job ideas (immutable snapshot, progress stages, cancellation, temp output, validation);
- codec/format test infrastructure and golden checks.

Keep the Octavius export job interface and UI, map its native project into the existing `render_monitor`/audio-snapshot pipeline, and pass normalized RGBA frames/PCM samples into a selected encoder/muxer adapter.

### 6.4 The correct export contract

Export should be a deterministic consumer of the same frame evaluator and render pipeline used by the Program Monitor—not a second, reduced rendering implementation.

The contract should be:

`Project snapshot + Asset resolver + Time/frame mapper → evaluated frame → render RGBA → audio PCM → encoder/muxer → validate → finalize output`

Required rules:

- Take an immutable render snapshot at the start; editing while exporting cannot mutate frames mid-job.
- Resolve all media before allocating a long export, or report a preflight list of unresolved sources.
- Preserve the exact time domain at each boundary (Octavius timeline ms, frame index, source time and audio sample position).
- Render **every required frame**, including transitions, keyframes, text, masks, colour and effects.
- Mix the matching audio time range and sample count, including resampling, gain automation and clip/track effects.
- Write to a temporary output, finalize the container, check it can be reopened/decoded, then atomically promote it to the requested path.
- Cancellation must stop decode/render/encode, release handles and clearly report whether a partial file was discarded.
- “Done” means the container is complete and validation passes—not merely that the frame loop ended.

### 6.5 Prioritised export fixes

1. Remove ambiguity about which transport/backend is in use; log it and surface the selected backend in diagnostics.
2. Ensure import stores a durable native source and that export uses exactly the same canonical resolver.
3. Make FFmpeg usage explicit. Either bundle/manage the required executable deterministically or adopt FilmCraft’s built-in encoders/muxers. Do not depend on whichever executable happens to be on PATH.
4. Run a codec/container preflight before render work begins.
5. Build tests that compare frames from the preview and export pipeline at the same timestamps.
6. Validate duration, frame count, frame rate, dimensions, audio channels/sample count and decodeability of the completed file.

---

## 7. Effects: how to adopt implementations without creating another effect system

### 7.1 FilmCraft’s effect architecture

The bundle describes a registry in `crates/project/src/effect.rs` and CPU implementations in `crates/render/src/effects.rs` / `crates/render/src/vfx/`. The Effects and Effect Controls interfaces are generated from registry definitions; the renderer uses a match/dispatch path. The standard image representation is **linear-light, premultiplied RGBA f32**. Spatial effect parameters must scale to working resolution. The GPU path is not automatically equivalent: common effects can run on CPU or be explicitly implemented as GPU `FxOp` operations with WGSL passes and CPU-vs-GPU parity tests.

That makes FilmCraft’s code useful, but it is not a drop-in effect plugin API for Octavius. Each adopted effect needs a mapping from the FilmCraft parameters and image conventions into Octavius’s parameter registry and render contract.

### 7.2 The adoption unit must include the complete effect contract

For every selected effect, bring over or implement all of these together:

1. Stable effect ID (with alias/migration rules if it differs from Octavius’s ID).
2. Parameter schema: types, defaults, ranges, units, colour encoding, choices, animatability.
3. Parameter evaluation at source/clip/sequence time, including keyframe interpolation.
4. Pixel algorithm plus explicit input/output alpha and colour-space conventions.
5. UI registry mapping so the existing Effects panel renders the appropriate controls without changing layout.
6. Undo/redo persistence and project round-trip tests.
7. Preview/export shared implementation or pixel-equivalence checks.
8. CPU performance limits and, only where justified, an accelerated backend.

Do not add only a registry name. A registered effect with a missing renderer is the same kind of failure as a transition that silently becomes a dissolve.

### 7.3 Effects adoption tiers

**Tier A — straightforward pointwise effects:** brightness, contrast, saturation, exposure, temperature, tint, invert, levels and similar effects. These are the easiest to adapt if parameter and colour-space semantics are explicit.

**Tier B — multi-pass/spatial effects:** Gaussian blur, sharpen, glow, glint, noise, distortion, corner pin and other effects involving neighborhoods, multiple frames or substantial intermediate buffers. These may work in FilmCraft’s CPU render path but can be slow at full resolution. Use low-resolution preview tiers only if parameter scaling is proven to match export.

**Tier C — graph/track-aware effects:** track matte, time echo, stabilization, masks, motion analysis and effects that depend on other clips/frames. These need more of the evaluation/scene dependency model. Do not force them through a single-image `apply(image, params)` callback if they require multi-track data.

### 7.4 GPU strategy

Do not port everything to GPU immediately. Use the CPU implementation as the correctness baseline first. For each adopted effect:

- make the CPU output testable and deterministic;
- wire it into Octavius’s render graph;
- add a neutral-parameter identity test and at least one known-value test;
- measure performance at a representative preview resolution;
- only then add a GPU path if the speed-up is material;
- compare CPU/GPU output under alpha, odd dimensions and edge cases.

FilmCraft’s convention that the GPU planner may pre-render layers with standard effects on the CPU can help you ship compatibility before a GPU rewrite. It is a correctness shortcut, not a guarantee of interactive speed.

---

## 8. Keying: Ultra Key and related effects

### 8.1 What FilmCraft actually contains

The bundle contains a real `ultra_key` implementation, not just a placeholder registry entry. The implementation uses a Y′CbCr/chroma-based model and describes matte generation, matte cleanup, spill suppression and colour correction stages. The registry exposes parameters including key colour, output mode (composite/alpha/color), setting, transparency, highlight, shadow, tolerance, pedestal, choke, soften and spill. Extended parameters cover contrast/midpoint, desaturation/range/spill luma and colour correction saturation/hue/luminance.

The source also includes `track_matte`, `color_key` and `luma_key` effect entries. The Ultra Key test includes a known-value case intended to ensure pure green becomes transparent while a neutral foreground remains opaque. The source review does not prove the algorithm’s visual quality on your real green-screen footage; it establishes that the algorithm and a test exist.

### 8.2 Compatibility work required

Before copying the function, answer these questions at the render boundary:

- Are incoming pixels sRGB/encoded RGB, linear RGB, straight alpha or premultiplied alpha?
- Does Octavius pass an 8-bit frame buffer, f32 linear-light data, planar YUV or a GPU texture?
- Where is alpha applied and un-premultiplied? Does the render chain preserve newly produced transparency through subsequent transforms and blending?
- Does the keyer run before or after colour effects, crop, masks, transform and opacity? That ordering changes the output.
- Does Octavius’s effect registry support grouped parameters and enum/choice values in the same way as FilmCraft’s?
- Are all key parameters animatable, and if they are, are they evaluated in clip-local time?
- Can preview and export execute the same keyer code at the correct frame resolution?

If Octavius uses a different buffer convention, adapting the math is mandatory. A naïve per-channel colour comparison could compile and still produce fringes, black edges or a halo after compositing.

### 8.3 Recommended first implementation

Add an Octavius effect ID such as `ultra-key` or a stable native equivalent, with a versioned map to FilmCraft’s `ultra_key` ID. Preserve the current UI shell. Port the CPU algorithm to the Octavius `ner-renderer` / effect dispatch boundary through a small adapter that converts parameter values and pixel format. Keep the first pass CPU-only for parity. Add a GPU implementation only after the CPU version matches and the full-res CPU cost is measured.

Do not claim Adobe compatibility or copy Adobe artwork/presets. FilmCraft describes itself as an independent clean-room implementation and is dual-licensed MIT/Apache-2.0; use the implementation under its actual license and carry the relevant notices.

---

## 9. Transitions: fixing the silent fallback problem

### 9.1 What FilmCraft offers

The supplied bundle documents 84 modern video transitions, 21 legacy transitions and 7 hidden obsolete transitions. They are procedural implementations grouped into wipe, motion, dissolve, lights, grunge and special modules. Shared primitives include scalar-field wipes with feather/border/anti-aliasing and textured 3D cards for flips/spins/cubes/folds. FilmCraft tests transition endpoints, continuity, finite/deterministic output, parameter sensitivity and direction differences; there are golden fingerprints/contact-sheet tools.

Important limits are also documented:

- There is no separate GPU transition path in the supplied implementation; transition layers are rendered on CPU.
- Morph Cut is described as a cross dissolve rather than face-tracked morphing.
- VR transitions are flat/equirectangular approximations rather than full spherical reprojection.
- Some Smart Tools/Text transitions are procedural stand-ins, not content analysis or real typed text.

Therefore the benefit is substantial, but not every label has a production-grade semantic implementation.

### 9.2 Octavius’s current transition defect

The previous Octavius audit found that 24 of 52 enabled native transition kinds silently fall back to cross-dissolve and that some transition easing does not match the TypeScript source. That is a user-facing correctness bug: the UI advertises a selected transition, but the renderer shows a different one.

### 9.3 Adopt by explicit capability mapping

For every transition ID in Octavius, maintain a capability record:

- `implemented` — dedicated CPU kernel, tested;
- `gpu-accelerated` — dedicated GPU path also tested;
- `cpu-only` — valid but possibly slower;
- `intentional-approximation` — the UI and docs say what it approximates;
- `unavailable` — cannot be selected or export is blocked/preflight warns.

**Never silently route an unsupported transition to cross dissolve.** If a migration file references a transition that is not yet supported, keep the ID and params in the project, mark the transition unavailable and report it visibly. This avoids destroying edit intent.

### 9.4 Transition adapter contract

The adapter must translate:

- transition ID and aliases;
- A/B source frame ordering;
- normalized progress and direction/reversal;
- duration/overlap/handles;
- all numeric, colour, enum and bool parameters;
- edge semantics at progress 0 and 1;
- easing function identifiers.

Transition progress should be clamped and finite. `p=0` must return A exactly, `p=1` must return B exactly, and the middle must reflect the requested transition. Tests must render the same synthetic A/B frames at p = 0, .25, .5, .75 and 1 for each supported transition.

### 9.5 Recommended first transition batch

Port the highest-ROI missing wipes, pushes/slides, zooms, iris/clock transitions and useful dissolves first. Leave the more expensive 3D card, grunge and specialised transitions for a second pass. Start with CPU correctness and use FilmCraft’s golden-fingerprint/contact-sheet idea. Only enable each registry item after its dedicated renderer and tests pass.

---

## 10. Masks, rotoscoping, tracking and other “extra features”

FilmCraft’s supplied design represents an effect mask as a closed cubic Bézier path in clip-pixel coordinates. Each mask has keyframable path, feather, opacity and expansion, plus invert and a combine mode (add/subtract/intersect/lighten/darken/difference). Coverage is evaluated through a signed-distance/falloff model. The implementation also documents a GPU mask path and a feature-tracking pipeline based on Shi–Tomasi features, pyramidal Lucas–Kanade optical flow, forward/backward checks, RANSAC and least-squares transforms.

This is valuable to adopt, but it has more integration dependencies than Ultra Key. In particular:

- The Octavius mask model must carry the equivalent path/tangents, invert, combine mode, feather, expansion and opacity.
- The monitor overlay needs to edit vertices and tangents and create ellipse/polygon/free-draw masks; the current UI must remain the same, so wire the current controls rather than transplanting FilmCraft’s monitor tools.
- The path must evaluate in the right coordinate space after crop/scale/rotation; clip-pixel and sequence-pixel masks cannot be conflated.
- Mask path keyframes need the correct time domain and interpolation semantics.
- Masked effects must blend the original/effected result correctly, while opacity masks must influence the layer at the proper compositing stage.
- Tracking is a background job that may produce many keyframes; cancellation, undo grouping and progress have to integrate with Octavius history/state.

**Recommendation:** implement mask support in this order: data model + serialization adapter → static mask CPU rasterization → effect masking → opacity masks → UI overlay wiring → mask path keyframes → tracker integration → optional GPU path. Do not copy tracking before the static mask is visually correct in preview and export.

Other effect families follow the same principle. For Lumetri/colour, reconcile the source colour space, transfer function, LUT representation, parameter domains and export colour metadata. For text/captions, the hard part is not only drawing glyphs; it is fonts, shaping, wrapping, baseline, monitor scaling, animation time and identical text layout in export. For audio, ensure the imported source identity reaches both waveform/playback and offline mix, and only then map FilmCraft DSP effect parameters into Octavius.

---

## 11. Compatibility risks that must be resolved at the boundary

### 11.1 Time: milliseconds vs ticks

Octavius’s editing model uses milliseconds and has an explicit clip-local versus timeline-time distinction for keyframes and source time. FilmCraft uses `Tick(i64)` at 254,016,000,000 ticks per second to represent frame/sample time exactly, with rational frame rates.

This is not an insurmountable issue; it is a conversion boundary. Use a single conversion module with named functions, not scattered `* 1000` or division expressions. Preserve rational frame rate and avoid converting frame identity through floating-point seconds more than once.

Suggested adapter surface:

```rust
fn octavius_ms_to_filmcraft_tick(ms: f64) -> Result<filmcraft_time::Tick, TimeError>;
fn filmcraft_tick_to_octavius_ms(tick: filmcraft_time::Tick) -> f64;
fn output_frame_to_octavius_ms(frame_index: u64, fps_num: u32, fps_den: u32) -> f64;
```

The function signatures are illustrative; pick types that match the real API. Every conversion should define rounding/snap behaviour and reject NaN/infinity/out-of-range values.

### 11.2 Time domains: timeline, clip-local and source/media time

An effect/transition kernel can be correct but still animate incorrectly if it receives the wrong time domain. Before using FilmCraft’s animated effects or masks, map:

- sequence/timeline time;
- clip-local time;
- source/media time after trim, speed, reverse, frame hold or time remapping;
- output frame index/rational fps;
- audio sample position.

The previous Octavius audit already found a native keyframe ingress bug where timeline milliseconds were passed to a primitive that expected clip-local milliseconds. Use that as a regression test for every new bridge. Do not port FilmCraft keyframe code without understanding which converted time it receives.

### 11.3 Frame representation, alpha and colour

FilmCraft’s CPU effects expect premultiplied linear-light f32 RGBA. Its keying math converts to an encoded colour representation for the artist-facing operation, then converts back. Octavius’s frame/provider/renderer contracts must be inspected before reuse; the supplied text bundle does not establish that the two runtimes use identical pixel representations in every path.

Create explicit conversion functions and test transparent pixels, semi-transparent edges, black/white, saturations, HDR/SDR transfer functions, and odd-sized frames. Do not assume that `RGBA` by itself specifies transfer function or alpha convention.

### 11.4 Effect identity and parameter schemas

Effect IDs are persistent project data. FilmCraft uses IDs such as `ultra_key`; Octavius uses its own registry and naming/parameter conventions. Preserve existing Octavius IDs whenever they exist; add aliases for imported or adopted donor IDs. Unknown effects must preserve stored data and report degraded rendering rather than being silently deleted.

A conversion table should map parameter IDs, defaults, units, enum ordinals and optional/new fields. Store a mapping version so future FilmCraft updates cannot silently change the interpretation of an old Octavius project.

### 11.5 Image dimensions and scaling

FilmCraft’s spatial parameters are expressed in full-resolution clip pixels and scaled by a render context when previews render below full resolution. Octavius has preview quality tiers/proxy support in the supplied TypeScript source. If a donor effect assumes full-resolution pixels while Octavius feeds proxy-sized frames, blur radius, mask feather, key choke/soften or transition border widths can change visibly.

Make dimensions and scale explicit in the adapter. Test the same frame at 25%, 50% and 100% and compare the output after scaling back to the same dimensions.

### 11.6 CPU/GPU parity

FilmCraft’s described transition path is CPU-only, while its effect stack has both CPU and explicitly registered GPU operations. Octavius has native render and GPU/WebGL shader paths from earlier source bundles. Do not assume that porting a CPU algorithm automatically updates the shader path. Either route the operation through the same CPU renderer in every backend until parity is complete or implement and test a dedicated GPU counterpart.

### 11.7 Build, threading and platform assumptions

Before importing FilmCraft crates, check:

- workspace Rust version and edition;
- Windows/MSVC and Tauri packaging requirements;
- dependencies/features for default builds and platform code;
- `Send`/`Sync` and thread ownership for frame/decoder objects;
- wasm-only code in FilmCraft’s web crate versus native code;
- any native SDK or hardware-decode dependencies;
- license and notice files.

Prefer a small dependency feature set over adding the entire FilmCraft workspace, platform UI and browser stack. Add only the required crates and their dependency graph.

---

## 12. Proposed integration architecture

```text
EXISTING OCTAVIUS UI (preserve it)
 React Project panel / Timeline / Effects / Monitor / Export dialog
                    │
                    ▼
EXISTING OCTAVIUS BRIDGE CONTRACTS
 native-ingest · source locator · native preview · export job IPC
                    │
                    ▼
OCTAVIUS ASSET AUTHORITY (keep one identity)
 staged file → hash/dedupe → real probe → MediaAsset → durable locator
                    │
                    ▼
SOURCE/DECODER ADAPTER (new integration seam)
 canonical locator → FilmCraft codec/container opener or existing decoder
                    │
                    ▼
OCTAVIUS TIME + EVALUATION AUTHORITY (keep one authority)
 project snapshot → clip/source time → keyframes → effect/transition parameters
                    │
                    ▼
RENDER ADAPTERS
 Octavius compositor + chosen FilmCraft effect/transition kernels
 explicit colour/alpha/pixel-size conversions
                    │
          ┌─────────┴───────────┐
          ▼                     ▼
PREVIEW SURFACE             EXPORT FRAME LOOP
 on-demand + stream          every output frame
          │                     │
          ▼                     ▼
same frame semantics        audio PCM + FilmCraft encoders/muxers
                                │
                                ▼
                         validate + finalize output
```

### Ownership rules

1. **UI ownership:** Octavius remains the authority for visible editor UI and interaction.
2. **Project ownership:** Octavius remains the authority for its project data, effect IDs and undo/history.
3. **Asset ownership:** one Octavius asset registry and resolver; no duplicate FilmCraft media pool in production.
4. **Time ownership:** Octavius evaluates the project time and passes explicit normalized values into donor algorithms; no second project timeline.
5. **Render ownership:** use one Octavius frame-evaluation path for preview and export. Donor algorithms are operations in that path, not a parallel render graph.
6. **Codec ownership:** a decoder/encoder adapter may select FilmCraft implementation(s) for a format but must emit one Octavius-defined frame/audio contract.
7. **Failure ownership:** all failures cross the same bridge as typed errors and remain visible; no silent substitute effects, fake metadata or black frames reported as success.

---

## 13. Work plan, in the correct order

### Phase 0 — Freeze the boundary contracts

Before changing render algorithms, document and test:

- `MediaAsset` fields and the canonical source locator;
- source resolver accepted URL/path schemes;
- decoded video-frame type, dimensions, stride, colour space, transfer function and alpha semantics;
- decoded audio sample type, sample rate, channels and time origin;
- Octavius time conversion and source-time logic;
- current render entry point used by preview and export;
- current native IPC event/command schemas;
- effect/transition ID and parameter mapping.

Create a small architecture ADR called `FILMCRAFT_ADOPTION_BOUNDARIES.md` and keep it updated as the work progresses.

**Exit criteria:** every item above has one owner, one written contract and at least one unit/contract test where applicable.

### Phase 1 — Close import reliability before adopting a new decoder

1. Enumerate every file-to-clip path: native picker/import, drag-and-drop, remote/Pexels downloads, extracted audio, still images, audio-only, relink/reconnect, proxies and generated media.
2. Route each through the same native ingest function or explicitly define a different `SourceHandle` only when the source is intentionally streaming.
3. Require a complete import result: asset ID, durable path/locator, original display name, size, kind, real probe result or an explicit metadata-unknown state, duration/fps/dimensions when available, thumbnail status and warnings.
4. Make ingest atomic: temporary staging file → incremental hash → validate/probe → move to permanent asset store → register asset. On failure, remove the staging file and create no media row.
5. Ensure extracted audio and downloaded files are staged through the same path; never leave a blob-only companion clip in a native project.
6. Add startup/reload/reopen checks for durable sources and missing-media diagnostics.
7. Add a diagnostic command/report to list every project source and its resolver status before playback/export.

**Exit criteria:** a test matrix imports video, audio, stills, mixed AV, large media, unusual extensions, unsupported/corrupt files and generated audio; every successful import survives app restart and can be resolved by preview, audio and export.

### Phase 2 — Make preview decoding reliable

1. Stabilise the existing `MediaProviderCache` lifecycle and resolver behavior before swapping decoder libraries.
2. Define an adapter trait with operations appropriate to the actual current code, for example `open(locator)`, `metadata()`, `frame_at(source_time)`, `audio_at(range)`, `seek`, `cancel` and `close`. Do not force audio into the video interface if the decoder exposes separate streams.
3. Prototype FilmCraft `filmcraft-codecs` behind that trait for a narrowly selected input set: H.264 MP4/MOV + AAC first, followed by still images and common audio, then ProRes/DNxHR/MKV/MXF formats according to need.
4. Preserve per-source caching, timestamped frame requests, in-flight request coalescing, decode error memory and eviction.
5. Verify playback, pause, scrub, reverse/retime cases, seek near GOP boundaries, VFR/fractional frame rate, missing audio, rotation metadata and end-of-file behavior.
6. Keep existing native decoder as a selectable fallback during migration. Record which opener was selected and why.

**Exit criteria:** the same corpus renders the same expected source frame at the same requested time under the old and new providers within agreed tolerances; no deadlocks or unbounded frame queues; errors are explicit.

### Phase 3 — Make export reproducible and validate it

1. Build one export integration test against a saved Octavius project with known media; do not start by replacing the UI/export queue.
2. Snapshot the Octavius project and asset mappings once per job.
3. Preflight all source paths, decoder availability, output codec/muxer, audio settings, write permissions and output path.
4. Feed Octavius-rendered frames/audio into an export adapter. Initially use FilmCraft H.264/AAC + MP4 components only if the dependency/build API can be isolated cleanly.
5. Compare export frames to preview frames at known timestamps, including at least one transition, animated transform/effect, text overlay and semi-transparent edge.
6. Validate the completed file by reopening it with an independent or separately instantiated decoder; verify number of frames, fps, dimensions, duration, audio channels, sample count and A/V sync.
7. Add temp output + atomic finalization, cancellation, progress states, cleanup and precise errors.
8. Keep the legacy export path available behind the existing developer flag until the full parity gate passes; do not switch all users just because a single MP4 succeeds.

**Exit criteria:** on a clean machine without an undeclared FFmpeg install, the selected native exporter completes a golden project and the output can be decoded completely with matching frame/audio counts.

### Phase 4 — Adopt the most valuable transitions

1. Diff the Octavius transition registry against the FilmCraft transition registry and native implementation set by stable ID/semantic group.
2. Identify which 24 Octavius transitions currently fall back to cross dissolve, and pair each with a compatible FilmCraft implementation or mark it unavailable.
3. Create a converter for transition progress/direction and parameters; do not share the full transition/project struct.
4. Port CPU kernels for basic dissolves, common wipes, pushes/slides and iris/clock shapes first.
5. Add tests at progress endpoints, midpoints, reversed direction, odd frame sizes, overlap boundaries and handle-zero transitions.
6. Gate registry exposure on implementation status; log/warn if an unsupported transition is loaded from an old project.

**Exit criteria:** no enabled transition silently uses a different algorithm; expected output is consistent between paused preview and export.

### Phase 5 — Adopt Ultra Key and pointwise effects

1. Audit Octavius’s pixel and parameter contracts.
2. Port Ultra Key’s CPU kernel into the current effect stage through an explicit colour/alpha adapter.
3. Add parameters to Octavius’s existing registry and controls, preserving familiar UI placement.
4. Test synthetic matte samples (solid green/blue/grey, anti-aliased edges, semi-transparent hair-like boundaries where generated) and representative real clips.
5. Validate effect ordering and alpha through subsequent blend/composite stages.
6. Add simple colour/brightness/contrast effects as low-risk examples of the reuse pattern.
7. Add GPU paths only where benchmarks justify them.

**Exit criteria:** keyer parameter changes are visible in preview, persist, undo/redo correctly, render consistently during playback and survive export.

### Phase 6 — Add masks/tracking, audio and advanced families

Follow the mask adoption tier in §10 and apply the same pattern to audio DSP, text/graphics, Lumetri/LUT and temporal effects. Each family needs a separate compatibility matrix. Avoid a multi-feature “big bang” branch: each adopted effect or DSP operation should be independently testable and reversible.

---

## 14. Test strategy: the gates that prevent this from breaking the editor

### Gate A — inlet / source integrity

- Every accepted input can be staged, hashed and registered exactly once.
- A failed import leaves no final asset or partial media row.
- Same bytes imported twice dedupe to the same content identity while preserving display names separately.
- Files with spaces, Unicode, non-ASCII paths, Windows drive letters and long paths resolve.
- `blob:` URLs are never persisted as the sole source for native clips.
- Source paths survive save, app restart and project reopen; missing sources fail visibly.
- Video with audio and extracted-audio companions both resolve natively.
- Probed duration/fps/dimensions/rotation/audio stream metadata are measured or explicitly unknown—never fabricated.

### Gate B — decode / preview parity

For each test clip, request fixed frames at source start, middle, near GOP boundary, end, and through a seek after a different frame was previously cached. Verify:

- correct frame timestamp and dimensions;
- no stale frame after scrubbing while paused;
- no queue explosion during rapid pointer scrubbing;
- cache eviction works when clips are removed;
- missing/corrupt media produces structured error state;
- playback, pause and seek use consistent timing;
- audio and video share the same canonical source identity;
- CPU and hardware/accelerated decode paths agree within tolerances.

### Gate C — export determinism

Use one compact “parity project” with:

- two video clips and one transition;
- one animated transform with at least three keyframes;
- one adopted effect and one alpha/mask case;
- a text/caption overlay;
- audio with volume and a fade;
- fractional fps if supported by the Octavius project.

Render preview snapshots and export the same timestamps. Verify frame hashes/tolerances, frame count, duration, audio samples and A/V sync. Run a second export from the same immutable project and compare deterministic output where the encoder settings promise determinism.

### Gate D — effect correctness

For each effect:

- unknown ID preserves project data and yields visible unsupported status;
- neutral/default parameters have a known expected behavior;
- one known-value case validates math;
- changes to each parameter are visible where appropriate;
- save/reload and undo/redo work;
- keyframes evaluate in clip-local/source time correctly;
- output is finite with valid alpha at 1×1, odd dimensions and transparent edges;
- reduced preview tiers match full-resolution semantics after scaling;
- CPU and GPU outputs agree if both exist.

### Gate E — transition correctness

For each transition:

- `p=0` equals outgoing A; `p=1` equals incoming B;
- p=.25/.5/.75 changes appropriately;
- reversed direction differs when expected;
- easing matches Octavius’s defined semantic contract;
- transition overlap with zero handles does not produce black frames;
- both clips are resolved and rendered in the overlap;
- export and paused monitor match.

### Gate F — clean environment and packaging

- Do not assume `ffmpeg` or `ffprobe` is installed unless the app explicitly ships/resolves it.
- Run import/export smoke tests in a clean Windows environment with no developer PATH dependencies.
- Test with GPU unavailable or driver failure to confirm CPU fallback and actionable diagnostics.
- Confirm all transitive licences and package files are included.

---

## 15. What not to adopt now

1. **FilmCraft’s UI/egui panels.** They solve a different UI layout and workflow. Keep the current Octavius React editor.
2. **FilmCraft’s project/session and timeline model.** It would create two competing sources of truth and require a full project migration.
3. **FilmCraft’s media import command/UI.** It would register FilmCraft project items, not Octavius media assets. Reuse decoder/container layers instead.
4. **A second preview/player.** One monitor UI and one native preview state should remain authoritative.
5. **A second export rendering loop that ignores Octavius effects.** FilmCraft’s encoder/muxers may be reused, but Octavius must generate frames from its canonical evaluator.
6. **A full FilmCraft GPU renderer as the first move.** It brings image, geometry, colour, render-plan and scheduling assumptions. Start at the smallest adapter boundary.
7. **Every effect/transition at once.** Registry parity without working kernels is dangerous; use a capability gate per ID.
8. **The CEF host as part of inlet/outlet.** The supplied context has no code bodies and is a browser-host topic, not a codec/decode/export contract.
9. **The power-word-detection backend as a media dependency.** It is an upstream analysis service; keep caption generation loosely coupled to the media pipeline.

---

## 16. Licensing and project hygiene

The supplied FilmCraft README says the code is dual-licensed under MIT or Apache-2.0, and its contributing guidance says contributions are licensed the same way. That supports reuse in principle; it is not permission to discard notices or to assume every bundled asset shares the code license.

Before merging donor code:

- include and preserve FilmCraft’s appropriate license/NOTICE material;
- track every imported crate and its exact version/commit;
- audit transitive dependencies, especially the Symphonia MPL-2.0 path and native platform FFI;
- do not copy FilmCraft/ArtCraft logos, branded screenshots, fonts or third-party assets unless the separate license permits the use;
- avoid presenting “Ultra Key” as an Adobe product affiliation. Use the term only to identify the FilmCraft effect/compatible workflow internally; choose an Octavius product label if trademark review says one is needed;
- keep provenance comments in adapters so future upgrades can be traced back to the corresponding upstream functions and tests.

Also verify the current FilmCraft commit/version that corresponds to the supplied bundle. The context snapshot date is 9 October 2026; do not build an integration that depends on an unpinned moving branch.

---

## 17. Concrete first implementation tickets

These are proposed engineering tickets, ordered to minimize rework.

### Ticket 1 — `MediaSourceContract` audit and tests

**Scope:** no UI changes.  
**Files:** Octavius `octavius-media/src/source.rs`, `media_ops.rs`, `media_providers.rs`, `native-ingest.ts`, `native-media-client.ts`, `upload-store.ts`, the native Tauri command handlers.  
**Deliver:** a written contract and test table that proves every input route resolves the same durable asset in preview, audio and export.

### Ticket 2 — ingest all generated media

**Scope:** unify direct uploads, remote downloads and extracted audio.  
**Deliver:** one native ingestion helper, no native clip may be constructed from blob-only source data, structured partial/failure report and clean cancellation.

### Ticket 3 — decoder adapter spike

**Scope:** a separate branch; H.264 MP4/MOV with AAC only.  
**Deliver:** FilmCraft decoder opens one imported asset via an absolute path/reader, returns the same source frame and metadata as the current provider, seeks reliably and can be cancelled/closed. It must not change the timeline or editor model.

### Ticket 4 — preview source provider parity

**Scope:** selectable donor decoder provider behind existing cache.  
**Deliver:** same source frame at fixed timestamps; pause/scrub does not show stale frames; visible diagnostics on unresolved sources; old provider retained as fallback during validation.

### Ticket 5 — export encoder/muxer spike

**Scope:** no new export UI.  
**Deliver:** Octavius-generated raw frames and PCM are encoded using FilmCraft H.264/AAC/MP4 components, the output reopens and decodes successfully, and a clean environment does not require an undeclared FFmpeg executable.

### Ticket 6 — import/preview/export parity project

**Scope:** save a small test project plus synthetic media fixtures (fixtures should be generated or openly licensed and not accidentally add unlicensed media to the repository).  
**Deliver:** one repeatable smoke command and a report of source resolution, rendered frames, audio samples, mux output and parity tolerances.

### Ticket 7 — effect/transition inventory mapper

**Scope:** machine-readable mapping from Octavius IDs to FilmCraft IDs with implementation status.  
**Deliver:** identify the 24 fallback transition IDs, parameter deltas and the first 5–10 kernels to port. Registry entries without implementations are disabled or visibly marked unsupported.

### Ticket 8 — Ultra Key CPU port

**Scope:** one effect end to end.  
**Deliver:** schema mapping, CPU pixel adapter, known-value tests, green-screen preview/export parity, persistence and undo/redo. No GPU work until this passes.

### Ticket 9 — common transitions CPU port

**Scope:** begin with common wipes/slides/iris and source ID mapping.  
**Deliver:** endpoints/golden tests, overlap boundary tests and no silent fallback.

---

## 18. What “success” looks like

At the end of the first adoption tranche, the experience should be:

- A file can be imported once, and the project remembers it across restart.
- The Project panel shows actual measured metadata and a useful thumbnail; no false zero-byte rows or invented media properties.
- Any clip accepted into the timeline has a resolvable native source.
- The Program Monitor displays the requested frame while playing, paused, stepping and scrubbing.
- The audio companion clip references the same durable asset system, not a fragile blob.
- Export preflight catches missing media/encoders before a long render; completed outputs are validated and audio is included when requested.
- Preview and export use the same project evaluation and effect/transition semantics.
- A transition is either genuinely implemented, intentionally approximated and labelled as such, or unavailable; it is never silently replaced by a dissolve.
- Ultra Key and any adopted effect survive save/reload, keyframing, undo/redo, preview scaling and export.
- Existing Octavius UI layout, panel placement, interaction, timeline and project storage contracts remain intact.

## Final verdict

**The recommended path is: repair and prove the Octavius media-source contract → adopt FilmCraft’s decoder/container components → adopt FilmCraft encoder/muxer components → port selected transition/effect algorithms through explicit adapters → bring in masks/tracking/audio DSP in separate, testable slices.**

The most important engineering principle is to reuse the implementation where the contract is stable and translate the contract where it is not. Keep Octavius as the owner of project state, timeline semantics and UI; use FilmCraft to avoid reinventing codecs, encoding, keying and transition maths.
