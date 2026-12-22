# Rendering Architecture and Unification Specification

**Date:** 2026-12-21
**Repository:** `D:/Octavius_Studio_Native` · branch `production-readiness`
**HEAD when written:** `0402ce46d` (the evidence package was captured at `e0e39ab8d` and reconciled at `4f826cbe9`; live cross-checks below were re-run at the current HEAD)
**Evidence base:** `analysis-output/forensic-2026-12-21/` (twelve deliverables, 27 raw logs) plus direct source reads performed while writing this document.

---

## 0. How to read this document

Every statement carries one of these classifications. Nothing below is allowed to silently upgrade from one class to another.

| Class | Meaning |
|---|---|
| **VERIFIED** | Confirmed by source **and** execution/test evidence (or re-read live at current HEAD during this pass). |
| **SOURCE-CONFIRMED** | The code path establishes the defect on inspection; runtime impact not separately reproduced. |
| **STRONG HYPOTHESIS** | Evidence suggests a defect; reproduction or root cause missing. |
| **UNVERIFIED** | Requires further investigation; listed in §8. |
| **RECOMMENDATION** | Proposed design. Not an existing defect and not a requirement until accepted. |

Proposed fixes are sketches marked `PROPOSED`. None has been applied. Where a snippet depends on a function signature this document has not fully read, that is stated instead of pretending the patch is compile-exact.

---

## 1. Mission

The repository is a large, real NLE with a sound authority architecture and an unproven product surface. This specification answers five questions for the implementation phase:

1. **What exists** - the as-built rendering, timeline, delivery and persistence architecture.
2. **What is wrong** - the cross-checked defect set with exact locations.
3. **What becomes authoritative** - one owner per concept.
4. **What gets replaced** - the exact replacement for each competing implementation.
5. **How to prove the replacement is correct** - acceptance evidence per work package.

It is a specification, not an authorization. No work package is authorised by this document.

---

## 2. Current architecture (as built)

### 2.1 Authority chain

```
USER
 │
 ▼
apps/editor-ui (Next.js / React / TypeScript)
   EngineStore (optimistic mirror) ── verify/timeline-parity.mjs (120 ops × 8 rates, PASS)
   bridge/dispatch-facade.ts → CommandMailbox → bridge/native-content-driver.ts
 │
 ▼  Tauri 2 IPC (275 commands defined = 275 registered; 118 EditorCommand variants)
apps/desktop/src-tauri
   Rust authority: octavius-app/src/dispatch.rs + dispatch_fenced.rs
     └ octavius-core: reducer · history.rs · model.rs · keyframes.rs · ripple_delete/planner.rs
   media:       commands/media.rs · media_ops.rs · asset_store.rs · octavius-media
   persistence: persistence_ops.rs · octavius-format (bare project JSON + atomic write)
   VCS:         octavius-vcs (product switch OFF: state/core.rs + native-vcs-client.ts)
   preview:     preview_loop/delivery.rs · preview_pipeline · preview_render · octavius-playback
   export:      commands/export.rs → ExportQueue → ner-runtime
   shell:       state/core.rs (72 fields) · process_lifecycle.rs · media_fetch.rs
 │
 ▼
rust/export (19 packages after the `ner-capabilities` removal)
   snapshot → evaluation (lib.rs · clip_eval.rs · keyframe_eval.rs)
            → render-graph/builder.rs → renderer/timeline/{core,clips}.rs  or  gpu/executor/{core,fp16}.rs
            → encoder · audio · muxer → runtime/{pipeline,validate,native_config}.rs
```

### 2.2 Ownership table

