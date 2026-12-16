# D. PROFESSIONAL TECHNOLOGY COMPARISON & E. PROPOSED TARGET ARCHITECTURE

Tags: **[SRC]** source-confirmed in this repo · **[DOC]** upstream/project documentation · **[REC]** recommendation · **[UNV]** needs measurement/spike.
Licences are as published by the projects; verify at adoption time (they can change).

## D.1 Classification of candidates

| Class | Examples |
|---|---|
| Industry standards | ITU-R BT.709/BT.2020/BT.2100, EBU R128 / ITU-R BS.1770, ST 2084 (PQ), HLG, ICC/OCIO config conventions, OpenFX plugin ABI, OpenTimelineIO schema, Git object model |
| Widely adopted professional frameworks/libraries | GStreamer, FFmpeg/libav, OpenColorIO, OpenEXR, OpenImageIO, Skia, HarfBuzz, ICU/ICU4X, OpenCV, ONNX Runtime, SQLite, libebur128, OpenFX, OpenTimelineIO, whisper.cpp |
| Proprietary implementations | Premiere Pro, DaVinci Resolve, Media Composer, Final Cut Pro internals — **not** claimed here; only publicly documented behaviours/interchange formats are referenced |
| Experimental / avoid for core | new/unproven models or frameworks without Windows offline story; adopting them for core processing is not recommended |
| Unsuitable for our constraints | cloud-only services, paid-API-only AI, frameworks requiring always-online licence checks, server-side rendering |

## D.2 Technology evaluation matrix

