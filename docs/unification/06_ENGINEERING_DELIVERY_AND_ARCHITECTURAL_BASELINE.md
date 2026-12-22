# 06 - Engineering Delivery and Architectural Baseline

**Status:** PROPOSED - normative implementation and delivery addendum.
**Date:** 2026-12-21
**Repository baseline:** `D:/Octavius_Studio_Native` · branch `production-readiness` · HEAD `0402ce46d`

**Companion documents:** `00_INDEX.md`, `00_MASTER_UNIFICATION_CHECKLIST.md`, `01_EVIDENCE_AND_CROSS_CHECKS.md`, `02_AUTHORITATIVE_CONTRACTS.md`, `03_UNIFIED_DEFECT_CATALOGUE.md`, `04_IMPLEMENTATION_PLAN.md`, `05_VERIFICATION_GATES.md`.

---

## 1. Purpose and authority

This document establishes the engineering baseline Octavius Studio must achieve through the whole-repository unification programme. It answers five questions:

1. What must the architecture look like after implementation?
2. What must each subsystem actually deliver?
3. What behaviour must the user receive?
4. What constitutes a complete correction rather than a superficial test pass?
5. What evidence must exist before an implementation can be declared complete?

It is not a new implementation phase. It does not replace W1-W8, S1-S6, the defect catalogue or the master checklist. It establishes the acceptance baseline against which all those tasks are implemented.

### 1.1 Normative language

- **MUST:** mandatory for acceptance.
- **MUST NOT:** prohibited.
- **SHOULD:** expected unless a documented technical reason justifies an alternative.
- **MAY:** optional implementation choice.

An implementation that passes a test but violates a mandatory architectural or behavioural requirement is not accepted. A test suite becoming green is not, by itself, evidence of successful unification.

## 2. Global architectural outcome

```
                 OCTAVIUS STUDIO
                         |
             Authoritative Project State
                         |
          +--------------+--------------+
          |                             |
     Editing Model                Project Persistence
          |                             |
          |                       Project File
          |                       Recovery Journal
          |                       Explicit VCS
          |                       Undo / Redo
          |
     Authoritative Dispatch
          |
     Canonical Evaluation
          |
     Semantic Render Graph
          |
     Capability Qualification
          |
     +----+-------------------+
     |                        |
  CPU Backend              GPU Backend
     |                        |
     +-----------+------------+
                 |
          Render Specification
                 |
       +---------+----------+
       |                    |
    Preview                Export
       |                    |
       |               Delivery Validation
       |                    |
       +---------+----------+
                 |
          User-visible Result
```

Media and audio are shared services, not independent competing implementations:

```
Media Registry
    +-- MediaBlob  +-- MediaAsset  +-- MediaReference
    +-- Import / Probe  +-- Derived Media
    +-- Reference Tracking  +-- Garbage Collection

Audio Execution
    +-- Streaming Resampler  +-- Stateful Effect Rack
    +-- Automation  +-- Channel Mapping
    +-- Preview Consumer  +-- Export Consumer
```

This diagram describes ownership and data flow, not mandatory crate boundaries.

### 2.1 Architectural acceptance criteria

The final architecture MUST satisfy all of the following:

- One authoritative semantic representation of project state.
- One defined mutation and dispatch authority.
- One defined time-conversion authority.
- One authoritative media registry.
- One canonical rendering evaluation and graph.
- One generated capability source.
- One defined persistence authority per purpose.
- One shared audio execution model.
- Explicit lifecycle ownership.
- Explicit fallback and failure behaviour.
- No silent disagreement between Rust and TypeScript authorities.
- No silent disappearance of unsupported rendering or media operations.
- No unnecessary competing implementation remaining active.

An editing-oriented UI model is allowed. A preview-specific execution strategy is allowed. A GPU-specific execution strategy is allowed. A separate export consumer is allowed. What is not allowed is for these components to independently redefine the meaning of the same project operation.

## 3. Rendering: exact expected output

A backend is not correct merely because it returns a frame.

### 3.1 Canonical compositing example

Background opaque blue, foreground opaque red at 0.5 opacity, normal blend, same linear compositing space:

