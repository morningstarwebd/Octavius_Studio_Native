# ENGINEERING DECISION REGISTER

> **No entry marked `PROPOSED` is approved.** This register separates binding
> human decisions from audit recommendations. Evidence: repository reports and
> source at `rename/catalogue-rebrand` / `6e531fa13` (2026-12-17).

## Status vocabulary

| Status | Meaning |
|---|---|
| `ACCEPTED` | Human-approved and binding |
| `PROPOSED` | Recommended by an audit; **not** approved |
| `PENDING` | Needs investigation or measurement before a decision |
| `REJECTED` | Considered and declined |
| `SUPERSEDED` | Replaced by a later entry |

---

## A. ACCEPTED decisions (binding)

| ID | Decision | Status | Source |
|---|---|---|---|
| AD-01 | EO01 Transit removal is accepted; the unused vendored Transit DAW engine is removed and the cpal fork retained. | ACCEPTED | User directive; `EXECUTION_01_COMPLETION_REPORT.md` |
| AD-02 | EO02 Craft ecosystem audit is complete as a read-only provenance/dependency/integration audit. | ACCEPTED | User directive; `EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md` |
| AD-03 | EO03-TEPA is the active technology investigation. Do not interrupt, replace, restart or duplicate it. | ACCEPTED | User directive |
| AD-04 | EO03-CRAFT remains paused. | ACCEPTED | User directive |
| AD-05 | Existing FilmCraft-derived functionality, RNNoise, and other adopted components must not be casually removed. Provenance and real usage must be verified, and attribution preserved. | ACCEPTED | User directive; EO02 |
| AD-06 | No commits without explicit human authorisation. | ACCEPTED | User directive |
| AD-07 | No broad rewrites or dependency upgrades without evidence and approval. | ACCEPTED | User directive |
| AD-08 | Offline-first philosophy; avoid paid AI APIs and mandatory subscription dependencies. | ACCEPTED | Project constraints (`Readme.md`, EO audit constraints) |
| AD-09 | Respect the Rust-native processing direction; TypeScript/Node.js remains for the existing frontend and editing systems; no Python in the editor processing pipeline. | ACCEPTED | Project constraints |
| AD-10 | Rendering precision is selected by one authoritative typed profile: `Rgba8Fast` remains the default fast profile; `Rgba16FloatQuality` is the quality profile. Quality mode must never silently downgrade to RGBA8; unsupported operations/components must fail explicitly. Do not redesign the renderer or introduce a second precision architecture. | ACCEPTED | Human directive 2026-12-19 (Wave 2A acceptance + Wave 2B brief) |
| AD-11 | Rendering Wave 1 (RGBA8 infrastructure) and Wave 2A (production FP16 integration) are complete; Wave 2B (full FP16 rendering subsystem support) is the active rendering workstream; Wave 2C (end-to-end delivery and qualification: preview cache, complete FP16 export integration) must not start until 2B is complete and qualified. | ACCEPTED (status superseded by AD-12) | Human directive 2026-12-19; `CURRENT_PROJECT_STATE.md` §3.1; AW-20261219-01/02 |
| AD-12 | Wave 2B is implementation-complete. Temporal blending is evaluated into `RenderNode::Media::temporal_blend` using the same `temporal_neighbour` helper as the CPU pre-pass; the FP16 executor fetches the neighbour canonical frame and blends in linear premultiplied working space, failing explicitly on a missing neighbour. 8-bit in-process stills and GStreamer sources reporting ≤8-bit decode depth are qualified; >8-bit GStreamer and >8-bit stills are rejected, never silently downgraded. RGBA8 remains the default fast profile. Human accepted the reported scope and tests as evidence of substantial completion 2026-12-19 while keeping formal acceptance pending integration/qualification gaps. | ACCEPTED (substantial completion 2026-12-19; formal acceptance pending) | Wave 2B implementation 2026-12-19; `CURRENT_PROJECT_STATE.md` §3.1, §4; AW-20261219-02 |
| AD-13 | Wave 2C is ACTIVE (2026-12-19). Its six carry-ins are preview delivery, precision-aware preview cache, export integration, application profile selection, KI-28 high-bit-depth streaming, and end-to-end qualification on GTX 1650. Do not reopen Wave 2A/2B for broad investigation. FP16 working precision is distinct from high-bit-depth source preservation: 8-bit GStreamer/stills participating in FP16 rendering does not recover original source precision. An RGBA8 cache artifact must never be served as FP16 or vice versa. | ACCEPTED | Human directive 2026-12-19; `CURRENT_PROJECT_STATE.md` §3.1; AW-20261219-03 |
| AD-14 | Preview cache precision is explicit, not inferred: `FrameKey` and cached frames carry `RenderingProfile` plus a `CachePixelFormat` (`Rgba8SrgbStraight` or `Rgba16FloatLinearPremultiplied`). A profile change clears the whole cache; mismatched keys/payloads are hard misses; the shell's RGBA8 boundary conversion is tagged RGBA8 even when produced under the quality profile and therefore never satisfies an FP16 lookup. No silent conversion is attempted in either direction. | ACCEPTED (implementation decision 2026-12-19) | Wave 2C-2; `octavius-playback/src/frame_cache.rs`; `apps/desktop/src-tauri/src/preview_loop/render.rs`; `apps/desktop/src-tauri/src/state/core.rs` |
| AD-15 | Export working precision is owned by `ExportConfiguration.rendering_profile` (and `BakeSettings.rendering_profile` for bake jobs), defaulting to RGBA8 for older clients. The renderer and canonical bridge preserve FP16 working data; the RGBA8 encoder/raw-stream boundary converts explicitly. Requesting a >8-bit final delivery format remains refused until a verified high-bit-depth output path exists; FP16 working precision is not equivalent to high-bit-depth delivery. | ACCEPTED (implementation decision 2026-12-19) | Wave 2C-3; `ner-protocol/src/export_config.rs`; `ner-protocol/src/messages.rs`; `ner-runtime/src/bake_job.rs`; `ner-encoder/src/lib.rs`; `apps/desktop/src-tauri/src/commands/export.rs` |
| AD-16 | Application rendering profile selection is one persisted, typed preference. The shell's `PreviewConfig` carries the profile, `octavius_preview_config` rejects unknown spellings, and every preview write (enable, resize, cancel, adoption, preference change) replays the requested profile so geometry-only writes cannot restore RGBA8. A profile change retires live/paused/historical/baked GPU pipelines and clears the precision-aware cache; new export configs inherit the global selection while the canonical config field remains authoritative at export time. | ACCEPTED (implementation decision 2026-12-19) | Wave 2C-4; `apps/desktop/src-tauri/src/models.rs`; `apps/desktop/src-tauri/src/commands/preview.rs`; `apps/desktop/src-tauri/src/state/transport.rs`; `apps/editor-ui/src/features/editor/settings/app-preferences.ts`; `apps/editor-ui/src/features/editor/player/native-preview-driver.ts`; `apps/editor-ui/src/features/editor/render/export/export-config.ts` |

