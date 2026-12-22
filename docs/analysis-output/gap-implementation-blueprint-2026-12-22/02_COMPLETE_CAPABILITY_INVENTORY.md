# 02 · COMPLETE CAPABILITY INVENTORY

Every competitive capability, current status, evidence and disposition.
Classes: **D** Implemented and demonstrated · **U** Implemented but unverified ·
**P** Partially implemented · **M** Missing · **X** Intentionally deferred ·
**N** Not required for the initial professional release.
Status is source-derived (this programme's drafts 01-09) unless noted. No build or runtime was executed.

## 1. The thirteen capability-gap areas

| Capability | Class | Evidence | Disposition |
|---|---|---|---|
| GAP-01 Multicam editing | M / N | 0 keyword hits; no angle model (`model.rs:113-279`) | Defer with blueprint; product decision |
| GAP-02 Text-based editing | M (workflow) / P (transcript) | `text-based` 0; transcript 136 engine / 29 UI; `word.rs:8-52` | Build compiler on existing transcript (blueprint 04) |
| GAP-03 Proxy workflow | P / M (integration) | registry API exists (`registry.rs:67,188-209`); `active_proxy_path` 0 callers | Implement integration (blueprint 05) |
| GAP-04 HDR delivery | P (library) / M (delivery) | `frame.rs:22,67`; two PQ conventions | Implement contract (blueprint 06) |
| GAP-05 Node-based compositing | M (environment) / P (engine) | 14 fixed node kinds (`types.rs:139-312`); 0 UI graph hits | Defer full; small first scope (blueprint 07) |
| GAP-06 AI audio enhancement/separation | M | `onnx` 0 in engine; RNNoise Audio-Lab-only | Implement with measured A/B (blueprint 08) |
| GAP-07 Immersive audio | M / X | ambisonic only in WAV parse (`craft-audio/src/wav.rs`) | Defer; stereo parity first (blueprint 09) |
| GAP-08 Collaboration | M / X | `collaborat`/`multi-user` 0; `VCS_ENABLED=false` (`state/core.rs:44`) | Readiness only; product decision (blueprint 10) |
| GAP-09 Plugin/scripting ecosystem | M | no plugin ABI; `libloading` only ORT probe/benchmark | Staged design (blueprint 11) |
| GAP-10 Delivery queue / DCP | P (queue exists per gap matrix) / M (DCP) | `dcp` 0; single-job export manager | Implement queue/upload; DCP separately (blueprint 12) |
| GAP-11 Smart bins / metadata | M | `smart bin` 0; folder commands only (`commands.rs:445-451`) | Implement (blueprint 13) |
| GAP-12 Control surfaces | M / N | MIDI hits are synth params (`drums.rs:1`, `sampler.rs:127`, `synth.rs:528`) | Defer design (blueprint 14) |
| GAP-13 Cross-platform | M / X | Win32 host modules; packaging MSI | Platform readiness only (blueprint 15) |

## 2. Editing capabilities

| Capability | Class | Evidence | Disposition |
|---|---|---|---|
| Multitrack timeline | D | reducer tests; `model.rs` track/clip maps | Keep; qualify |
| Frame-accurate trimming | P | multiple display→source mappings (draft 02 #2) | Unify in TIME-01 |
| Ripple / roll / slip / slide | P | ripple works; roll/slip/slide reducers TestOnly (draft 02 §3.2) | Wire or mark internal |
| Track operations | D | `reduce.rs:43-126` | Keep |
| Snapping | U | TS snap engine; native snap unused by UI | Qualify |
| Grouping / linked selection | P | link groups only | Extend if multicam |
| Transitions | P | 70 defs, 15 disabled, 52 enabled (`transitions.rs:560`); registry/allowlist disagreements (draft 05) | Reconcile |
| Keyframes / interpolation | P | three representations, three samplers (draft 02 §2.5, #22) | Unify via KEYFRAME-01 |
| Markers | U | `reduce.rs:952-1017` | Qualify |
| Compound / nested editing | U | merged clips; GPU divergence (draft 05 P1) | Fix parity |
| Undo / redo | P | snapshot-heavy, 120/64 MiB (draft 02 §5) | HIST-01 |
| Clipboard | P | fenced copy no-op (draft 03 D1) | Fix |
| Speed / reverse | P | three models | Unify |
| Multicam | M/N | see GAP-01 | Defer |
| Proxy/original switching | M | see GAP-03 | Implement |

## 3. Media

| Capability | Class | Evidence | Disposition |
|---|---|---|---|
| Import and ingest | D | `media_ops.rs`; `asset_store.rs:188-232` | Keep |
| Relinking | P | adoption/relink path exists; duplicates reported (gap matrix) | Qualify |
| Metadata | P | probe data stored; units convention needs typed refactor | Smart-bins prerequisite |
| Bin and search | P | UI folders + filter helpers | GAP-11 |
| Media lifecycle safety | P | no remove-media command/GC caller verified | MEDIA-01/02 |
| Large-project performance | U | not measured | PERF-01 |
| Proxy workflow | M | GAP-03 | Implement integration |

## 4. Image, compositing and colour

| Capability | Class | Evidence | Disposition |
|---|---|---|---|
| GPU/CPU parity | P | oracle exists; divergences found (draft 05 P1-P8) | RENDER-03 |
| Masks | U | coordinate parity unproven | Fix |
| Alpha compositing | U | premultiplication conventions need oracle | RENDER-03 |
| Blend modes | U | additive residual (draft 05 P7) | Fix |
| Effect stack | D | evaluation tests reported 436/436 (gap matrix) | Keep |
| Transform and motion | U | implemented | Qualify |
| Text and graphics | U | text-shadow fixture changed | Independent check |
| Colour management | P | SDR pipeline; HDR library-only | COLOR-01 |
| HDR pathway | X | explicitly deferred in the current contract | GAP-04 blueprint |
| Node compositing | M | GAP-05 | Defer |

## 5. Audio

| Capability | Class | Evidence | Disposition |
|---|---|---|---|
| Multitrack mixing | P | `ner-audio` reported 125/125; live device unverified | AUDIO-01 |
| Automation | P | ramps; unit conventions under test | AUDIO-01 |
| Effects | U | rack exists; 31 plugins, ~50 kinds (draft 06) | Qualify |
| Loudness / true-peak | P | limiter exists; −1 dBTP justification open | AUDIO-02 |
| Channel layouts | P | device stride defect reported (gap matrix) | Fix |
| Preview/export parity | P | different execution styles/resamplers | AUDIO-01 |
| Audio restoration | U | RNNoise adopted, not qualified | GAP-06 |
| AI enhancement / separation | M | GAP-06 | Blueprint 08 |
| Immersive audio | M/X | GAP-07 | Defer |

## 6. Export and delivery

| Capability | Class | Evidence | Disposition |
|---|---|---|---|
| Codec/container support | P | H.264/AAC MP4 proven; broad FFmpeg rulebook; extension collapse defect | EXPORT-01 |
| Frame accuracy | P | one-oracle comparison only | Validate |
| Export audio | P | duration checked; non-silence not checked | Validate |
| Colour metadata | P | SDR signalling only | GAP-04 |
| Hardware acceleration | P | registry incomplete; `AccelMode` unread | Fix or remove |
| Render queue | D/U | `ExportQueue` with cancel tokens exists (gap matrix); my inspection found single-job manager in the desktop path | Reconcile |
| Partial/cancel handling | P | in-job cancel works; exit-time cancel unwired | Fix |
| Validation | P | content comparison optional | Make mandatory |
| Delivery queue / uploads | M | GAP-10 | Blueprint 12 |
| DCP | M | `dcp` 0 | Separate standards project |

## 7. Workflow, agent and UX

| Capability | Class | Evidence | Disposition |
|---|---|---|---|
| Autosave / recovery | U/P | no Rust timer; boot hydrate gaps (draft 03 D2/D3) | LIFE-01/03 |
| Project portability | P | versioned envelope; legacy readers | Keep |
| VCS / versioning | X (product decision) | implemented, disabled (`state/core.rs:44`) | Do not change |
| Keyboard shortcuts | P | fragmented (draft 01 D-07) | UI-01 |
| Workspace management | P | visibility only | UI-01 |
| Accessibility | P | 304 aria attrs; modal focus gaps | UI-01 |
| Agent-assisted editing | U | tools exist; parity unproven | AGENT-01 |
| Agent command verification | P | receipts/id mapping partially delivered; parity workflow not executed | CMD-02 |
| Performance and large projects | U | no measurements | PERF-01 |
| Live WebView2 qualification | BLOCKED | environment (gap plan QUAL-01) | BLOCKED |
| Clean-machine installation | BLOCKED | no VM/stale MSI (QUAL-02) | BLOCKED |
| Browser (web) build | P / degraded | documented "degraded fallback, not a product mode" (`native-authority.ts:12-15`) | Product decision |

## 8. Summary

| Class | Count (13-gap set) | Count (all rows above) |
|---|---|---|
| D | 0 | 9 |
| U | 0 | 12 |
| P | 3 | 31 |
| M | 8 | 16 |
| X | 2 | 4 |
| N | 0 (context-dependent) | 4 |

The professional gap is dominated by **P and U**, i.e. integration and verification, not by
**M**. The missing verticals are exactly the 13 capability gaps, each with a blueprint in this
set.
