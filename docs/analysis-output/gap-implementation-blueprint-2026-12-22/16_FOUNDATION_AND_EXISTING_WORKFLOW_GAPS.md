# 16 · FOUNDATION AND EXISTING WORKFLOW GAPS

The non-feature correctness and workflow gaps, reconciled against the existing workstreams
(CMD, TIME, HIST, MEDIA, LIFE, RENDER, COLOR, EXPORT, AUDIO, UI, AGENT, PERF, QUAL) in
`03_DETAILED_IMPLEMENTATION_PLAN.md` and the defect register in
`OCTAVIUS_RUNTIME_AND_QUALITY_BASELINE.md` (KI-xx).

## 1. Command and editing integrity (CMD)

| Gap | Evidence | Disposition |
|---|---|---|
| Ordinary vs fenced dispatch disagree on undo/history classification | `is_undoable` vs `OperationClass`; draft 02 #4, 03 D12 | CMD-01 (one `CommandSemantics` descriptor) |
| Fenced clipboard copy becomes NoOp receipt | `dispatch_fenced.rs:254-258`; draft 03 D1 | CMD-01 |
| TS mirror implements 95 arms vs 118 Rust registry strings | `03_DETAILED_IMPLEMENTATION_PLAN.md` CMD-01 | CMD-01 + parity suite |
| No-op roll/slip/slide create undo entries | `timeline_ops.rs:727-808`; `reduce.rs:183-194` | CMD-01 / HIST-01 |
| `SPLIT_CLIP.temporaryIds` ignored | `clips.rs:402-411` vs `:438-441` | CMD-02 |
| Duplicate registration `octavius_vcs_preview_begin`; duplicated `#[cfg(not(test))]` | `app.rs` macro (lead count 275 raw / 274 unique) | CMD-01 hygiene |

## 2. Time (TIME)

| Gap | Evidence | Disposition |
|---|---|---|
| One source-time mapping not used everywhere | `timeline_ops.rs:30-39` vs `time_convert.rs`; draft 02 #2 | TIME-01 |
| Two fps preset tables | `time.rs:140-159` vs `timebase.rs:61-84` | TIME-01 |
| Empty timeline duration contract | `content_upper_ms` returns 10,000 ms for empty (`commands/playback.rs:118`) | TIME-02 (delivered per handoff) |

## 3. History (HIST)

| Gap | Evidence | Disposition |
|---|---|---|
| Exact inverses for 7 variants only; snapshots otherwise | `history.rs:936-1156`; draft 02 §5 | HIST-01 |
| Depth collapses on large projects (120 entries / 64 MiB) | `history.rs:45,52` | HIST-01 |
| Split undo can be lost when `finish_clip_edit` returns None | `dispatch.rs:188-202`; `history.rs:1264-1284` | HIST-01 |

## 4. Media (MEDIA)

| Gap | Evidence | Disposition |
|---|---|---|
| One media registry not authoritative | `MediaAsset` in persistence, uploads in UI; `03_DETAILED_IMPLEMENTATION_PLAN.md` MEDIA-01 | MEDIA-01 |
| No remove-media command / GC caller verified | gap matrix | MEDIA-01/02 |
| Lease/GC race protection unproven | draft 04, 08 | MEDIA-02 |
| Proxy model with no consumer | `active_proxy_path` 0 callers | GAP-03 |

## 5. Lifecycle and recovery (LIFE)

| Gap | Evidence | Disposition |
|---|---|---|
| Boot hydrate skips publication gate; `saved_revision=0` vs revision 1 | `project.rs:304-339` vs `:259-260`; `state/core.rs:555` | LIFE-01/02 |
| No Rust autosave timer; recovery UI-driven | `commands/vcs.rs:609-665` | LIFE-03 |
| Recovery start failure silently discarded | `project.rs:248-256` | LIFE-03 |
| `clean_exit` never persisted true | `recovery.rs:275-281` | LIFE-03 |
| Recovery debounce duplicated; `should_snapshot` production-dead | `vcs.rs:21-22,626-630`; `recovery.rs:216-232` | LIFE-03 |
| Out-of-order `project-changed` emission possible | `models.rs:217-229` | LIFE-02 / UI-01 |

## 6. Rendering and colour (RENDER, COLOR)

