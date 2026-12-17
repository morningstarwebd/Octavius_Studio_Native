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
