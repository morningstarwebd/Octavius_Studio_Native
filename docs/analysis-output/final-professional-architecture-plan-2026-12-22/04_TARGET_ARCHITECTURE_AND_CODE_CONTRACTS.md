# 04 - Target Architecture and Code Contracts

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Status:** PROPOSED designs. Every type is labelled with its intended module and whether it is a replacement, addition or migration. None of this is implemented by this assignment.

---

## 17.1 Command and transaction pipeline

**Intended modules:** `octavius-core` (command catalogue, types) · `octavius-app` (Store pipeline) · TS `bridge` types.

```rust
// ADDITION - octavius-core/src/command.rs
pub struct CommandEnvelope {
    pub schema_version: u16,
    pub command_id: CommandId,          // stable, client-generated
    pub project_id: ProjectId,
    pub expected_revision: Option<ProjectRevision>,
    pub origin: CommandOrigin,          // User | Agent { agent_id, operation_id } | System | Recovery
    pub payload: EditCommand,
}

pub enum CommandSemantics {
    // exactly one policy per command, no default
    history: HistoryPolicy,             // None | SemanticInverse | SnapshotFallback
    atomicity: CommandAtomicity,        // Single | TransactionalBatch | ExternalEffect
    projection: ProjectionPolicy,       // ApplyReceipt | ReconcileSnapshot
    execution: CommandExecution,        // LocalReducer | RuntimeOperation | ExternalEffect
}

pub struct DispatchOptions {
    pub expected_revision: Option<ProjectRevision>,
    pub fence: Option<DispatchFence>,
    pub record_history: bool,
}

pub struct DispatchReceipt {
    pub command_id: CommandId,
    pub project_id: ProjectId,
    pub base_revision: ProjectRevision,
    pub committed_revision: ProjectRevision,
    pub applied: bool,                  // false = true no-op (distinguishable from failure)
    pub id_mappings: Vec<IdMapping>,     // temporary -> authoritative
    pub history_entry_id: Option<HistoryEntryId>,
    pub resulting_state_hash: Option<ContentHash>,
}

pub struct IdMapping {
    pub temporary_id: TemporaryEntityId,
    pub authoritative_id: EntityId,
    pub entity_kind: EntityKind,
}

pub enum DispatchError {
    ProjectMismatch, RevisionConflict, InvalidCommand(String), NotFound(String),
    DuplicateId(String), StalePlan, Unsupported, InvariantViolation(String), Internal(String),
}
```

**Entry modes to one pipeline (REPLACEMENT of the split):**

```rust
impl Store {
    pub fn dispatch(&mut self, env: CommandEnvelope, opts: DispatchOptions)
        -> Result<DispatchReceipt, DispatchError>
    {
        // 1 revision check  2 prepare  3 validate  4 capture inverse
        // 5 apply  6 project invariant check  7 history  8 revision bump  9 receipt
    }
}

// ordinary entry  = dispatch(env, DispatchOptions { fence: None, .. })
// fenced entry    = dispatch(env, DispatchOptions { fence: Some(f), .. })
```

Fencing wraps the canonical execution; it does not define a second semantics. A no-op returns `applied: false` and creates no history. A command that cannot execute returns an error - never a successful receipt for a reducer no-op.

**TS representation:** mirror `DispatchReceipt`/`IdMapping` in `native-content-driver.ts`; reconcile `id_mappings` before applying any follow-up command.

---

## 17.2 Typed time contract

**Intended module:** `octavius-core/src/time_convert.rs` (existing) extended.

