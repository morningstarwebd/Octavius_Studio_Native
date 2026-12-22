# 04 - Implementation Plan

**Programme model:** one continuous unification programme. This is not a phase plan. Work is split by **file ownership** so streams can run in parallel without collision, while **shared contracts** (§1) are agreed before either side of a duplicate is replaced.

**Governing rule (from the engineering assessment):** do not replace code merely because it looks duplicated. Establish one correct semantic contract, prove the new owner satisfies it, then migrate callers.

**Evidence rule:** every "done" statement below requires a validator that passed *after* the last relevant change. Stale green suites do not count.

---

## 0. Programme layout

```
Shared infrastructure (contracts + gates), agreed first
  S1 oracle harness · S2 capability generator · S3 time module
  S4 media registry model · S5 parity harness expansion · S6 delivery oracle
        │
        ├── W1 Render semantics ─────────────┐
        ├── W2 Timeline & dispatch integrity ┤ share snapshot contract
        ├── W3 Delivery truth ───────────────┤ depends on W1
        ├── W4 Media & persistence ──────────┤ depends on W2
        ├── W5 Audio seams ──────────────────┤
        ├── W6 Preview delivery ─────────────┤
        ├── W7 Lifecycle & startup ──────────┤
        └── W8 Qualification & security ─────┘
```

**File-ownership map** (a file belongs to exactly one stream while it is being changed):

| Stream | Owned files |
|---|---|
| W1 | `rust/export/crates/{render-graph,evaluation,gpu,preflight,protocol,renderer}/src`, `rust/export/tests` goldens |
| W2 | `rust/engine/crates/octavius-core/src/{reducer,history.rs,keyframes.rs,ripple_delete}`, `rust/engine/crates/octavius-app/src/{dispatch,dispatch_fenced}.rs`, `apps/editor-ui/src/features/editor/engine/engine-core`, `verify/timeline-parity.mjs` |
| W3 | `rust/export/crates/runtime/src`, `muxer`, `apps/desktop/src-tauri/src/commands/export.rs`, `apps/editor-ui/src/features/editor/export-workspace` |
| W4 | `rust/engine/crates/{octavius-media,octavius-format,octavius-vcs}`, `octavius-app/src/{media_ops,persistence_ops,asset_store}.rs`, `commands/{media,vcs,project}.rs`, `apps/editor-ui/src/store/upload-store.ts`, `bridge/media-reconciliation.ts`, `bridge/native-vcs-client.ts`, `apps/desktop/src-tauri/src/state/core.rs` |
| W5 | `rust/engine/crates/octavius-playback/src/audio_session.rs`, `rust/export/crates/audio/src` |
| W6 | `apps/desktop/src-tauri/src/preview_loop`, `preview_pipeline`, `monitor_presentation`, `apps/editor-ui/src/features/editor/{preview-readback,player}` |
| W7 | `apps/desktop/src-tauri/src/{app.rs,process_lifecycle.rs,preview_render}`, `rust/engine/crates/octavius-preview-cache/src`, `rust/export/crates/decoder/src/decoder_policy.rs` |
| W8 | `.github/workflows`, `scripts/ci`, `packaging`, `apps/desktop/src-tauri/{tauri.conf.json,capabilities,media_fetch.rs}`, `rust/export/crates/bootstrap`, `apps/desktop/src-tauri/src/ai/gateway` |

Shared boundary files (`rust/export/crates/snapshot`, `protocol`) are changed only by W1, with W2 reviewing the parity impact.

---

## 1. Shared infrastructure (agreed before parallel work)

### S1 - Semantic oracle harness

The authority for render correctness is an **analytically calculated fixture**, not either backend. New test crate (e.g. `rust/export/crates/ner-testkit/` or `rust/export/tests/oracle/`):

```rust
/// Analytically derived expectation, independent of both renderers.
pub fn over_normal(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let (sa, da) = (src[3], dst[3]);
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 { return [0.0; 4]; }
    let rgb = |s: f32, d: f32| (s * sa + d * da * (1.0 - sa)) / oa;
    [rgb(src[0], dst[0]), rgb(src[1], dst[1]), rgb(src[2], dst[2]), oa]
}

#[test]
fn red_half_opacity_over_blue_matches_analytic() {
    let expected = over_normal([0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 0.0, 0.5]);
    assert_approx_eq!(expected, [0.5, 0.0, 0.5, 1.0], 1e-6);
}
```

Every backend (CPU, GPU/RGBA8, GPU/FP16) is asserted against the analytic value. The CPU renderer is the reference only for operations that have such a fixture.

