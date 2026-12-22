# OCTAVIUS COMPLETE IMPLEMENTATION PLAN

**Status:** REVISED DRAFT - not approved. No production-code changes are permitted until this plan is approved.
**Date:** 2026-12-22 · **Branch:** `production-readiness` · **HEAD:** `0402ce46d`
**Revision:** 2 (incorporates the seven critical corrections, ownership corrections and sequence corrections from the plan review).
**Basis:** source read directly at the current tree; documentation only from `analysis-output/` and `docs/unification/`.

**Execution model:** one approved implementation programme. G0-G7 are internal engineering checkpoints inside that programme, not separate rounds requiring approval between them. Parallel work is allowed only on files with exclusive ownership.

---

## 1. Revalidation snapshot

At plan time: 49 tracked files modified externally, 28 untracked, 0 staged, HEAD `0402ce46d`. The tree changed during earlier examinations (`octavius-format/src/lib.rs` moved from bare JSON to a versioned envelope between two reads). **Every line reference must be re-read immediately before editing.**

Already landed by the concurrent owner since the register snapshot (verified in source):

| Item | Current source | Test status |
|---|---|---|
| D-01 compound clips | `render-graph/src/builder.rs:1135-1149` | Landed; not independently verified |
| D-02 hidden tracks | `evaluation/src/clip_eval.rs:153-156` | Landed; not independently verified |
| REND-N1 opacity | `builder.rs:319-325,344` | Landed; not independently verified |
| PREV-N1 frame admission | `preview_loop/delivery.rs:10-38,355-363` | **Implemented in source, not test-verified.** Reconciled: 4 MiB is the **aggregate in-flight budget**, not a per-frame cap; a single frame is admitted when the queue is empty up to the **64 MiB absolute budget** (`DELIVERY_ABSOLUTE_FRAME_BUDGET`) |
| D-03 ripple locks | `reducer/trim.rs:213-227` | Landed; not independently verified |
| D-04 batch undo/redo | `octavius-app/src/dispatch.rs:596-610` | Landed with tests `:2256-2257` |
| D-05 ripple flags | `ripple_delete/planner.rs:554-555` | Landed; not independently verified |
| D-06 history wedge | `octavius-core/src/history.rs:732-739` | Landed; not independently verified |
| D-12 sequence export | `runtime/src/native_config.rs:39-51` | Landed with test `:85-92` |
| D-15 content validation | `runtime/src/validate.rs:39-41,164-168` | Landed (oracle frame optional + MAE + audio duration) |
| D-28 Ctrl+S | `navbar.tsx:109-116` | Landed; not independently verified |
| D-29 project envelope | `octavius-format/src/lib.rs:131-135` | Landed; not independently verified |
| D-36 bootstrap integrity | `bootstrap/src/install.rs:9-27` | Landed; not independently verified |
| F10 null envelope | `native-content-driver.ts` (this programme) | **Verified:** 2/2 regression tests, `tsc` exit 0 |

---

## 2. Four inventories (corrected)

The previous single list mixed defects, landed work, unknowns and product decisions. They are separated.

### Inventory 1 - Confirmed defects

| ID | Defect | Evidence |
|---|---|---|
| C-01 | TL-N01: native receipt carries no id mapping; TS/Rust mint different ids; `delete_clips_linked` returns `true` if *any* requested id existed (`clips.rs:8-21`, re-read) | Source |
| C-02 | Lifecycle: preview workers have no owned join handles; no exit-time export cancellation; shutdown coordinator unwired | Source |
| C-03 | Recovery session is created only inside a VCS command path (`commands/vcs.rs:645`); `mark_clean` (`recovery.rs:254`) / `shutdown` (`:275`) have no production caller | Source |
| C-04 | D-22 **SUSPECTED** unit mismatch (not confirmed): `commands/media.rs:1128` currently computes `duration_ms: existing.duration.map(|s| s * 1000.0)`, i.e. it assumes `MediaAsset.duration` is seconds; `audio_lab.rs:310` must be checked too. The unit of `MediaAsset.duration` from every producer must be established before any change | Source read; unit unconfirmed |
| C-05 | D-07: three display→source mappings | `[package]` |
| C-06 | Parity coverage gap: 95 TS reducer arms vs 118 Rust registry strings - **not directly comparable sets**; the common command universe must be established first. The comparator also drops tested fields | Source extraction |

### Inventory 2 - Implemented, not independently verified

D-01, D-02, D-03, D-04, D-05, D-06, REND-N1, PREV-N1, D-12, D-15, D-28, D-29, D-36 (see §1), plus F10 (verified locally) and O-13.

**O-13 status: `IMPLEMENTED_UNVERIFIED`.** The second reconciliation appears removed (`service.rs` no longer shows `reconcile(`; `store.rs:159` remains the single call), but the startup readiness boundary is unverified. It is not counted as an active defect.

### Inventory 3 - Unverified investigation items

| Item | Why unverified | Needed |
|---|---|---|
| O-11 VCS-N2 representation mismatch | The Dec 22 summary reports `octavius-vcs` 47/47; the register recorded 4 failures. Revalidation required, no code change scheduled. | Exact test names, hash inputs, canonicalization per representation, the 47/47 output, and a test proving a semantically different project hashes differently |
| Media lifecycle impact (O-05) | No delete command exists to exercise | Reference graph review |
| Audio findings (O-07) | Five failures lack identities | Actual failing output |
| Capability implementation (O-12) | `preflight/src/capability/*` externally modified | Re-read + executor contracts |

### Inventory 4 - Product decisions and accepted limitations