```rust
// MIGRATION of existing types where possible
pub struct RationalTime { pub numerator: i128, pub denominator: i128 } // reduced, den > 0
pub struct TimelineTime(pub RationalTime);
pub struct SourceTime(pub RationalTime);
pub struct MediaTimestamp(pub RationalTime);
pub struct FrameRate { pub numerator: u32, pub denominator: u32 }
pub struct FrameIndex(pub i64);

pub enum SourceFrameMap {
    Cfr { fps: FrameRate },                            // pts[i] = i * 1000*den/num ms
    Vfr { pts: Vec<MediaTimestamp>, default_duration: RationalTime },
}

impl SourceFrameMap {
    pub fn frame_at(&self, t: SourceTime) -> Option<FrameSpan>;   // half-open [start, end)
    pub fn last_frame_before(&self, end: SourceTime) -> Option<FrameSpan>;
}

pub struct TimeMapSegment {
    pub timeline_start: TimelineTime, pub timeline_end: TimelineTime,
    pub source_start: SourceTime, pub source_end: SourceTime,
    pub speed: Rational,                 // signed: negative = reverse
}

pub struct TimelineSourceMap { pub segments: Vec<TimeMapSegment> }

impl TimelineSourceMap {
    pub fn source_at(&self, t: TimelineTime) -> Result<SourceTime, TimeMapError>;
    pub fn validate(&self) -> Result<(), TimeMapError>;
}
```

**Rules:** one mapping consumed by split, trim, slip, slide, ripple, overwrite, reverse, speed, remapping, keyframe evaluation, preview seek, export. Frame lookup is media-anchored (never trim-anchored); timeline frame quantization uses the timeline rate; audio maps on the sample grid with its own function. `wire_time::FrameResult` uncertainty is preserved - an ambiguous wire timestamp is never silently converted to a frame. Bit-exact rational arithmetic inside; f64 only at declared boundaries.

**Worked example:**

```
timeline 24 fps, source 24 fps CFR, clip starts at timeline frame 100, source_in = 10 ms
playhead = timeline frame 101  -> elapsed = 1 frame = 41.6667 ms
source = 10 + 41.6667 = 51.6667 ms -> frame_at(51.6667) = frame 1 [41.667, 83.333)
split at this position -> Rust mints ids, receipt maps temp->auth
next command addresses the mapped id
```

---

## 17.3 Media registry

```rust
// ADDITION/MIGRATION - octavius-media
pub struct AssetId(pub Uuid);
pub struct BlobId(pub ContentHash);

pub struct BlobRecord {
    pub id: BlobId,
    pub storage: BlobStorageLocation,   // content-addressed path
    pub size_bytes: u64,
    pub state: BlobState,              // Live | Reclaiming | Quarantine | Gone | RepairRequired
    pub generation: u64,
}

pub struct MediaAsset {
    pub id: AssetId, pub blob_id: BlobId, pub metadata: MediaMetadata,
    pub status: AssetStatus,           // Ready | Offline | Missing | Relinking | PendingImport
    pub provenance: Provenance,
}

pub struct MediaReference {
    pub project_id: ProjectId, pub asset_id: AssetId,
    pub owner: ReferenceOwner,         // clips, recovery, VCS, export, undo
}

pub struct MediaLease { /* RAII: holds blob generation, decrements on drop */ }

pub trait MediaRegistry {
    fn get(&self, id: AssetId) -> Result<&MediaAsset, MediaError>;
    fn remove_reference(&mut self, reference: MediaReferenceId) -> Result<(), MediaError>;
    fn acquire_lease(&self, id: AssetId) -> Result<MediaLease, MediaError>;
    fn collect_garbage(&mut self) -> Result<GcReport, MediaError>;
}
```

Ownership: the registry owns asset and blob records; the store owns references; readers hold leases; GC only reclaims `Live` blobs with zero references and zero leases after transitioning to `Reclaiming` under the registry lock, with durable markers and hash-verified startup reconciliation.

---

## 17.4 Project lifecycle

```rust
// ADDITION - octavius-app/src/lifecycle.rs (adapt existing commands)
pub enum ProjectLifecycleState {
    Closed, Opening, Hydrating, ReadyClean, ReadyDirty,
    Saving, Recovering, Closing, Failed(ProjectLifecycleError),
}

pub enum ProjectLifecycleCommand {
    NewProject(NewProjectOptions), OpenProject(OpenProjectOptions),
    Save, SaveAs(SaveAsOptions), SaveCopy(SaveCopyOptions),
    Close, Recover(RecoveryCandidateId), RejectRecovery(RecoveryCandidateId),
}

pub struct ProjectRevisionState { pub current: ProjectRevision, pub saved: ProjectRevision }
impl ProjectRevisionState { pub fn is_dirty(&self) -> bool { self.current != self.saved } }
```