### S2 - Capability generator

One machine-readable source (`capabilities/effects.toml` or JSON) → generated Rust and TS modules, with the full `Capability` struct from `02_AUTHORITATIVE_CONTRACTS.md` §C4. Consumers: preflight, GPU executor, CPU executor, UI availability. Exhaustive round-trip test over all entries.

### S3 - Time conversion module

`octavius-core/src/time_convert.rs`: `SourceMs`, `DisplayMs`, `FrameIndex`; golden matrix for all supported rates; property tests for round-trip. All boundary call sites migrate to it.

### S4 - Media registry model

`MediaBlob` / `MediaAsset` / `MediaReference` as in the contracts. `uploads` becomes a view. Includes `REMOVE_MEDIA` command and reference-driven GC.

### S5 - Parity harness expansion

`verify/timeline-parity.mjs` grows to cover every semantic the TS mirror implements: ripple trim/delete, multi-track edits, locks, batch gestures, clipboard, transitions, merged clips, speed/reverse, keyframes. Its canonicalization must not drop fields under test (today it drops `solo: false`, empty arrays and `sceneMoveableRef`, which hides D-05 by construction).

### S6 - Delivery oracle

Given an `ExportExpectation`, produce the expected frames/audio from the authoritative render specification (not from the encoded file), so export validation can compare content with an explicit lossy-encode tolerance.

---

## 2. Workstreams

### W1 - Render semantics

**Objective:** every clip type renders the same correct pixels on every backend; hidden tracks produce nothing; capability gaps fail before rendering.

**Changes**
1. **Compound clips (D-01) - group semantics, not flatten.** Add an explicit group boundary to the graph and evaluate children into it; parent transform/mask/opacity/effects apply once to the group result. Sketch (exact node types to be confirmed in `render-graph/src/nodes.rs`):

   ```rust
   ClipType::Merged => {
       let mut child_layers = Vec::new();
       for entry in &clip.merged_clip_data {
           // intersect parent display window with entry window; evaluate child
           let evaluated = eval_child(entry, clip_window, ctx)?;
           child_layers.push(builder.layer_for(evaluated)?);
       }
       let group = next_id();
       nodes.push(RenderNode::Group { node_id: group.clone(), layers: child_layers });
       (group, parent_rect) // parent chain applies after the group
   }
   ```
   Simple layer expansion is used only if a fixture proves the compound contract has no parent-level operations.
2. **Hidden tracks (D-02).** One gate in `clip_eval::evaluate_clip` after track resolution (`:152-154`) for visual clips; audio keeps mute/solo. Sketch:
   ```rust
   let track = project.tracks.iter().find(|t| t.id == clip.track_id);
   if track.map_or(false, |t| t.hidden) && is_visual {
       return None; // exact no-output variant confirmed against evaluation/src/types.rs at edit time
   }
   ```
3. **Opacity once (R-N1).** Source nodes carry 1.0; the composite layer carries `effective_opacity`. Remove the duplicate from Text's node (`:791`) or set layer opacity to 1.0 - the analytic fixture decides which site is correct.
4. **FP16/preflight (R-N7).** Preflight consumes the capability table (S2); no unsupported profile/kind combination reaches rendering.
5. **Remaining render findings (R-N2, R-N8, R-N13, R-N14).** Each gets an analytic fixture or is routed explicitly to CPU.
6. **CPU reference correctness.** For every operation where the CPU path is the current reference, add the analytic fixture first; fix the CPU path where it disagrees (R-N13 is already a CPU defect).

**Done evidence:** analytic fixtures per clip type pass on CPU, GPU/RGBA8 and GPU/FP16 (or the type is explicitly CPU-only); group fixture (two overlapping children + parent opacity 0.5 + parent transform + parent mask); hidden/muted fixture; capability rejection test.

**Depends on:** S1, S2.

---

### W2 - Timeline and dispatch integrity

**Objective:** no edit can corrupt project state; the two reducers cannot silently diverge; ids reconcile.

**Changes**
1. **Locks (D-03).** Build the full ripple move set, then decline if any destination track is locked:
   ```rust
   let locked: HashSet<String> = project.tracks.iter()
       .filter(|t| t.locked)
       .flat_map(|t| t.clip_ids.iter().cloned())
       .collect();
   if updated.keys().any(|id| locked.contains(id)) {
       return ReduceResult::Declined("ripple-touches-locked-track");
   }
   ```
   (Exact return type per reducer at edit time; clamping at the locked boundary is the alternative product decision.)