```rust
let background = [0.0, 0.0, 1.0, 1.0];
let foreground = [1.0, 0.0, 0.0, 1.0];
let opacity = 0.5;
let expected = [0.5, 0.0, 0.5, 1.0];
```

The result must be the same semantic image on all qualified backends. Colour space, alpha representation and numerical tolerance must be defined before comparing.

### 3.2 Opacity exactly once

```rust
let source = RenderSource { opacity: 1.0, content: source_content };
let layer = CompositeLayer { source, effective_opacity: clip.opacity };
compositor.composite(layer);
```

Invariant: `effective_output_opacity = source_alpha × effective_layer_opacity`. No second multiplication of the same clip opacity in the source shader or an intermediate stage. Coverage: video, text, captions, shapes, colour mattes, images, nested compounds, transition-generated layers.

### 3.3 Compound clips preserve semantics

```
Parent Compound
      +-- Child A  +-- Child B  +-- Child C
      v
 Group Composite
      +-- Parent Transform  +-- Parent Mask
      +-- Parent Opacity    +-- Parent Effects
      v
 Final Composite
```

Parent operations apply to the combined child result unless that is explicitly the defined operation. Preserve child ordering, child source-time mapping, parent display-time mapping, nested compounds, parent transforms/masks/opacity/effects, bounds and clipping. Validate against an analytically specified group fixture. A transparent fallback node is not acceptable. Simple flattening is acceptable only where proven semantically equivalent.

### 3.4 Hidden tracks

```rust
if track.hidden && clip.is_visual() {
    return EvaluationResult::NoVisualOutput; // exact variant per existing architecture
}
```

Hidden video track contributes no pixels; muted audio contributes no sound; solo semantics preserved; hiding video must not mute audio unless the product specifies it. Consistent between preview and export.

### 3.5 Capability failure

```rust
match capability_registry.resolve(operation, profile, context) {
    CapabilityResult::Supported(executor) => executor.execute(operation),
    CapabilityResult::SupportedWithFallback(fallback) => fallback.execute(operation),
    CapabilityResult::Unsupported(reason) => return Err(RenderError::UnsupportedOperation(reason)),
}
```

Unsupported operations never become transparent nodes, silently disappear, or produce incomplete output while reporting success.

## 4. Timeline and project-state integrity

### 4.1 Timeline time

```rust
pub struct RationalTime { pub numerator: i64, pub denominator: u64 }
pub struct FrameRate { pub numerator: u32, pub denominator: u32 }
pub struct SourceMs(pub f64);
pub struct DisplayMs(pub f64);
pub struct FrameIndex(pub u64);
```

Validate denominators, finite boundary values, overflow and rounding. One documented policy for source time, display time, frame indices, fractional rates, speed changes, reverse playback, split, trim, ripple and export frame selection. An edit must not shift, lose or duplicate frames because one subsystem uses seconds while another uses milliseconds.

### 4.2 Locked-track ripple behaviour

```rust
let affected = calculate_complete_ripple_move_set(project, operation)?;
for movement in &affected {
    validate_source_track(movement)?;
    validate_destination_track(movement)?;
}
apply_ripple_moves_atomically(project, affected)?;
```

A locked track must not be modified indirectly. If the operation cannot legally proceed, decline it or follow an explicitly approved product rule. Never partially move clips.

### 4.3 Undo and redo

```rust
if batch_depth > 0 {
    return DispatchOutcome::declined("batch-gesture-open");
}
```

Both undo and redo. A failed history application must not wedge the stack: restore the pre-operation state atomically, or quarantine the failed entry with diagnostics while preserving a valid state. Never silently discard valid history or leave a partially mutated project.

### 4.4 Cross-language identity

```rust
pub struct IdMapping { pub temporary_id: String, pub authoritative_id: String }
pub struct DispatchReceipt {
    pub operation_id: String,
    pub committed: bool,
    pub revision: u64,
    pub id_mappings: Vec<IdMapping>,
    pub error: Option<String>,
}
```

The TS side reconciles optimistic state on commit and rolls it back on decline. The same logical clip retains identity through split, delete, save, hydrate, restore and later edits. Unknown-ID deletion must not report success.

## 5. Media: exact expected architecture