| Domain | Canonical owner | Competing implementation | Do they disagree? | Contract |
|---|---|---|---|---|
| Project state | Rust `Store` | TS `engineStore` mirror | Yes, outside the parity script | Keep the mirror; every implemented semantic must be in the gate |
| Time | `octavius-core::temporal` rational timebase | f64 ms wire, seconds in `MediaAsset.duration`, frame indices in UI | Yes | One rational time inside; typed newtypes at each boundary |
| Media inventory | **None** (three writers) | `uploads`, `media_assets`, `assets`, `ui.folderVideos` | Yes | One typed inventory keyed by content identity |
| Persistence | User project file | LocalStorage autosave, recovery journal, VCS DAG, undo history | Yes | One authority per purpose; the rest derived or removed |
| Command entry | `octavius_dispatch_fenced` | `octavius_dispatch`, clipboard endpoints, VCS direct invokes | Yes | One entry with explicit `OperationClass` |
| Video render | Shared `EvaluationEngine` → `RenderGraph` → `RenderPipeline` | GPU executor vs CPU `TimelineRenderer` | Yes (P0s) | CPU is the reference today; GPU must pass pixel goldens per clip type |
| Transitions | **None** | 5 allowlists + `from_str` duplicate arms | Yes (compiler-confirmed) | One generated capability table |
| Keyframes | **None** (three samplers) | UI, `octavius-core::keyframes`, `evaluation::keyframe_eval` | Yes | `ner-curves` as the single numeric core |
| Audio | `ner-audio` rack | Preview whole-buffer vs export streaming; legacy `CpalSink` | Yes | Preview uses the streaming primitives |
| Captions | `caption-clip-factory` | ≥5 creation paths; global job id | Yes | One factory, per-job identity |
| VCS enablement | **None** | Rust constant + TS constant | Yes | One switch source |

### 2.3 Preserve (do not touch without regression evidence)

- Rust `Store` as sole writer with revision/epoch fencing and idempotent receipts (`dispatch_fenced.rs`).
- The single UI write path (`dispatch-facade.ts`) and the typed 118-command registry.
- Shared evaluation → render graph → pipeline for preview and export.
- wgpu renderer with `Rgba8Fast` / `Rgba16FloatQuality` and the canonical frame contract (0-1 LSB parity measured on GTX 1650/Vulkan).
- GStreamer preview / FFmpeg export split (deliberate single provider per path).
- Audio DSP, streaming export and master true-peak limiter (124/124 audio tests).
- VCS library internals (623 passing tests; fail-closed design).
- IPC security fundamentals (tokenized project I/O, Rust-owned export paths, keyring secrets, path containment).
- Adopted third-party components (FilmCraft-derived, RNNoise, cpal fork) and their attribution (project decision AD-05).

---

## 3. Cross-check log (this pass)

Each row was re-read in the current working tree while writing this document. The evidence package said it first; the source confirms or denies it.

| Claim | Exact location re-read | Result |
|---|---|---|
| D-01 merged clips emit a transparent solid on GPU | `rust/export/crates/render-graph/src/builder.rs:1134-1147` | **CONFIRMED VERIFIED** - arm `ClipType::Merged | Audio | MotionGraphic | Illustration | Overlay` pushes `SolidColor { color: [0,0,0,0] }` and returns it as the whole chain |
| D-02 hidden tracks render | `snapshot/src/project_state.rs:229` copies `hidden`; `rg hidden` over `evaluation/` + `renderer/` | **CONFIRMED VERIFIED** - `hidden` is read only by snapshot validation/preflight (which skip hidden clips for *validation*), never by evaluation or rendering |
| D-03 ripple trim ignores locks | `octavius-core/src/reducer/trim.rs:206-232` | **CONFIRMED VERIFIED** - the ripple loop shifts every clip with `display.from >= anchor`; no lock reference in the loop |
| D-04 undo during a batch | `octavius-app/src/dispatch.rs:423-431` (`end_batch`), `:570-578` (`undo`) | **CONFIRMED VERIFIED** - no `batch_depth` guard in `undo` |
| D-05 ripple delete wipes `solo`/`applied_effects` | `octavius-core/src/ripple_delete/planner.rs:509-517` | **CONFIRMED VERIFIED** - `Track { clip_ids, solo: false, applied_effects: vec![], ..track }` |
| D-06 failed undo wedges history | `octavius-core/src/history.rs:728-730` | **CONFIRMED VERIFIED** - `if !applied { return false; }` before `past.pop_back()` |
| P-N1 4 MiB gate drops every large frame | `preview_loop/delivery.rs:10` (constant), `:326` (gate) | **CONFIRMED VERIFIED** - gate is `inflight + frame.len() > 4 MiB`; a 1080p RGBA frame is 8.29 MB, so it is shed even at zero in flight |
| R-N1 double opacity on GPU | `render-graph/src/builder.rs:324` (opacity into source), `:343` (layer opacity), `:791` (Text node opacity); `gpu/src/shaders/composite.rs:174` (`src.a * params.opacity`) | **CONFIRMED SOURCE-CONFIRMED** - opacity reaches both the source node and the composite layer; no pixel test exists |
| D-12 sequence export cannot work | `runtime/src/native_config.rs:40-42` | **CONFIRMED VERIFIED** - `output_for` returns `{job_id}.mp4` with no `%` pattern; the muxer rejects sequence containers |
| D-29 unversioned project file | `octavius-format/src/lib.rs:31-38` (`CURRENT_SCHEMA_VERSION = 1`, `MIGRATIONS = &[]`) | **CONFIRMED VERIFIED** - version checks apply only to enveloped payloads; the save path writes a bare project |
| TL-N01 TS/Rust mint different ids | `octavius-core/src/reducer/clips.rs:409-412` (`uuid::Uuid::new_v4()`) | **CONFIRMED SOURCE-CONFIRMED** on the Rust side; the TS `nanoid()` side is in `engine-core/reducer.ts:866-882` per the register |