2. **Batch undo (D-04).** Decline undo/redo while `batch_depth > 0`:
   ```rust
   pub fn undo(&mut self) -> bool {
       if self.batch_depth > 0 {
           tracing::warn!("undo declined: a batch gesture is open");
           return false;
       }
       // unchanged
   }
   ```
3. **Ripple delete flags (D-05).** Delete `solo: false,` and `applied_effects: vec![],` from `planner.rs:509-517`.
4. **History wedge (D-06).** On a failed apply, quarantine or drop the failing entry with a diagnostic; never leave it on top.
5. **Id reconciliation (TL-N01).** Native dispatch returns minted ids:
   ```rust
   pub struct DispatchOutcome {
       pub committed: bool,
       pub revision: u64,
       pub minted_ids: Vec<MintedId>, // TS replaces optimistic ids with these
   }
   ```
   Unknown-id delete declines (`false`) instead of returning `true` unconditionally (`clips.rs:8-21`). The TS mirror reconciles in the receipt handler.
6. **Parity gate (S5).** Expand the script before or with the fixes; remove canonicalization of fields under test.
7. **D-07 one time mapping; D-10/D-11 dispatch classes.**

**Done evidence:** reducer test per defect; parity replay covering every expanded operation; split → delete → hydrate does not resurrect; batch undo history test; history-wedge test.

**Depends on:** S3, S5.

---

### W3 - Delivery truth

**Objective:** an export either produces a correct, retrievable artifact or fails loudly.

**Changes**
1. **Sequence export (D-12):** container-derived output path with a `%06d` pattern and streaming frame writes:
   ```rust
   pub fn output_for(&self, job_id: &str, container: ContainerKind) -> PathBuf {
       match container {
           ContainerKind::Mp4 => self.work_root.join(format!("{job_id}.mp4")),
           ContainerKind::PngSequence => self.work_root.join(format!("{job_id}-%06d.png")),
           // one arm per advertised format
       }
   }
   ```
2. **Validation (D-15):** compare against S6's expected frames with an explicit tolerance per codec; verify requested codec/container; audio against expected samples, timing and channel layout:
   ```rust
   let expected = render_reference(exp, frame_idx).await?;
   let actual = decode_check_frame(path, exp).await?;
   compare_frames(&actual, &expected, Tolerance::for_codec(exp.codec))?;
   compare_audio(path, &exp.audio_reference, AudioTolerance::default())?;
   ```
3. **Missing-source guard (EXPORT-N1):** intersect with `start_frame`/`end_frame` using the correct helper (`snapshot/src/validate.rs:307-315`).
4. **Artifact lifecycle:** successful artifacts retrievable from the Export page; temp files cleaned or bounded.

**Done evidence:** one real fixture per container; PNG sequence produces N numbered files and no `.mp4`; negative fixtures (all-black, wrong clip, short audio, wrong codec) all rejected; range export with missing source inside/outside the range.

**Depends on:** W1 (correct pixels), S6.

---

### W4 - Media and persistence lifecycle

**Objective:** one media authority with real deletion; one persistence authority per purpose; VCS reachable or removed.

**Changes**
1. **Media registry (S4):** migrate `uploads`/`media_assets`/`assets`/`folderVideos` into blobs/assets/references; `REMOVE_MEDIA` command; GC with a production caller; TS mirror merges full records (MEDIA-N1); one probe shape.
2. **Unit correctness (D-22):** `duration_ms` in milliseconds with a unit type at `commands/media.rs:1128` and `audio_lab.rs:310`.
3. **Project file (D-29):** versioned envelope that preserves unknown fields:
   ```rust
   #[derive(Serialize, Deserialize)]
   struct ProjectFile {
       format: String,          // "octavius.project"
       schema_version: u32,
       generator: String,
       project: Project,
       #[serde(flatten)] unknown: serde_json::Map<String, serde_json::Value>,
   }
   ```
   `decode` keeps accepting bare JSON; save writes the envelope; a migration policy is recorded.
4. **VCS switch (D-27) and Ctrl+S (D-28):** one switch source; Ctrl+S saves the project; recovery rides the same switch.
5. **Revision guards (D-30) and recovery lifecycle (D-31).**
6. **Three-representation invariant (NEW-02):** one canonicalization shared by project writer, VCS snapshot and the test; make decode→encode idempotent under it. Resolve which representation is wrong with the instrumentation described in `01_EVIDENCE_AND_CROSS_CHECKS.md` §6.

**Done evidence:** reopen round-trip preserving every field; duplicate import creates one blob; delete+GC frees bytes; failed import leaves none; three representations agree; restore-during-edit race; new-project-then-save.