| Item | Decision |
|---|---|
| VCS product surface | Version control is **user-controlled and intentional**, not automatic background history. The immediate objective is removing conflicting switches, **not silently enabling an unfinished feature**. |
| Caption accuracy | Unmeasured; requires a licence-clean fixture and model |
| VFR handling | Probed but unused; magnitude unverified |
| SSRF (D-39) | Security concern - its own investigation and priority |
| Clean-machine installation | Release qualification activity, not a source-code defect |

---

## 3. Exact root causes (remaining confirmed defects)

| ID | Root cause |
|---|---|
| C-01 | Two independent id-minting implementations and a boolean-only receipt; the mirror cannot learn authoritative ids. Delete accepts partial matches as success. |
| C-02 | Services hold shared `Arc` state with no `Drop` and no owned join handles; the shutdown coordinator was never connected. `RunEvent::Exit` only stops playback and clears the decode marker. |
| C-03 | The recovery session is stored in `AppState.recovery_session` (`state/core.rs:400`) but is only manipulated by VCS command paths; save/close never touch it. Save marks whatever revision is current unless the persisted revision is passed. |
| C-04 | **SUSPECTED only** - `commands/media.rs:1128` multiplies `existing.duration` by 1000 (it assumes seconds), but the actual unit of `MediaAsset.duration` from every producer has not been established. No root cause is declared. |
| C-05 | Three independent implementations: TS overwrite mapping, Rust `source_at_ms`, split/trim `timeRemap% × playbackRate`. |
| C-06 | The mirror implements editing semantics independently; the parity script covers a subset and canonicalises away fields (including `sceneMoveableRef`, the only TS-only command's field). |

---

## 4. Unified target contracts

Defined in `docs/unification/02_AUTHORITATIVE_CONTRACTS.md`: C1 Time · C2 Media · C3 Rendering · C4 Capability · C5 Persistence · C6 Dispatch · C7 Audio, with the delivery baseline in `06`. Each fix below must satisfy its contract and its gate.

---

## 5. Workstreams (final structure)

### W-A - Frontend / native state contract

**A1. ID mapping (C-01) - complete contract before implementation.**

The client generates the temporary ids and sends them with the command:

```ts
const optimisticIds = { left: nanoid(), right: nanoid() };
dispatch({ type: "SPLIT_CLIP", clipId, temporaryIds: optimisticIds });
```

Rust validates them (non-empty, unique, not already present), mints authoritative ids, and returns the correspondence:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdMapping {
    pub temporary_id: String,
    pub authoritative_id: String,
    pub entity_kind: EntityKind, // Clip, Track, Effect, Keyframe, ...
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionReceipt {
    pub transaction_id: String,
    pub committed_revision: u64,
    #[serde(default)]
    pub id_mappings: Vec<IdMapping>,
}
```

Exact types follow the existing receipt conventions in `dispatch_fenced.rs`.

Frontend reconciliation:

```ts
function reconcileReceipt(receipt: TransactionReceipt, project: ProjectState): ProjectState {
  if (receipt.idMappings.length === 0) return project;
  const mappings = new Map(
    receipt.idMappings.map(({ temporaryId, authoritativeId }) => [temporaryId, authoritativeId]),
  );
  return replaceEntityIdsEverywhere(project, mappings);
}
```

`replaceEntityIdsEverywhere` must update: clip dictionary keys · track clip references · selection · linked clips · effect and keyframe references · other entity relationships · pending optimistic operations referencing those ids.

**Atomic delete contract:**

```rust
pub fn delete_clips_linked(project: &mut Project, requested: &[String]) -> Result<(), DeleteError> {
    for id in requested {
        if !project.clips.contains_key(id) {
            return Err(DeleteError::ClipNotFound(id.clone()));
        }
    }
    // Build and validate the complete deletion set, then apply once.
    Ok(())
}
```

Retries of an already committed operation are resolved through **transaction idempotency**, never by treating an unrelated missing id as a successful deletion. The idempotency key is the client-generated `transactionId` (`native-content-driver.ts:413`); a retry MUST reuse it. The Rust side already returns the stored receipt for a matching transaction and rejects payload reuse with `IdReused` (`dispatch_fenced.rs:202-210`, test `:466-475`) - this behaviour is kept and extended with `id_mappings`.

**Acceptance:** split → receipt → reconcile → select → move → delete → undo → hydrate, with authoritative ids and all references correct throughout. **Do not implement until this contract is documented and approved.**

**A2. Null-envelope guards - DONE** (3 sites; 2/2 tests; `tsc` clean). Included in the integration inventory, not redone.

**A3. Operation classification and semantic parity.** First define the **common command universe**: the set of operations that both command models intentionally support. The 95 TS reducer arms and 118 Rust registry strings are not directly comparable - the difference includes native-only-by-design operations and intentionally absent frontend operations, which are *not* missing implementations.

Procedure:
1. Classify every command in `U_rust ∪ U_ts` as: native-only by design · optimistic frontend · delegated through a helper · intentionally absent from the frontend (or from Rust) · expected on both sides.
2. The **common universe** is the last class.
3. A **genuine parity gap** is a command in the common universe whose TS and Rust behaviour differs when both reducers are executed on the same input - measured by execution, not by name membership.
4. Report three separate numbers: common-universe size, native-only/intentionally-absent counts, genuine parity gaps.
5. Expand `verify/timeline-parity.mjs` to the common universe and stop canonicalising tested fields.

### W-B - Timeline and time correctness

**B1. D-07 source-time mapping (C-05).**

The semantics must be settled first:

| Concept | Definition |
|---|---|
| Display position | Timeline time of the frame being shown |
| Timeline start | Clip's display start on the timeline |
| Source in/out | Trimmed source range |
| Rate | Rational `PositiveRational { numerator, denominator }` |
| Reverse | Explicit direction, never implied by a signed rate |
| Boundary | Frame-based: half-open `[in, out)`. Sample-based for audio: declared separately |

**Established source semantics (verified in `timeline_ops.rs:30-39`):** the current implementation is

```rust
let rel = (display_ms - clip.display.from).max(0.0) * speed;
if reverse { clip.trim.to - rel } else { clip.trim.from + rel }
```

Two defects: `trim.to` is the **exclusive** end of the half-open source range `[from, to)`, so the first displayed frame maps outside the valid range; and `.max(0.0)` silently clamps negative display positions instead of declaring a preroll policy.

**Three rates must stay distinct:**

| Name | Meaning | Owner |
|---|---|---|
| `playback_rate` | Source time advanced per timeline time (speed multiplier) | Clip property |
| `source_frame_rate` | The media's frame rate (CFR) | Media probe |
| `timeline_frame_rate` | The sequence rate; defines display frame boundaries | Sequence |

Frame duration comes from the **source frame map** - never from `playback_rate`. At 1× speed the previous rule `Δ = 1000·rate_den/rate_num` yields 1000 ms, which is a second, not a frame.

```rust
pub struct FrameSpan { pub index: u64, pub start: RationalTime, pub end: RationalTime }

pub enum SourceFrameMap {
    Cfr { fps: PositiveRational },                       // grid anchored at media origin: pts[i] = i * Δs
    Vfr { pts: Vec<RationalTime>, default_duration: RationalTime },
    // Audio is deliberately NOT a variant: audio uses a sample grid (separate operation).
}

impl SourceFrameMap {
    pub fn frame_at(&self, source: RationalTime) -> Option<FrameSpan>;   // containing frame, half-open
    pub fn last_frame_before(&self, end: RationalTime) -> Option<FrameSpan>;
}

/// Separate operation - audio is never treated as a video frame map.
pub fn audio_source_at(
    in_sample: i64, out_sample_exclusive: i64, playback_rate: PositiveRational,
    elapsed: RationalTime, reverse: bool,
) -> Result<i64, TimeMapError>;
```

**The source frame grid is anchored to the original media PTS/frame index, never to `source_in`.** A trim may start between frames; `in + floor((S − in)/Δs) × Δs` is therefore invalid and is withdrawn. The lookup is `frame_at(S)` against the media grid.

**Timeline-frame quantization is separate.** The caller passes an exact timeline `FrameIndex`; the display time is `t = index × Δt` with `Δt = 1000·tl_den/tl_num` (timeline rate). No arbitrary f64 display positions enter the source mapping.

**Normative formulas (CFR, rational):**

- Forward: `S = source_in + (t − start) × R`, then `span = map.frame_at(S)`.
- Reverse: `S = map.last_frame_before(source_out).start − (t − start) × R`, then `span = map.frame_at(S)`.
- Exactness: `pts[i] = i × Δs` in rational arithmetic - no drift over any count. Frame-span lookup uses the half-open interval containment rule only (no rounding); ties-to-even applies solely to the explicitly defined numeric conversions (`ms_to_timeline_frame` and audio sample positions).
- Bounds: the containing frame must **overlap** the trim range - `span.start < source_out && span.end > source_in` - else `Err(OutOfRange)`. A returned `span.start` may be below `source_in` when the trim starts mid-frame; that is the correct containing frame, not an error.

**VFR intervals:** frame `i` covers `[pts[i], pts[i+1])`. The **final frame** covers `[pts[n−1], min(pts[n−1] + d_last, source_out))`, where `d_last` is the previous inter-PTS delta if available, else `default_duration`. A query at or beyond that end is out of range - the final frame is never unbounded.

**Audio:** a separate sample-grid operation: `last = out_sample − 1`; forward `in_sample + round(elapsed_samples)`; reverse `last − round(elapsed_samples)`; ties to even.

**Golden cases to encode** (primary cases use exact `FrameIndex` values; timeline rate `24/1` → `Δt = 1000/24 ms` unless stated):

| Source map | Timeline `FrameIndex` | Playback rate | Dir | Expected source result |
|---|---|---|---|---|
| 24 fps CFR | 0 | 1× | fwd | `frame_at(in)` start |
| 24 fps CFR | 1 | 1× | fwd | `in + Δs` |
| 24 fps CFR, `in = 10 ms` | 0 | 1× | fwd | frame 0 start (0) - **grid stays at media origin**; 0 < `in` is allowed because the frame overlaps the trim |
| 24 fps CFR | 0 | 1× | rev | last frame start before `out` |
| 24 fps CFR | 1 | 2× | fwd | `in + 2Δs` (offset doubled, Δs unchanged) |
| 24 fps CFR | 1 | 2× | rev | `last − 2Δs` |
| 23.976 CFR | 10⁹ | 1× | both | exact rational values, no drift |
| VFR PTS [0, 30, 70, 110] ms, timeline 20/1 | 1 (= 50 ms) | 1× | fwd | 30 |
| VFR PTS [0, 30, 70, 110] ms, timeline 20/1 | 0 | 1× | rev | 70 |
| Any | frame at/after `out` | any | fwd | `Err(OutOfRange)` |

**Conversion tests are a separate operation:** `ms_to_timeline_frame(display_ms: f64, rate: PositiveRational) -> Result<FrameIndex, TimeMapError>` is tested independently - rounding, tie rule, the wire error bound and negative rejection. These are not source-frame lookup tests.

**Audio is a separate operation, not a `SourceFrameMap`:** `audio_source_at` tests at 48 kHz - forward elapsed 20.8333 ms → sample 1000; reverse → `out_sample − 1`; ties to even.

```rust
pub fn source_at(
    timeline_frame: FrameIndex,        // exact sampling position - no arbitrary f64 display input
    timeline_rate: PositiveRational,   // Δt = 1000 * den / num ms
    clip_start_frame: FrameIndex,
    source_in: SourceMs,
    source_out_exclusive: SourceMs,
    playback_rate: PositiveRational,
    reverse: bool,
    map: &SourceFrameMap,
    preroll: PrerollPolicy,
) -> Result<SourceMs, TimeMapError> {
    let elapsed_frames = match timeline_frame.0.checked_sub(clip_start_frame.0) {
        Some(d) => d,
        None => match preroll {
            PrerollPolicy::Clamp => 0,
            PrerollPolicy::Reject => return Err(TimeMapError::BeforeClipStart),
        },
    };
    // Exact display time derived from the timeline frame index.
    let elapsed = RationalTime::from_frames(elapsed_frames, timeline_rate);
    let offset = elapsed.mul_ratio(playback_rate.numerator(), playback_rate.denominator())?;
    let continuous = if reverse {
        let last = map
            .last_frame_before(source_out_exclusive.0)
            .ok_or(TimeMapError::EmptyRange)?;
        SourceMs(last.start.0).checked_sub(offset)?
    } else {
        source_in.checked_add(offset)?
    };
    let span = map.frame_at(continuous.0).ok_or(TimeMapError::NoFrame)?;
    // Normative OVERLAP predicate: a trim starting between frames still owns its containing frame.
    if span.start.0 >= source_out_exclusive.0 || span.end.0 <= source_in.0 {
        return Err(TimeMapError::OutOfRange);
    }
    Ok(SourceMs(span.start.0))
}
```

Sketch: exact types (`PositiveRational`, `PrerollPolicy`) follow the existing `temporal.rs` conventions at edit time.

**One authoritative mapping.** TS consumes Rust-calculated mappings, or implements the same explicitly specified semantics with cross-language golden tests. The three existing mappings are removed.

**Acceptance:** forward and reverse at 0.5×, 1×, 1.5×, 2×, fractional rates, boundaries, negative positions where permitted, and source-range limits.

**B2. Complete C1 disposition.** D-07 is one consumer; C1 also requires:

- one authoritative internal representation (rational ticks);
- explicit frame / millisecond / sample conversions;
- rational frame rates including fractional;
- defined rounding and tie-breaking;
- overflow and out-of-range handling;
- explicit uncertainty where a conversion cannot be exact (`wire_time.rs` `FrameResult`, already implemented with 6 tests);
- golden tests shared by Rust and TypeScript.

No second time abstraction is introduced for D-07; it uses the existing `temporal.rs`/`time.rs`.

**B3. Regression qualification of the landed F1-F8 fixes:** separate commands (cargo accepts one filter):
`cargo test -p octavius-core` (full crate), or `cargo test -p octavius-core trim` / `ripple` / `history` one at a time. The workspace package name is confirmed before running.

### W-C - Rendering and capability correctness

**C1. Capability schema (revised - no premature fields):**

```rust
pub struct Capability {
    pub kind: CapabilityKind,          // Effect, Transition, Mask, Codec, RenderOp...
    pub aliases: &'static [&'static str],
    pub supported_backends: BackendSet, // both CPU and GPU possible
    pub supported_profiles: ProfileSet,
    pub alpha_requirement: AlphaRequirement,
    pub supports_masks: bool,
    pub supports_keyframes: bool,
    pub preview: ExecutionSupport,
    pub export: ExecutionSupport,
    pub fallback: FallbackPolicy,
    pub cache_policy: CachePolicy,
}
```

Scope (which capability kinds the table covers) and every field must be derived from the actual executor contracts, not from what sounds useful.

**C2. Non-circular executor verification.**

The executor registration must be independent of the generator's output. Verification is bidirectional and behavioural:

1. Every declared executable capability has a real registered implementation.
2. Every registered implementation has a declaration.
3. Backend, preview/export support, fallback and required inputs match actual behaviour (an implementation unusable in preview is not preview-supported).

```rust
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct ExecutorEntry {
    pub kind: CapabilityKind,
    pub backend: Backend,
    pub context: ExecutionContext, // Preview | Export
    pub profile: Profile,
    pub required_inputs: InputMask,
}

// Probe of the REAL executor registration - never built from the generated table.
fn probe_executor(backend: Backend) -> BTreeSet<ExecutorEntry>;

#[test]
fn capability_table_matches_executor_registration() {
    for backend in [Backend::Cpu, Backend::Gpu] {
        assert_eq!(probe_executor(backend), declared_entries(backend), "{backend:?}");
    }
}
```

The comparison is at tuple granularity - kind, backend, preview/export context, profile and required inputs - not capability-kind sets. A registered effect that supports GPU execution but not GPU preview therefore fails.

**Behavioural tests** (not just membership):
- Every declared `preview: Supported` operation runs a preview fixture successfully; every `preview: Unsupported` returns the explicit unsupported error - never a blank frame.
- Every declared fallback is exercised: with the primary backend unavailable, the CPU path must actually produce the oracle result.
- Every declared profile renders under that profile.
- **Overstatement meta-test:** mutate a copy of the table (mark an unsupported operation preview-supported, or add a non-existent entry) and assert the verification **fails** - proving the gate can detect a declaration that overstates the executor.

The `registered_kinds()` probe is itself part of the implementation and must be shown to fail when an executor implementation is removed.

**C3. FP16 acceptance - measured, not prescribed.**

The fixed 2-ULP/1-ULP/1e-5 numbers are **not approved yet**. The contract defines the machinery now and the limits are measured on representative GPU/FP16 fixtures before encoding:

- Domains: RGB finite scene-linear (including negatives and values > 1 where the renderer permits); alpha [0, 1].
- Hard failures: NaN, Inf, out-of-domain.
- ULP distance computed from actual FP16 representable bit patterns with monotonic ordering across ±0.
- Per output domain: absolute error floor near zero, relative/ULP term, alpha endpoint exactness.
- Colour-space conversion, subnormals, ±0, overflow neighbourhood covered by fixtures.

Procedure: run CPU, GPU/RGBA8 and GPU/FP16 on the oracle fixtures, record the distributions, derive the tolerance per domain with justification, then encode it in a test. **Do not alter production FP16 execution merely to make a comparison pass.**

**C4. Independent render oracle** (`ner-testkit`): analytically derived fixtures; must not import the renderer's compositing helpers. Includes the group fixture (overlapping children + parent opacity/transform/mask) and the hidden/muted fixture.

### W-D - Preview, export and application lifecycle

**D1. Graceful shutdown before final exit.**

Initiate shutdown at `RunEvent::ExitRequested`, prevent the first exit, complete cleanup, then request final exit:

```rust
RunEvent::ExitRequested { api, .. } => {
    if !shutdown_complete.load(Ordering::Acquire) {
        api.prevent_exit();
        if begin_shutdown_once() {
            let handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                let result = shutdown_services(&handle).await;
                record_shutdown_result(&result);
                shutdown_complete.store(true, Ordering::Release);
                handle.exit(if result.is_ok() { 0 } else { 1 });
            });
        }
    }
}
```

The exact callback and ownership must be checked against the current setup. `RunEvent::Exit` remains the last-resort marker/GPU handling.

**D2. Ownership established.** `ExportQueue` **is** Tauri-managed state: `AppState.export: Mutex<ExportQueue>` (`state/core.rs:117`, initialised `:482`). The shutdown path reaches it through `try_state::<AppState>()`, not by assuming a separate managed instance.

**D3. Worker ownership.** `PreviewRenderService` currently has no owned `JoinHandle` fields (verified by search), and the export path stores none either (the only spawns are a watchdog thread `export.rs:1127` and a tokio task `:1236`). Calling `holder.shutdown()` only sets `stop`/wakes the gate - it cannot prove workers stopped. **Cancellation tokens do not join tasks.** Required supervisor (shared by preview and export):

```rust
pub enum WorkerHandle {
    Thread(std::thread::JoinHandle<()>),
    Task(tokio::task::JoinHandle<()>),
}