| Technology | Role / responsibility transferred | Licence (published) | Windows / offline | Maturity | What it lets Octavius **delete or retire** | Fit & risks |
|---|---|---|---|---|---|---|
| **GStreamer** | Media pipeline: demux, decode, seeking, timestamps, A/V sync, colour conversion, pipeline clock | LGPL-2.1+ core/apps; plugins vary (some GPL) — verify plugin set | yes / yes; already bundled and integrated for preview | very mature | FFmpeg-CLI per-frame decode (`video_provider.rs`), `craft-media` demuxers, parts of custom playback clock/scheduling (investigate), custom resampler (evaluate) | **ADOPT as authoritative media pipeline.** Risks: plugin availability/licensing per plugin, determinism, seek accuracy; gate with frame-identity parity. |
| **FFmpeg / libav** | Probing, encode, mux, codec fallback | LGPL-2.1+ or GPL depending on build; bundled pinned build hash-verified | yes / yes | very mature | `ner-encoder` convert layer, `craft-media` muxers, duplicate pixel-format handling | **RETAIN as supporting technology** (probe/encode/mux/fallback). Do not add a second in-process FFmpeg binding (rejected: `ffmpeg-next` duplicates integration). |
| **Skia (+ SkParagraph)** | Text shaping integration, line layout, rasterization, font fallback | BSD-3-Clause (skia-safe wrapper MIT) | yes / yes | very mature | legacy painter (`word_run.rs`, legacy path in `pipeline.rs`), custom measurement split, custom per-word shaping loop where paragraph API covers it | **ADOPT/CONSOLIDATE.** Verify `skia-safe` paragraph feature availability for pinned 0.159 **[UNV]**; if unavailable, keep rustybuzz + ICU4X line breaking and Skia raster. |
| **HarfBuzz / rustybuzz** | Shaping engine | MIT (HarfBuzz), MIT (rustybuzz) | yes / yes | very mature | nothing extra — already used | **RETAIN rustybuzz.** Replacing it with C++ HarfBuzz has no demonstrated benefit (previous audit agrees). |
| **ICU4X (or ICU)** | Unicode script itemisation, bidi, line breaking, locale data | Unicode-3.0 / ICU licence (permissive) | yes / yes | mature | hand-rolled script/locale logic, missing fallback/itemisation | **ADOPT** for text itemisation/bidi/line-break data. Offline data baked in. |
| **OpenColorIO (OCIO)** | Colour-management framework: config-driven input/working/display/output transforms; CPU + GPU processors | BSD-3-Clause | yes / yes (C++ library; Rust bindings thin) | mature, industry standard | u8 grading path, duplicate GPU/CPU grading transforms, hardcoded `ColorSpace::Srgb` defaults, `ner-color` transform tables (after parity) | **ADOPT after/with float pipeline.** Risks: C++ build dependency; must be paired with FP16/FP32 frame contract — OCIO does not fix 8-bit by itself. |
| **OpenEXR / half-float** | High-precision intermediate representation / interchange | BSD-3-Clause | yes / yes | mature | 8-bit intermediate contract; ad-hoc conversion chains | **INVESTIGATE/ADOPT representation** (FP16 GPU textures, f32 CPU frame). Library only needed for EXR file I/O; representation can be native. |
| **OpenImageIO** | Image I/O / processing utilities | Apache-2.0 | yes / yes | mature | custom image I/O where it duplicates | **DEFER** — only if a concrete image I/O gap appears; do not add for prestige. |
| **OpenFX** | Third-party effects plugin ABI | BSD-3-Clause | yes / yes | mature industry standard | nothing internally; enables external plugin ecosystem | **INVESTIGATE later** as plugin boundary only. High integration cost (C ABI host, GPU/CPU plugin hosting). Not a model for internal effects. |
| **OpenTimelineIO** | Editorial interchange | Apache-2.0 | yes / yes; C++ core with Python bindings — Rust/Tauri integration needs FFI or offline helper | mature | XMEML-only connector if OTIO covers it | **INVESTIGATE** after round-trip diff. Do not claim OTIO replaces the interactive timeline engine. |
| **libebur128** | EBU R128 / BS.1770 loudness + true peak | MIT | yes / yes | mature | custom loudness/true-peak implementation (or keep custom only if it passes EBU Tech 3341/3342 vectors) | **INVESTIGATE then REPLACE** — small, standards-tested, removes maintenance risk. |
| **Symphonia** | Audio decode (Rust) | MPL-2.0 (per published crate metadata) | yes / yes | mature | FFmpeg audio decode fallback only if GStreamer covers all formats | **RETAIN or CONSOLIDATE into GStreamer** after format-coverage comparison. |
| **rubato** | Resampling | MIT | yes / yes | mature | — | **RETAIN** until GStreamer resampler quality measured (libsoxr LGPL is the fallback candidate). |
| **cpal** | Audio device output (WASAPI) | Apache-2.0/MIT | yes / yes | mature | — | **RETAIN** (vendored fork) or replace with GStreamer audio sink if GStreamer owns playback. |
| **ONNX Runtime (`ort` crate)** | Model inference runtime bindings | MIT (ORT), MIT/Apache-2.0 (`ort`) | yes / yes; DirectML/CPU providers | mature | custom `ort_sys.rs` FFI (libloading), hand-maintained ABI bindings | **ADOPT** — replaces custom FFI with maintained bindings; verify DirectML provider parity. |
| **OpenCV** | Mask ops (morphology, distance transform, contours), classical tracking | Apache-2.0 | yes / yes (C++/Rust bindings) | very mature | custom SDF refine / donor tracker if equivalent | **INVESTIGATE** — only for operations that duplicate OpenCV; avoid pulling the full library for one function. |
| **whisper.cpp / whisper-rs** | Offline ASR | MIT | yes / yes | mature | — | **RETAIN** for ASR; **REPLACE** alignment heuristics with forced aligner (CTC/wav2vec2/MMS-family ONNX via ORT, or whisper alignment mode) after measurement. |
| **SQLite (rusqlite)** | Transactional storage for autosave/recovery/index (and maybe project store) | Public domain | yes / yes, embedded | very mature | custom autosave rotation/recovery machinery, `localStorage` mirror | **INVESTIGATE** — strong candidate for recovery/index; keep portable JSON manifest. |
| **Git (gix/git2) + LFS** | Object store, refs, commits, branches, atomic ref updates; large binary handling | MIT/Apache-2.0 (gix), MIT (git2) | yes / yes | very mature | generic part of `octavius-vcs` (object store, refs, transactions, crash recovery) if spike succeeds | **INVESTIGATE** — keep semantic merge; do not assume Git fits project-level semantic diffs. |
| **wgpu** | GPU abstraction | MIT/Apache-2.0 | yes / yes | mature | — | **RETAIN.** Vulkan/D3D12 are backends, not replacements. |
| **OpenFX / OpenImageIO / OCIO combined** | — | — | — | — | — | **Caution:** do not add all four; each must own a distinct responsibility. |

## D.3 What the comparison says (decision logic)

1. **Adopt a framework only when it lets us delete an owner.** GStreamer is justified because it can own decode + seek + timing + A/V sync + conversion and let us delete a per-frame FFmpeg spawn path, a custom demuxer library (35k lines), and potentially parts of custom playback scheduling. OCIO is justified only once the frame contract is float; otherwise it is another layer.
2. **Do not replace working generic libraries.** wgpu, rustybuzz, rubato, whisper.cpp, FFmpeg encode/mux, Tauri, cpal stay.
3. **The biggest wins are deletions that need no new dependency**: transit vendor (379k lines), craft-audio/craft-media/craft-xml (≈ 99k lines), duplicate CPU kernels, duplicate TS reducer, duplicate registries, dead stub crates.
4. **The second-tier wins are single-owner consolidations**: one media pipeline, one audio graph, one text pipeline, one colour system, one effects manifest, one state machine, one presentation path.
5. **Replacements that need spikes before commitment**: git-backed VCS, SQLite persistence, OTIO interchange, GStreamer clock for playback, OpenCV for mask ops, forced aligner selection.