```rust
struct MediaBlob { content_hash: String, physical_path: PathBuf, byte_length: u64 }
struct MediaAsset {
    asset_id: AssetId, blob_id: BlobId, metadata: MediaMetadata,
    provenance: Provenance, derivation: Option<Derivation>,
}
struct MediaReference { project_id: ProjectId, asset_id: AssetId, owner_type: OwnerType, owner_id: String }
```

Required outcomes:
1. Two logical assets may share one physical blob.
2. Removing one reference must not delete a blob still in use.
3. Removing an asset must not invalidate VCS snapshots or undo history that still reference it.
4. Failed imports leave no orphaned files.
5. Reopening a project restores the same logical media relationships.
6. Extracted audio, proxies and derived assets retain provenance.
7. The UI maintains no independently authoritative media inventory.

### 5.1 Import transaction

```
Start transaction → acquire bytes → hash → probe/validate → register blob
→ register asset → register references → commit
On failure: rollback registration, remove unreferenced temporary bytes, return explicit error
```

### 5.2 Garbage collection

Reference-driven. Never remove media referenced by an open project, undo entry, VCS snapshot, recovery data, or a running export/preview job. Deletion must be safe under concurrent project edits and persistence operations.

## 6. Persistence and VCS

### 6.1 Project document

A saved project must have a format identifier, schema version, migration policy, complete project data, defined unknown-field handling and media relationship integrity. Unknown fields are preserved at every supported level or rejected explicitly - never silently dropped in a read-and-resave cycle.

### 6.2 Save transaction

```rust
let snapshot = project_store.capture_consistent_snapshot()?;
let encoded = project_format.encode(&snapshot)?;
validate_encoded_project(&encoded)?;
atomic_replace_project_file(destination, encoded)?;
project_store.confirm_saved(snapshot.revision);
```

Must handle interrupted writes and concurrent edits; must not mark a newer in-memory revision saved when an older one was written.

### 6.3 VCS

Must reliably support: save a version, inspect history, restore a version, create/switch branches where supported, preserve project and media relationships, and avoid overwriting newer edits without revision validation. Ctrl+S saves the project document per the save contract - never a silent call into a disabled VCS. VCS is either reachable and qualified in the shipped product or explicitly excluded from the advertised feature set.

## 7. Preview and export: one semantic result

```
Project Snapshot → Evaluation Engine → Canonical Render Specification
        ├── Preview Consumer → Display Frame
        └── Export Consumer → Encoded Artifact → Delivery Validation
```

Preview and export may use different consumers and optimizations; they must not use independently defined rendering semantics.

### 7.1 Preview

Required: correct frame identity, ordering, timestamp, clip visibility, effects/transitions, group rendering, audio sync; no silent loss of oversized frames within the documented memory policy; no stale frame presented as current. A mechanism that drops every 1080p frame is unacceptable because smaller test frames pass.

### 7.2 Export

The artifact must contain the expected video content, effects, transitions, captions/text, masks/compositing, audio, dimensions, frame rate, duration, codec and container. An export that produces an MP4 of raw source video, or returns success while omitting requested audio, is a failed export.

### 7.3 Export validation

```rust
let expected = render_specification.expected_frame(frame_index)?;
let actual = decode_exported_frame(artifact, frame_index)?;
compare_with_tolerance(&actual, &expected, codec_tolerance)?;
validate_audio_against_expectation(artifact, &render_specification.audio)?;
validate_container_and_codec(artifact, &render_specification.output)?;
```

A deliberately black scene must export successfully; an incorrectly black frame for a non-black expected scene must fail. Silence is accepted when expected. Image sequences produce numbered files, not a misleading MP4 path.

### 7.4 Resource behaviour

Streaming where appropriate; no unnecessary whole-project accumulation; defined memory limits; cancellation; worker termination; temp cleanup; no unbounded frame queues; no silent corruption at limits. Fail explicitly when the render cannot complete within the supported envelope.

## 8. Audio: exact expected behaviour

```
Audio Timeline → Evaluation → Streaming Resampler → Stateful Effect Rack
→ Volume/Pan/Automation → Channel Mapping → { Preview Output | Export Output }
```

