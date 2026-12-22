# Architectural Scatter and Duplication

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Rule:** a duplicate is a defect only when two components claim the same responsibility and can disagree. Deliberate specialization (GPU vs CPU backend, GStreamer preview vs FFmpeg export) is kept but must be qualified by an executing gate.

Evidence classes: **VERIFIED** (read this session) · **SOURCE-CONFIRMED** (`[package]` + source) · **STRONG HYPOTHESIS** · **UNVERIFIED**.

| # | Pattern | Instance | Class | Impact | Resolution |
|---|---|---|---|---|---|
| 1 | Duplicate state authorities | Rust `Store` vs TS `engineStore` (`dispatch.rs` vs `engine-core/reducer.ts:426`) | VERIFIED (both exist); gate narrowness SOURCE-CONFIRMED | Divergence outside the 120/144-op parity script | Keep the mirror; expand the gate to every implemented semantic; reconcile minted ids |
| 2 | Duplicate state authorities | Media records: `uploads`, `media_assets`, `assets`, `ui.folderVideos` (`model.rs:1170-1201` `[package]`) | SOURCE-CONFIRMED | Save-time synthesis rewrites the inventory; no deletion/GC | One registry (Blob/Asset/Reference); `uploads` becomes a view |
| 3 | Duplicate state authorities | Persistence: project file, LocalStorage, recovery journal, VCS DAG, undo | VERIFIED (five mechanisms) | Undeclared precedence; recovery shutdown uncalled | Declare authority per purpose; remove or wire the rest |
| 4 | Duplicate state authorities | VCS enablement: Rust `VCS_ENABLED` (`state/core.rs:43-46`) + TS `VCS_ENABLED` (`native-vcs-client.ts:29`) | VERIFIED | Two switches must agree; recovery rides the TS one | One switch source over IPC |
| 5 | Duplicate reducers | Rust reducer (`octavius-core/src/reducer`) vs TS reducer (`engine-core/reducer.ts:426`) | VERIFIED | Semantic drift (locks, flags, ids) | Parity gate expansion; no second authority |
| 6 | Multiple representations | Time: rational ticks (`temporal.rs`), f64 ms wire, seconds (`MediaAsset.duration`), frames (UI) | VERIFIED | Unit bugs (D-22), three display→source mappings (D-07) | One conversion module + typed domains (contract C1) |
| 7 | Multiple representations | Project file: bare JSON and versioned envelope both accepted (`format/lib.rs:133-136,163-169`) | VERIFIED | Unknown fields silently dropped on re-save | Write the envelope; preserve or reject unknown fields |
| 8 | Multiple representations | VCS snapshot vs disk file vs memory | SOURCE-CONFIRMED (4 failing tests) | Hash invariant fails; root cause unresolved | Shared canonicalization; instrumentation |
| 9 | Competing registries | Transition allowlists: `from_str` arms, SUPPORTED 48, CPU_ONLY 85, VERIFIED 155 (133 distinct), parity-verified 69, TS 68, 3 broken | SOURCE-CONFIRMED (`[package]`; 23 unreachable arms compiler-proven) | Inconsistent availability; mid-export failures | One generated capability table |
| 10 | Competing registries | Effect kinds across protocol/evaluation/renderer; `EffectKind` 156 = 128 CPU + 28 audio; 106 GPU shaders | SOURCE-CONFIRMED | Partition consistent today, maintained by hand | Same generated table |
| 11 | Multiple implementations of a stage | Keyframe samplers: UI, `octavius-core::keyframes`, `evaluation::keyframe_eval` | SOURCE-CONFIRMED | Confirmed drift (legacy handles, in-handle, presets) | `ner-curves` as the single numeric core + golden corpus |
| 12 | Multiple implementations of a stage | GPU executor vs CPU `TimelineRenderer` | VERIFIED | Merged blank on GPU, hidden tracks, double opacity | Analytic oracle; GPU golden per clip type or explicit CPU routing |
| 13 | Multiple implementations of a stage | Preview whole-buffer audio vs export streaming; legacy `CpalSink` | SOURCE-CONFIRMED | Window state resets, one-shot resampler | Share streaming primitives; remove dead sink only after proof |
| 14 | Circular dependencies | No Rust crate cycle established in this examination | UNVERIFIED (not exhaustively checked) | - | Keep dependency direction UI → boundary → Rust → engines |
| 15 | Unnecessary round trips | 165 main-thread IPC commands `[package]`; synchronous analysis readback on the UI thread `[package]` | SOURCE-CONFIRMED | UI stalls under load | `spawn_blocking` for heavy handlers; move readback off-thread |
| 16 | Redundant serialization / conversion | Snapshot → evaluated clips → render graph; base64 frame readback `[package]` | SOURCE-CONFIRMED | Copies and conversions per frame | Reduce copies at the frame boundary; measure first |
| 17 | Excessive IPC boundaries | Per-frame delivery over IPC; 275 commands in one shell | VERIFIED (count); impact UNVERIFIED | Frame delivery is the observed bottleneck (P-N1) | Fix admission; measure before changing transport |
| 18 | Multiple caches | Preview artifact cache; dead render caches were removed in the cleanup | VERIFIED (store), `[package]` (removals) | Double reconcile at startup | One reconcile off-thread |
| 19 | Unnecessary full rebuilds | Audio prep rebuilt on every structural edit `[package]`; snapshot rebuilt per request | SOURCE-CONFIRMED | 2.4-3.5 s prep `[package]` | Reuse windows; profile first |
| 20 | Unclear worker ownership | Preview bake/reader, playback clock, render loop, export workers, audio device, Chromium | SOURCE-CONFIRMED for preview (`[package]`) | Shutdown does not join them | One shutdown coordinator with bounded joins |
| 21 | Missing cancellation/shutdown propagation | `PreviewRenderService::shutdown` (`service.rs:189`) has no shell caller; active export cancel/join not established | SOURCE-CONFIRMED / UNVERIFIED | Resource leaks; stale work after exit | Wire both; test repeated start/stop |
| 22 | Legacy reachable from production | VCS product surface (compiled, switched off); `CpalSink` behind a never-enabled feature; `octavius_compute_scopes` uncalled | SOURCE-CONFIRMED | Dead advertised surface | Enable-and-qualify or remove, per product decision |
| 23 | One entry with too many operations | `AppState` 72 fields; `octavius-app` 25 modules; shell owns preview/export/VCS/media/persistence/lifecycle | VERIFIED | Hidden coupling, hard lifecycle ownership | Split ownership by contract, not by new crates |
| 24 | Hidden coupling | Snapshot contract shared by render and timeline; capability lists across preflight/exec/gpu; media records shared by persistence/VCS/undo | VERIFIED | A change in one silently affects the other | Integration owners per boundary (see `docs/unification/04` R2.2) |

## Deliberate specialization (kept, with conditions)

| Pair | Why it is legitimate | Condition |
|---|---|---|
| GPU executor vs CPU renderer | Different hardware paths for the same semantics | Must pass the same analytic oracle; unsupported types route explicitly |
| GStreamer preview vs FFmpeg export | Single provider per path, documented; live playback vs offline encoding have different requirements | Shared evaluation semantics; no second definition of the render |
| TS optimistic mirror | UI responsiveness without blocking on IPC | Every implemented semantic in the parity gate |
| Persistent VCS DAG | Content-addressed history is a real feature | Reachable or explicitly excluded |

## Summary

Genuine architectural duplication: **1, 2, 3, 4, 5, 9, 10, 11, 12, 13** (with 12 and 13 being qualified specialization today). Complexity without an owner: **20, 21, 23, 24**. No circular Rust dependency was established, and none is claimed.
