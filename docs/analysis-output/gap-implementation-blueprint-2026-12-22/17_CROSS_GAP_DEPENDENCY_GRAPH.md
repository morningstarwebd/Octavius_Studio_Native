# 17 · CROSS-GAP DEPENDENCY GRAPH

Shared contracts, critical path, parallel work and blockers across the 13 capability gaps and
the foundation workstreams. 2026-12-22.

## 1. Shared contracts (must be stable before dependent gaps)

| Contract | Owner | Consumers |
|---|---|---|
| Command envelope + receipt + `CommandSemantics` | CMD-01 (`octavius-core`, `octavius-app`) | GAP-02, GAP-05, GAP-08, GAP-09, AGENT-01 |
| One timeline↔source time map | TIME-01 (`time_convert`, `temporal`) | GAP-01, GAP-02, GAP-04, GAP-06, GAP-07 |
| Media identity + registry + lease/GC | MEDIA-01/02 (`octavius-media`, `asset_store`) | GAP-03, GAP-10, GAP-11 |
| Canonical frame + colour context + HDR metadata | COLOR-01 / RENDER-01 (`ner-color`, `renderer/frame.rs`) | GAP-04, GAP-05, GAP-06 |
| Render plan from immutable snapshot | RENDER-01 (`evaluation`, `render-graph`) | GAP-04, GAP-05, GAP-06 |
| Project lifecycle + recovery state machine | LIFE-01/02/03 (`commands/project.rs`, `state/core.rs`) | GAP-08, GAP-10 |
| Local inference/model management | GAP-06 (pattern: `mask-intel` ORT) | GAP-07, GAP-09 |
| VCS snapshot/merge API | octavius-vcs (disabled in product) | GAP-08 |
| Preview/export audio parity | AUDIO-01 (`ner-audio`) | GAP-06, GAP-07 |
| Platform abstraction | GAP-13 | GAP-08 (server), GAP-12 (device) |

## 2. Dependency graph

```mermaid
graph TD
  subgraph Foundation
    CMD[CMD-01 command semantics]
    TIME[TIME-01 time map]
    HIST[HIST-01 undo model]
    MEDIA[MEDIA-01/02 registry+GC]
    LIFE[LIFE-01/02/03 lifecycle]
    RENDER[RENDER-01/02/03/04 parity]
    COLOR[COLOR-01 colour pipeline]
    EXPORT[EXPORT-01 delivery correctness]
    AUDIO[AUDIO-01/02 audio primitives]
    UI[UI-01 projection]
    PERF[PERF-01 measurement]
    QUAL[QUAL-01/02 runtime+install]
  end
  CMD --> HIST
  TIME --> GAP01[GAP-01 Multicam]
  TIME --> GAP02[GAP-02 Text-based editing]
  CMD --> GAP02
  MEDIA --> GAP03[GAP-03 Proxy]
  RENDER --> GAP04[GAP-04 HDR]
  COLOR --> GAP04
  EXPORT --> GAP04
  RENDER --> GAP05[GAP-05 Node compositing]
  CMD --> GAP05
  AUDIO --> GAP06[GAP-06 AI audio]
  GAP04 --> GAP06
  AUDIO --> GAP07[GAP-07 Immersive]
  GAP06 --> GAP07
  LIFE --> GAP08[GAP-08 Collaboration]
  VCS[(octavius-vcs)] --> GAP08
  CMD --> GAP09[GAP-09 Plugin SDK]
  MEDIA --> GAP10[GAP-10 Delivery/DCP]
  EXPORT --> GAP10
  MEDIA --> GAP11[GAP-11 Smart bins]
  UI --> GAP12[GAP-12 Control surfaces]
  GAP13[GAP-13 Cross-platform]
  GAP08 -. server .-> GAP13
  GAP12 -. device .-> GAP13
  PERF --> RENDER
  QUAL --> EXPORT
  QUAL --> GAP04
```

## 3. Critical path

1. **Wave 0**: measurement + parity harness + CI (PERF-01, RENDER-03 harness, test integrity).
2. **Wave 1**: CMD-01 → HIST-01; TIME-01; RENDER-01→04; COLOR-01; EXPORT-01; LIFE-01→03;
   AUDIO-01→02; MEDIA-01→02; UI-01.
3. **Wave 2** (integration-first): GAP-03 Proxy (MEDIA), GAP-11 Smart bins (MEDIA),
   GAP-10 Delivery queue (EXPORT), GAP-02 Text-based editing (CMD+TIME).
4. **Wave 3** (contract-changing): GAP-04 HDR (COLOR+RENDER+EXPORT), GAP-06 AI audio
   (AUDIO+inference), GAP-01 Multicam (TIME+CMD+UI).
5. **Wave 4** (architecture/product): GAP-05 Node compositing, GAP-09 Plugin SDK,
   GAP-08 Collaboration (blocked PD-01), GAP-07 Immersive, GAP-12 Control surfaces,
   GAP-13 Cross-platform (blocked PD-04).

## 4. Parallel work groups (no shared files)

| Group | Gaps | Safe in parallel with |
|---|---|---|
| A | GAP-03 Proxy + GAP-11 Smart bins | Everything (media registry paths) |
| B | GAP-10 Delivery queue | Everything except EXPORT-01 owner |
| C | GAP-02 Text-based editing | GAP-01 (both touch core commands? no: GAP-02 touches captions + commands; coordinate `commands.rs`) |
| D | GAP-04 HDR + GAP-06 AI audio | GAP-03/10/11 |
| E | GAP-01 Multicam + GAP-05 Compositing | Not each other (both touch model/render graph) |
| F | GAP-08/09/12/13 design-only | Everything (documents only) |

## 5. Blockers

| Blocker | Blocks | Type |
|---|---|---|
| Ownership handoff of `dispatch_fenced.rs`, `history.rs`, `keyframes.rs`, `reducer/*`, `time_convert.rs`, `reducer.ts`, `state/core.rs` | CMD-01, CMD-02, TIME-01, HIST-01, KEYFRAME-01 | Process (Wave 1 handoff NOT ESTABLISHED) |
| PD-01 VCS enablement | GAP-08 | Product decision |
| PD-04 platform scope | GAP-13 | Product decision |
| EN-01 no runtime on this host | All "runtime" acceptance gates | Environment |
| EN-04 shell build libclang | Shell verification | Environment |
| Render parity (RENDER-03) | GAP-04, GAP-05, GAP-06 quality proof | Technical |
| Audio parity (AUDIO-01) | GAP-06, GAP-07 | Technical |

## 6. Conflict rules

- Two gaps may not edit the same file concurrently. `18_FILE_LEVEL_IMPLEMENTATION_INDEX.md`
  records file ownership.
- A gap depending on an unstable contract may only produce design documents until the
  contract's owner releases it.
- The concurrent programme's in-progress files are read-only to this programme.