**Depends on:** W2 (project state stable), S3, S4.

---

### W5 - Audio seams

**Objective:** preview and export share one signal path; effects stay continuous across windows; units and device formats are correct.

**Changes**
1. Reuse prepared PCM across windows (D-18); measure prep with a budget test.
2. Carry rack state or crossfade at window boundaries (D-19).
3. Preview uses the streaming resampler with flush and delay compensation (D-20).
4. One volume unit convention (A-N6); real channel count and mapping in the device callback (A-N1).
5. Remove `cpal_impl`, the `Cpal` variant and its feature **only after proving** no active caller or required device path depends on them (C7 revision); keep `NullSink`/`PreviewAudioSink`.

**Done evidence:** prep-time budget; reverb continuity across a 5 s window; mono/6-channel callback coverage; volume-ramp golden; seek latency.

**Depends on:** W2 (project state), S3.

---

### W6 - Preview delivery

**Objective:** correct frame admission and truthful presentation state.

**Changes**
1. **Admission (P-N1) with the explicit oversized policy:**
   ```rust
   let inflight = state.frame_stream.inflight_bytes();
   let frame_len = frame.rgba.len();
   let admit = if inflight == 0 {
       frame_len <= DELIVERY_ABSOLUTE_FRAME_BUDGET
           && !(frame_len > DELIVERY_INFLIGHT_GATE_BYTES
                && state.preview_delivery.oversized_in_flight())
   } else {
       inflight.saturating_add(frame_len) <= DELIVERY_INFLIGHT_GATE_BYTES
   };
   if !admit { shed(); continue; }
   if frame_len > DELIVERY_INFLIGHT_GATE_BYTES { state.preview_delivery.mark_oversized(); }
   ```
   The oversized marker clears on acknowledgement or release. One oversized frame at a time; the absolute budget rejects anything larger.
2. Identity check that can fail (P-N4); readback off the UI thread (P-N6); GPU-texture tap correctness (P-N7); frame-index monotonicity (P-N9); terminal job reaping (P-N15).

**Done evidence:** 1080p frame delivered when the consumer keeps up; two oversized frames never in flight together; over-budget frame rejected; identity mismatch test; readback cost test.

**Depends on:** W1.

---

### W7 - Lifecycle and startup

**Objective:** one owner for startup and shutdown.

**Changes**
1. `ShutdownCoordinator` invoked from `RunEvent::Exit`, stopping preview bake/reader, playback clock, render workers, delivery and Chromium in reverse dependency order with bounded joins (D-32).
2. Software-decode marker: PID-liveness check and clear on next successful startup (D-33).
3. Single preview-cache reconcile, off the main thread after first paint (D-34) - `store.rs:158-159` inside `open()` and the second at `service.rs:259`.

**Done evidence:** repeated start/stop leaves no threads/children; single-reconcile assertion; marker liveness test; startup stages recorded before/after.

**Depends on:** W6, W4.

---

### W8 - Qualification and security

**Objective:** the programme's claims are enforced by CI and the release artifact.

**Changes**
1. CI runs the full editor TS suite, full engine/export workspaces (partitioned as needed), full shell suite, VCS suites and the expanded parity harness; the release gate builds the installer (D-41).
2. Fix or quarantine the known-red baseline with tracked reasons (NEW-01, NEW-03, VCS, evaluation).
3. Clean-VM install/upgrade/uninstall test.
4. Licensing: FFmpeg GPL notice + exact source + written offer, or an LGPL-compatible build (D-37); legal notices for the components actually shipped (assessed per component - FilmCraft-specific notices are explicitly not restored).
5. Security: hash/signature-verified bootstrap archive (D-36); SSRF resolved-IP and redirect validation (D-39); CSP tightening (D-40); bounded AI responses.

**Done evidence:** CI configuration review; clean-VM smoke; licence checklist; tampered-archive test; DNS-rebinding fixture; CSP review.

**Depends on:** the correctness streams for the suites it runs; the security items can proceed in parallel.

---

## 3. Consolidation and caller migration

For each competing implementation:

1. Write the contract (`02_AUTHORITATIVE_CONTRACTS.md`) and the gate (S1/S2/S5).
2. Prove the chosen owner passes the gate.
3. Migrate every caller; the old implementation stays until the caller list is empty.
4. Delete the loser only with full suites green and no dynamic consumer (no plugin load, generated registration or indirect dispatch).

Never delete a test to make a suite green. Never replace code because it looks duplicated - only when the gate proves the new owner is semantically equal or better.