Required: identical automation interpretation; correct gain/volume units (no 100× discontinuity); correct SRC with flush and delay compensation; stateful effects continue across windows; correct channel mapping for mono, stereo and supported multichannel; no unexpected clipping; no unexplained silence; no unbounded work or blocking in the real-time callback. A reverb/delay must not reset every five seconds because the engine processes fixed windows.

Audio quality is assessed with expected signals, timing, channel layout and continuity - not just the presence of samples.

## 9. Capability and fallback

Every advertised effect, transition and operation has a truthful capability entry: what operation it represents, accepted inputs, valid parameters, supported profiles, executing backends, mask/keyframe support, preview/export support, hardware requirements, fallback, error tolerance for approximate execution, and determinism/cacheability. An operation that cannot execute is identified before rendering and never silently becomes an empty result.

## 10. Performance and resource qualification

The finished application must have measured performance under its declared supported hardware profile (Windows desktop, Tauri/WebView2, Rust, TypeScript, offline-first, constrained consumer hardware). The **minimum hardware profile is declared in the repository**, and every measurement names it. Workloads must be reproducible representative projects - committed or deterministically generated media with checksums, a fixed project file and fixed settings - so any number can be re-run by another engineer. Measure: timeline responsiveness; preview FPS and dropped frames; seek latency; CPU/GPU render time and memory; export speed/memory/completion; audio underruns/seek/continuity; media import/probe/registry; startup to usable editor and first preview; shutdown time.

Each measurement records resolution, frame rate, clip count, effects, hardware, backend, cache state, memory, method. Do not invent targets from unrelated editors - set explicit budgets from Octavius requirements and measured baseline, then demonstrate them. A performance gain in one metric must not silently degrade another critical metric.

## 11. Lifecycle, reliability and operational correctness

Explicit ownership of playback clocks, decoder workers, preview workers, export workers, audio resources, cache workers, media import workers, Chromium/WebView2 processes and background AI tasks. Startup establishes dependencies in a defined order; shutdown releases in reverse. Required: no orphaned workers, no unintended children, no stale decoder state, no repeated reconciliation, no use of incomplete cache state, no false successful shutdown after a timeout, no project-data loss on exit. Guarantees hold across repeated start/stop cycles.

## 12. Preservation requirements

Unification is not permission to reduce functionality. Preserve all working and intended functionality unless a separate explicit product decision approves removal: editing operations, effects, transitions, keyframes, captions, masks/rotoscoping, colour, audio, media management, export formats, preview features, version control, offline capabilities and existing supported project compatibility. Never remove a duplicate merely because another exists - the replacement demonstrates equivalent or improved behaviour first. Never weaken, delete or skip a test to make a new implementation pass. Existing project files remain recoverable under the documented migration policy.

## 13. Security, distribution and legal qualification

Validate downloaded runtime archives before extraction; enforce size/integrity limits; prevent SSRF through DNS resolution and redirect manipulation; restrictive production CSP; bounded AI gateway responses; a real distributable installer; documented install/upgrade/uninstall; the legal notices and source obligations applicable to components actually distributed.

Third-party licensing is assessed against the actual shipped binaries and source components. This does **not** authorize restoring FilmCraft-specific licensing, attribution or notice files that have been explicitly excluded from the project.

## 14. Defect closure: the acceptance standard

Every defect receives an explicit disposition. A defect is not closed merely because its location changed, its function was replaced, its test was removed, its caller no longer reaches the old implementation, a new architecture was introduced, or a nearby suite passes.

VERIFIED requires: (1) the original behaviour reproduced or its source-level mechanism independently established; (2) the corrected implementation provides the intended behaviour; (3) a regression test proves the original failure no longer occurs; (4) neighbouring functionality remains correct; (5) affected callers migrated; (6) cross-contract integration succeeds where applicable; (7) evidence generated after the final relevant modification.

A strong hypothesis requires executed reproduction before it can be called confirmed or resolved.

### 14.1 Defect status vocabulary

Not started · Implementing · Blocked · Fixed - unverified · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Verified · Superseded with evidence · Accepted limitation with approval.

A pass at one level never automatically advances to a stronger level.

## 15. End-to-end acceptance scenarios

**A - Complete editing and rendering:** create project; import video/image/audio; multiple tracks; edit/split/trim/move; compound clip; effects and transitions; keyframes; hide a visual track; preview; export; reopen the artifact; compare decoded output with the authoritative render expectation. Expected: the intended edit, no missing effects, no transparent compounds, no hidden-track leakage, no unexplained audio loss.