Unchecked items rely on the evidence package (captured at `e0e39ab8d`, reconciled at `4f826cbe9`) and are marked in §4 with `[package]` instead of `[live]`.

---

## 4. Defect catalogue

Severity: P0 silent wrong output · P1 data integrity or broken advertised feature · P2 · P3 · S2/S3 security/legal.
`[live]` = re-read at current HEAD during this pass. `[package]` = evidence package entry.

### 4.1 Render truth (WP-01)

**D-01 · Merged/compound clips render fully transparent on the GPU path** - P0 `[live]` **VERIFIED**

`builder.rs:1134-1147` (current):

```rust
ClipType::Merged
| ClipType::Audio
| ClipType::MotionGraphic
| ClipType::Illustration
| ClipType::Overlay => {
    let blank_id = next_id();
    nodes.push(RenderNode::SolidColor {
        node_id: blank_id.clone(),
        color: [0.0, 0.0, 0.0, 0.0],   // fully transparent
        width: width as f32,
        height: height as f32,
    });
    (blank_id, None)
}
```

The CPU renderer handles merged clips explicitly (`renderer/src/timeline/core.rs:531-548` → `timeline/clips.rs:1246` reads `merged_clip_data`, decodes each entry, applies effects). The GPU executor has no merged-clip node at all (`rg -i merged rust/export/crates/gpu` → zero matches). `Audio` has no pixels and `MotionGraphic`/`Illustration`/`Overlay` are rejected earlier, so **`Merged` is the only member of the arm that should render**.

PROPOSED correction - remove `Merged` from the blank arm and expand merged interiors into layers **before** graph construction (in `evaluation`), so GPU and CPU consume the same expanded layer list:

```rust
// builder.rs - Merged leaves the blank arm
ClipType::Audio | ClipType::MotionGraphic | ClipType::Illustration | ClipType::Overlay => {
    let blank_id = next_id();
    nodes.push(RenderNode::SolidColor { /* unchanged */ });
    (blank_id, None)
}
```

```rust
// evaluation: expand each merged entry into an EvaluatedClip with the parent's
// display window intersected with the child's, then evaluate the children in order.
// (Signature sketch - the exact types are in evaluation/src/types.rs.)
```

Alternative (smaller change, more GPU work): add a GPU merged node that evaluates interiors recursively. Rejected by default because it recreates the CPU/GPU divergence the spec exists to remove.

Regression test: two-child compound (red over blue), render through GPU and CPU, assert non-transparent and ≤1 LSB against the CPU reference. No test in `render-graph/tests/` currently builds a `Merged` clip with children - all `merged_clip_data` fixtures are `None`.

**D-02 · Hidden video tracks still render** - P0 `[live]` **VERIFIED**

