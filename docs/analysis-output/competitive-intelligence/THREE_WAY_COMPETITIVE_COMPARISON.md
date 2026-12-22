# THREE-WAY COMPETITIVE COMPARISON

Octavius Studio vs Adobe Premiere Pro vs DaVinci Resolve, normalised to equivalent
capabilities. 2026-12-22.

Status vocabulary: **Superior · Comparable · Behind · Missing · Not applicable · Unknown.**

Rules applied:
- A capability is only marked Comparable or Superior when both sides have a real, equivalent
  workflow. A same-named control is not enough.
- Octavius status is source-derived (`drafts/01-09`); competitor status is from official pages
  (`PREMIERE_PRO_COMPETITIVE_RESEARCH.md` P1-P10, `DAVINCI_RESOLVE_COMPETITIVE_RESEARCH.md`
  R1-R12). Competitor items without a reachable official source are **Unknown**, never guessed.
- Performance is not scored where no measurement exists.

## 1. Editing and timeline

| Capability | Octavius | Premiere | Resolve | Evidence |
|---|---|---|---|---|
| Basic three-point editing, insert/overwrite/append | Comparable | Comparable (stated) | Comparable (stated) | Oct: `reduce.rs:127-317`; Res: R3 |
| Drag-and-drop clip moving on timeline | Comparable | Comparable (stated) | Comparable (stated) | Oct: `timeline-drag-session.ts`; R3 |
| Trim (normal, ripple) | Comparable | Comparable (stated) | Comparable (stated) | Oct: `trim.rs:8-296`; R3 |
| Roll / slip / slide | Behind (implemented but TestOnly, no production producer) | Unknown | Comparable (stated smart trim) | Oct: registry TestOnly; R3 |
| Context-sensitive smart trim | Behind (separate tools, no auto-switch) | Unknown | Comparable (stated) | R3 |
| Split / razor | Comparable | Unknown | Comparable (stated) | Oct: `clips.rs:396-535` |
| Ripple delete | Comparable | Unknown | Comparable (implied by ripple) | Oct: `ripple_delete/planner.rs` |
| Snapping | Comparable | Unknown | Unknown | Oct: `snap-engine.ts` |
| Multitrack editing | Comparable | Unknown | Comparable (stated) | Oct: tracks model |
| Multicam editing | Missing (not established in source) | Unknown (guide blocked) | Comparable (training, R11) | R11 |
| Nested / compound sequences | Partial (merged clips; GPU divergence) | Unknown | Unknown | draft 05 P1 |
| Text-based editing (edit from transcript) | Missing | Comparable (stated) | Unknown | P1 |
| Linked A/V clips, split edits | Comparable | Unknown | Comparable (stated) | R3 |
| Track lock / mute / solo / hidden | Comparable | Unknown | Unknown | draft 02 §2.2 |
| Speed / reverse | Behind (three inconsistent models) | Unknown | Unknown | draft 02 #2 |
| Frame-accurate rational timebase | Unknown vs competitors (their internals not public) | Unknown | Unknown | Oct: `time.rs:10-12` |
| Markers | Comparable | Unknown | Unknown | `reduce.rs:952-1017` |

## 2. Media management

| Capability | Octavius | Premiere | Resolve | Evidence |
|---|---|---|---|---|
| Media import + metadata | Comparable | Comparable (stated) | Comparable (stated) | Oct: native ingest; R8 |
| Bins / folders organisation | Comparable (folders) | Unknown | Comparable (bins, smart, power) | R8 |
| Metadata-driven smart bins | Missing | Unknown | Comparable (stated) | R8 |
| Proxy workflow | Partial (registry no Rust callers) | Unknown | Unknown | draft 04 |
| Relink | Partial | Unknown | Unknown | draft 04 |
| Sync audio/video by waveform/timecode | Unknown | Unknown | Comparable (stated) | R8 |
| Clone/backup camera media with checksum | Unknown | Unknown | Comparable (stated, XXHash64) | R8 |
| Format breadth | Unknown matrix (FFmpeg/GStreamer) | Unknown (formats page blocked) | Comparable (wide, stated) | R3, R8 |
| Content-addressed asset store | Superior (narrow technical capability) | Unknown | Unknown | `asset_store.rs:126-160` |
| Media lifetime / cache management | Comparable | Unknown | Unknown | draft 04 |

## 3. Playback and preview

| Capability | Octavius | Premiere | Resolve | Evidence |
|---|---|---|---|---|
| Real-time preview | Comparable (function exists) | Comparable (stated GPU effects) | Comparable (stated real-time) | draft 04; P3; R9 |
| GPU-accelerated effects playback | Comparable | Comparable (stated) | Comparable (stated) | P3; R9 |
| Preview resolution/quality controls | Comparable (governor, ladder) | Unknown | Unknown | draft 04 |
| Cache (frame, preview) | Comparable | Unknown | Unknown | draft 04 |
| Hardware decode | Unknown | Unknown | Comparable (Studio, stated) | R9 |
| Measured performance | Unknown | Unknown | Unknown | no benchmarks run |