## 4. Completion rule

A workstream item is complete when: the contract exists, the owner passes the gate, the caller migration is done, the regression suite is green, and the evidence was produced after the last change. Anything less is reported as partial.

---

## Revision 2 - accepted corrections from the specification review

### R2.1 Programme model clarification

S1-S6 are **shared foundations, not six sequential milestones**. A checklist item defines the contract, implements the necessary infrastructure *and* the actual correction together, creates the regression test alongside it, migrates callers, tests integration, and stays open until all acceptance criteria pass. The programme does not pause after building infrastructure while defects remain untouched.

### R2.2 Integration ownership

File ownership is necessary but not sufficient. Each cross-workstream boundary gets an explicit **integration owner** who reconciles contracts, approves interface changes and runs the combined acceptance test:

| Boundary | Integration test |
|---|---|
| W1 × W2 (snapshot contract) | Timeline parity after snapshot changes |
| W1 × W8 (capability) | Preflight rejects what executors cannot run |
| W2 × W4 (project state) | Media references survive save/reopen |
| W3 × W4 (artifacts) | Export artifact retrievable and re-openable |
| W5 × W6 (audio preview) | Preview and export signal equivalence |
| W6 × W7 (lifecycle) | No orphaned workers after repeated start/stop |

Shared boundary files carry a **review rule**, not just an ownership rule: W1 owns `snapshot`/`protocol`, but W2 must approve any parity impact before integration.

### R2.3 Shared-foundation refinements

- **S1 oracle:** use separate tolerances for floating-point math, RGBA8 output, FP16 output and lossy encoded delivery - they are not equivalent acceptance criteria. The oracle must not share its compositing helper with the renderer it judges.
- **S2 capability:** add a CI check that regenerates the Rust and TS outputs and fails if the checked-in files differ. Cross-check the table against real executor registration/dispatch paths, not only against itself.
- **S3 time module:** the checklist includes every existing conversion path, caller migration, removal of competitors only after migration, and tests for speed/reverse, split/trim/overwrite/ripple/transition/export boundaries, fractional rates and long durations.
- **S4 media registry:** includes migration of all existing inventories, references held by project state, VCS and undo history, temporary imports, extracted audio, proxies and derived assets - plus a migration strategy for existing project files and stored media, with recovery behaviour.
- **S5 parity harness:** compares operation outcomes (e.g. unknown-ID delete declined on both sides), not only final project state.
- **S6 delivery oracle:** expectation comes from the authoritative render specification, not raw source pixels.

### R2.4 Workstream corrections

| WS | Required correction |
|---|---|
| W1 | Add the colour-model definition; group time mapping; nested-group behaviour; group bounds/surface/cache; complete operation fixtures. A fix does not pass D-01 merely by replacing the transparent node - it must produce the expected compound result. |
| W2 | The lock check must resolve each affected clip's actual source and destination track, not a convenient ID set. A failed history entry must be made atomic or rolled back, then quarantined with diagnostics. |
| W3 | Container support end-to-end: verify the muxer interprets the pattern, frames stream, artifact is retrievable. Per advertised format test filename pattern, format, frame count/dimensions, decoded content and audio behaviour. |
| W4 | Add the explicit migration checklist: interrupted migration, backup/rollback, older schema versions, missing media, duplicated media, VCS snapshots created before the registry. |
| W5 | Add real-time callback safety and an explicit preparation-time budget. |
| W6 | Make the oversized-frame rule an explicit state machine: Normal · Oversized admitted · Awaiting acknowledgement · Released · Rejected-over-budget. The marker clears only through the ownership/release lifecycle, never by timeout; test consumer disconnect while oversized. |
| W7 | Add a startup readiness boundary so no consumer can use the cache before reconciliation completes. A bounded join that times out must produce visible failure and diagnostics, never a false successful shutdown. |
| W8 | No FilmCraft restoration, attribution or licensing task exists - FilmCraft-specific notices stay excluded by explicit prior decision; only obligations for components actually shipped are assessed. SSRF must bind the validated address to the actual connection and validate each redirect hop. |

### R2.5 Multi-agent operating model

- **Integration orchestrator:** maintains the master checklist, assigns ownership, resolves shared-contract decisions, coordinates integration, checks for omitted findings.
- **Workstream owners:** implement assigned defects, tests and migrations.
- **Integration reviewer:** checks cross-workstream contracts and that one stream has not invalidated another.

A shared **integration ledger** records the contract version and interface assumptions each workstream is using, so no agent implements against an obsolete snapshot or dispatch contract.