pub struct WorkerSupervisor {
    stop: CancellationToken,
    handles: Mutex<Vec<(WorkerId, &'static str, WorkerHandle)>>,
    children: tokio_util::task::TaskTracker, // nested/child tasks
    next_id: AtomicU64,
}

impl WorkerSupervisor {
    pub fn spawn_thread(&self, label: &'static str, f: impl FnOnce(CancellationToken) + Send + 'static)
        -> Result<WorkerId, SupervisorError>;
    pub fn spawn_task(&self, label: &'static str, fut: impl Future<Output = ()> + Send + 'static)
        -> Result<WorkerId, SupervisorError>;

    /// Async context: signal, drain handles without holding the lock across await,
    /// join ordinary threads via spawn_blocking, await tasks with the same deadline.
    pub async fn shutdown_async(&self, timeout: Duration) -> Result<(), ShutdownTimeout>;

    /// Sync context (exit handler): signal, then block_on(shutdown_async) on a runtime handle.
    pub fn shutdown_blocking(&self, timeout: Duration) -> Result<(), ShutdownTimeout>;
}
```

**Admission lifecycle (atomic, lock-serialized):** states `Running → Stopping → Stopped`. Registration - `spawn_thread`, `spawn_task` and every child task - acquires the registry mutex, checks the state, and pushes the handle before releasing. The transition to `Stopping` is performed **while holding that same mutex**, never by a compare-exchange before the lock: `shutdown_async` locks, sets `Stopping`, drains the handles, unlocks, then joins. Therefore no registration can complete after admission closes, and every registration that completed is in the drained set. `TaskTracker::spawn` must not be called directly - a `spawn_child` wrapper performs the same admission-checked registration. `Stopped` is set only when admission is closed, every registered handle has terminated and the tracker is empty. A timeout leaves the state at `Stopping`, survivors retained. Concurrency test: N threads call spawn while shutdown starts; every spawn either registered before `Stopping` (and was awaited) or returned `AdmissionClosed` - never both unregistered and unawaited.

Deadline enforcement and ownership: one absolute `Instant` deadline is shared by every join; remaining time is recomputed per handle. Ordinary threads cannot be timed out by `join()`, so the supervisor polls `JoinHandle::is_finished()` with a short backoff until the deadline (std 1.61+), and Tokio tasks are awaited under `tokio::time::timeout_at`. Handles are taken out of the mutex before awaiting (never hold a lock across `.await`), and **unfinished handles are put back into the registry with their `WorkerId` and label - never dropped or detached**. `Err(ShutdownTimeout { survivors })` names them; a later shutdown attempt retries the survivors. The only way to discard one is an explicit `abandon(worker_id)` that records the leaked worker in diagnostics.

Child tasks: every child task goes through the admission-checked `spawn_child` wrapper (which may internally use `TaskTracker::spawn`) and inherits the same `CancellationToken`. No supervised component may call `TaskTracker::spawn` or `tokio::spawn` directly - merely storing a tracker does not register arbitrary child tasks. Success requires every registered handle finished **and** the tracker empty.

`shutdown_blocking`: it must not block a Tokio runtime thread that cleanup needs. It first calls `Handle::try_current()`; if it is on a runtime thread it returns `Err(WouldBlockRuntime)` instead of blocking (the caller must await `shutdown_async`). The exit handler runs on the Tauri main event loop, which is asserted at runtime before blocking. Tests cover the 2×2 matrix: cooperative and non-cooperative workers, each as thread and task - non-cooperative yields `Err(Timeout)` and the survivor remains registered and joinable on the next attempt; cooperative yields `Ok(())`.

**D4. Shutdown sequence:**
1. Refuse new editing/background jobs.
2. Signal application shutdown (`ShutdownCoordinator::request_shutdown`).
3. Stop new preview-render requests.
4. Cancel active exports (`cancel_tokens`).
5. Wait for export workers or the bounded timeout.
6. Stop preview workers and join where supported.
7. Flush and close the recovery session.
8. Release remaining resources.
9. Permit final exit.

A timeout produces a visible failure and diagnostics - never a reported successful shutdown.

**Acceptance:** repeated start/stop; exit during export; export cancellation; timeout behaviour proving no false success while workers remain active.

**D5. Frame admission reconciliation (PREV-N1).** Verified in `preview_loop/delivery.rs:10-38,355-363`:

- `DELIVERY_INFLIGHT_GATE_BYTES` (4 MiB) is the **aggregate in-flight budget** for the frame stream - not a per-frame cap.
- `DELIVERY_ABSOLUTE_FRAME_BUDGET` (64 MiB) is the largest single frame the gate will ever admit.
- `OversizedAdmissionGate::admit`: when nothing is in flight, one frame up to the absolute budget is admitted and, if it exceeds the in-flight budget, marked oversized; while it is in flight nothing else is admitted; the marker clears only when in-flight bytes return to zero.

The correction is implemented and wired. It is **not marked landed as verified** until these tests run: 1080p frame admitted when idle · second oversized frame rejected until release · frame above the absolute budget rejected · normal frames still bounded by 4 MiB aggregate.

### W-E - Project persistence and media lifecycle

**E1. Recovery independent of VCS.**

The session is created at project open/create in the normal path, not in a VCS command. Lifecycle:

```
project open/create → session created → mutations recorded
   save success   → mark_clean(persisted_revision)
   project close  → flush + shutdown
   project switch → close old session, create new one
   app shutdown   → flush + shutdown
   crash          → scan at next start
```

`mark_clean(persisted_revision)` takes the revision captured **in the save snapshot**, never the current revision - otherwise an edit made during the save (rev 11 while rev 10 is written) is wrongly marked clean.

Distinct operations: successful save · project close · project switch · application shutdown · unexpected termination + recovery scan. They are not interchangeable.

**E2. Media: logical removal vs physical reclamation.**

Three concepts first: `MediaBlob` (immutable bytes by content hash), `MediaAsset` (logical identity, metadata, provenance), `MediaReference` (project/editing-object reference).

```rust
pub fn remove_media_reference(
    project: &mut Project,
    reference_id: &MediaReferenceId,
) -> Result<(), MediaError> {
    // Remove the project reference only. Physical bytes are never deleted here.
    // References required by undo/recovery semantics are preserved.
    Ok(())
}

pub fn collect_garbage(
    registry: &AssetRegistry,
    reference_index: &GlobalReferenceIndex,
) -> Result<GcReport, GcError> {
    // 1. Identify blobs with no live references.
    // 2. Exclude blobs with active read/write leases.
    // 3. Recheck immediately before deletion.
    // 4. Delete only after the reference state is stable.
    todo!()
}
```

`GlobalReferenceIndex` and `AssetLease` are **required design contracts, not existing types**. Before implementing GC, establish: whether media references cross projects, whether undo history retains assets, whether a background decoder can still read a blob. Acceptance: removing media from a project must not invalidate another project, an undoable operation, an active decoder or a recoverable project.

**Atomic reference/lease protocol (required before any physical deletion):**

Blob lifecycle state: `Live → Reclaiming → Gone`, changed only under the registry lock.

1. **Lease acquisition** (every reader: decoder, thumbnailer, export, preview): under the lock, require state `Live`; if `Reclaiming`, wait or return a retryable error; increment the lease count and record the blob generation. The returned `AssetLease` decrements on drop (RAII).
2. **Reference creation**: under the same lock; if the blob is `Reclaiming`, **reject with a retryable error and wait**. A new generation may be established only after the old one is `Gone` (deletion complete) or after the old bytes were atomically moved to a generation-specific quarantine path. Re-registering while the old generation's physical deletion is running is **prohibited** - a new reference must never reuse a physical path that is still being deleted.
3. **GC**: lock → candidates are blobs with zero references and zero leases → transition each to `Reclaiming` (acquirers now see it) → unlock → delete bytes → lock → remove the record → unlock.
4. Race proof: a lease cannot be created for a `Reclaiming` blob (checked under the lock), and deletion cannot start while a lease exists (transition requires zero leases). A re-import after reclaim creates a **new generation**, so stale leases can never resurrect the deleted bytes.
5. **Acceptance test:** concurrent readers (lease acquisition + read), GC (K cycles) and **new reference/import creation** run simultaneously; no reader ever observes deleted bytes, no import ever attaches to a path that is being deleted, and the final state has no leaked leases or records. Also exercise the quarantine variant: after the atomic rename, a new generation may proceed while the quarantined bytes are deleted separately.
6. **Crash recovery (durable reclamation record).**
   - **Durable ordering:** a reference is persisted (project save / journal fsync) before it is visible to GC, and GC reads reference state from that same durable index under the registry lock. A persisted reference is therefore either present before the reclaim marker (GC skips the blob) or is created after `Reclaiming` (rejected/waits). No window exists in which a persisted reference is invisible to GC while deletion proceeds.
   - **Marker:** written and fsynced before any byte is deleted or moved - generation, live path, state (`Deleting` | `Quarantined`), quarantine path, **expected content hash**, timestamp.
   - **Startup reconciliation** (all transitions under the registry lock; the content hash is verified before any restore):

| Condition | Required action |
|---|---|
| Quarantine exists, no references | Finish deletion; then `Gone` |
| Quarantine exists, references exist, hash valid | Atomically rename back to the live path; then `Live` |
| Quarantine exists, references exist, hash invalid | `RepairRequired`; keep the marker; never serve |
| Live path exists, references exist, hash valid | Remove the marker; `Live` |
| Live path exists, references exist, hash invalid | `RepairRequired`; keep the marker; never serve |
| Live path exists, no references | Retry deletion/quarantine |
| Neither live nor quarantine exists, references exist | `RepairRequired` |
| Neither exists, no references | `Gone`; remove the marker |

   - **Durable marker removal:** the marker is removed (and fsynced) only after the corresponding filesystem operation is durably complete - directory fsync after rename or unlink. A crash can therefore never leave a blob untracked or misclassified: the marker outlives every incomplete operation.
   - **Concurrency:** the same registry lock protects reference creation and recovery transitions; a reference created during recovery forces the restore-or-`RepairRequired` branch, never `Gone`.
   - A `RepairRequired` blob is never served. It leaves that state only by verified repair (re-import of identical content - hash match → `Live`) or by removing its references.
   - An unresolved `Reclaiming` record is **never** `Gone`, and no new generation may reuse the path while the marker exists. Failed deletions keep the marker and retry with a diagnostic after repeated failure.
   - **Acceptance:** simulated crash with marker + intact file → `Live`; marker + corrupted file → `RepairRequired`, never served; marker only → `Gone`; interrupted quarantine → recovered; re-import of identical content → `Live`.

**E3. D-22 units:** verify both input units first, then convert with a typed ms newtype.

**E4. Mirror merge:** the TS mirror merges full records, never replaces probe/provenance/sourceReview with a partial record.

**E5. VCS configuration:** one switch source. Do not enable the feature; the product decision is user-controlled versioning.

**E6. VCS-N2:** revalidate before scheduling (see §7 B).

### W-F - Audio continuity

**F1. First identify the five playback failures** (exact test names, assertions, expected/actual) and reproduce with `--test-threads=1`. No audio implementation changes before that.

**F2. Shared processing contract:**

```rust
pub struct AudioRenderState {
    pub effect_state: EffectRackState,
    pub resampler_state: ResamplerState,
    pub automation_state: AutomationState,
    pub sample_cursor: SamplePosition,
}

pub trait AudioProcessor {
    fn process_block(
        &mut self,
        input: AudioBlock,
        output: &mut AudioBlock,
        context: &AudioProcessContext,
    ) -> Result<(), AudioError>;
    fn reset(&mut self, reason: AudioResetReason);
}
```

A proposed shape - reuse the existing DSP abstractions where possible (`ner-audio`, `audio_session.rs`).

**F3. Contract:**
1. Continuous playback preserves effect and resampler state across block boundaries.
2. Seeking resets or reconstructs state at a defined point.
3. Looping has explicit reset semantics.
4. Preview and export share DSP parameter interpretation.
5. Device channel layout is explicit, never inferred from a count.
6. Real-time callbacks do not allocate, block or prepare expensively.
7. Offline export may process larger blocks without changing the sound.

**F4. Candidate locations to verify `[package]`:** `audio_session.rs:1921-2270` (prep), `:4184-4310` / `:5289-5315` (window rack), `audio/src/lib.rs:807-826` (limiter), `:2560-2626` (resampler), `rack/automation_helpers.rs:164-191` (volume units).

**F5. Tests:** adjacent-block equivalence; seek state; compressor automation position; crossfade envelope; mono/stereo/multichannel mapping; preview-vs-export equivalence; resampler flush and delay compensation.

### W-G - Qualification and release evidence

Prerequisite: the **actual December 22 failing output** - test names, assertions, expected/actual and logs for all 19 failures. Category labels are not enough. The GPU timing failures are a separate qualification question, not ordinary functional failures.

The counts are: **5 TypeScript bridge/workflow · 5 playback audio · 8 Tauri shell · 1 evaluation text-shadow**, plus 2 GPU cold-start timing failures. (An earlier revision of this plan misstated these labels - corrected.)

Per failure: reproduce → first divergence → root cause → classification (product defect / stale test / fixture / contract / environment) → minimal correction → targeted regression → suite re-run.

Then: independent testing of every Inventory-2 fix; the cross-subsystem regression matrix; clean-machine installation qualification; and the final acceptance report.

---

## 6. Ownership (corrected - no overlaps)

| Agent | Owns |
|---|---|
| A | Receipt, bridge, id reconciliation (`dispatch_fenced.rs` receipt types with B's review, `native-content-driver.ts`, parity script) |
| B | Timeline semantics and time mapping (`octavius-core`, `dispatch.rs`, **`engine-core/reducer.ts`**) |
| C | Rendering and capability (`rust/export/{render-graph,evaluation,gpu,preflight,protocol}`, testkit, capabilities) |
| D | Preview and lifecycle (`app.rs`, `process_lifecycle.rs`, `preview_loop`, `preview_render`, `commands/export.rs`) |
| E | Persistence and media (`octavius-{format,media,vcs}`, `media_ops`, `persistence_ops`, `upload-store.ts`, `native-vcs-client.ts`, `state/core.rs`) |
| F | Audio (`audio_session.rs`, `rust/export/crates/audio`) |
| G | Qualification reproduction and integration reporting - **does not edit subsystem tests** |
| Orchestrator | File ownership, contract versions, integration ledger, cross-checks |

`engine-core/reducer.ts` has one owner (B). Agent A submits a narrowly defined change proposal for the reconciliation hook instead of editing it. Each subsystem owner owns its own regression tests.

---

## 7. Sequence corrections

- **A. Test commands:** cargo accepts one filter. Use `cargo test -p octavius-core` (full crate) or one of `trim` / `ripple` / `history` per run. Confirm the package name against the workspace.
- **B. VCS-N2 before scheduling:** require exact test names, hash inputs, the canonicalization function used by each representation, the 47/47 output, and a test proving an intentionally different semantic project hashes differently. If those pass, close O-11 without rewriting canonicalization.
- **C. O-13:** `IMPLEMENTED_UNVERIFIED` - not an active defect until investigation finds one.
- **D. C1:** complete the whole time contract (W-B2), not just D-07.
- **E. Clean-machine qualification:** specify where it runs, who owns the environment, and what happens if no suitable machine is available. A failed environment setup is never a pass; an unavailable hypervisor does not block source-level fixes.

---

## 8. Snapshot protection (G0)

1. Every concurrent owner declares which working-tree changes are theirs.
2. The integration owner obtains an agreed snapshot and records HEAD plus hashes of all files in scope.
3. File ownership is exclusive for the duration.
4. Any unexpected hash change invalidates the affected workstream's baseline and stops it.
5. Nobody silently overwrites another owner's changes. No commits during the programme.

---

## 9. Implementation order (internal checkpoints)

| Checkpoint | Contents | Exit condition |
|---|---|---|
| G0 Snapshot | Ownership declarations, hashes, exclusive lock | Snapshot record |
| G1 Bridge contract | W-A1 design approved + W-A3 classification | Contract documented; then implement with tests |
| G2 Time/timeline | W-B1, W-B2 | Cross-language golden matrix |
| G3 Rendering/capability | W-C1..C4 | Executor probe + oracle fixtures + measured FP16 policy |
| G4 Lifecycle | W-D1..D4 | Repeated start/stop; exit during export; visible timeout |
| G5 Persistence/media | W-E1..E6 | Reopen; three representations; safe GC |
| G6 Audio | W-F1..F5 | Five failures identified; continuity tests |
| G7 Qualification | W-G | 19 failures with individual dispositions; full suites; scenarios A-F |

Parallel execution: G1/G2/G4/G6 touch disjoint files and may run together after G0. G3 shares the snapshot boundary with G2 - coordinate through the orchestrator. G5 depends on G1 and G4.

---

## 10. Regression and qualification matrix

| Area | Targeted | Subsystem | Cross-pipeline | Qualification |
|---|---|---|---|---|
| Time | golden conversions | core | TS↔Rust goldens | 8 rates, boundaries, negative |
| Timeline | each defect test | core + app | parity replay | full editor suite |
| Render | oracle per clip type | graph/evaluation | CPU↔GPU↔oracle | export pixel test |
| Capability | round-trip | preflight/executors | declared↔registered | CI regeneration check |
| Delivery | sequence + negative fixtures | runtime | preview↔export spec | real export per container |
| Media/persistence | reopen, GC, envelope | format/media/vcs | save↔VCS↔memory | crash recovery E2E |
| Audio | continuity, devices | playback/audio | preview↔export | prep budget |
| Lifecycle | start/stop, timeout | shell | export during exit | no orphan processes |
| Frontend | null envelope, id reconcile | bridge | TS suite | full TS suite |
| Whole app | - | - | scenarios A-F | clean-machine install |

---

## 11. Acceptance requirements

| Requirement | Expected result |
|---|---|
| F9 | Correct correlation between optimistic and authoritative ids, including split |
| D-07 | Correct forward/reverse source mapping with rational time semantics |
| Lifecycle | Shutdown initiated before final exit; workers actually owned and joined |
| Recovery | Independent of VCS and revision-safe |
| Media | Safe separation of references, assets and physical blobs |
| Capability | Independently verified against real executors |
| FP16 | Evidence-based comparison policy, not arbitrary tolerances |
| Audio | Complete block-continuity and preview/export contract |
| Inventory | Defects separated from unverified items and product decisions |
| Ownership | No overlapping file ownership |
| Qualification | Exact identities and assertions for the outstanding failures |
| Snapshot | Stable source baseline and exclusive write ownership |
| Acceptance | Every outstanding item has a proven disposition |

A quarantined test is **not** an automatic release pass: an exception needs an explicit reason, owner, impact and approval.

---

## 12. One-shot operation

```
APPROVED PLAN → G0 snapshot + exclusive ownership
   → parallel: Bridge · Timeline · Rendering · Lifecycle · Persistence · Audio
   → integrated implementation → consolidated qualification → final acceptance
```

All changes remain uncommitted and unstaged unless explicitly authorised.

## 13. Rollback

Each checkpoint is revertible by file. The id-mapping receipt uses `#[serde(default)]` and an optional TS field so old and new shells interoperate. Generated capability files land together so a revert is one change.

## 14. Still unverified

- Exact identities of the 5 playback audio, save-copy, text-shadow and some shell failures (the Dec 22 report is not in the permitted documentation set).
- VCS-N2 current state.
- Capability implementation state.
- Runtime behaviour of every source-level finding (no application run in this pass).
- FP16 tolerances (must be measured).
- D-22: the unit of `MediaAsset.duration` from every producer (suspected mismatch only).
- PREV-N1: the admission tests have not been executed; the correction is source-verified only.
- Worker handle ownership: the supervisor is a design, not an implementation.
- Media lease protocol: a design contract, not an implementation.
