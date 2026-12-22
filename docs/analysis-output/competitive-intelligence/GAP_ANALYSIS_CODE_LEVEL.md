# CODE-LEVEL GAP ANALYSIS

Octavius Studio Native vs professional NLE capability areas · 2026-12-22

Scope: every capability identified as missing or partial in the three-way comparison, examined
at source level in the Octavius repository.

**Evidence boundary, stated first:**
- Octavius is the only product whose source exists here. Every Octavius claim below cites
  `file:line` and was produced by reading the code, never from documentation.
- Adobe Premiere Pro and DaVinci Resolve are closed source. No code-level comparison with them
  is possible or claimed. Their capability statements come only from the official pages already
  gathered (`PREMIERE_PRO_COMPETITIVE_RESEARCH.md`, `DAVINCI_RESOLVE_COMPETITIVE_RESEARCH.md`).
- The "how professional editors do it" paragraphs are **general post-production engineering
  knowledge**, labelled as such. They describe the standard architecture of such systems, not
  reverse-engineered vendor internals.
- Absence evidence: keyword searches cover all first-party `.rs/.ts/.tsx` under `rust/engine`,
  `rust/export`, `apps/desktop/src-tauri/src` and `apps/editor-ui/src`, excluding
  `vendor/target/node_modules`. A zero count proves no literal match in that boundary; it does
  not prove a feature cannot be composed from other parts. Where a partial mechanism exists,
  it is shown rather than claimed absent.

## 0. Summary matrix

| # | Capability | Octavius code state | Strongest evidence |
|---|---|---|---|
| GAP-01 | Multicam editing | Absent | `multicam/multi_cam/multicamera` = 0 hits in all four areas |
| GAP-02 | Text-based editing | Absent as workflow; transcript data exists | `text-based` = 0; `transcript` = 136 engine / 29 UI |
| GAP-03 | Proxy workflow | Data model only, no consumer | `active_proxy_path` has 0 callers |
| GAP-04 | HDR delivery | Library supports HDR; output forced SDR | `frame.rs:22,67` |
| GAP-05 | Node-based compositing | Internal fixed render DAG, no user graph | `render-graph/src/types.rs:139-312`; UI `node graph` = 0 |
| GAP-06 | AI audio enhancement / voice separation | Classical DSP only | `onnx` = 0 in engine; RNNoise only in Audio Lab |
| GAP-07 | Immersive audio | WAV format parsing only | `ambisonic` only in `craft-audio/src/wav.rs` |
| GAP-08 | Real-time collaboration | Absent (VCS exists, disabled) | `collaborat`/`multi-user`/`project server` = 0; `state/core.rs:44` |
| GAP-09 | Scripting API / plugin ecosystem | Absent | no plugin ABI; `libloading` only for ORT probe |
| GAP-10 | Platform uploads / DCP delivery | Absent | `dcp` = 0; export writes local files only |
| GAP-11 | Smart bins / metadata media management | Absent | `smart bin` = 0; folders only |
| GAP-12 | Hardware control surfaces | Absent | MIDI hits are synth parameters, not device input |
| GAP-13 | macOS / Linux support | Windows-only implementation | Win32 modules in shell; few `target_os` cfgs |

---

## GAP-01 · Multicam editing

**How professional editors do it** (general architecture): several source clips are synced
(timecode, audio waveform correlation, or markers) into a *multicam group* that records each
angle's offset. A viewer shows all angles; while playing, the user switches angles and the
system records angle cuts, producing either a flattened timeline or a special multicam clip
whose angle is keyframed. Resolve documents multicam editing in its official training
curriculum (R11).

**Octavius code reality:**
- Zero occurrences of `multicam`, `multi_cam`, `multicamera` anywhere in the four source areas.
- The project model has no angle/group concept: `Clip` carries display/trim ranges, transform,
  details JSON, effects, `link_group_id`, rotoscope and merge fields only
  (`octavius-core/src/model.rs:113-176`), and `Track` carries ordered clip ids and flags
  (`model.rs:251-279`).