## B. PROPOSED decisions (audit recommendations — NOT approved)

From `docs/architecture-replacement-audit/02_DECISION_REGISTER.md` (R-series).
Each entry's full rationale and deletion/replacement detail is in that report.

| ID | Subsystem | Proposed decision | Status |
|---|---|---|---|
| R-01 | Media pipeline (demux/decode/seek/timestamps) | Consolidate on GStreamer; remove craft codecs/demuxers and per-frame FFmpeg spawn | **PROPOSED** |
| R-02 | Audio engine | One mix graph + one DSP stack; replace loudness analysis; remove Transit duplicates | **PROPOSED** |
| R-03 | Typography | One Skia shaping/layout/paint pipeline; ICU4X itemisation; remove legacy painter | **PROPOSED** |
| R-04 | Colour/grading/precision | OpenColorIO + FP16 linear; one grading implementation; delete u8 grading | **PROPOSED** |
| R-05 | GPU rendering/compositing | Retain wgpu; consolidate compositing on GPU; remove duplicate CPU kernels | **PROPOSED** |
| R-06 | Effects/transitions | Single registry + single execution model; investigate OpenFX as plugin boundary | **PROPOSED** |
| R-07 | Captions/alignment | Replace timing heuristics with an established forced aligner; retain whisper.cpp ASR | **PROPOSED** |
| R-08 | Masking/rotoscoping | Maintained ORT bindings; investigate OpenCV mask ops; retain SAM2 | **PROPOSED** |
| R-09 | Version control/history | Investigate git-backed history vs custom VCS; retain semantic merge | **PROPOSED** |
| R-10 | Persistence/autosave/recovery | Investigate SQLite transactional store; one save authority; retain manifest | **PROPOSED** |
| R-11 | Playback/preview/presentation | Consolidate one presentation path; investigate GStreamer clock | **PROPOSED** |
| R-12 | UI state/command/IPC | Rust single source of truth; remove TS reducer twin | **PROPOSED** |
| R-13 | Encoding/muxing/validation | Retain FFmpeg encode/mux; remove unused encoder/craft muxers | **PROPOSED** |
| R-14 | Interchange | Investigate OpenTimelineIO; remove unused XML path | **PROPOSED** |
| R-15 | Media assets/proxies/caches | Retain asset store; add proxy generation; investigate preview cache | **PROPOSED** |
| R-16 | Diagnostics/resource/dev tools | Retain bounded diagnostics; remove off-path Python tool | **PROPOSED** |
| R-17 | Build/CI/packaging/hygiene | Add CI gates; remove dead stubs/artifacts | **PROPOSED** |
| R-18 | Dead vendored code | Remove Transit DAW; keep cpal | **PROPOSED** (effectively executed by AD-01) |