## 4. Effects, transitions, masks, tracking

| Capability | Octavius | Premiere | Resolve | Evidence |
|---|---|---|---|---|
| Built-in effect catalogue | Comparable breadth (120 kinds) | Comparable ("hundreds", stated) | Comparable (dozens + Resolve FX) | draft 02 §6; P2; R9 |
| Built-in transitions | Comparable breadth (70 defs) | Comparable ("hundreds", stated) | Comparable (dozens, stated) | draft 02; P2; R3 |
| Keyframable effect parameters | Comparable | Unknown | Comparable (keyframes stated) | draft 05 §3.3 |
| Keyframable transition parameters | Missing | Unknown | Unknown | draft 05 D14 |
| Masking (shape, feather, combine) | Comparable | Comparable (shape masks, stated) | Comparable (windows/qualifier) | draft 02 §6.4; P3; R5 |
| AI object mask/tracking | Comparable (SAM2 + fallback) | Comparable (AI Object Mask, stated) | Comparable (Magic Mask, Studio) | draft 05 §2.10; P3; R9 |
| Object-aware rotoscoping | Comparable (SAM2 + tracking commands) | Comparable (Roto Brush in AE) | Comparable (Magic Mask) | R9 |
| Node-based compositing | Missing | Missing (After Effects separate) | Comparable (Fusion, stated) | R6 |
| 3D motion graphics/text | Missing (2D text only) | Unknown | Comparable (Fusion 3D, stated) | R6 |
| Third-party effect ecosystem | Missing (no plugin system established) | Unknown | Comparable (OFX ecosystem implied) | - |

## 5. Colour

| Capability | Octavius | Premiere | Resolve | Evidence |
|---|---|---|---|---|
| Primary correction (wheels, curves, etc.) | Comparable | Comparable (stated) | Comparable (stated) | draft 05 §2.9; P1; R5 |
| Secondary / qualifier | Comparable (HSL secondary in grading) | Unknown | Comparable (qualifier, stated) | R5 |
| Node-based grade structure | Missing | Unknown | Comparable (stated) | R5 |
| Colour management / wide gamut | Partial (library yes, output SDR) | Unknown | Comparable (wide gamut/HDR, stated) | draft 05 §5 |
| HDR delivery | Missing | Unknown | Comparable (Studio, Dolby Vision/HDR10+) | R9 |
| LUT support | Partial (no render-graph stage) | Unknown | Unknown | draft 05 D11 |
| Scopes | Comparable basic (8-bit SDR) | Unknown | Comparable (HDR scopes in Studio) | `scopes.rs`; R9 |
| 32-bit processing | Partial (FP16 quality profile) | Unknown | Comparable (stated 32-bit) | R5 |
| Grade management (versions, groups, trim passes) | Missing | Unknown | Comparable (MultiMaster, group versions, 21.1) | R2 |

## 6. Audio

| Capability | Octavius | Premiere | Resolve | Evidence |
|---|---|---|---|---|
| Mixing with effects | Comparable | Comparable (stated) | Comparable (Fairlight, stated) | draft 06; P4; R7 |
| Built-in DSP effects (EQ, comp, limiter) | Comparable | Comparable (stated) | Comparable (stated) | draft 06; R7 |
| Noise reduction | Comparable (RNNoise in Audio Lab; other denoiser in rack) | Comparable (AI Enhance Speech, stated) | Comparable (AI noise reduction, Studio) | draft 06; P4; R9 |
| AI dialogue enhancement | Missing | Comparable (Enhance Speech, stated) | Comparable (voice isolation, Studio) | P4; R9 |
| AI voice separation | Missing | Comparable (stated) | Comparable (dialogue separator, Studio) | P1; R9 |
| Immersive / Atmos audio | Missing | Unknown | Comparable (Atmos mastering, stated) | R7, R9 |
| Audio automation | Comparable (keyframes) | Unknown | Comparable (automation, stated) | draft 06; R7 |
| Sample-level waveform editing | Missing | Unknown | Comparable (stated) | R7 |
| Multichannel | Partial | Unknown | Comparable (stated) | R7 |

## 7. Captions, text and graphics

| Capability | Octavius | Premiere | Resolve | Evidence |
|---|---|---|---|---|
| Local transcription | Comparable (whisper.cpp) | Unknown (cloud/local mix) | Unknown | draft 06; P1 |
| Caption import/export (SRT/VTT) | Comparable | Unknown | Unknown | draft 06 |
| Caption editing UI | Comparable (subtitle panel) | Comparable (stated) | Unknown | draft 01 #29 |
| Caption translation | Missing | Comparable (20+ languages, stated) | Unknown | P1 |
| Title/template library | Partial (31 caption templates, text presets) | Comparable (graphics templates, stated) | Comparable (Fusion titles, stated) | draft 02 §6.5; P1; R6 |
| Motion-graphics authoring | Missing | Unknown | Comparable (Fusion, stated) | R6 |
| Word-level timing/provenance | Comparable | Unknown | Unknown | `word.rs:8-52` |