- The 118-command surface (`octavius-core/src/commands.rs`) contains no multicam command
  family (families enumerated in draft 02 §3).
- Media sync: the media page equivalent in Octavius is `octavius-media` + `media_ops.rs`; no
  multicam grouping exists there either (0 hits).

**Exact gap:** the data model, command set, sync algorithm, angle viewer and flattening step
all do not exist.

**Where to work:** `rust/engine/crates/octavius-core` (model + commands + reducer),
`octavius-app` (timeline_ops grouping), `apps/editor-ui/src/features/editor/timeline` and
`player` (angle viewer), `octavius-playback` (source selection).

**Closure evidence:** a source-level multicam model, angle-switch commands reducing in both
TS and Rust, and a test syncing ≥3 angles by waveform offset.

---

## GAP-02 · Text-based editing

**How professional editors do it** (general architecture): ASR produces a transcript with
word-level timing; each word/segment is mapped back to a clip and source range. The user edits
the text document (delete filler words, reorder paragraphs, trim). Those text edits are
compiled into timeline operations (ripple delete, move, trim) and applied through the same
command layer as manual edits. Premiere markets exactly this workflow ("refine, reorder, and
trim clips just like you'd edit a text document", P1).

**Octavius code reality:**
- `text-based` = 0 occurrences; but a real transcript subsystem exists: `transcript` appears
  136× in `rust/engine` (mostly `octavius-captions`), 5× in the shell, 29× in the UI.
- Captions are produced by local whisper.cpp with word-level provenance
  (`WhisperToken | ForcedAlignment | Interpolated`, `octavius-captions/src/word.rs:8-52`)
  and edited in a subtitle panel (`subtitle-panel.tsx`, `subtitle-edit-panel.tsx`).
- No transcript→timeline command exists: the 118 command families (draft 02 §3) cover clips,
  tracks, keyframes, masks, markers, captions as clips, but no "edit sequence from transcript".
- The forced-alignment path is reserved/not linked, and the LLM caption refiner is an
  identity stub (draft 06).

**Exact gap:** the transcript exists as caption text; it is not an editing surface over the
timeline, and no compiler maps text edits to edit commands.

**Where to work:** `octavius-captions` (word timing/provenance), `octavius-core/src/commands.rs`
(new transcript-edit commands or reuse of ripple/move), `apps/editor-ui/src/features/editor/captions`
and `panels/subtitle-edit-panel.tsx`, `bridge/dispatch-facade.ts`.

**Closure evidence:** a test that deletes a sentence in text mode and observes the corresponding
timeline ripple in both reducers.

---

## GAP-03 · Proxy workflow

**How professional editors do it** (general architecture): transcoding originals into
low-resolution, edit-friendly proxies; a binding original↔proxy; switching proxy/original for
playback vs export; cache keys that include proxy state; relinking and missing-proxy handling.

**Octavius code reality (the interesting case: data model without consumer):**
- The media registry *has* proxy fields and methods:
  `pub proxy_path: String` (`octavius-media/src/registry.rs:67`), `attach_proxy`
  (`:188-195`), `set_proxy_active` (`:196-204`), and
  `active_proxy_path()` returning the proxy when active else the original (`:205-210`).
- But `active_proxy_path` has **zero callers** anywhere in `rust/` (lead search, 2026-12-22).
- The VCS media adapter explicitly does not own proxies: "proxies (no proxy field …)"
  (`octavius-vcs/src/adapter/media.rs:12`); the media schema notes "no proxy linkage field
  exists" (`schema/media_schema.rs:22`).
- The preview cache has its own resolution-parameterised bake profile
  (`octavius-preview-cache/src/profile.rs:5-6`: a 720p and a 1080p proxy are different
  pictures), which is a *render cache*, not a proxy-management workflow.
- `proxy` in UI (9 hits) and shell (15) exists (relink/proxy UI concepts), but no Rust consumer
  reads the active proxy for decode.

**Exact gap:** proxy lifecycle (generate, bind, activate, relink, use in decode) is not wired;
only a dormant registry API exists.

**Where to work:** `octavius-media/src/registry.rs`, `octavius-playback` (decode provider
selection), `octavius-preview-cache` (profile keys), `commands/media.rs`,
`apps/editor-ui/src/features/editor/panels/project-panel.tsx`.

**Closure evidence:** a test where an active proxy is chosen by the decode path and the cache
key changes when proxy state flips.

---

## GAP-04 · HDR delivery

**How professional editors do it** (general architecture): linear-light working space; explicit
transfer functions (PQ/HLG) and primaries; mastering-display / MaxCLL metadata carried
end-to-end; a display transform for SDR monitoring; nits-based scopes; 10/12-bit delivery.
Resolve Studio documents Dolby Vision and HDR10+ grading/rendering (R9) and wide-gamut/HDR
colour (R5).

**Octavius code reality:**
- The colour library genuinely supports PQ/HLG and Rec.2100 working spaces
  (`ner-color`: transfer functions `color/src/lib.rs:88-129`, working spaces
  `spaces.rs:300-339`, tone mapping `transform.rs`).
- But the renderer's output contract is SDR:
  ```rust
  // rust/export/crates/renderer/src/frame.rs:22
  pub const RENDERER_OUTPUT_COLOR: ColorInfo = ColorInfo::SRGB_FULL;
  // :29
  pub const RENDERER_FP16_COLOR: ColorInfo = ColorInfo::LINEAR_REC709_FULL;
  ```
- And HDR metadata is explicitly discarded at the canonical boundary:
  ```rust
  // rust/export/crates/renderer/src/frame.rs:66-67
  let mut descriptor = FrameDescriptor::tight(...)?;
  descriptor.hdr = HdrMetadata::default();
  ```
- Two PQ normalisations coexist (100-nit `color/src/lib.rs:276` vs 203-nit
  `color/src/transform.rs:25,43`), so PQ is not even internally single-valued.
- `rec2100` appears 35× in `rust/export` (colour library), 0× in the shell.

**Exact gap:** HDR colour science exists in the library; the render/export frame contract is
SDR Rec.709 and stamps empty HDR metadata, so an HDR source cannot be delivered as HDR.

**Where to work:** `rust/export/crates/color` (single PQ convention), `renderer/src/frame.rs`
(frame descriptor), `render-graph/src/types.rs`, `gpu`, `encoder`, `muxer`, `protocol`
(export settings), `preflight`.

**Closure evidence:** an HDR round-trip test: PQ source → grade → encode → ffprobe shows
PQ/Rec.2020 metadata and measured luminance.

---

## GAP-05 · Node-based compositing

**How professional editors do it** (general architecture): a user-editable DAG of nodes
(media, transform, merge, mask, tracker, text, 3D), each with parameters and image inputs,
evaluated topologically with caching and a graph editor UI. Resolve's Fusion is this system
(R6, 200+ tools).

**Octavius code reality:**
- Octavius has a real render DAG, but it is built *programmatically from the timeline*:
  `RenderNode` variants are a fixed enum of 14 (`render-graph/src/types.rs:139-312`:
  Media, Copy, SolidColor, Shape, Transform, Crop, EffectStack, Transition, Composite,
  Adjustment, Text, MaskNode, GlobalGrading, Output), constructed by `builder.rs:32-434`.
- There is no user-facing graph editor: `node graph` = 0 hits in the UI source.
- `node graph` in export = 3 hits (comments/types in the render-graph context, not an editor).

**Exact gap:** a compositor *engine* exists internally; a compositing *environment* (authoring
graph, per-node UI, tracking integration, 3D) does not.

**Where to work:** `render-graph` (extend node kinds), `evaluation`, new UI panel under
`apps/editor-ui/src/features/editor/panels`.

**Closure evidence:** a saved node graph in the project that round-trips and renders identically
to its timeline-equivalent.

---

## GAP-06 · AI audio enhancement and voice separation

**How professional editors do it** (general architecture): neural speech enhancement
(denoise/dereverb), stem separation (dialogue/music/effects, or voice separation), diarization;
inference via ONNX/Torch runtime, often GPU. Premiere markets Enhance Speech, voice separation
and audio category separation (P4); Resolve Studio documents voice isolation, music remixer and
dialogue separator (R9).

**Octavius code reality:**
- The engine has real classical DSP, not ML: 31 SoundCraft effect plugins
  (`soundcraft-dsp/src/plugins.rs:20-52`) and ~50 rack effect kinds mapped to biquad/FFT/
  envelope stages (`rust/export/crates/audio/src/rack/builder.rs:320-572`).
- `onnx` appears **0 times in `rust/engine`** and 84 times in `rust/export` (mask intelligence).
  There is no neural audio model runtime in the audio stack.
- The only neural denoiser is RNNoise, wired only into Audio Lab
  (`octavius-audio-lab-core/src/process.rs:155-170`); the export rack's `noise-reduction` is a
  different algorithm (draft 06).
- `voice separation` = 0 hits. `source separation` appears only as isolated references
  (1 engine, 1 UI) with no model or DSP module behind them in the tree.

**Exact gap:** no AI speech enhancement, no source/voice separation, no diarization.

**Where to work:** new inference module in `soundcraft-dsp` or a new crate (mirroring
`mask-intel`'s ORT integration), `rust/export/crates/audio` (rack effect kinds),
`octavius-audio-lab-core`, `commands/audio_lab.rs`.

**Closure evidence:** a measured enhancement A/B and a separation test producing ≥2 stems with
null-test evidence.

---

## GAP-07 · Immersive audio

**How professional editors do it** (general architecture): object- and bed-based buses,
3D panners, a renderer producing binaural/stereo/Atmos deliverables, ADM BWF import/export,
speaker layouts 5.1.2–9.1.6, and monitoring chains. Resolve Studio documents Atmos mastering,
IAB/ADM, ambisonics up to 5th order and a 3D panner (R7, R9).

**Octavius code reality:**
- `ambisonic` occurs only in WAV format parsing:
  ```rust
  // rust/engine/crates/craft-audio/src/wav.rs:84-88 (from lead grep)
  if tail == GUID_TAIL || tail == AMBISONIC_TAIL {
      fmt.ambisonic = tail == AMBISONIC_TAIL;
  ```
  and the channel layout becomes unordered for ambisonic files (`wav.rs:40-45`).
- The playback mixing model is `AudioSession` with program/source sessions and a cpal output
  (`state/core.rs:70-84`); no object audio, panner, bed/object model or ADM was found
  (draft 06: multichannel handling partial).
- `atmos` = 1 hit (engine), not a subsystem.

**Exact gap:** file-format awareness only; no immersive mixing architecture.

**Where to work:** `rust/export/crates/audio` (bus/channel model), `octavius-playback/src/audio_session.rs`,
`craft-audio` (ADM/WAV I/O), UI mixer panels.

**Closure advice from the roadmap:** do not start before stereo path parity (GAP-14 style
correctness) is closed.

---

## GAP-08 · Real-time collaboration

**How professional editors do it** (general architecture): a shared project database or file
sync with user roles, change tracking, per-item locks or merge, asset sharing, and live
presence. Resolve documents Blackmagic Cloud multi-user on one project with change review and
timeline compare/merge (R10).

**Octavius code reality:**
- The hard part - a semantic mergeable project store - exists: `octavius-vcs` snapshots,
  commit DAG, 17 subsystem merge adapters, refs CAS, OS lock (draft 08).
- But it is disabled in production: `pub const VCS_ENABLED: bool = false;`
  (`apps/desktop/src-tauri/src/state/core.rs:44`), consumed once (`:573`), and the frontend
  mirrors the kill switch (`native-vcs-client.ts:29`).
- `collaborat`, `multi.?user`, `cloud.?sync`, `project.?server` = **0 hits** in all four areas.
- `websocket` hits (10 export, 10 shell, 26 UI) belong to the legacy export transport, not
  collaboration.

**Exact gap:** no network project sharing, presence, or multi-client sync; the local merge
engine is unused.

**Where to work:** `octavius-vcs` (merge), new sync server/client layer, `state/core.rs`
(VCS_ENABLED product decision), `commands/vcs.rs`.

**Closure evidence:** two clients editing one project, merging without loss, in a test.

---

## GAP-09 · Scripting API and plugin ecosystem

**How professional editors do it** (general architecture): a stable public API (Resolve:
Python/LUA + workflow integration plug-ins with JavaScript APIs, R9), plus media-plugin SDKs
(OFX, VST/AU, Adobe UXP/CEP). Requires ABI/versioning, sandboxing, documentation.

**Octavius code reality:**
- No plugin ABI: `abi_stable|dlopen|LoadLibrary` = 0; the only `libloading` uses are the ONNX
  Runtime probe (`rust/export/crates/mask-intel/src/ort_probe.rs:6`) and a benchmark loading
  `dxgi.dll`.
- `plugin` hits in the engine (229) are internal audio effect "plugins" (SoundCraft,
  `soundcraft-dsp/src/plugins.rs`), not third-party extension points; shell hits are Tauri
  plugins.
- `scripting` = 1 hit, a comment about SVG being a scripting format
  (`browser/upload_policy.rs:25`).
- The Tauri command surface (274 commands) is a typed IPC boundary, but it is internal
  (frontend-only) and carries no stability/versioning contract for external users.

**Exact gap:** no external extension surface of any kind.

**Where to work:** `octavius-app` dispatch API as the stable core; a new SDK crate or a
constrained Tauri API; long-term OFX/VST hosts in the render/audio crates.

---

## GAP-10 · Platform uploads and DCP delivery

**How professional editors do it** (general architecture): a render queue with presets,
watch folders, authenticated uploads, and DCP creation (JPEG2000 essence in MXF + CPL/PKL/ASSETMAP XML). Resolve documents direct YouTube/Vimeo/TikTok upload, render queue and DCP creation (R8).

**Octavius code reality:**
- `\bdcp\b` = 0 hits in all four areas.
- Export is file-based: `ner-runtime` pipeline → FFmpeg → muxer → validation → atomic promote
  (draft 07). `upload` hits concern media ingest (`upload-store.ts`, `octavius_ingest_blob_*`),
  not delivery.
- A render queue is absent; the export manager tracks single jobs (`export_manager.rs`,
  `export_watchdog.rs`).

**Exact gap:** no delivery queue, no authenticated upload, no DCP/broadcast packaging.

**Where to work:** `commands/export.rs`, `rust/export/crates/runtime`, `muxer`, `encoder`
(JPEG2000 via FFmpeg), new delivery module.

---

## GAP-11 · Smart bins and metadata media management

**How professional editors do it** (general architecture): a media database with rich
metadata and saved queries that materialise as auto-updating bins; power bins shared across
projects; face/person tagging. Resolve documents Smart Bins, Power Bins and 200+ metadata
parameters (R8).

**Octavius code reality:**
- `smart.?bin` = 0 hits everywhere.
- Organisation is folder-based: the command set includes `ADD_FOLDER`, `REMOVE_FOLDER`,
  `RENAME_FOLDER`, `MOVE_FILE_TO_FOLDER` (`octavius-core/src/commands.rs:445-451`) and
  `Project.folders` (`model.rs`).
- Metadata exists (media probes, `MediaAsset`), but no query/index over it was found in the
  inspected media paths.

**Exact gap:** metadata-driven, query-based bins and cross-project power bins do not exist.

**Where to work:** `octavius-app/src/media_ops.rs`, `asset_store`, `octavius-media`, project
panel UI.

---

## GAP-12 · Hardware control surfaces

**How professional editors do it** (general architecture): MIDI/HID/USB device protocols
(Mackie Control, HUI, EuCon), mapping transport/knobs/faders to commands, and feedback to
displays. Resolve documents a panel/console ecosystem (R12).

**Octavius code reality:**
- No MIDI device input: the `midi` hits are virtual-instrument parameters - General-MIDI-style
  drum note map (`soundcraft-dsp/src/plugins/drums.rs:1`), MIDI key/velocity parameters
  (`sampler.rs:127`), a `fn midi(...)` note dispatcher (`synth.rs:528`), and file-extension MIME
  types (`media_ops.rs:695-718`).
- `control.?surface` = 1+1+1 hits (incidental).
- Transport control is the in-app UI/commands (`playback_clock.rs`, `commands/playback.rs`).

**Exact gap:** no external control-surface device layer.

**Where to work:** new shell module bridging MIDI/HID to `EditorCommand` transport commands;
`playback_clock.rs`.

---

## GAP-13 · macOS / Linux support

**How professional editors do it** (general architecture): platform abstraction for windowing,
audio devices, GPU backends, file dialogs, process management, and packaging per OS.
Resolve lists macOS, Windows and Linux support (R12).

**Octavius code reality:**
- The Tauri shell contains Win32-specific implementations: `browser/host/imp/windows_imp/*`
  (win32 window embedding), `preview_surface/win32.rs`, `resource_telemetry_pdh.rs`
  (Windows PDH), `browser/chromium_host/win32_window.rs`.
- `target_os` cfgs are sparse (windows 4, macos 6, linux 9, android 3, ios 1 across rust/ and
  the shell), i.e., platform branching exists mainly in audio/device code, not in the UI host.
- Packaging is a Windows WiX MSI (`packaging/wix/Product.wxs`, `output.msi`).
- `tauri.conf.json` targets the Windows webview offline installer
  (`windows.webviewInstallMode: offlineInstaller`).

**Exact gap:** Windows-only at the host layer; cross-platform would require abstracting the
browser host, preview surface, telemetry and packaging.

**Where to work:** `browser/host/imp/` (platform trait already exists: `facade.rs`,
`imp/mod.rs` with `stub.rs`), `preview_surface`, `resource_telemetry_platform.rs`, `packaging`.

---

## 1. Cross-cutting pattern

The gaps are not uniformly "feature not written". They fall into four distinct classes, which
need different engineering responses:

| Class | Examples | Response |
|---|---|---|
| **Absent at every layer** (model, commands, UI) | multicam, smart bins, DCP, collaboration, control surfaces | Design and build the whole vertical |
| **Data model or engine exists, no consumer** | proxy registry, VCS merge engine, `interchange.rs`, unused ops modules | Wire or delete; integration work, not new invention |
| **Format or library support only** | HDR colour science, ambisonic WAV parsing, MIDI synth params, LUT module | Plumb through the render/export/mix contracts |
| **Internal analogue, not a product feature** | render-graph vs node compositor; SoundCraft plugins vs plugin SDK; transcript vs text-based editing | Productise the internal mechanism |

## 2. Where the real work is

Ranked by leverage for the user, based on the evidence above:

1. **Wire what exists** (proxy, VCS, interchange, LUT) - cheapest, highest trust payoff.
2. **Plumb partial capabilities** (HDR frame contract, immersive bus) - medium cost, needs one
   contract decision each.
3. **Build absent verticals** (multicam, text-based editing, smart bins, delivery) - full
   feature work.
4. **Productise internal analogues** (node compositor, plugin SDK, AI audio) - largest scope,
   only after 1-3.

This is consistent with the roadmap's premise: correctness and trust first, capability parity
second, differentiation last.