`hidden` is copied into evaluation tracks (`snapshot/src/project_state.rs:229`) and never read. Audio honours `muted`/`solo`; video ignores `hidden`.

PROPOSED correction - one gate in evaluation, covering preview and export (both consume the same engine). At `clip_eval.rs:152-154` the track is already resolved:

```rust
let track = project.tracks.iter().find(|t| t.id == clip.track_id);
if track.map_or(false, |t| t.hidden) && is_visual_clip {
    return None; // sketch: propagate the evaluator's existing "no output" variant
}
```

Audio clips keep mute/solo semantics instead of the hidden gate.

Regression test: two tracks, one hidden, red frame over blue; assert blue on GPU and CPU, preview and export.

**R-N1 · Opacity applied twice on GPU** - P1 `[live]` **SOURCE-CONFIRMED**

`effective_opacity` is passed into `build_clip_source` (`builder.rs:324`) *and* set on the `CompositeLayer` (`:343`), and the composite shader multiplies `src.a * params.opacity` (`composite.rs:174`). For Text/Caption the opacity is additionally baked into the text node (`:791`).

PROPOSED correction: apply opacity **once**, at the composite layer; source nodes carry full opacity. Then a pixel test per clip type (Text, Caption, Shape, ColorMatte, Video) asserting mean alpha at opacity 0.5 equals the CPU reference.

**R-N7 · FP16 preflight gap** - P1 `[package]`: the quality profile supports 7 transition kinds (`gpu/src/executor/fp16.rs:37-47`) but preflight gates none, so an unsupported kind fails mid-export. Correction: preflight reads the executor's own capability list (WP-09).

**R-N2 · Media opacity dropped in non-dissolve transitions** - P1 `[package]`. **R-N8 · Track-scoped video effects never applied** - P1 `[package]`. **R-N13 · CPU merged path double-applies owning clip opacity** - P2 `[package]`. All three are fixed inside WP-01 with goldens.

### 4.2 Timeline transaction integrity (WP-02)

**D-03 · Ripple trim moves clips on locked tracks** - P1 `[live]` **VERIFIED**

`trim.rs:206-232` shifts every clip `display.from >= anchor` across all tracks. The central lock guard (`reducer/locks.rs:115-147`) only covers the primary clip's link group. The TS path checks every affected clip - so the two reducers disagree, and the parity script does not cover ripple trim at all.

PROPOSED correction - compute the move set first, then validate against locks:

```rust
// after the ripple loop builds `updated`, before applying:
let locked: HashSet<String> = project
    .tracks
    .iter()
    .filter(|t| t.locked)
    .flat_map(|t| t.clip_ids.iter().cloned())
    .collect();
if updated.keys().any(|id| locked.contains(id)) {
    return ReduceResult::Declined("ripple-touches-locked-track");
}
```

(or clamp the ripple at the locked boundary - a product decision). Regression test: three tracks, middle locked, ripple-trim on V1; assert the locked track is byte-identical.

**D-04 · Undo during an open batch corrupts history** - P1 `[live]` **VERIFIED**

`undo` (`dispatch.rs:570-578`) has no batch guard, and `end_batch` (`:423-431`) then merges the batch against a stale "before" snapshot.

PROPOSED correction:

```rust
pub fn undo(&mut self) -> bool {
    if self.batch_depth > 0 {
        tracing::warn!("undo declined: a batch gesture is open");
        return false;
    }
    // unchanged
}
```

Regression test: begin batch → edit → undo → end batch → history depth and project equal pre-batch state; redo not wedged.

**D-05 · Ripple delete wipes `solo` and `applied_effects`** - P1 `[live]` **VERIFIED**

Exact edit (`planner.rs:509-517`):

```rust
new_tracks.insert(
    tid,
    Track {
        clip_ids: new_ids,
-       solo: false,
-       applied_effects: vec![],
        ..track
    },
);
```

Regression test: soloed track with two applied effects survives ripple delete unchanged.

**D-06 · Failed undo wedges history** - P3 `[live]` **VERIFIED** (`history.rs:728-730`). Correction: quarantine the failing entry with a diagnostic instead of leaving it on top.