## 8. Export and encoding

| Capability | Octavius | Premiere | Resolve | Evidence |
|---|---|---|---|---|
| Video export (H.264 etc.) | Comparable (FFmpeg-backed) | Comparable (stated) | Comparable (stated) | draft 07; P2; R8 |
| Broad codec/container surface | Comparable (26 video codecs in rulebook) | Unknown | Comparable (ProRes/H.264/H.265 etc.) | draft 07; R8 |
| Hardware encoding | Partial (fallback-only, `AccelMode` dead) | Unknown | Comparable (Studio hardware encode) | draft 07; R9 |
| Direct upload to platforms | Missing | Unknown | Comparable (YouTube/Vimeo/TikTok) | R8 |
| Render queue / batch | Missing (per-export watchdog; no queue) | Unknown | Comparable (render queue, stated) | R8 |
| DCP / broadcast mastering | Missing | Unknown | Comparable (DCP, stated) | R8 |
| Export reliability / validation | Partial (post-mux validation; path bugs) | Unknown | Unknown | draft 07 |

## 9. AI and intelligent editing

| Capability | Octavius | Premiere | Resolve | Evidence |
|---|---|---|---|---|
| AI assistant that edits via tools | Comparable (Agent X with native batches) | Comparable (AI Assistant, stated) | Unknown | draft 01 #39-40; P1 |
| Generative video/sound | Missing (no generation backend) | Comparable (Firefly/Kling/Veo + sound gen, stated) | Comparable (AI speech generator, 21.1) | P1; R2 |
| Auto captions | Comparable (local) | Comparable (stated) | Unknown | draft 06; P1 |
| Content-aware search | Missing | Unknown | Comparable (IntelliSearch, 21.1) | R2 |
| Auto highlight/clipping | Comparable (clipping pipeline) | Unknown | Unknown | draft 06 |
| Local/offline inference | Superior (narrow: no mandatory paid API; whisper/SAM2 local) | Unknown (generative credits imply cloud) | Unknown (Neural Engine on-device marketed) | draft 06; P1; R9 |

## 10. Collaboration, extensibility, platform

| Capability | Octavius | Premiere | Resolve | Evidence |
|---|---|---|---|---|
| Real-time multi-user collaboration | Missing (VCS designed, kill-switched; no cloud) | Unknown | Comparable (Blackmagic Cloud, stated) | draft 08; R10 |
| Version control / history of project | Comparable in capability, Missing in product (disabled) | Unknown | Unknown | `state/core.rs:44` |
| Scripting API | Missing (not established) | Unknown | Comparable (Python/LUA, Studio) | R9 |
| Plugin/workflow integration | Missing | Unknown | Comparable (workflow plug-ins, stated) | R9 |
| NLE interchange (XML/EDL/SRT) | Comparable (connector exports xmeml, SRT) | Unknown | Unknown | draft 08 |
| Windows desktop | Comparable | Unknown | Comparable | R12 |
| macOS / Linux | Missing | Unknown | Comparable (macOS/Linux) | R12 |
| Hardware control surfaces | Missing | Unknown | Comparable (panels/consoles) | R12 |

## 11. Reliability, performance, usability

| Capability | Octavius | Premiere | Resolve | Evidence |
|---|---|---|---|---|
| Measured performance | Unknown | Unknown | Unknown | no benchmarks possible |
| Crash recovery | Partial (sessions exist; boot gate gap) | Unknown | Unknown | draft 03 D2/D3 |
| Undo scalability | Partial (snapshot-heavy, 120/64 MiB) | Unknown | Unknown |
| Test evidence | Comparable volume declared (~9,539), not run | Unknown | Unknown |
| UI accessibility | Partial (304 aria attrs, no a11y tests) | Unknown | Unknown |
| Stability/maturity | Unknown (no runtime) | Lead (mature commercial product) | Lead (mature commercial product) |

## 12. Summary of standing

**Where Octavius is genuinely comparable (source-evidenced):**
core timeline editing and trimming, ripple delete, multitrack/linked-clip model, effect and
transition catalogue breadth, masking and keyframing, real audio DSP racks, local AI
transcription/masking/agent, NLE interchange export, and a content-addressed asset/VCS core.

**Where Octavius is behind or missing:**
text-based editing, multicam, AI voice separation/enhancement, immersive audio,
node-based compositing and colour management, HDR delivery, generative AI, collaboration,
scripting/plugins, delivery tooling (queue, upload, DCP), and platform breadth.

**Where Octavius may be structurally differentiated (not yet proven in use):**
native Rust offline-first architecture, transactional single-writer editing core with fenced
receipts, embedded content-addressed VCS with semantic three-way merge (currently disabled),
and fully local AI inference without mandatory paid APIs.

**What is unknowable from this evidence set:**
performance, stability, real-world output quality, and most deep technical parity with
Premiere (whose documentation was blocked).