Allowed transitions are defined in the table in `08`; every transition validates its precondition. The TS side mirrors state through `native-persistence-client.ts` and never decides project identity.

---

## 17.5 Undo/redo

```rust
// MIGRATION - octavius-core/src/history.rs
pub enum HistoryEntry {
    Inverse(InverseOperation),
    Patch(ProjectPatch),
    Snapshot { before: ProjectSnapshot, after: ProjectSnapshot },
}

pub enum HistoryStrategy { SemanticInverse, Delta, SnapshotFallback, NonUndoable }
```

Per command, `CommandSemantics::history` selects the strategy. Example: `MOVE_CLIP` → `SemanticInverse` (store old ranges); `RIPPLE_DELETE` → `Patch` if the plan is reversible else `SnapshotFallback`; `SET_SELECTION` → `NonUndoable`. A no-op never records an entry. Undo respects revisions and keeps id mappings stable.

---

## 17.6 Rendering

```rust
// PROPOSED - rust/export render-graph / protocol
pub struct RenderPlan {
    pub frame_time: TimelineTime,
    pub frame_rate: FrameRate,
    pub colour: ColorContext,
    pub layers: Vec<RenderLayer>,
    pub required: Vec<CapabilityRequirement>,
}

pub struct CapabilityDescriptor {
    pub id: RenderOperationId,
    pub version: u32,
    pub preview: ExecutionSupport,
    pub export: ExecutionSupport,
    pub cpu: BackendSupport,
    pub gpu: BackendSupport,
    pub parameters: ParameterSchema,
    pub alpha: AlphaSupport,
    pub masks: MaskSupport,
    pub keyframes: KeyframeSupport,
    pub colour_spaces: Vec<ColourSpace>,
    pub fallback: FallbackPolicy,
}

pub enum ExecutionSupport { Supported, Unsupported { reason: String }, Restricted { limitations: Vec<String> } }
pub enum BackendSupport { Supported, Unsupported, RequiresFallback }
```

Backend selection resolves capabilities for the requested (context, profile); unsupported operations are rejected before rendering or routed explicitly to CPU. Preview and export consume the same `RenderPlan`.

---

## 17.7 Audio

```rust
// PROPOSED - octavius-playback / ner-audio
pub struct AudioRenderState {
    pub effect_state: EffectRackState,
    pub resampler_state: ResamplerState,
    pub automation_state: AutomationState,
    pub sample_cursor: SamplePosition,
}

pub trait AudioProcessor {
    fn prepare(&mut self, spec: AudioStreamSpec) -> Result<(), AudioError>;
    fn process(&mut self, ctx: AudioBlockContext, input: &AudioBuffer, output: &mut AudioBuffer)
        -> Result<(), AudioError>;
    fn reset(&mut self, position: SamplePosition) -> Result<(), AudioError>;
}
```

The preview device adapter and the export adapter are separate; both drive the same processor chain. State survives block boundaries; seek resets at a defined position; loop reset is explicit; the callback allocates nothing and takes no blocking locks.

---

## 17.8 Agent

```ts
// PROPOSED - apps/editor-ui/src/features/editor/ai
export interface AgentEditRequest {
  requestId: string;            // idempotency key = command_id
  expectedRevision: number;
  operations: AgentEditOperation[]; // constrained to canonical EditCommand
}
export interface AgentEditResult {
  requestId: string; revisionBefore: number; revisionAfter: number;
  results: AgentOperationResult[]; idMappings: Record<string, string>;
}
```

Flow: agent → canonical `CommandEnvelope` → the same `dispatch` pipeline → receipts → TS reconciliation. No agent-only editing engine, no pre-validation mutation, explicit success/no-op/failure.