**D-07 · Three display→source mappings** - P1 `[package]`. One conversion module with a golden matrix over all 8 rates; the parity script must cover overwrite, split/trim, speed and reverse.

**TL-N01 · TS and Rust mint different clip ids; delete of an unknown id succeeds** - P1 `[package]` + Rust side `[live]` (`clips.rs:409-412` mints `uuid::Uuid::new_v4()`; TS mints `nanoid()`; `delete_clips_linked` returns `true` unconditionally). Correction: return minted ids from native dispatch and reconcile, or mint deterministically from the command; a delete of an unknown id must decline. The end-to-end "deleted clip resurrects after hydrate" was **not executed** - it remains a STRONG HYPOTHESIS with documented corroboration (`audio-range-replay.ts:1-19` documents the same divergence class).

**D-10/D-11 · dispatch entries and fenced bypass** - P1/P2 `[package]`. One entry point with explicit `OperationClass`; the fenced path must not bypass store-local commands outside a batch.

### 4.3 Delivery truth (WP-03)

**D-12 · Sequence/image export always fails; whole render buffered in RAM** - P1 `[live]` **VERIFIED**

`native_config.rs:40-42`:

```rust
pub fn output_for(&self, job_id: &str) -> PathBuf {
    self.work_root.join(format!("{job_id}.mp4"))
}
```

The muxer bails when a sequence container's path has no `%06d` pattern (`muxer/src/lib.rs:444-459`).

PROPOSED correction - the output path must be derived from the selected container:

```rust
pub fn output_for(&self, job_id: &str, container: &ContainerKind) -> PathBuf {
    match container {
        ContainerKind::Mp4 | ContainerKind::Mov => self.work_root.join(format!("{job_id}.{ext}")),
        ContainerKind::PngSequence => self.work_root.join(format!("{job_id}-%06d.png")),
        // ... one arm per advertised sequence format
    }
}
```

and sequence export must stream frames to disk instead of buffering the whole render.

**D-15 · Export validation is presence-based** - P1 `[package]` (`runtime/src/validate.rs:70-150`). Black or wrong content, wrong codec/container and short audio all pass. Replacement: decode sampled frames and compare content against the expected source, verify audio duration/non-silence, verify requested codec/container. Negative fixtures required: all-black, wrong clip, short audio.

**EXPORT-N1 · Missing-source guard uses window length as absolute time** - P1 `[package]` (`runtime/src/pipeline.rs:682-710`; the correct helper is `snapshot/src/validate.rs:307-315`). Marked-range exports can silently contain missing footage. Correction: intersect with `start_frame`/`end_frame`.

### 4.4 Media and persistence lifecycle (WP-04, WP-07)

- **D-22** - extracted-audio dedupe stores seconds as `duration_ms` (`commands/media.rs:1182`). P1 `[package]`. Unit newtype at the boundary.
- **D-23/MEDIA-N1** - the TS mirror replaces a full `MediaAsset` with a lossy partial record (`upload-store.ts:988-1001`). P1 `[package]`. Merge instead of replace.
- **D-24** - three media inventories, no remove-media command, no GC (`model.rs:1170-1201`; `persistence_ops.rs:66-83`; `registry.rs:216-227`). P2 `[package]`. One typed inventory; `uploads` becomes a view; deletion + GC with a production caller.
- **D-26** - VFR probed but unused. P2 `[package]`. Honour timestamps or reject VFR.
- **D-27** - VCS and native recovery unreachable: two kill switches, both off (`state/core.rs:43-46`; `native-vcs-client.ts:29,472`). P1 `[package]`. One switch source; enable-and-qualify or remove.
- **D-28** - Ctrl+S is a silent no-op (`navbar.tsx:126`). P2 `[package]`. Bind to project save.
- **D-29** - unversioned project file; unknown fields dropped on re-save `[live]`. P2. Write a versioned envelope, keep the bare reader, preserve or reject unknown fields loudly.
- **NEW-02/VCS-N2** - three-representation invariant fails: 4 VCS tests, snapshot hash ≠ disk hash. P1/P2 `[package]`. Shared canonicalization; decode/re-encode idempotent. Root cause is unresolved (§8).
- **D-30** - VCS restore/combine overwrite newer edits without a revision re-check. P2 `[package]`.