From `EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md` (D-series):

| ID | Subject | Proposed decision | Status |
|---|---|---|---|
| D-01 | `craft-audio` WAV float32 subset | Retain + investigate conditional replacement | **PROPOSED** |
| D-04 | `soundcraft-dsp` | Retain (active Audio Lab chain/meters) | **PROPOSED** |
| D-05 | `rnnoise` | Retain; third-party notice must remain | **PROPOSED** |
| D-07 | `ner-audio/src/rack/adopted/*` | Retain (11 active FilmCraft DSP ports) | **PROPOSED** |
| D-08 | `ner-renderer/src/vendor/*` | Retain (25 active FilmCraft modules) | **PROPOSED** |
| D-10 | Evaluation FilmCraft-derived helpers/registries | Retain + investigate consolidation | **PROPOSED** |

From `EXECUTION_03B_TECHNOLOGY_EXPLORATION_PERFORMANCE_AUDIT.md`:

| ID | Candidate | Decision status |
|---|---|---|
| TQ-01 | GStreamer as media authority | Qualification candidate — **NOT ADOPTED** |
| TQ-02 | Persistent libav/FFmpeg decode | Qualification candidate — **NOT ADOPTED** |
| TQ-03 | wgpu render authority | Qualification candidate — **NOT ADOPTED** |
| TQ-04 | Skia text authority | Qualification candidate — **NOT ADOPTED** |
| TQ-05 | OpenColorIO colour authority | Qualification candidate — **NOT ADOPTED** |
| TQ-06 | Forced-aligner captions | Qualification candidate — **NOT ADOPTED** |

The decision rule: no replacement is authorised until capability, parity,
licence, build, Windows/GPU/offline, and measured-advantage gates pass.

## C. PENDING investigations

| ID | Question | Blocked on |
|---|---|---|
| P-01 | Which media authority should own demux/decode/seek? | EO03-TEPA-A measurements + EO03B decision rule |
| P-02 | Does Craft WAV decode require native codecs at runtime? | EO03-CRAFT (paused) |
| P-03 | Is the custom VCS the right long-term owner vs git? | No active phase; R-09 is a proposal only |
| P-04 | Is SQLite justified for autosave/recovery? | No active phase; R-10 is a proposal only |
| P-05 | What is the real export throughput bottleneck? | EO03-TEPA-A |
| P-06 | Should GitHub language statistics be corrected by vendoring rnnoise? | Human decision; see the 2026-12-17 C-classification report |

## D. Register rules

1. Only a human can move an entry to `ACCEPTED` or `REJECTED`.
2. Agents must not cite `PROPOSED` entries as if they were policy.
3. Every accepted entry must name its evidence.
4. Superseding a decision requires a new entry that references the old one.