---

# E. PROPOSED TARGET ARCHITECTURE

## E.1 Ownership model (one authoritative owner per responsibility)

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ UI: Next.js/React (view + optimistic patches only, no reducer twin)         │
│  IPC: Tauri 2 typed commands/events (Rust authoritative store)              │
└───────────────────────────────┬─────────────────────────────────────────────┘
                                │
┌───────────────────────────────▼─────────────────────────────────────────────┐
│ EDITING CORE (Rust, retained)                                               │
│  octavius-core (model, commands, reducer, history) · octavius-app (dispatch)│
│  octavius-format (portable JSON manifest) · persistence via SQLite [INVEST.]│
│  octavius-vcs (semantic merge retained; generic storage via Git [INVEST.])  │
└───────────────────────────────┬─────────────────────────────────────────────┘
                                │
┌───────────────────────────────▼─────────────────────────────────────────────┐
│ MEDIA PIPELINE — GStreamer authoritative                                   │
│  demux · decode · seek · timestamps · A/V sync · colour conversion          │
│  preview + export share one pipeline contract; FFmpeg retained for          │
│  probe / encode / mux / codec fallback                                      │
└───────┬───────────────────────┬───────────────────────┬─────────────────────┘
        │                       │                       │
┌───────▼─────────┐   ┌─────────▼─────────┐   ┌─────────▼──────────────────┐
│ FRAME EVALUATION│   │ COLOUR & RENDER   │   │ AUDIO                      │
│ ner-evaluation  │   │ Canonical frame:  │   │ one MixPlan + one DSP      │
│ keyframes,      │   │ FP16 linear RGBA  │   │ live & offline hosts       │
│ timeline, masks │   │ + ColorInfo       │   │ libebur128 delivery report │
│                 │   │ OCIO transforms   │   │ optional limiter (opt-in)  │
│                 │   │ wgpu compositor   │   │                            │
│                 │   │ (CPU fallback     │   │                            │
│                 │   │  minimal/retired) │   │                            │
└───────┬─────────┘   └─────────┬─────────┘   └─────────┬──────────────────┘
        │                       │                       │
┌───────▼───────────────────────▼───────────────────────▼─────────────────────┐
│ TEXT — Skia (+ paragraph) · rustybuzz shaping · ICU4X itemisation/bidi     │
│ single layout→measure→paint path · font fallback chain                     │
├─────────────────────────────────────────────────────────────────────────────┤
│ CAPTIONS — whisper.cpp ASR + offline forced aligner (ORT)                  │
├─────────────────────────────────────────────────────────────────────────────┤
│ MASKING — SAM2 via ORT (`ort` crate) · OpenCV primitives [INVEST.]         │
├─────────────────────────────────────────────────────────────────────────────┤
│ EFFECTS/TRANSITIONS — one manifest → codegen → GPU dispatch; OpenFX [later] │
├─────────────────────────────────────────────────────────────────────────────┤
│ EXPORT — preflight → audio → evaluate → render → FFmpeg encode/mux →       │
│          ffprobe validate → atomic promote                                  │
└─────────────────────────────────────────────────────────────────────────────┘
```

## E.2 Canonical frame contract (must be defined before render migration)

| Field | Required definition |
|---|---|
| Input bit depth | 8 / 10 / 12-bit preserved at decode boundary |
| Source primaries / transfer / matrix / range | carried as `ColorInfo` from probe/decode into renderer |
| Working colour space | scene-linear float (FP16 GPU, f32 CPU) |
| Alpha convention | one explicit convention (straight or premultiplied) shared by CPU/GPU/composite |
| Intermediate formats | GPU `Rgba16Float`; CPU f32 planar/interleaved frame type |
| Output transform | OCIO display/output transform to delivery space (SDR/HDR) |
| Final encoding | codec + pixel format + metadata written to container |
| Resource budget | measured on 8 GB RAM / GTX 1650 / i5 |

## E.3 Explicit non-goals / guardrails

- **Not** adding OCIO/OpenEXR/OpenImageIO/OpenFX/OTIO/OpenCV/ICU as a shopping list. Each adoption must name what it deletes or retires (rule: *every technology adoption has a corresponding technology-removal decision*).
- **Not** replacing the interactive timeline engine or keyframe/easing model — product-specific, retained.
- **Not** rewriting wgpu, Tauri, FFmpeg encode/mux, rustybuzz, rubato, whisper.cpp.
- **Not** claiming runtime gains before measurement; every replacement is gated by a parity/benchmark harness (see `05_…`).