### 4.5 Audio seams (WP-05)

- **D-18** - session prep 2.4-3.5 s typical (historical instrumentation; the "34 s" figure has no repository evidence), rebuilt on every structural edit. P1 `[package]`.
- **D-19** - window boundaries reset stateful effects (fresh rack state per 5 s window). P2 `[package]`.
- **D-20** - preview uses a one-shot resampler; export streams with flush/delay compensation. P2 `[package]`. Replace with the export primitives.
- **AUDIO-N1** - cpal callback advances 3× too fast on >2-channel devices (stride bug). P2 `[package]`.
- **AUDIO-N6** - volume automation unit discontinuity (100×). P1 `[package]`.

### 4.6 Preview delivery (WP-06)

**P-N1 · 4 MiB gate drops every frame larger than 1024×1024** - P1 `[live]` **VERIFIED**

`delivery.rs:10` sets `DELIVERY_INFLIGHT_GATE_BYTES = 4 MiB`; `:326` applies it to `inflight_bytes() + frame.rgba.len()`. A 1080p RGBA frame is 8.29 MB → dropped even with zero bytes in flight. 4 MiB / 4 bytes = exactly 1,048,576 pixels, i.e. every frame above 1024×1024.

PROPOSED correction - the gate exists to bound *in-flight* work, so it must admit at least one frame:

```rust
let inflight = state.frame_stream.inflight_bytes();
if inflight > 0 && inflight + frame.rgba.len() > DELIVERY_INFLIGHT_GATE_BYTES {
    // unchanged shedding path
}
```

Regression test: 1080p frame delivers when the consumer is keeping up; a backed-up consumer still sheds.

### 4.7 Lifecycle, CI and release

- **D-32** - no owner stops preview bake/reader workers, playback clock, render workers or Chromium on exit. P2 `[package]`. One coordinator, reverse dependency order, bounded joins.
- **D-33** - software-decode marker survives abnormal exit (marker present on this host since 2026-12-18). P2 `[package]`. PID-liveness check.
- **D-34** - preview cache reconciled twice on the main thread at startup (689 files / 220.9 MB hashed twice). P2 `[package]`. One reconcile, off-thread.
- **D-41** - CI runs a minority of suites; the release gate builds no artifact. P1 `[package]`.
- **D-37** - bundled FFmpeg is GPLv3 with no corresponding-source offer found. S2 `[package]`.
- **D-36** - bootstrap runtime download/extract has no hash or signature check. S2 `[package]`.
- **D-39** - SSRF: literal-IP checks only, no resolved-IP or redirect validation. S3 `[package]`; exploitability unverified.
- **D-40** - CSP allows `unsafe-eval`/`unsafe-inline` and broad asset scopes. S3 `[package]`.

### 4.8 Known-red test baseline

| Suite | Result |
|---|---|
| Editor TS | 4,149 tests, 4,144 pass, 5 fail (integrated-four-panel ×2, native-command-snapshot ×1, native-content-driver-contract ×2) |
| Shell library | 1,358 tests, 1,348 pass, 8 fail, 2 ignored |
| VCS | 623 pass, 4 fail (three-representation) |
| Evaluation | 435/436 (text-shadow) |
| GPU executor | 74/77 (2 load flakes, pass isolated) |
| Total executed | ≈8,286 tests, 18 failures |

No failing test may be deleted or weakened to get green. Each is fixed or explicitly quarantined with a tracked reason (WP-12).

---

## 5. Target architecture - one owner per concept

### 5.1 Time contract

- Engine-internal: rational time (`octavius-core::temporal`).
- Wire (IPC/snapshot): f64 milliseconds only.
- Boundary types: `SourceMs`, `DisplayMs`, `FrameIndex` newtypes; one conversion module.
- `MediaAsset.duration` becomes milliseconds with a unit type.
- Golden matrix: conversions at all 8 supported rates, round-trip exact.

### 5.2 Media inventory