**B - Project integrity:** create, import, save, close, reopen; verify timeline, assets, effects, keyframes, media references; edit, save again, verify the correct revision on disk. Expected: no missing fields/media, no overwrite, no divergence.

**C - VCS integrity:** create revision, change, save an explicit version, create another revision, create/switch branch, restore a version, verify project and media integrity, confirm newer edits cannot be overwritten without revision validation.

**D - Audio continuity:** music and audio clips, volume automation, stateful effects, preview across window boundaries, repeated seeks, export the same timeline, compare preview/export signal behaviour. Expected: no gain discontinuity, no reset state, no wrong resampling, no unexplained silence.

**E - Resource and lifecycle reliability:** open a representative project; start/stop preview repeatedly; seek and change resolution; start/cancel export; close; repeat; inspect workers/children. Expected: bounded resources, no orphans, no stale state.

**F - Failure handling:** invalid import; unsupported operation; failed export; interrupted operation; restore over a newer revision; incompatible/malformed project. Expected: explicit errors, no silent corruption, no false success, no loss of valid data.

## 16. Programme-wide acceptance criteria

**Architecture:** [ ] seven contracts implemented · [ ] competing authorities eliminated or justified · [ ] caller migration complete · [ ] cross-language semantics reconciled · [ ] no unresolved contradictions.

**Defects:** [ ] every registered finding has an explicit disposition · [ ] every confirmed defect has post-change regression evidence · [ ] every hypothesis resolved or explicitly open · [ ] no known-red test silently removed or weakened.

**Rendering and delivery:** [ ] oracle fixtures pass · [ ] qualified backends correct · [ ] preview/export consistency demonstrated · [ ] advertised formats produce valid artifacts · [ ] content, codec, container and audio validated.

**Data integrity:** [ ] media registry authoritative · [ ] migration and reopen qualified · [ ] persistence and VCS revisions agree under canonicalization · [ ] recovery/deletion preserve referenced media.

**Audio and preview:** [ ] streaming behaviour consistent · [ ] effect state survives boundaries · [ ] preview delivery obeys the memory contract · [ ] seek/playback correctness measured.

**Reliability:** [ ] lifecycle ownership implemented · [ ] repeated startup/shutdown qualified · [ ] resource limits and failure paths qualified.

**Release:** [ ] required suites pass or approved tracked exceptions · [ ] CI runs release qualification · [ ] installer built · [ ] clean-machine install/upgrade/uninstall tested · [ ] security and legal distribution addressed.

## 17. Implementation reporting

Every implementation owner reports:

```
WORKSTREAM:            OWNER:
FINDING IDS:           CONTRACTS AFFECTED:
FILES MODIFIED:
ORIGINAL DEFECT:       INTENDED BEHAVIOUR:
IMPLEMENTATION DELIVERED:
CALLERS MIGRATED:
REGRESSION TESTS:      INTEGRATION TESTS:      E2E TESTS:
TESTS EXECUTED AFTER LAST CHANGE:
RESULT:  PASS / FAIL / PARTIAL
KNOWN LIMITATIONS:     REMAINING WORK:
WORKING-TREE IMPACT:
```

No completion claim without exact evidence. The report distinguishes implemented code, tested behaviour and independently verified results.

## 18. Final engineering standard

The required result is a coherent professional editing engine, not a collection of individually functioning subsystems: correct project-state semantics, reliable timeline operations, consistent CPU/GPU rendering, correct compound and effect behaviour, reliable preview and export, consistent audio execution, managed media lifecycle, reliable persistence and explicit VCS, bounded resources, predictable startup/shutdown, preserved editing functionality, reproducible tests and release qualification.

**Acceptance principle:** the architecture must be correct, the implementation must deliver the specified behaviour, and the running application must demonstrate that delivery. Passing tests is evidence of that result - not a substitute for it.

This document applies continuously across the entire programme. It introduces no sequential phases and does not permit implementation to stop after creating contracts, tests, reports or verification infrastructure. All work remains governed by the master unification checklist and the existing file-ownership and coordination rules.