| Gap | Evidence | Disposition |
|---|---|---|
| Merged-clip GPU divergence | draft 05 P1 | RENDER-03 |
| Mask coordinate space mismatch | draft 05 P2 | RENDER-03 |
| 54 GPU effect kinds via 7 family shaders | draft 05 P3 | RENDER-02/03 |
| FP16 qualifies 6 transitions, no fallback | `fp16.rs:37-45`; `pipeline.rs:1615-1624` | RENDER-02 |
| 3 GPU-advertised transitions absent | draft 05 P5 | RENDER-02 |
| Additive blend differs | draft 05 P7 | RENDER-03 |
| Two FP16→RGBA8 conversions | `pipeline.rs:753-778` | RENDER-03 |
| Cross-dissolve residual 17.468 vs law `< 2.0` | Wave 1 handoff | RENDER-04 (do not change tolerance first) |
| Two PQ normalisations | `color/lib.rs:276` vs `transform.rs:25,43` | COLOR-01 |
| Grading vs Lumetri units | `grading.rs:61-77` vs `lumetri.rs:394-414` | COLOR-01 |
| Renderer SDR-only; HDR metadata discarded | `frame.rs:22,67` | GAP-04 |
| User LUT stage absent | draft 05 D11 | COLOR-01 |
| GPU/parity tests pass without adapter | draft 05 D16 | Test integrity (below) |

## 7. Export (EXPORT)

| Gap | Evidence | Disposition |
|---|---|---|
| Extension collapse for many formats; sequence export blocked | draft 07 | EXPORT-01 |
| Bake placeholder reports success | draft 07 | EXPORT-01 |
| `AccelMode` unread; hardware fallback flags wrong | draft 07 | EXPORT-01 |
| Two pipelines / three job-state owners | draft 07 | EXPORT-01 |
| Validation optional | gap matrix | EXPORT-01 |

## 8. Audio (AUDIO)

| Gap | Evidence | Disposition |
|---|---|---|
| Two render paths with different resamplers | draft 06 | AUDIO-01 |
| Channel-layout device stride defect | gap matrix | AUDIO-01 |
| Limiter ceiling justification | gap matrix | AUDIO-02 |
| RNNoise only in Audio Lab | `process.rs:155-170` | GAP-06 |

## 9. UI and agent (UI, AGENT)

| Gap | Evidence | Disposition |
|---|---|---|
| <1024 px drops timeline/project/effect panels | draft 01 D-03 | UI-01 |
| Shortcut surface fragmented | draft 01 D-07 | UI-01 |
| 4 context menus, 3 drag mechanisms | draft 01 D-08, #61 | UI-01 |
| Panel sizes not persisted | draft 01 D-09 | UI-01 |
| VCS UI offers disabled actions with misleading messages | draft 01 D-01 | UI-01 (do not enable VCS) |
| New Project doesn't reset native identity | draft 01 D-05 | UI-01 |
| Modal accessibility | draft 01 #66 | UI-01 |
| Agent vs UI edit parity unproven | draft 01 #39-40 | AGENT-01 |

## 10. Performance and qualification (PERF, QUAL)

| Gap | Evidence | Disposition |
|---|---|---|
| No benchmark measurements | this programme | PERF-01 |
| Live WebView2 qualification blocked | context docs; gap plan QUAL-01 | QUAL-01 (BLOCKED) |
| Installation qualification blocked | gap plan QUAL-02 | QUAL-02 (BLOCKED) |
| Shell build historically blocked by whisper-rs bindgen/libclang | engineering-control context | Environment limitation |

## 11. Cross-cutting structural debt

| Gap | Evidence | Disposition |
|---|---|---|
| TS and Rust reducers | `dispatch-facade.ts:32-41` | CMD-01; keep TS as labelled projection |
| Slint-era modules with no consumer | draft 03 D15 | Removal candidate |
| Unused ops modules | draft 03 D16 | Disposition needed (planned vs leftover) |
| 59 Rust-only IPC commands | draft 01 Appendix C | Wire or remove |
| Legacy WS export pipeline | draft 07 | Retire one |
| Test-only duplicate browser host (~120 KB) | draft 09 | Remove or justify |
| Mojibake comments (39 files shell) | draft 09 | Hygiene |
| Stale CEF/WebView2 comments (147 mentions) | draft 09 | Hygiene |

## 12. Disposition summary

| Disposition | Count |
|---|---|
| Covered by an existing foundation workstream | 41 |
| Covered by a capability blueprint in this set | 7 |
| Requires a product decision | 4 (VCS, web build, collaboration, cross-platform) |
| BLOCKED by environment | 3 (live qualification, installation, benchmark on this host) |
| Removal/cleanup candidate | 6 |

No foundation gap disappears between the analysis and the execution plan: each maps to a
workstream, a blueprint, a product decision or a documented block.