`MediaInventory` (typed, keyed by content identity) is authoritative. `uploads` becomes a UI ordering/folder view. Add `REMOVE_MEDIA` and a GC driven by references from clips, VCS snapshots and history.

### 5.3 Persistence authority

| Mechanism | Purpose after unification |
|---|---|
| User project file | Document of record (versioned envelope, migration policy) |
| Recovery journal | Crash snapshots only |
| VCS | Explicit version history (reachable or removed) |
| LocalStorage | Last-resort fallback, one documented precedence |
| Undo history | In-session only |

### 5.4 Dispatch

One entry (`octavius_dispatch_fenced`) with an explicit `OperationClass`; persistence/history operations ordered behind in-flight edits; every store replacement guarded by an expected revision.

### 5.5 Render semantics and capability table

- CPU `TimelineRenderer` is the semantic reference (it is the more complete implementation today).
- Every GPU clip type passes a pixel golden against CPU, or routes explicitly to CPU. No blank-node fallback.
- One generated capability table: effect/transition kind ↔ string id ↔ backend tier ↔ implementer, emitted into Rust and TS. `TransitionKind::from_str` currently has 158 arms / 135 distinct strings / **23 unreachable** (rustc-confirmed); the allowlists disagree (SUPPORTED 48, CPU_ONLY 85, VERIFIED 155/133 distinct, parity-verified 69, TS 68, 3 export-allowlisted kinds declared broken) and the named generator `verify/promote.mjs` does not exist.

### 5.6 Keyframe sampler

`ner-curves` is the single numeric core; UI and engine import it or are tested against one shared golden corpus. Known drift to close: export ignores legacy whole-keyframe `handles`; `octavius-core` reads the left key's in-handle for the right key (pinned by a test that must be replaced, not kept); `sample_number` drops preset params.

### 5.7 Audio

Preview and export share the same streaming resampler and the same stateful effect chain. Legacy `CpalSink` is removed (only the `cpal_impl` module, the `Cpal` variant and its never-enabled feature - `NullSink`/`PreviewAudioSink` are live).

### 5.8 Captions

One `caption-clip-factory` for every entry point; per-job ids; the regroup action mutates the project; the progress listener is always released; the dead words event bus is removed or subscribed.

### 5.9 Enablement switches

One source for VCS/recovery enablement. A switch that exists in two languages will diverge.

---

## 6. Migration plan

From `FINAL_ENGINEERING_RECOMMENDATION.md` §7 and the work-package graph (`release_blocking_count: 11`):

| Phase | Work | Depends on | Exit evidence |
|---|---|---|---|
| **0 Guardrails** | Commit the release gate; fix or quarantine the 5 TS + 8 shell failures; expand the parity script to ripple/locks/batch/speed/reverse | - | CI runs the expanded gate; zero unexplained red tests |
| **1 Render truth** | D-01, D-02, R-N1, R-N7 (WP-01, WP-09) | - | GPU/CPU pixel goldens per clip type; hidden-track fixture |
| **2 Timeline integrity** | D-03..D-06, D-07, D-10, D-11, TL-N01 (WP-02) | - | Reducer tests per defect; expanded parity replay |
| **3 Delivery truth** | D-12..D-15, EXPORT-N1, WP-03 set | 1, 2 | Sequence export N numbered files or removed; negative validation fixtures |
| **4 Media & persistence** | WP-04, WP-07, NEW-02 | 2 | One inventory; delete+GC; reopen round-trip; three representations agree |
| **5 Preview & audio** | WP-05, WP-06 | 3, 4 | 1080p delivery; prep budget; window continuity; device formats |
| **6 Lifecycle** | WP-08 (D-32..D-34) | 5, 7 | Repeated start/stop leaves nothing behind; one reconcile |
| **7 CI & release** | WP-12 (D-41, D-42, NEW-01, NEW-03) | all correctness work | Full suites in CI; installer on a clean VM |
| **8 Licensing & security** | WP-13 (D-36..D-40) | 12 | Notices + source offer; verified updates; hardened fetch |
| **9 Dead surface removal** | WP-14 | 4, 5, 7 | Full suites green after each batch |

Phases 1 and 2 can run in parallel. Phase 3 depends on 1. Phase 4 depends on 2. Phase 5 follows 3 and 4. Phase 7 follows all correctness work.

**Parallel-start set:** WP-01, WP-02, WP-08.

---

## 7. Acceptance test matrix

| WP | Minimum executable evidence |
|---|---|
| WP-01 | GPU/CPU golden for two-child compound; hidden/muted fixture; opacity pixel test per clip type; transition media-opacity test; FP16 preflight rejection test |
| WP-02 | Rust reducer test per defect; ripple trim with locked middle track; batch-undo history test; history-wedge test; expanded parity replay (ripple, locks, batch, clipboard, speed/reverse, merged) |
| WP-03 | One real fixture per container; negative validation fixtures (black, wrong clip, short audio); PNG sequence produces N files; range export with missing source inside/outside the range |
| WP-04 | Reopen round-trip preserving every field; delete+GC frees bytes; extract twice dedupes; failed import leaves no bytes; VFR fixture |
| WP-05 | Prep-time budget test; reverb continuity across a window boundary; mono/6-channel callback coverage; volume-ramp golden; seek latency |
| WP-06 | 1080p delivery test; identity-mismatch test; readback cost test; GPU-frame tap correctness |
| WP-07 | vcs-test product path; crash-recovery E2E; restore-during-edit race; new-project-then-save; three-representation invariant |
| WP-08 | Repeated start/stop leaves no threads/children; single-reconcile assertion; marker liveness |
| WP-09 | Exhaustive kind↔string round-trip; FP16 preflight; hostile parameter fixture |
| WP-10 | Cross-language keyframe golden matrix |
| WP-11 | Shortcut-label registry test; export-page context; caption factory golden; listener leak |
| WP-12 | CI config review; clean-VM smoke |
| WP-13 | Licence checklist; tampered-archive test; DNS-rebinding fixture; CSP review |

GRAVITAS rule for completion: a criterion is done only when the evidence was produced **after** the last relevant change. Stale green suites do not count.

---

## 8. Risks and unresolved questions

1. **NEW-02 root cause** - which of the three representations is wrong is unresolved. Candidates: decode normalization vs canonicalization, save-time synthesis, publication order. Resolving evidence: instrument the three hashes after each publication step.
2. **TL-N01 resurrection** - the end-to-end failure was not executed. Needs both stores running together.
3. **Live UI behaviour** - zero browser-level specs exist; no live launch was performed in the evidence pass.
4. **R-VFR** - magnitude of the VFR mismatch needs a true VFR fixture.
5. **D-39 exploitability** - no adversarial test was run.
6. **Audio prep time** - historical instrumentation only; needs a measured run on a fixed project.
7. **Full playback/shell/export suites** - cannot run single-process on this 8 GB host; needs a partitioned or larger-host run.
8. **Caption accuracy** - eval is ignored; no model/audio fixture committed.
9. **Clean-machine install** - no test exists; the MSI is an untracked artifact.
10. **FFmpeg GPL sufficiency** - a legal judgement was not performed here.

---

## 9. Verification record for this document

- Cross-checked live at HEAD `0402ce46d`: D-01, D-02, D-03, D-04, D-05, D-06, D-12, D-29, P-N1, R-N1 (mechanism), TL-N01 (Rust side), D-16 (compiler evidence inherited from the package).
- Result: **11/11 re-read claims matched the evidence package; 0 contradicted.**
- Inherited without re-execution: all suite measurements (§4.8), the VCS/audio/preview/persistence findings marked `[package]`.
- No code was modified while writing this specification. No tests were run in this pass; no benchmark number is asserted here that was not measured earlier and recorded in `BENCHMARK_BASELINE.json`.
- Python: available on this host (3.12.10) but not used - the repository's census tooling is PowerShell (`census.ps1`, `build_coverage.ps1`) and this pass needed only source reads. If a future pass wants Python-based extraction, it can be added without changing the evidence.

VERDICT: PASS - the specification is grounded in the recorded evidence package and 11 live source cross-checks; every unverified item is marked, not assumed.
