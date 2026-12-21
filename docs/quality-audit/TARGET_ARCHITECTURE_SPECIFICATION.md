# Octavius Studio — Target Architecture & Engineering Implementation Specification

> **Living record.** This document is the tracked specification for the professional-readiness
> programme. It is delivered in volumes, one subsystem at a time, and is append-only: a delivered
> volume is not silently rewritten; corrections go in the change log.
>
> **Snapshot:** repository at `e0e39ab8d` (`production-readiness`), 2026-12-21.
> **Status:** DESIGN STAGE. Nothing in this document authorises implementation by itself.
> **Rule of construction:** target interfaces derive from source read in this campaign. Items
> marked **[TARGET]** are design proposals, not existing or compiled code.
> **Decision integrity:** no `PROPOSED` entry in `ENGINEERING_DECISION_REGISTER.md` is promoted by
> this document. AD-01…AD-16 stand unchanged.

---

## 1. Progress tracker

| Volume | Domain | Status | Delivered | Notes |
|---|---|---|---|---|
| 0 | Foundation (laws, evidence rules, template) | **Delivered** | 2026-12-21 | Applies to all volumes |
| A | Timeline engine | **Delivered (Revision 3.7)** | 2026-12-21 | Correctness core; Rev 1 in §4, corrections in §4.14–§4.18; 3.2 retained but not approved; Gate 1 not passed |
| B | Media management & asset intelligence | **Pending** | — | Library identity, metadata, relink, proxies, lifecycle |
| D | Native application & command infrastructure | **Pending** | — | Lifecycle, shutdown, cancellation, IPC contracts |
| C | Interchange | **Pending** | — | Import/export, XMEML/OTIO, round-trip fidelity |
| E | Packaging & security | **Pending** | — | One release pipeline, CSP, trust boundary, installer |
| F | CI & release verification | **Pending** | — | Windows gates, engine/shell verification, release artifacts |

Dependency note: A and B define contracts that C consumes. E and F define the release definition.
D's lifecycle contracts are independent of B/C.

---

## 2. Change log

| Date | Change | By |
|---|---|---|
| 2026-12-21 | Document created. Volume 0 and Volume A recorded. Benchmark programme and decision register filed as appendices. | SubQ Savant 1.4 (opencode) |
| 2026-12-21 | Revision 3 of Volume A: source investigation of U-A1…U-A10; corrections C1–C14; corrected temporal, source-mapping, transaction, projection, keyframe, transition/linked, mutation and history contracts. Gate 1 stays closed (open register O-1…O-8). | SubQ Savant 1.4 (opencode) |
| 2026-12-21 | Revision 3.1: targeted correction pass after technical review. Transaction/history contracts (atomic snapshot planning, validated builder, history lineage for multi-undo, transaction receipts, ack vs event separation, batch lifecycle); one typed playback representation; written T1–T8 / L1–L5 and operation matrix; keyframe shape/colour/legacy/handle/duplicate/tolerance policies; command field policy and full history reconciliation; audio interface boundary. Status corrected to "source investigation substantially complete; architecture contracts partially corrected; implementation readiness not established". Gate 1 remains closed (O-1…O-13). | SubQ Savant 1.4 (opencode) |
| 2026-12-21 | Revision 3.2: second targeted correction pass. Snapshot fabrication closed (Store-only private constructor, builder receives the snapshot, plan/snapshot/commit fence invariant); operation-class model tying revision to content rather than undoability, with production (not debug-only) lineage enforcement; receipt identity defined without cross-language byte hashing and with explicit Unknown semantics; end-to-end staged batch overlay flow; grounded speed-semantics matrix separating legacy/canonical/migration (O-14/O-15); `SourcePosition` unit contract with a `SourceMs` decoder boundary; keyframe time-domain distinction and true ULP equality; grounded T3a/T3b, T4, L5, slip and unmerge corrections; colour representation only, interpolation owned by the colour pipeline. Gate 1 remains closed. | SubQ Savant 1.4 (opencode) |
| 2026-12-21 | Revision 3.3 correction notes after the 3.2 review: history barrier and undo-safety policy for non-undoable content; grounded transient-UI classification from the VCS strip list; snapshot atomicity tied to the real `Mutex<Store>` borrow model; receipt restart/epoch lifecycle; batch overlay feasibility reassessed with an incremental inverse-journal plan; merge/slip invariant corrections; `SourceMs` rounding contract. Revision 3.2 remains in this record but is not approved. Gate 1 remains closed (O-1…O-19). | SubQ Savant 1.4 (opencode) |
| 2026-12-21 | Revisions 3.4–3.7 recorded: batch isolation (Option B: committed read state + working state), complete `Project.ui` matrix with undo masking, server-issued transition approvals, bounded `SourceTick` conversion, rollback/lifecycle separation, RAII poison semantics, infallible approval finalization. The design-revision cycle is closed; Gate 1 is not passed. | SubQ Savant 1.4 (opencode) |

---

## 3. Volume 0 — Foundation

### 3.1 Purpose and authority

This document specifies the architecture a subsystem **must** have before implementation is
authorised. It is not an audit, a roadmap or a proposal register. It does not move any entry in
`ENGINEERING_DECISION_REGISTER.md`; `PROPOSED` entries remain proposals.

An implementation agent may decide *local* matters: function decomposition, naming inside a
private module, test organisation. It may not decide:

- which component owns canonical state;
- which time domain is authoritative;
- whether a second implementation of a reducer/registry/library may exist;
- how cancellation, shutdown or errors propagate;
- whether a capability is reachable from the product;
- the acceptance criteria.

Those are fixed here.

### 3.2 Evidence base and status vocabulary

| Status | Meaning in this document |
|---|---|
| **Grounded** | Directly read from source in this campaign (`file:line` cited in the audit). |
| **Target** | A required future architecture, specified here, not yet implemented. |
| **Static inference** | Conclusion from source shapes that needs runtime confirmation. |
| **Unmeasured** | No number exists yet; acceptance must produce it. |
| **Delegated** | Owned by another workstream (persistence, rendering, performance, UI, captions, VCS). This document states the interface only. |

### 3.3 Global architecture laws

These apply to every domain. A design that violates one is rejected regardless of local merit.

| Law | Statement |
|---|---|
| G1 | **One canonical owner per mutable domain.** A second implementation is allowed only as a *projection*, and must be proven equal by an executing gate, not by name matching. |
| G2 | **Exact time in the canonical domain.** Floating point is a wire format only; it is converted once at the boundary. |
| G3 | **Commands are data; planners are pure; one apply function mutates.** A command handler may not mutate the project directly. |
| G4 | **Candidate → validate → publish** for every risky mutation. No partial publish. |
| G5 | **No capability without a producer, a consumer and a test.** Unreachable variants are classified `internal` or removed. |
| G6 | **A gate that cannot fail is not a gate.** Missing fixtures, skipped tests and unread env vars are failures, not warnings. |
| G7 | **Determinism.** Canonical serialization; no HashMap iteration order may influence persisted bytes, history equality or merges. |
| G8 | **Fail closed.** No silent repair, no placeholder success, no default-on-invalid. |
| G9 | **No blocking work on the main thread.** Bounded queues, bounded joins, cooperative cancellation. |
| G10 | **Windows is the shipped platform.** A verification claim that cannot run on Windows is not a release claim. |
| G11 | **Remove a layer before optimising it.** Keep a subsystem only when it is load-bearing; if a replacement is proven, delete the old one rather than maintaining both. |
| G12 | **Preserve accepted decisions.** AD-01…AD-16 stand. Adopted third-party work (FilmCraft-derived, RNNoise, cpal fork) is not removed without provenance, usage and human approval (AD-05). |

### 3.4 The per-problem record template

Every significant problem in every volume is recorded with these ten fields:

1. **Existing implementation** 2. **Root cause** 3. **Target architecture** 4. **Data contracts** 5. **Execution flow** 6. **Reference implementation** 7. **Invariants** 8. **Failure handling** 9. **Migration** 10. **Acceptance criteria**

---

## 4. Volume A — Timeline Engine

### 4.1 Scope

Covers: canonical project-state ownership for editing, time handling, command execution and
validation, undo/redo transactions, keyframe evaluation, preview-to-native consistency, and
gesture/command lifecycle.

Does not cover: rendering precision (AD-10…AD-16), persistence format (delegated), playback
scheduling (delegated), UI interaction design (delegated), VCS internals.

### 4.2 Existing implementation map (Grounded)

| Responsibility | Current owner | Evidence |
|---|---|---|
| Canonical project state | Rust `Store` over `octavius-core::model::Project` | `octavius-app/src/dispatch.rs:25-61` |
| Command reduction | `octavius_core::reducer::reduce` | `reducer/reduce.rs:25-40` |
| Undo/redo | `octavius_core::history::History` | `history.rs:45-52,483-529` |
| Optimistic preview | TS `engine-core/reducer.ts` (2,332 lines) via `dispatch-facade.ts` | audit A §5 |
| Time primitive | `Tick(i64)` + rational `FrameRate`, perimeter only | `time.rs:10-28,116-139` |
| Canonical time fields | f64 milliseconds (`TimeRange { from, to }`) | `model.rs:136-137,179-183` |
| Keyframe model | `keyframes.rs` + JSON bags + `ner_curves` + export evaluator | audit A §7 |
| Edit gestures | `octavius-app/src/timeline_ops/*` emitting commands | audit A §6 |

The structural fact: **the exact-time machinery exists, but the canonical model is f64
milliseconds**, and **two full reducers exist, with no executing parity gate between them**.

### 4.3 Target architecture

```text
                    ┌─────────────────────────────┐
 React gesture ────►│ TS projection (no history)  │  preview only in native mode
                    └──────────────┬──────────────┘
                                   │ invoke octavius_dispatch
                                   ▼
┌──────────────────────────────────────────────────────────────────┐
│ Rust Store (sole writer)                                          │
│                                                                   │
│  command ──► CapabilityRegistry ──► Planner (pure)                │
│                                        │                          │
│                                        ▼                          │
│                                   EditPlan                         │
│                              (preconditions, mutations,           │
│                               affected slices, intent)            │
│                                        │                          │
│                          ┌─────────────┴─────────────┐            │
│                          ▼                           ▼            │
│                    validate(plan)               History::commit   │
│                          │                     (inverse from       │
│                          ▼                      mutations)         │
│                    apply(plan) ──► Project                         │
│                          │                                        │
│                          ▼                                        │
│                  ApplyOutcome { Applied | NoOp | Rejected }        │
└──────────────────────────────────────────────────────────────────┘
                                   │
                                   ▼
                     changed slices ──► octavius://project-changed

 Time rule: ms (wire) ── TimeContext::ticks ──► Tick (all math) ── TimeContext::ms ──► ms (wire)
```

**Component responsibilities**

| Component | Owns | Must not do |
|---|---|---|
| `TimeContext` | The single f64↔Tick conversion, frame snapping, rational rate derivation | Call `select_fps`, hold mutable state |
| `Planner` (per edit intent) | Pure computation of an `EditPlan` from `&Project` + `&TimeContext` + input | Mutate, touch history, read globals |
| `EditPlan` | Typed, invertible mutation list + preconditions + affected slices | Contain closures or raw JSON blobs |
| `apply` | The only project mutator for timeline edits; validates preconditions first | Partially apply, panic on user data |
| `History` | Transaction inverse entries; byte budget | Capture per-command by hand; store UI-only commands |
| `CapabilityRegistry` | Every wire command's class, producers, contract test | Be maintained by hand without a completeness test |
| TS reducer | Projection for preview/web | Claim historical authority in native mode |

**Boundaries with other owners**

- **Persistence (delegated):** the wire format stays f64 ms. `TimeContext` converts at the reducer
  edge, so no project-format migration is required. Canonical serialization for history is an
  engine-local concern; any change to saved project bytes requires the persistence owner.
- **Rendering (accepted decisions):** this spec does not touch `RenderingProfile` or render
  precision. It consumes `FrameRate` as the exact clock the renderer already uses
  (`selectors.rs:258`).
- **Playback:** preview consistency is defined by canonical project JSON equality, not by pixel
  state.
- **VCS:** the canonical-serialization requirement (G7) is stated here because history equality
  depends on it; VCS merge semantics are untouched.

### 4.4 Data contracts

All code below is **[TARGET]** design. It is written against existing names (`Project`, `Tick`,
`FrameRate`, `Store`, `History`) and is not compiled.

#### 4.4.1 TimeContext — the only float boundary

```rust
// octavius-core/src/time_context.rs
use crate::model::{Sequence, TimebaseError};
use crate::time::{FrameRate, Tick};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeContext {
    rate: FrameRate,
}

impl TimeContext {
    /// The single rational-rate derivation. Sequence rational fields win;
    /// legacy f64 fps goes through `derive_timebase_from_fps` only.
    pub fn for_sequence(seq: &Sequence) -> Result<Self, TimebaseError> { /* ... */ }

    pub fn rate(&self) -> FrameRate { self.rate }
    pub fn frame(&self) -> Tick { self.rate.frame_duration() }

    /// The only f64(ms) -> Tick conversion in the engine.
    pub fn ticks(&self, ms: f64) -> Tick { Tick::from_millis_f64(ms) }

    /// The only Tick -> f64(ms) conversion in the engine.
    pub fn ms(&self, t: Tick) -> f64 { t.to_millis_f64() }

    pub fn floor_frame(&self, t: Tick) -> Tick { self.rate.snap(t) }

    pub fn ceil_frame(&self, t: Tick) -> Tick {
        let f = self.rate.frame_at(t);
        if self.rate.tick_of(f) == t { t } else { self.rate.tick_of(f + 1) }
    }
}
```

#### 4.4.2 EditPlan and invertible mutations

```rust
// octavius-core/src/edit/mod.rs
use std::collections::BTreeSet;
use crate::model::{Clip, Project, TimeRange, Transition};
use crate::time::Tick;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditIntent { Insert, Overwrite, Trim, Roll, Slip, Slide, Split, Move, RippleDelete }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    NoSuchClip(String),
    NoSuchTrack(String),
    LockedTrack(String),
    OutOfSourceBounds { clip: String, requested: TimeRange, available: TimeRange },
    InvalidTimebase(String),
    TemporalOverflow,
    PlanRejected(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Precondition {
    ClipExists(String),
    TrackUnlocked(String),
    SourceHasRoom { clip: String, needed: TimeRange },
}

#[derive(Debug, Clone)]
pub enum Mutation {
    SetClipDisplay { clip: String, before: TimeRange, after: TimeRange },
    SetClipTrim    { clip: String, before: TimeRange, after: TimeRange },
    SetClipDetails { clip: String, before: serde_json::Value, after: serde_json::Value },
    SetTrackClips  { track: String, before: Vec<String>, after: Vec<String> },
    InsertClip     { clip: Clip, track_index: usize },
    RemoveClip     { clip: Clip, track_index: usize },
    SetKeyframes   { clip: String, before: Option<serde_json::Value>, after: Option<serde_json::Value> },
    SetTransitions { before: Vec<Transition>, after: Vec<Transition> },
    SetSequenceDuration { before: f64, after: f64 },
    SetSelection   { before: Vec<String>, after: Vec<String> },
}

impl Mutation {
    pub fn inverse(&self) -> Mutation { /* swap before/after; InsertClip <-> RemoveClip */ }
    pub fn is_noop(&self) -> bool { /* before == after */ }
}

#[derive(Debug, Clone)]
pub struct EditPlan {
    pub intent: EditIntent,
    pub preconditions: Vec<Precondition>,
    pub mutations: Vec<Mutation>,
    pub affected_clips: BTreeSet<String>,
    pub summary: String,
}

impl EditPlan {
    pub fn is_noop(&self) -> bool { self.mutations.iter().all(Mutation::is_noop) }
    pub fn inverse(&self) -> EditPlan { /* reverse order, each mutation inversed */ }
}

pub enum ApplyOutcome {
    Applied { changed_clips: BTreeSet<String>, slices: Vec<String> },
    NoOp,
    Rejected(EditError),
}
```

#### 4.4.3 History entry

```rust
// octavius-core/src/history.rs  (target)
pub enum HistoryEntry {
    /// Normal case: inverse of the plan's typed mutations.
    Transaction { intent: EditIntent, inverse: EditPlan, summary: String },
    /// Only for a plan that cannot be inverted, with the reason recorded.
    Snapshot { reason: SnapshotReason, canonical_json: String },
}

pub enum SnapshotReason {
    NonInvertibleCommand,
    BatchFallback,
    ExternalRestore,
}
```

Rule: `Snapshot` is an explicit exception, never the default. The existing `Snapshot(String)`
remains for legacy entries during migration.

#### 4.4.4 Command capability registry

```rust
// octavius-core/src/commands/registry.rs
pub enum CommandClass { Reachable, Internal, TestOnly, Deprecated }

pub struct CommandCapability {
    pub wire: &'static str,                 // "ROLL_CLIP"
    pub class: CommandClass,
    pub producers: &'static [&'static str], // TS/UI/gesture entries
    pub contract_test: Option<&'static str>,
}
```

Completeness test: the registry must contain exactly the set of serde-renamed variants in
`commands.rs`; any `Reachable` entry without a producer or a contract test fails the build.

#### 4.4.5 Keyframe contract

```rust
// one authority: ner_curves (already the export evaluator's dependency)
pub struct KeyframeTrack {
    pub property: String,
    pub default_value: f64,
    /// Sorted by time at all times. Insertion maintains the invariant.
    pub keyframes: Vec<Keyframe>,
}

impl KeyframeTrack {
    pub fn sample(&self, time_ms: f64) -> f64 {
        debug_assert!(self.is_sorted());
        ner_curves::sample_sorted(&self.keyframes, self.default_value, time_ms)
    }
    pub fn upsert(&mut self, kf: Keyframe) { /* binary search by frame-grid equality */ }
}
```

`ner_curves::sample_sorted` must use `partition_point` and borrow instead of clone-sorting.
Interpolation vocabulary is `ner_curves`' set; engine and TS types are generated or validated
against it.

#### 4.4.6 Type-safety newtypes (unit-mixing fix)

```rust
pub struct Ms(pub f64);            // display/trim/insertion in milliseconds
pub struct SourceSeconds(pub f64); // source_duration today is seconds
```

Conversion is explicit (`SourceSeconds::to_ms`), and `slip` takes `Ms`, so the current
seconds/ms bug becomes a compile error.

### 4.5 Execution flows

#### 4.5.1 One edit

1. UI/gesture emits `EditorCommand`.
2. `CapabilityRegistry` lookup: `Reachable` required (otherwise test failure).
3. `Store::dispatch`:
   - `is_undoable(cmd)` from the shared classification;
   - acquire `TimeContext` from the sequence;
   - call the planner for the intent → `Result<EditPlan, EditError>`;
   - if `Err` → `Rejected`, no mutation, no history;
   - `plan.is_noop()` → `NoOp`, no mutation, no history, return `false`;
   - validate preconditions against the project;
   - `apply(plan)` on a candidate clone for plans that can partially fail; otherwise in place
     after validation;
   - on success: `history.commit(plan.inverse())`, bump revision, emit changed slices;
   - return `true`.
4. Background render invalidation stays in the shell layer (Domain D), not in the reducer.

#### 4.5.2 Undo

`History::undo` takes the most recent entry, applies its inverse (or restores the snapshot),
verifies canonical bytes, pushes to the redo stack. A failed verification is a hard error, not a
silent skip.

#### 4.5.3 Keyframe sample

`sample(property, time_ms)` → locate track in `keyframes_by_clip` → `KeyframeTrack::sample` →
`ner_curves::sample_sorted` (binary search, no allocation beyond a small stack buffer).

### 4.6 Reference implementation

**[TARGET] not compiled.** The two pieces that matter most: the exact-time split and the generic
history commit.

```rust
// A split at the playhead, exact-time, no mutation before validation.
fn plan_split(
    project: &Project,
    time: &TimeContext,
    clip_id: &str,
    at_ms: f64,
) -> Result<EditPlan, EditError> {
    let clip = project.clip(clip_id).ok_or_else(|| EditError::NoSuchClip(clip_id.into()))?;
    let at = time.floor_frame(time.ticks(at_ms));
    let display = time_range_to_ticks(&clip.display, time);
    if at <= display.from || at >= display.to {
        return Err(EditError::OutOfSourceBounds {
            clip: clip_id.into(),
            requested: ticks_to_range(at, at),
            available: ticks_to_range(display.from, display.to),
        });
    }
    let cut_offset = at - display.from;
    let left_trim_to = clip.trim.from + time.ms(cut_offset);
    let right_trim_from = left_trim_to;
    let track_index = project.track_index_of(clip)?;

    Ok(EditPlan {
        intent: EditIntent::Split,
        preconditions: vec![Precondition::TrackUnlocked(clip.track_id.clone())],
        mutations: vec![
            Mutation::SetClipDisplay {
                clip: clip_id.into(),
                before: clip.display,
                after: TimeRange { from: clip.display.from, to: time.ms(at) },
            },
            Mutation::SetClipTrim {
                clip: clip_id.into(),
                before: clip.trim,
                after: TimeRange { from: clip.trim.from, to: left_trim_to },
            },
            Mutation::InsertClip {
                clip: clip.split_right_at(right_trim_from),
                track_index: track_index + 1,
            },
        ],
        affected_clips: [clip_id.to_string()].into(),
        summary: format!("split {clip_id} at {at_ms} ms"),
    })
}
```

History commit (generic, no per-command capture):

```rust
fn commit_plan(history: &mut History, plan: &EditPlan) {
    if plan.mutations.iter().all(Mutation::is_noop) { return; }
    history.push(HistoryEntry::Transaction {
        intent: plan.intent.clone(),
        inverse: plan.inverse(),
        summary: plan.summary.clone(),
    });
}
```

### 4.7 Invariants

| ID | Invariant |
|---|---|
| INV-A1 | After any transaction, `undo` restores canonical project bytes exactly; `redo` restores the post-state exactly. |
| INV-A2 | A command that changes nothing returns `false` and adds no history entry. |
| INV-A3 | UI-only commands never appear in history (Rust and TS share one classification list). |
| INV-A4 | All clip boundaries in canonical state lie on the exact frame grid of their sequence rate after a snapping edit; no accumulated float error across operations. |
| INV-A5 | `trim` never exceeds source availability (unless the operation is explicitly rate/freeze). |
| INV-A6 | Keyframe tracks are sorted; sampling is O(log n); preset parameters survive engine and export. |
| INV-A7 | Linked groups remain consistent after every edit or the edit is rejected. |
| INV-A8 | Every wire command is classified; every `Reachable` command has a producer and a contract test. |
| INV-A9 | No `unwrap`/`expect`/`partial_cmp().unwrap()` on user-controlled time. |
| INV-A10 | History bytes stay within the budget; oldest entries are evicted before the newest. |

### 4.8 Failure handling

- Planners return `EditError`; they never mutate.
- `apply` validates all preconditions before the first mutation; if a mutation cannot be applied
  after validation, the project is restored from the candidate clone and `Rejected` is returned.
- NaN/∞ time is `EditError::InvalidTimebase`, never a panic.
- Overflow uses the existing `checked_*` i128 paths and maps to `TemporalOverflow`.
- A history byte-budget overflow evicts, never fails the edit.
- A failed undo verification surfaces as an error event; it is never swallowed.
- The TS leg may decline; it may never apply a command the Rust leg rejected (the facade
  reconciles from the native event).

### 4.9 Migration

Every step is independently shippable and leaves the project format unchanged.

| Step | Work | Gate |
|---|---|---|
| A-M0 | Add canonical serializer for history snapshots; add the executing parity harness in `verify/`; generate the command registry (fail on unclassified) | Harness reproduces known current diffs (so it can fail); registry complete |
| A-M1 | Introduce `TimeContext`; convert at the reducer boundary; replace `select_fps().max(1.0)` uses; consolidate rate derivation (23.98 = 24000/1001) | Rate matrix passes; existing tests unchanged |
| A-M2 | Generalise the ripple-delete `planner`/`state` pattern to trim, roll, slip, slide, insert, overwrite; derive history inverse from plan; `ApplyOutcome` | INV-A1/A2 property tests; no snapshot entries for these intents |
| A-M3 | Wire roll/slip/slide/insert in the UI through the registry; classify or delete unreachable variants | INV-A8; UI integration tests |
| A-M4 | Keyframe single authority: sorted invariant, O(log n) sampling, preset params, handle ownership; migrate legacy maps behind a shim | Parity across vocabulary; perf baseline recorded |
| A-M5 | Shrink TS reducer to projection or generate it from the shared semantics; remove legacy maps | Parity harness green for 120-op sequences at 8 rates |

Rollback: each step is a commit-sized change behind existing tests; none requires data migration.
A-M5 is the only step that reduces redundancy, and it waits for a proven harness.

### 4.10 Acceptance criteria

| ID | Criterion | Evidence required |
|---|---|---|
| AC-A1 | Parity harness runs 120 scripted operations (trim, split, ripple delete, move, link, roll, slip, slide, insert, overwrite, keyframe edits) at 8 rates and compares canonical project JSON after every operation and final undo depth | `verify/timeline-parity.mjs` output: **0 diffs**, and a deliberately injected divergence fails it |
| AC-A2 | Property test: 10,000 random command sequences; undo-all restores initial bytes; redo-all restores final bytes; history bytes ≤ budget | Test output with seed |
| AC-A3 | Rate matrix at 2-hour duration: split at frame n, trim ±1 frame, ripple delete; every resulting boundary is an exact frame multiple in Tick | Test output per rate |
| AC-A4 | Command registry: 120/120 classified; every `Reachable` has producer + contract test; a new unclassified variant fails CI | Generated manifest + failing-test proof |
| AC-A5 | No-op audit: every command that changes nothing returns false and leaves history length unchanged | Table-driven test per command |
| AC-A6 | Keyframe parity: engine vs `ner_evaluation` for the full vocabulary and 1,000 random curves; preset parameters preserved; 10k-key sampling time recorded | Test output + recorded baseline |
| AC-A7 | Slip at speed 1 and 2 with a 10 s source: moved source window is correct in milliseconds | Unit test |
| AC-A8 | 500 clips / 20 tracks / 1,000 keyframes / 120 ops: dispatch and undo p50/p95/p99 recorded on Host A and Host B | Measurement log (Unmeasured today) |
| AC-A9 | `cargo clippy -p octavius-core -- -D warnings` and no new `unwrap` on time paths | CI log |

No performance threshold is fixed in advance. AC-A8 records the baseline; the threshold is set
from it and from the competitor anchor measured in the benchmark programme (Appendix A).

### 4.11 Forbidden patterns

1. A second authoritative reducer, or a TS command that changes canonical state without the Rust
   leg in native mode.
2. Chained f64 arithmetic to compute clip boundaries; any `fps` passed as `f64` into edit math.
3. A command handler that mutates `Project` outside `apply`.
4. Hand-written per-command history capture for ordinary edits; whole-project snapshots as the
   default.
5. New interpolation vocabulary outside `ner_curves`.
6. HashMap-order-dependent persisted bytes or history equality.
7. `unwrap`/`expect`/`partial_cmp().unwrap()` on user data; panics as error handling.
8. A registered command with no producer, consumer or test (G5).
9. Optimising a duplicated layer instead of deleting it once a replacement is proven (G11).
10. Any change to the accepted rendering-precision architecture (AD-10…AD-16) in the name of
    timeline work.

### 4.12 Problem records

#### PR-A1 · Dual reducer ownership

1. **Existing:** TS `engine-core/reducer.ts` (2,332 lines) runs as the local leg before the Rust
   leg in `dispatch-facade.ts`; Rust `reduce.rs` (+ helper modules) is canonical. The only
   cross-check is variant-name parity (`native-command-scope-contract.test.ts:111-127`).
2. **Root cause:** the migration was additive. Both reducers were kept, and the gate was written
   against *structure* (variant names) because a behavioural gate did not exist.
3. **Target:** Rust canonical; TS is a projection with no history authority in native mode; an
   executing parity harness is the merge gate.
4. **Contracts:** canonical project JSON comparison; `NATIVE_UI_ONLY_COMMANDS` is the only
   permitted TS-only semantic set, itself tested against Rust.
5. **Flow:** dispatch → TS preview (`skipHistory`, no persistence) → native dispatch →
   project-changed event reconciles the TS mirror from Rust truth.
6. **Reference implementation:** `verify/timeline-parity.mjs` drives both reducers from one
   scripted command list and diffs canonical JSON.
7. **Invariants:** INV-A1, INV-A8.
8. **Failure handling:** on divergence, the command is marked native-authoritative and the TS leg
   is skipped for it, with an explicit event (never silent).
9. **Migration:** A-M0 (harness) → A-M2 (semantics) → A-M5 (shrink).
10. **Acceptance:** AC-A1.

#### PR-A2 · f64-millisecond canonical time and float-fps edit math

1. **Existing:** `TimeRange { from: f64, to: f64 }` is canonical (`model.rs:179-183`); edit paths
   use `select_fps(...).max(1.0)` (`timeline_ops/clips.rs:107-108,295-297`;
   `ripple_delete/planner.rs:38-43`); `Tick`/`FrameRate` are perimeter utilities.
2. **Root cause:** the TS wire format (f64 ms) was made the canonical model, and exact-time code
   was added at the edges without a boundary conversion in the reducer.
3. **Target:** `TimeContext` at the reducer boundary; exact Tick math inside planners; f64 only on
   read/write of the wire model.
4. **Contracts:** §4.4.1.
5. **Flow:** §4.5.1.
6. **Reference implementation:** §4.6 `plan_split`.
7. **Invariants:** INV-A4.
8. **Failure handling:** `InvalidTimebase`, `TemporalOverflow`; never panic.
9. **Migration:** A-M1.
10. **Acceptance:** AC-A3, AC-A7.

#### PR-A3 · Phantom command surface

1. **Existing:** `RollClip/SlipClip/SlideClip` have no caller (unit-tested for roll/slip, not
   slide); `OverwriteClip` is test-only; there is no `INSERT_CLIP`; `rate_stretch` does not exist
   despite the module doc; `insert_source_clips` is test-only.
2. **Root cause:** the command enum was built by mirroring TS and by speculation, with no
   reachability gate and no single edit algebra.
3. **Target:** the capability registry plus one planner/apply algebra; a command is reachable,
   internal, or gone.
4. **Contracts:** §4.4.4.
5. **Flow:** UI/gesture → command → planner → apply.
6. **Reference implementation:** registry completeness test.
7. **Invariants:** INV-A8.
8. **Failure handling:** an unreachable `Reachable` entry is a build failure.
9. **Migration:** A-M3.
10. **Acceptance:** AC-A4, plus UI integration tests for roll/slip/slide/insert.

#### PR-A4 · History model: snapshot cost, UI noise, false success

1. **Existing:** `HistoryEntry::{Snapshot, ParamDiff, Clips, Patch, Split}` (`history.rs:483-495`);
   only seven command kinds get exact deltas; UI-only commands enter Rust history
   (`helpers.rs:117-146` vs `store.ts:43-52`); no-op commands return `true`.
2. **Root cause:** inverse capture is hand-written per command; `is_undoable` is a blacklist, not
   a shared classification; snapshot is the fallback.
3. **Target:** plan-derived inverses; `NoOp` outcome; shared UI-only list; canonical bytes.
4. **Contracts:** §4.4.3.
5. **Flow:** §4.5.2.
6. **Reference implementation:** `commit_plan` in §4.6.
7. **Invariants:** INV-A1, A2, A3, A10.
8. **Failure handling:** non-invertible plan → explicit `Snapshot { reason }`; undo verification
   failure is a hard error.
9. **Migration:** A-M2.
10. **Acceptance:** AC-A2, AC-A5.

#### PR-A5 · Keyframe divergence

1. **Existing:** three vocabularies (13 Rust, 7 TS, `ner_curves`); core sampler clones+sorts per
   sample, drops `preset_params`, reads the wrong in-handle; exact f64 equality for same-time
   replacement; two keyframe stores plus `Clip.keyframe_ids`.
2. **Root cause:** keyframes were implemented independently in engine, TS and export, with no
   single authority.
3. **Target:** `ner_curves` is the authority; sorted invariant; O(log n) borrowing sample; preset
   params passed; frame-grid equality; one store with a compatibility shim.
4. **Contracts:** §4.4.5.
5. **Flow:** §4.5.3.
6. **Reference implementation:** `KeyframeTrack::sample`.
7. **Invariants:** INV-A6.
8. **Failure handling:** malformed authored track fails closed (the existing
   `authored_keyframe_track_is_malformed` policy is kept); sampler never panics on unsorted input
   in release (debug assertion + defensive sort only at load).
9. **Migration:** A-M4.
10. **Acceptance:** AC-A6.

#### PR-A6 · Unit mixing and duplicate stores

1. **Existing:** `source_duration` is seconds while `insertion_in/out` and trims are milliseconds
   (`clips.rs:110`; `drop.rs:376-378`); `slip_edit` treats seconds as ms (`timeline_ops.rs:736-739`);
   two rational types (`time.rs:116-119`, `timebase.rs:7-10`); duplicated constants
   (`MIN_CLIP_MS`, `js_round`, `EPSILON_MS`); two marker stores.
2. **Root cause:** bare `f64` carries no unit, and concepts were copied during migration rather
   than moved.
3. **Target:** newtypes (`Ms`, `SourceSeconds`), one rational type (`FrameRate`), one constant
   module, one marker/keyframe store with a shim.
4. **Contracts:** §4.4.6.
5. **Flow:** conversion only at the boundary where a source value is read.
6. **Reference implementation:** `impl SourceSeconds { fn to_ms(self) -> Ms }` used by `slip`.
7. **Invariants:** no arithmetic between differently-typed `f64` wrappers.
8. **Failure handling:** compile-time, not runtime.
9. **Migration:** folded into A-M1/A-M4.
10. **Acceptance:** AC-A7 plus a repo-wide grep gate for the removed duplicate symbols.

### 4.13 Open items requiring further source inspection

These are deliberately not frozen yet, because exact names must come from the files, not from
memory:

- The exact `Sequence` field set and how `fps`/`fpsNum`/`fpsDen` are stored at `e0e39ab8d`
  (needed for `TimeContext::for_sequence`).
- The full `EditorCommand` variant list and which variants already have exact history capture
  (needed to classify all 120).
- The TS `engineStore` batch API and `MAX_HISTORY` usage (needed to define the projection
  contract).
- The `ripple_delete` plan/apply types (needed to generalise the pattern without duplicating it).
- Whether `octavius-format` already canonicalizes serialization (persistence is delegated; the
  history requirement must not conflict).

---

### 4.14 Revision 3 (2026-12-21) — corrected Volume A

> **Mode:** read-only source investigation and design correction. No repository source was modified.
> **Basis:** Revision 2 plus six source investigations resolving U-A1…U-A9 and direct reads for U-A2/U-A10.
> **Gate 1 status: NOT PASSED.** Reasons in §4.14.5.

#### 4.14.1 Change log from Revision 2

| # | Correction | Source finding |
|---|---|---|
| C1 | Command count is **118 Rust / 95 TS**, not 120/96 | Naive `serde(rename)` scan counted nested field renames; enum body is `commands.rs:86-706` |
| C2 | Reverse is **partly representable**: clip-level `details.reverse` exists (video only); transport reverse does not; audio ignores it | `source_time.rs:122-137`; `reduce.rs:483-486`; no reverse in audio |
| C3 | Source mapping takes **clip-local elapsed time**, never absolute sequence time; one origin subtraction | `source_time.rs:60-75`; ADR D-001 |
| C4 | `source_duration` is **seconds**; `trim`/`display`/`insertion_*` are ms; hard bound is `[0, source_duration*1000]`; both Rev 2 invariants were wrong | `part_01.ts:230-243`; `reducer/clips.rs:105-113` |
| C5 | Keyframe composition time is **its own semantic type**, never `SequenceTick` | `keyframes.rs:76-83`; ADR D-001 |
| C6 | Revision fencing needs a **ProjectEpoch**; `octavius_get_project` returns no revision | `dispatch.rs:51-55,596-609`; `project.rs:443-446` |
| C7 | Projection queue is **strictly serialized, one canonical transaction in flight**; no `revision + index` arithmetic | NoOp does not advance revision |
| C8 | Keyframe time equality is a defined **ULP-based policy**, not a half-tick threshold | f64 persistence at large magnitudes |
| C9 | Keyframe values extend beyond four variants; vectors and discrete types have different interpolation policies | `typed_value.rs:19-32`; `keyframes.rs:26-33` |
| C10 | Linked groups are **atomic or rejected**, never warning-only for structural edits | `locks.rs:115-130`; `source_edit.rs:102-135`; `state.rs:106-131` |
| C11 | Mutations use **typed IDs** and an **exhaustive DetailField**, not free strings/JSON |
| C12 | History entries carry the **applied fence**; undo/redo validate it; notification is post-commit | `dispatch.rs:550-566` |
| C13 | Transition retargeting exists only for split/merge/unmerge; a full matrix is required | `transition_retarget.rs` call sites |
| C14 | Persisted project bytes stay **opaque**; equality is a canonical view; VCS identity is frozen | `format/lib.rs:136-141`; `vcs/canonical.rs:66-79` |

#### 4.14.2 U-A resolution register

**U-A1 · Command matrix.** Sources: `commands.rs:86-706`, `reduce.rs:33-1409`, `changed_slices.rs:91-277`, `dispatch.rs:101-259`, `history.rs:916-1320`, TS `commands.ts:10-240`. Verified: 118 Rust / 95 TS variants; every variant has a reducer arm and a slices arm (both exhaustive); only 8 have exact bounded history capture and **94 produce whole-project snapshots**; 92 Reachable / 15 Internal / 4 TestOnly / 7 Unsupported; **19 view-only variants push native snapshots TS suppresses**, 4 source-marker variants excluded natively though TS records them; 45/118 wire-tested. Unresolved: static producer detection. Interface: `CommandCapability { wire, class, producer, ipc, reducer, mutation, acknowledgement, reconciliation, contract_test }`; `Reachable` requires all eight.

**U-A2 · Batch API.** Sources: `store.ts:341-555`; `MAX_HISTORY = 10` (`types/part_02.ts:131`). Verified: under native authority the local batch does **not** push history (`store.ts:519-522`); `cancelBatch` decrements, never zeroes, and optionally restores. Interface: one gesture = one native transaction; `begin_batch`/`end_batch`/`cancel_batch(restore)`.

**U-A3 · Serialization.** Sources: `octavius-format/src/lib.rs:136-141`; `model.rs:1124-1179`; `octavius-vcs/src/canonical.rs:16-79`; `persistence_ops.rs:65-83`; `commands/vcs.rs:84-94`. Verified: the project file is pretty bare JSON with unspecified HashMap order (10 top-level maps + `Transition.params`); the only canonical form is the VCS view, which defines snapshot/commit/chunk identity and working-file guards; compatibility is decode-side and value-level. Unresolved: external hashing of the user file; production creation of the VCS working projection. Contract **CP-1** persisted bytes are opaque · **CP-2** Rust document equality is canonical sorted `to_value` bytes · **CP-3** edit identity is the frozen VCS projection · **CP-4** cross-language comparison stays semantic until a shared canonical JSON spec (e.g. RFC 8785 JCS) · **CP-5** compatibility means decoding to an equivalent Project.

**U-A4 · Interpolation.** Five evaluators (`ner_curves`, core adapter, `ner_evaluation`, TS engine, audio automation). Verified divergences: `step` is hold in Rust but linear in TS/audio; `auto*`/`continuous*` are bezier in Rust but linear in TS/audio; `ease` means four different things; `bezier` in audio uses left-handle mirroring with a different default; preset catalogs differ (39 TS ids vs wider Rust aliases). Handle ownership is wrong in `octavius-core::segment_progress` (reads `k0.handles.in` for `k1`), pinned by a test; TS fixed it; the snapshot drops legacy handles. Interface: normalize at the boundary with the existing `InterpolationMode::from_str_name`; preset id is a separate namespace; one cross-key handle resolver; `ner_curves` becomes authority only after a differential matrix over all 13 modes.

**U-A5 · Reverse.** `details.reverse` is untyped but real for video (`source_time.rs:122-137`); trim/split/caption/matte handle it; audio never reads it; transport rate is clamped `[0.1,4]` in TS, Rust and native (`reducer.ts:1711-1714`, `reduce.rs:483-486`, `playback/engine.rs:35-41`); the decoder has no reverse strategy. Interface: typed `ClipPlayback { rate, reverse }`, transport `direction` or one shared signed clamp, explicit audio policy, decoder pre-roll cache.

**U-A6 · Source mapping.** `resolve_source_time` (`source_time.rs:52-155`) is the one production video mapper; chain `pipeline.rs:119-123,801-812` / `projection.rs:694-707` → `clip_eval.rs:184-193` → `MediaRef` → renderer verbatim. Static rate `max(0.0625,(timeRemap/100)*max(0,playbackRate))`; keyframed `timeRemap` with >1 key replaces it and ignores `playbackRate`; single-key ignored; reverse mirror; endpoint clamp. **`source_duration` is seconds**; trim/display are ms; `hard_bounds_ms` uses `source_duration*1000`; evaluation never reads it; `slip_edit` treats seconds as ms (`timeline_ops.rs:737`). The rate/mirror formula is duplicated in ≥12 sites. VFR PTS are synthesized at nominal fps (`streaming/process.rs:433-438`). Interface: `SourceTimeInput` with `elapsed: ClipLocalTime`, `source_time_at`, `static_source_rate`, `clip_elapsed`; one `source_duration_ms()`.

**U-A7 · Audio timebase.** Seven conversion authorities; probe rate dropped at the asset record; mixer rate caller-supplied (`pipeline.rs:393` vs `job.rs:587`); playback fixed 48 kHz; device fallback without conversion; muxer declares caller rate. Verified: `TICKS_PER_SECOND = 254_016_000_000` divides 44,100 (5,760,000) and 48,000 (5,292,000) exactly, but nothing in audio uses `Tick`; 8,570/140,000 frame boundaries at 48 kHz differ by one sample under floor casts; a second unrelated `TICKS_PER_SECOND = 48_000` exists in `ner-curves/src/time.rs:72`. Unresolved: EO14 ownership is undefined. Interface: one shared `AudioTimebase` owning ms↔frame policies and the EA-02 exact formula.

**U-A8 · Speed.** Clip speed is untyped JSON (`playbackRate`, `timeRemap`, legacy `speed`); `timeRemap` is keyframable, `playbackRate` is not authorable but is evaluated by audio and deferred by snapshot validation. Five engine speed readers disagree. Verified divergences: video ignores single-key `timeRemap`, audio honors it; video integrates ramps by trapezoid, audio by 128-frame left sum; audio automation samples post-trim time while keyframes are clip-local (shift by `trim.from`); clip length bounded by static rate even with a ramp; preview treats 0 as 1.0, export floors at 0.0625. Interface: typed `ClipSpeed { base, remap }`, one `source_time_at` authority, derive `display.to` from the integral.

**U-A9 · Transitions/linked.** Retargeting exists only for split/merge/unmerge (`clips.rs:49,413,564`); split inside a transition is allowed and retargets one endpoint without re-clamping; ripple delete deletes split-original transitions and ignores `new_clips_map`; trim removes below 100 ms (vs 0.5 ms at apply) and never refreshes handles; roll/slip/slide touch no transitions although roll/slide report transition slices. Linked groups are atomic for delete/locks but best-effort for split/trim/roll, and ripple can silently unlink (`state.rs:106-131`); merge keeps the group in Rust, drops it in TS. Rules: invariants **T1–T8** (referential, shape, anchoring, exclusivity, representability, no straddle, total-or-reject, one rate authority) and **L1–L5** (membership, atomicity, no silent identity change, explicit policy `Atomic|BestEffort|BreakLinks`, lock blocks the group).

**U-A10 · Revision/epoch.** `Store.revision` starts at 0 per store and bumps on dispatch, batch close, undo, redo, cancel-restore and `replace_project` (`dispatch.rs:51-55,153-192,509,530,553,562,607`); it is a counter, not an identity. History entries do not record their revision; undo/redo apply blindly (`:550-566`); `octavius_get_project` returns no revision (`project.rs:443-446`); `saved_revision` is a separate VCS counter. Unresolved: all project replace/restore paths (O-2). Interface: `ProjectEpoch(Uuid)`, `RevisionFence { epoch, revision }`, `ProjectEnvelope { fence, project }` returned under one lock, fence on every command/ack/projection/resync, expected-fence undo/redo.

#### 4.14.3 Corrected normative contracts

**Temporal domains.** One physical scale (`Tick(i64)`, 254,016,000,000 ticks/s) with semantic types: `SequenceTick`, `ClipLocalTime` (ADR D-001 domain B), `CompositionTick` (keyframe clock; explicit conversion to `ClipLocalTime`, never to `SequenceTick`), `SourceTick` (computed only), `FrameIndex`, `AudioSampleIndex`, and `CompositionMs` (persisted f64 wire value). Frame↔tick is the matched pair `ceil(n·TPS·D/N)` / `floor(t·N/(TPS·D))`. Overflow: i128 intermediates, checked casts, `TemporalOverflow`; full i64 ≈ ±420 days, `Tick::MAX/MIN` ≈ ±105 days. Legacy ms→tick uses `round` with NaN/∞ rejected first. `fps: f64` converts only through `Sequence::timebase()` / `derive_timebase_from_fps` (23.98 = 24000/1001).

**Source mapping.** `source_time_at(SourceTimeInput { trim, details, speed_track, elapsed: ClipLocalTime, trim_from_override_ms }) -> SourceTime`; `clip_elapsed(sequence, effective_display_from_ms)` is the only origin subtraction; `static_source_rate` is the only static-rate formula. `source_duration_ms()` is the only seconds conversion. Trim invariant `0 ≤ trim.from ≤ trim.to ≤ source_duration_ms` is enforced at the planner. Reverse stays a post-map mirror.

**Transactions.** `EditTransaction { id, base: RevisionFence, intent, forward: Vec<TimelineMutation>, inverse, affected }`; `CommitResult { fence, transaction, outcome }`. Apply: revision check → stage into entity journal → validate preconditions, field-family uniqueness and referential integrity → publish project, history and revision under the existing store lock. No full clone and no second in-place path.

**Projection.** `confirmed: ProjectEnvelope` + `pending: VecDeque` + at most one inflight. The head is submitted at the actual confirmed fence (never speculative arithmetic). `applied` advances the fence from the ack; `noop` leaves it; `rejected` discards this and later pending, restores confirmed, resyncs. Timeout is `unknown` and queries the envelope. Idempotency by command id (bounded LRU in Rust). Epoch mismatch discards all and reloads.

**Keyframes.** `KeyframeValue { Number, Vec2, Vec3, Color, Bool, Choice, Text }`; `Curve`/`Path`/`Unknown` unsupported with typed errors until proven. Track carries `value_kind` and a typed default (wire compatibility preserved). Numeric kinds interpolate through `ner_curves`; discrete kinds hold. Time equality: both finite; exact first; else equal iff `|a−b| ≤ 4·f64::EPSILON·max(|a|,|b|,1.0)` ms (a few ULPs, always below 1e-6 ms, so user-distinguishable keys never merge). Ordering by `total_cmp`; duplicates merge on load with a repair notice; upsert replaces within tolerance; persisted values are never quantized.

**Transitions/linked.** Per U-A9: T1–T8, L1–L5, retarget matrix, and split inside a transition rejected unless an explicit straddle policy exists.

**Mutation typing.** `ClipId`/`TrackId`/`TransitionId`/`MarkerId`/`PropertyId` newtypes (`#[serde(transparent)]`) in the edit layer; `DetailField` exhaustive over writable details keys (initial verified set: `PlaybackRate`, `TimeRemap`, `Volume`, `Reverse`, each validated); one mutation per field family; referential integrity before publication.

**History lifecycle.** Entry `{ transaction, base: RevisionFence, applied: RevisionFence, forward, inverse, ui: Option<UiDelta> }`. Commit publishes state + history + revision atomically; notification is post-commit and not part of atomicity. Undo requires the current fence to equal `head.applied`; redo requires the fence produced by undo; a new edit clears redo; project swap/restore clears history and advances the epoch; notification failure triggers resync by fence, and an epoch mismatch forces a reload.

**Split planner.** Operates on `ClipLocalTime`; rejects a split covered by a transition; calls `source_time_at`; partitions keyframes by composition time and shifts the right keys by `−elapsed`; plans the whole linked group atomically or rejects; mints the new clip id through an injected `IdSource` (deterministic in tests); retargets or rejects transitions per the matrix.

#### 4.14.4 Contract consistency pass

| Check | Status | Evidence |
|---|---|---|
| Every time conversion uses the correct semantic domain | **OPEN** | Contract defined; audio has 7 authorities; `CompositionTick` is new |
| Source mapping uses one coordinate convention | **PASS (contract) / OPEN (implementation)** | Elapsed-based contract; ≥12 duplicated formulas remain |
| Every mutation typed and invertible | **OPEN** | `DetailField` inventory pending; inverse generated |
| Structural mutations preserve identity/references | **OPEN** | Ripple deletes instead of retargets; split-inside-transition |
| All transaction plans revision-fenced | **PASS (contract)** | §4.14.3 |
| Undo/redo use expected revisions | **OPEN** | Not implemented; contract defined |
| No-op commands create no false history | **OPEN** | 94 snapshot variants; 19 UI-only native entries |
| Frontend cannot submit speculative stale revisions | **PASS (contract)** | Single inflight |
| All linked operations preserve invariants | **OPEN** | Best-effort split/trim/roll/ripple |
| Every advertised command has a real E2E contract | **OPEN** | 92 Reachable; 45/118 wire-tested |
| Persistence and rendering ownership preserved | **PASS** | No byte-format change; rendering untouched (AD-10…AD-16) |
| Acceptance tests can detect the failures they claim | **OPEN** | Byte-stability test uses single-entry maps; canonical parity can silently skip |

#### 4.14.5 Gate 1 open register

| ID | Open item | Why it blocks | Resolution |
|---|---|---|---|
| O-1 | Exhaustive `DetailField` inventory | Cannot guarantee no untyped canonical write | Full inventory of `details` keys and validators |
| O-2 | All project replace/restore paths for epoch lifecycle | Fence can be invalidated incorrectly or missed | Read VCS restore, recovery, branch switch, hydrate |
| O-3 | Interpolation differential matrix | `ner_curves` cannot be accepted as authority without execution | Requires a build; outside this read-only mode |
| O-4 | VFR perceptual impact | Source mapping assumes CFR above the decoder | VFR fixture at runtime |
| O-5 | Browser-side `effectivePlaybackRate` | Its source files are absent from this repository | Confirm with the UI owner |
| O-6 | Straddling transition rendering | "No straddle" is derived, not observed | Runtime trace or reject-by-policy |
| O-7 | Audio reverse product decision | A/V mismatch is silent today | Product decision by the owner |
| O-8 | Sample-rate policy ownership | EO14 is undefined | Coordinator assignment |

**Gate 1 verdict: NOT PASSED.** U-A1…U-A9 are resolved from source; U-A10's contract is defined but O-2 remains; O-1, O-3, O-4 and O-6 cannot be closed by inspection alone in read-only mode.

#### 4.14.6 Disposition

**Approved as direction:** Rust sole writer; pure planners; centralized mutation/validation; rational time as edit math; behavioural reducer parity; plan-derived undo; one keyframe authority subject to proof; capability classification; explicit no-op/rejection; incremental migration.

**Contract-ready after this revision:** revision fencing with epoch, serialized projection submission, linked-group atomicity, source-mapping coordinate contract, canonical-comparison view, keyframe time-equality policy.

**Not approved:** implementing the split planner; JSON-backed mutations; removing the TS reducer; migrating the model's time representation; rewriting history; broad structural deletions.

---



---

### 4.15 Revision 3.1 (2026-12-21) — targeted correction pass

> **Mode:** read-only design correction. Gate 1 remains closed.
> **Status, corrected:** source investigation substantially complete; architecture contracts partially corrected; **implementation readiness not established**.
> **Evidence:** the six source investigations plus direct re-reads of `reducer/helpers.rs:110-146`, `dispatch.rs:395-544`, `history.rs:660-789`.

#### 4.15.1 What changed from Revision 3

| # | Rev 3 defect | Correction in 3.1 |
|---|---|---|
| A1 | Planners read `&Project` with no fence | `ProjectSnapshot { fence, project }`; the plan carries the fence |
| A2 | `EditTransaction` fields public | Private fields; only a validated `TransactionBuilder` constructs it |
| A3 | Undo rule `current == head.applied` breaks after two undos | History owns `lineage_revision`; revision lineage is separate from logical history position |
| A4 | Timeout recovery cannot know if applied | Bounded `TransactionReceipt` log + status lookup |
| A5 | "One in flight" contradicted by "out-of-order acks" | Command acks and project-change events are separate contracts |
| A6 | Batch mapped but not specified | Staged batch with begin/commit/abort/expiry semantics |
| B1 | `ClipPlayback`, `ClipSpeed`, raw details + speed track | One `ClipPlayback` consumed by the source mapper |
| B2 | Split could silently clamp to elapsed 0 | Strict interior validation and minimum-duration checks |
| B3 | `local_ms` ambiguous | `SourcePosition { media_ms, trim_from_ms, direction }` |
| B4 | Invariant only "enforced by planners" | Explicit legacy-data policy and a required `slip_edit` fix |
| B5 | Keyframe partition shifts keys only | Curve-preserving split; de Casteljau for Bézier; rejection policy otherwise |
| B6 | Reverse audio implicit | Fail closed; no silent forward audio |
| B7 | VFR correctness implied | Explicit capability boundary |
| B8 | Pre-roll override underspecified | Transition owns the window; one rate authority; legal range |
| C | T1–T8 / L1–L5 referenced, not written | Enumerated, plus the operation matrix |
| D | Keyframe contracts incomplete | Shapes, colour, legacy decode, handle round-trip, duplicates, corrected tolerance |
| E | 9-field struct said "8 required"; 16 commands unreconciled | Field policy fixed; history reconciliation completed |
| F | Volume A drifting into audio ownership | Interface requirement only; EO14 owns implementation |

#### 4.15.2 Transaction, revision and history contracts

**Planning snapshot.**
```rust
pub struct ProjectSnapshot<'a> { pub fence: RevisionFence, pub project: &'a Project }
pub struct PlannedEdit { pub base: RevisionFence, pub intent: EditIntent,
    pub forward: Vec<TimelineMutation>, pub affected: AffectedEntities }
fn plan_split(snapshot: ProjectSnapshot<'_>, ctx: &TimeContext, ids: &mut dyn IdSource,
    clip_id: ClipId, at: SequenceTick) -> Result<PlannedEdit, EditError>;
```
A planner reads only `snapshot.project` and copies `snapshot.fence` into `PlannedEdit.base`.

**Validated builder.**
```rust
pub struct TransactionBuilder<'a> { snapshot: &'a Project, plan: PlannedEdit }
impl TransactionBuilder<'_> { pub fn validate(self) -> Result<EditTransaction, EditError>; }
pub struct EditTransaction { id, base, intent, forward, inverse, affected } // private fields
```
The inverse is generated from the journal's captured pre-state; callers cannot supply one.

**History lineage (fixes multi-undo).**
```rust
pub struct HistoryLineage { past: VecDeque<HistoryEntry>, future: Vec<HistoryEntry>,
    lineage_revision: ProjectRevision }
```
Invariant while on the lineage: `store.revision == lineage_revision`. Commit sets it to the new revision and clears the future; undo/redo require it, then update it to the revision they produce; project replacement clears history and resets it (and advances the epoch). Entries keep base/result fences for diagnostics, but the gate uses `lineage_revision`, never a historical entry revision. Required test: A(1), B(2), C(3) → undo C(4) → undo B(5) → redo B(6) → redo C(7) → new edit D(8) clears the redo branch.

**Transaction receipts.**
```rust
pub struct TransactionReceipt { pub transaction: TransactionId, pub request_hash: String,
    pub base: RevisionFence, pub result: Option<RevisionFence>, pub outcome: ReceiptOutcome }
pub enum ReceiptLookup { Found(TransactionReceipt), Unknown, IdReused { existing_hash: String } }
fn octavius_transaction_status(transaction_id: TransactionId, request_hash: String) -> ReceiptLookup;
```
Timeout policy: `Found(Committed)` → confirm; `Found(Rejected)` → discard and restore; `Unknown` → full resync and discard pending; `IdReused` → hard error and resync. The log is bounded; eviction means `Unknown`, handled by resync.

**Acknowledgements vs events.** An ack is `{ command_id, transaction_id, fence, outcome }`, exactly one per submitted transaction, strictly ordered. A project-change event is `{ fence, changed_slices }`, zero or more per commit, coalescible, possibly late or out of order; it only refreshes mirrors by fence and never drives the pending queue. After every ack the frontend re-plans queued commands against the newly confirmed project.

**Batch lifecycle.** `BatchState { id, owner, base, deadline, staged }`. Members stage; nothing is published and the revision does not move. `end_batch` validates the aggregate and commits once; `cancel_batch` discards without a history entry; a failed commit leaves the project unchanged; owner disconnect/timeout expires the batch with an `Expired` receipt, and a lost ack is resolved by the receipt. Nested gestures keep the existing depth rule; only depth 0 publishes.

#### 4.15.3 Temporal and playback contracts

**One playback representation.**
```rust
pub struct ClipPlayback { pub base_rate: f64, pub speed: SpeedCurve, pub reverse: bool }
pub enum SpeedCurve { Static { percent: f64 }, Keyframed(KeyframeTrack) }
impl ClipPlayback { pub fn effective_rate_at(&self, local: ClipLocalTime) -> Result<f64, SpeedError>; }
```
Combination rule: `effective = max(0.0625, (percent(local)/100) * base_rate.max(0.0))`; keyframed speed integrates over local time; reverse applies after the speed map. Single-key tracks are canonically constant; the video `> 1 key` rule is legacy and changes only after a project data scan (O-9). `SourceTimeInput` consumes `&ClipPlayback`, not a details map.

**Split validation.** In Tick space: `display.from < at < display.to` strictly; a request before the origin is `OutsideClip` (never clamped); both display durations ≥ `MIN_CLIP_MS`; both trim ranges non-empty and inside `[0, source_duration_ms]`.

**Source coordinate.**
```rust
pub struct SourcePosition { pub media_ms: SourceTick, pub trim_from_ms: f64,
    pub direction: PlaybackDirection }
```
`media_ms` is milliseconds from the beginning of the source media file, after trim/speed/reverse mapping, clamped to the trim window, and is what the decoder receives. It is not decoder-local stream time. `local_ms` is retired.

**Invalid legacy ranges.** Validate `0 ≤ trim.from ≤ trim.to ≤ source_duration_ms` at every ingestion boundary (load, hydrate, snapshot import, VCS restore). On violation: do not clamp; record a load notice; mark the clip `MediaRangeInvalid`; evaluation returns a typed error (offline-like); the UI offers an explicit "clamp to media bounds" repair. Required `slip_edit` fix: call `source_duration_ms()` before clamping (`timeline_ops.rs:736-739`), regression-tested with a 5 s source and 2 s clip; the masking `Some(10000.0)` test value is removed.

**Curve-preserving keyframe split.**

| Segment | Method | Exact |
|---|---|---|
| linear | boundary lerp; key on both sides | yes |
| hold/step | boundary value = left value; both hold | yes |
| bezier | solve `X(t)=x(e)`, split the cubic by de Casteljau, boundary value `Y(t)`, handles from control points | yes |
| preset/auto/continuous | evaluate boundary, insert keys, differential-check; reject with `KeyframeSplitNotRepresentable` beyond tolerance | no |

Boundary keys are duplicated into both clips (left at end, right at 0) with their own handles. For retimed clips the right keys shift by `−e` and the planner asserts source continuity at the boundary.

**Reverse audio.** No silent forward audio. `reverse` stays stored; when audio cannot reverse, the audio path returns `UnsupportedReverseAudio`, the mix omits that clip's audio with an explicit notice, and the toggle is disabled for audio-bearing clips unless the user chooses "video only". Full support is O-7.

**VFR boundary.** Millisecond source mapping is defined for VFR. Frame-index-dependent features (frame-accurate keyframe integration, temporal neighbour blending, source frame stepping) are `Unsupported for VFR` until real PTS plumbing exists; the probe's `vfr` flag drives a badge and a typed error. No general VFR correctness is claimed.

**Transition pre-roll.** `TransitionSourceWindow { owner, effective_display_from, effective_trim_from }`. Only the transition module may set `trim_from_override`; it uses `ClipPlayback::effective_rate_at` including `timeRemap` (the current `adjusted_incoming` uses `playbackRate` only, `transition_eval.rs:341-363`); legal range `0 ≤ effective_trim_from ≤ trim.to`, else reject; reverse mirrors or rejects. Tests at IN/OUT/BETWEEN for forward 1×, forward 2× and reverse.

#### 4.15.4 Transition and linked-group invariants (normative)

- **T1 Referential:** outgoing exists; incoming, if `Some`, exists.
- **T2 Shape:** `BETWEEN` requires incoming; no self-reference; duration finite > 0; handles ≥ 0.
- **T3 Anchoring:** IN at outgoing entrance; OUT at outgoing exit; BETWEEN at outgoing exit and incoming entrance.
- **T4 Exclusivity:** no shared boundary or overlapping windows on one clip pair; at most one transition per clip is evaluated.
- **T5 Representability:** duration ≤ clamped handles, handles refreshed after geometry changes, duration ≥ one canonical minimum.
- **T6 No straddle:** no clip boundary strictly inside a transition window except its own anchor.
- **T7 Total-or-reject:** total endpoint mapping; lost → delete; ambiguous or self → reject the command with state untouched.
- **T8 One rate authority:** handle math uses `ClipPlayback::effective_rate_at`.
- **L1 Membership:** `linkGroupId` equality only.
- **L2 Atomicity:** plan the whole group; apply all or none.
- **L3 No silent identity change:** breaking requires `UNLINK_CLIPS` or an explicit policy.
- **L4 Policy:** `Atomic` is the default and the only policy for boolean reducer commands; `BestEffort` only where an inspectable plan with warnings and user confirmation exists (today ripple delete); `BreakLinks` only as an explicit command.
- **L5 Locks:** a locked member blocks the group, except ripple delete's declared scope.

**Operation matrix** (P preserve · T retarget · C clamp+refresh · D delete under policy · R reject):

| Operation | Transition action | Linked group |
|---|---|---|
| Split | T then C; R if strictly inside the window; P at a boundary | R unless every covering member can split |
| Merge | T outer, D interior, C | R unless the whole group merges |
| Unmerge | T entrance→first, exit→last, C | restore recorded groups |
| Trim edge | P, C | R if any partner cannot follow exactly |
| Trim absolute / UpdateClip timing | P, C | same |
| Roll | P for ids, C both windows | fan out or R |
| Slip | P | fan out or R |
| Slide | P, C | fan out or R |
| Ripple delete | T split originals, D removed endpoints, C | atomic under `preserve_linked_sync`; never silent unlink |
| Insert | P, C on shifted clips | group shifts together |
| Overwrite | T survivors, D fully covered, C | exact-range group unit; fix Rust lock check |
| Delete clip | D | whole group deleted |
| Apply/Update transition | validate T1/T2/T4; C | n/a |

#### 4.15.5 Keyframe contract corrections

- **Track shapes:** a property is either `ScalarTracks` (one per component, as transform and mask properties are today) or `StructuredTrack` (Vec2/Vec3/Color values), declared by the registry; never both. Array values remain per-key payloads only.
- **Colour:** `ColorValue { space: SrgbEncoded (compatibility default), alpha: Straight, rgba: [f64;4] }`; interpolation is component-wise in the declared space. Linear-light interpolation is an explicit conversion owned by the colour pipeline, not an implicit change.
- **Legacy decode vs canonical write:** separate functions. `decode_legacy_interpolation` maps at load with a notice (`step→Hold`, `ease→EaseInOut` as the Rust authority, `auto*→AutoBezier`, `continuous*→ContinuousBezier`); the writer emits normalized names only. Unknown strings stay linear fallback and are flagged.
- **Handles round-trip:** the snapshot boundary must migrate `handles.in/out` into `in_handle`/`out_handle` when absent, both directions, with a TS→protocol→Rust→protocol→TS test.
- **Duplicates and −0.0:** duplicates within tolerance collapse to the last occurrence in file order with a repair notice; upsert is last-wins; `−0.0` normalizes to `+0.0` at load/upsert so equality and `total_cmp` agree.
- **Tolerance, corrected:** the rule is a relative four-ULP tolerance. At ≈9.08×10⁹ ms it is ≈8.1×10⁻⁶ ms; across the full i64 range (≈3.63×10¹⁰ ms) it stays below 10⁻⁴ ms, four orders of magnitude below a 24 fps frame (41.7 ms). Supported keyframe range: `0 ≤ t ≤ Tick::MAX` ms (≈105 days); beyond that, out of range. The earlier "below 1 ns" claim was wrong.

#### 4.15.6 Command registry and history reconciliation

`CommandCapability` has **10 fields**: `wire, class, producer, ipc, reducer, mutation, acknowledgement, reconciliation, contract_test, integration_test`. `Reachable` requires the **8 evidence fields** (all except `wire` and `class`).

History reconciliation, grounded on `is_undoable` (`helpers.rs:117-146`, exactly 11 excluded):

| Category | Count | Variants |
|---|---|---|
| Exact bounded capture | 8 | AddClip, DeleteClip, SplitClip, MoveClip, UpdateClip, TrimClip, TrimClipEdge, UpdateEffect (ParamDiff) |
| Whole-project snapshot | 94 | all other undoable variants, incl. store-local PasteAtPlayhead, EffectPaste |
| Non-undoable by `is_undoable` | 11 | SetSelection, SetPlayhead, SetExportState, SetPlaying, SetPlaybackRate, UpdateMediaAssetSourceReview, AddSourceMarker, UpdateSourceMarker, RemoveSourceMarker, Undo, Redo |
| Store-local before history | 4 | CopySelection, EffectCopy, EffectCopyAll (no entry), CutSelection (inner ClipDelta) |
| Project replacement | 1 | LoadProject (history dropped with the previous file) |
| **Total** | **118** | |

Policy for the 16: 11 are deliberately non-undoable transport/UI/review commands; 3 clipboards are buffers; CutSelection is an inner-delta composite; LoadProject is a lifecycle event that clears history. The 92 Reachable classifications must be emitted as a per-command manifest, not a total.

#### 4.15.7 Audio boundary

Volume A defines only `AudioTimeRequest { timeline_ticks, sample_rate } -> AudioSampleIndex`. Implementation, device handling, resampling and reversed audio belong to the audio workstream; **EO14 ownership is undefined and must be assigned by the coordinator**. The reverse and playback-rate automation decisions are recorded as explicit ADR candidates. Volume A introduces no second audio clock authority.

#### 4.15.8 Open items

| ID | Item | Owner | Exit criterion |
|---|---|---|---|
| O-1 | Exhaustive `DetailField` inventory | Timeline | Every writable details key enumerated with a validator |
| O-2 | All project replace/restore paths for epoch lifecycle | Coordinator + timeline | Every path advances or preserves the epoch by rule |
| O-3 | Interpolation differential matrix | Verification (needs a build) | Executed matrix for all 13 modes |
| O-4 | VFR perceptual impact | Media | VFR fixture measured, or boundary accepted |
| O-5 | Browser-side `effectivePlaybackRate` | UI | Source confirmed or claim withdrawn |
| O-6 | Straddling transition rendering | Rendering/playback | Trace, or reject-by-policy accepted |
| O-7 | Audio reverse product decision | Product + audio | Decision recorded |
| O-8 | Sample-rate policy ownership | Coordinator (EO14) | Owner assigned |
| O-9 | Single-key speed-track compatibility scan | Timeline + data | Project scan before semantics change |
| O-10 | Colour working-space convention | Colour pipeline owner | Convention approved |
| O-11 | Keyframe split tolerance for preset/auto modes | Timeline | Tolerance defined and tested |
| O-12 | Transition pre-roll implementation ownership | Transitions | Window contract implemented |
| O-13 | Legacy invalid-range data scan | Persistence + timeline | Real project scan and repair policy verified |

**Gate 1 remains closed.** Revision 3.1 resolves the listed contract defects, but O-1, O-2, O-3, O-6, O-9, O-10 and O-13 still require source reads, project data or an executed build. No implementation is authorised and Volume B is not started.

---

---

### 4.16 Revision 3.2 (2026-12-21) — second targeted correction pass

> **Mode:** read-only design correction. Gate 1 remains closed.
> **Scope:** the nine blockers raised in review. The working direction is unchanged: Rust sole writer; pure revision-fenced planners; typed validated mutations; plan-derived undo; one in-flight canonical transaction; epochs invalidate stale requests; one source-mapping authority; one eventual keyframe authority subject to parity evidence; atomic linked edits by default; per-operation transition rules; frozen VCS identity; audio with the audio workstream; rendering/effects/export outside this pass.
> **Evidence added this pass:** `clip_eval.rs:38-92`, `reducer/clips.rs:30-89,555-634`, `ripple_delete/scope.rs:50-99`, `dispatch.rs:125-234`.

#### 4.16.1 Blocker 1 — snapshot fabrication

`ProjectSnapshot` fields are private and `Store::snapshot()` is the only constructor; `TransactionBuilder` receives the snapshot object (not a bare `&Project`); `validate()` rejects `plan.base != snapshot.fence()`; `Store::commit` independently rejects `tx.base != self.fence()`. No implicit rebase exists. Invariant: `plan.base == snapshot.fence == commit.expected_fence`.

#### 4.16.2 Blocker 2 — lineage validity in production

Grounded revision-bump paths (`dispatch.rs`): non-undoable commands do **not** bump (`:105-112`); exact clip capture bumps only when `finish_clip_edit` is `Some` (`:173-185`); snapshot path bumps (`:187-193`); batch members do not, `end_batch` bumps once (`:509`); undo/redo bump (`:553,562`); cancel-restore bumps (`:530`); `replace_project` bumps (`:607`).

Two holes follow: non-undoable **content** commands mutate without a bump; a reduce returning `true` with no history edit also skips it. Conversely `SET_ZOOM`, `SET_MARK_IN`, `SET_TOOL`, `SET_LAYOUT` are undoable in Rust (bump + snapshot) while TS classifies them UI-only via `isUiOnlyChange` (`store.ts:43-52,372-378`).

Contract: one shared `OperationClass { Content, PersistentUi, TransportMirror, NonUndoableContent, ProjectLifecycle }` derived from *what changed*, not command identity. `PersistentUi`/`TransportMirror`: no history, no bump. `Content`: history **and** bump, or reject before mutation (the `finish_clip_edit == None` case may not silently skip either). `NonUndoableContent`: explicit lifecycle policy, still bumps. `ProjectLifecycle`: clears history, advances epoch, bumps.

No debug-only protection: `HistoryLineage { epoch, lineage_revision }` is checked on every content mutation - normal dispatch mismatch rejects with `StateDiverged`; replacement/restore atomically clears history, advances `ProjectEpoch` and resets lineage; UI/transport never interact with it. Required tests: transport/UI commands leave revision and lineage unchanged; source-marker edits bump without history; failed reduces leave both unchanged; replacement advances the epoch.

#### 4.16.3 Blocker 3 — receipt idempotency

No cross-language byte hash. Receipt key is `(ProjectEpoch, TransactionId)`; the frontend generates the UUID. Rust records `base: RevisionFence`, `command_tag` and a **Rust-side** `payload_digest` computed after deserialization with a deterministic encoder (TypeScript never computes it). Resubmission with a matching key/fence/tag/digest returns the recorded outcome without re-applying; any mismatch returns `IdReused` and applies nothing. Lookup is `octavius_transaction_status(transaction_id)` with no hash parameter.

Retention is bounded and cleared on epoch change. `Unknown` is explicitly ambiguous (never submitted, evicted, or lost on restart), so recovery **resynchronizes from the canonical envelope** and reports "state resynchronized" - never "command failed". Id reuse after eviction is undetectable; UUID uniqueness within an epoch is the caller's documented obligation.

#### 4.16.4 Blocker 4 — batch staging end-to-end

```text
octavius_dispatch(cmd)
  ├─ batch_depth == 0 → normal path
  └─ batch_depth > 0 → stage_member(cmd)
        overlay = ProjectOverlay { base: &Project, journal }
        reduce(&mut overlay, cmd)      // reads fall through to base
        Ok  → journal.append(mutations) // field-family uniqueness checked
        Err → batch.poison(reason)
  end_batch (depth 0)
        ├─ poisoned → Rejected, overlay dropped, project untouched
        ├─ validate aggregate + inverse from journal
        └─ publish once: project, history, revision, receipt
  cancel / expiry → drop overlay (exact pre-batch state by construction)
```

Resolutions: members are intercepted before mutation; later members see earlier staged edits through the overlay; validation runs against the overlay and the aggregate; the TS optimistic mirror never reads the overlay; nested batches share the outermost identity/base/deadline and only depth 0 publishes; a member failure poisons the batch; a second mutation on the same field family is rejected at stage time; cancel/expiry restore is free because nothing published, so `cancel_batch(restore)` collapses to `cancel_batch()`.

Clone contradiction: the existing `batch_before` clone exists only because members mutate live state and the history fallback needs a pre-image. Under staging, rollback needs no clone, and the journal-derived inverse removes the fallback's need for one; the snapshot remains an explicitly marked legacy fallback until the migration step.

#### 4.16.5 Blocker 5 — playback-rate semantics classified, not decided

Grounded matrix:

| Case | Video | Audio | Preview |
|---|---|---|---|
| No speed track | `max(0.0625,(tr/100)·b)` | same | same |
| One-key `timeRemap` | **ignores track**, uses static | **uses key** | static |
| Multi-key `timeRemap` | integrates `p(t)` only; `b` ignored | integrates `(p(t)/100)·b` | unsupported |
| Static `b` + multi-key | `b` ignored | included | included |
| Keyframed `playbackRate` | ignored | evaluated | ignored |
| Negative/zero | `max(0)` then floor | same | `b==0` → 1.0 |
| Reverse | mirrors after map | **ignored** | not in scalar path |
| Trimmed | display-relative | post-trim (shifted by `trim.from`) | display-relative |

Three behaviours stay distinct: **legacy** (frozen per consumer), **canonical** (proposed `r(t)=clamp(max(0.0625,(p(t)/100)·b))`, with invalid-value policy and an upper clamp that is currently undefined - proposal 16.0), and **migration** (project-level semantics version or data scan, persistence owner). Until the owner decides, the interface returns `RateResolution::Legacy { video, audio }` or `Canonical(f64)`, and O-9 is widened to the whole matrix. New: **O-14** canonical formula + upper clamp; **O-15** migration mechanism.

#### 4.16.6 Blocker 6 — source-time units

`SourcePosition { media: SourceTick, trim_from: SourceTick, direction: PlaybackDirection }`, with `media_ms()` as an explicit lossy accessor. `SourceMs(f64)` exists only at protocol/decoder boundaries with one checked `to_tick()`. Ticks internally; no tick-typed field named `_ms`; NaN/∞ rejected before the decoder; the decoder keeps its own frame-selection responsibility.

#### 4.16.7 Blocker 7 — keyframe time domains

Distinguished: `Keyframe.time` (clip-local composition ms, persisted), handles (normalised control points, may exceed `[0,1]`), and transition pre-roll (derived, not a key). Negative key times are **invalid but recoverable legacy data**: preserved on load (never mutate user data), track marked `NeedsRepair`, sampling remains defined, edit commands refuse to write them, UI offers explicit repair. Write range: `[0, Tick::MAX ms]`.

Equality is a true 4-ULP distance:

```rust
fn ulp_key(x: f64) -> i64 { let b = x.to_bits() as i64; if b < 0 { i64::MIN - b } else { b } }
fn same_key_time(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && ulp_key(a).abs_diff(ulp_key(b)) <= 4
}
```

`-0.0` normalises before comparison. At 9.08×10⁹ ms, four ULPs is ≈8.1×10⁻⁶ ms; at the full i64 range ≈3.2×10⁻⁵ ms. This is an exact ULP comparison, not a relative-epsilon policy.

#### 4.16.8 Blocker 8 — grounded transition invariants

- **T3a geometry (corrects Rev 3):** interval defined solely by the outgoing clip - `IN=[display.from,+d]`, `OUT=[display.to−d,display.to]`, `BETWEEN=outgoing exit ± d/2` by alignment (`model.rs:448-471`). Incoming never affects geometry. The earlier "BETWEEN at outgoing exit and incoming entrance" is withdrawn as geometry.
- **T3b retarget roles:** entrance/exit mapping (`transition_retarget.rs:33-40`).
- **T4:** for any clip and evaluation time, at most one transition window contains it. The evaluator `break`s on the first containing window (`clip_eval.rs:52-87`), so overlapping windows are a validation error, not an iteration-order resolution.
- **L5:** a locked linked track currently yields a warning and broken linked sync (`scope.rs:82-90`). Policy: reject by default; breaking sync requires explicit `BreakLinks` confirmation.
- **Slip:** ids preserved, but handles change; re-clamp to refreshed handles, remove below the minimum, warn in the plan; reverse/retimed use the single rate authority.
- **Unmerge:** `merged_clip_data` stores full child clips (`model.rs:166-167`; `clips.rs:616`) and unmerge restores them verbatim (`clips.rs:84-87`), fail-closed on transition ambiguity (`:48-61`), so group restoration is supported for children. But the merged clip takes `first.link_group_id` (`clips.rs:608`) while TS sets none. Rule: merge requires all children to share one group or clears the merged group; a merged clip never advertises a partial group.

#### 4.16.9 Blocker 9 — colour

Volume A defines representation and transport only: `KeyframeColor { space: ColorSpaceTag, alpha: AlphaTag, rgba: [f64;4] }`, with interpolation delegated to a colour-owner function `lerp_color`. Until it exists, colour tracks hold exactly or are `Unsupported` - no silent per-channel guess. The earlier claim that SrgbEncoded/Straight preserves current behaviour is withdrawn; O-10 remains open, and the rendering/colour architecture is untouched.

#### 4.16.10 Open register after 3.2

O-1…O-13 remain as in §4.15.8, plus **O-14** (canonical playback-rate formula and upper clamp - blocking) and **O-15** (speed-semantics migration mechanism - blocking).

**Gate 1 remains closed.** Revision 3.2 corrects the nine blockers at contract level, but O-14/O-15 are product/compatibility decisions, and O-1/O-2/O-3/O-6/O-9/O-10/O-13 still need source reads, project data or an executed build. Implementation remains unauthorised and Volume B unstarted.

---

---

### 4.17 Revision 3.3 (2026-12-21) — correction notes after the Revision 3.2 review

> **Status:** Revision 3.2 remains in this record but is **not approved**. Revision 3.3 is the current correction set. Gate 1 remains closed; implementation is unauthorised and Volume B is unstarted.
> **Mode:** read-only design correction. No repository source was modified.

#### 4.17.1 A — Non-undoable content and history safety

Grounded: a snapshot undo replaces the whole project (`history.rs:679-687`) and stores the current project as the redo entry (`:696-703`), so content changed outside history is erased by undoing past it; updating the lineage does not help.

Required treatment per persistent content mutation (exactly one): (1) undoable validated inverse; (2) explicit history barrier; (3) invalidate/clear the affected lineage with an epoch advance; (4) scoped inverse migration preserving unrelated changes.

Decision: source-marker and media-asset-review commands become **undoable now** with typed inverses (`SetSourceMarker { id, before, after }`, `SetMediaAssetReview { id, before, after }`). A `Barrier { transaction, reason }` entry remains for any future non-invertible content mutation, and `History::undo` returns `BlockedByBarrier` instead of crossing it.

`Project.ui` is not automatically non-content. The only grounded transient set is what the VCS strips (`canonical.rs:16-43`): `playheadTime, isPlaying, playbackRate, zoom, scrollX, scrollY, selection, activeTrackId, displayProgressModal, exporting, exportProgress/Stage/Detail/ElapsedMs/EstimatedMs/TotalFrames/CurrentFrame/Output, drawerOpen, controItemDrawerOpen, showMenuItem, showControlItem, showToolboxItem, floatingControl`. Everything else in `ui` (`markIn`, `markOut`, crop, tool, layout, guides) is content identity and follows content rules:

```rust
pub enum UiClass { Transient, ContentIdentity }
```

Transient changes: no history, no content revision, no lineage effect. Content-identity changes: same rules as any content mutation.

#### 4.17.2 B — Snapshot synchronization model

Grounded: `AppState.store: Mutex<Store>` (`state/core.rs:56`); `Store` owns `project: Project` by value.

- `Store::snapshot(&self) -> ProjectSnapshot<'_>` borrows through the `MutexGuard`; the guard must outlive the snapshot (`let snap = state.store.lock().snapshot();` fails to compile, `E0716`).
- `ProjectSnapshot` is **not `Clone`** and never owns the project.
- Fence and project are read from the same `&self` under one guard, so they cannot tear.
- Planning happens while holding the guard; acceptable only while planning is O(affected). If measured latency demands more, `ProjectSnapshot { fence, project: Arc<Project> }` with copy-on-write publication (O(1) capture, planning outside the lock, commit re-checks the fence) is the alternative - a measured decision, not the default.
- A `trybuild` compile-fail test pins that a snapshot cannot outlive its guard.

#### 4.17.3 C — Receipts, restart and epoch

- Digest determinism is unproven until `EditorCommand` is inventoried field by field (unordered collections, non-finite `f64`, `Option`). Any `HashMap` is sorted explicitly; non-finite values are rejected before digesting. **O-16.**
- Restart: an in-memory edit may be unpersisted. After restart every transaction is `Unknown`; the contract resynchronizes and reports "state resynchronized", never success or failure. The persisted boundary belongs to the persistence workstream. **O-18.**
- Epoch: `Uuid::new_v4()` at `Store::new` and on every load/replace/restore; never persisted, never derived, never reused. A reconstructed store therefore always has a fresh epoch and stale commands cannot match. No epoch exists today; this is a target.

#### 4.17.4 D — Batch overlay feasibility

Grounded: `pub fn reduce(project: &mut Project, cmd: EditorCommand) -> bool` (`reduce.rs:25`). An overlay cannot be passed without a trait-generic reducer (touching every reducer arm) or materializing a full `Project`.

Incremental plan:
- **Phase 0 (compatible now):** members run on the live project under the store lock with publication suppressed - no history entry, no revision bump, no event per member. Exact inverses are accumulated. `end_batch` validates and publishes once. `cancel/expiry` applies inverses in reverse, or restores `batch_before` and poisons the batch when an inverse is missing or a member panicked.
- **Phase 1 families:** keyframe-track commands, mask commands, transition commands, marker commands.
- **Phase 2** (a reducer abstraction) is a **REPLACE** decision for the reducer architecture, not part of Volume A.

#### 4.17.5 E — Merge and slip

- **Merge:** all children share one group → preserve and validate the linked members; all unlinked → merged clip unlinked; mixed → **reject** (`LinkedGroupConflict`) unless the user explicitly invokes a supported unlink operation. The 3.2 rule "clear the merged group" is withdrawn because it violates L3.
- **Slip:** a warning is not authorisation to delete a transition. The planner returns `NeedsTransitionRemoval { transitions }`; the command is rejected unless an explicit user-confirmed `allow_transition_removal` flag is supplied, and slip plus deletion commit atomically or not at all.

#### 4.17.6 F — `SourceMs` rounding contract

`SourceMs(f64) -> SourceTick`: reject NaN/±∞; multiply by `TICKS_PER_MS` and round **half away from zero** (the existing `Tick::from_millis_f64` rule, `time.rs:36-38`); negative values use the same symmetric rounding and their legality is a domain decision; overflow is checked against `i64` bounds including rounding (`TemporalOverflow`). Round-trip is exact only while `|tick| ≤ 2^53` (≈9.85 h at 254,016,000,000 ticks/s) and explicitly lossy beyond that. `SourceMs` is a decoder boundary type, never stored, and is not frame-quantized.

#### 4.17.7 Open register additions

| ID | Item |
|---|---|
| O-16 | Verify every `EditorCommand` field for digest determinism (maps, floats, options) |
| O-17 | Classify every `Project.ui` field as transient vs content identity |
| O-18 | Restart/persistence boundary for receipt ambiguity (with the persistence owner) |
| O-19 | Batch inverse-capture migration families and acceptance evidence |

#### 4.17.8 Gate status

**Gate 1 remains closed.** A–F are corrected at contract level; O-1…O-19 still include decisions and measurements that cannot be closed by inspection alone. No implementation is authorised.

---

---

### 4.18 Revisions 3.4–3.7 (2026-12-21) — final Volume A closure cycle

> **Status:** 3.4–3.7 were delivered during the design-only correction cycle. 3.7 is the final targeted pass. Gate 1 is **not** passed. Revision 3.2 remains in this record but is not approved; 3.3–3.7 supersede it as the current correction set.

#### 4.18.1 Revision 3.4 — six blockers after 3.2

- **History safety.** Grounded: snapshot undo replaces the whole project (`history.rs:679-687`) and stores the current project as the redo entry (`:696-703`), so content changed outside history is erased by undoing past it; updating the lineage does not help. Every persistent content mutation now needs exactly one treatment: undoable validated inverse, explicit history barrier, lineage invalidation with epoch advance, or scoped inverse migration. Source-marker/review commands become undoable with typed inverses. A `Barrier { transaction, reason }` entry remains for future non-invertible content; `History::undo` returns `BlockedByBarrier` instead of crossing it.
- **`Project.ui` is not automatically non-content.** The only grounded transient set is what VCS strips (`canonical.rs:16-43`): `playheadTime, isPlaying, playbackRate, zoom, scrollX, scrollY, selection, activeTrackId, displayProgressModal, exporting, exportProgress/Stage/Detail/ElapsedMs/EstimatedMs/TotalFrames/CurrentFrame/Output, drawerOpen, controItemDrawerOpen, showMenuItem, showControlItem, showToolboxItem, floatingControl`. Everything else in `ui` follows content rules. `UiClass { Transient, ContentIdentity }`.
- **Snapshot synchronization.** `AppState.store: Mutex<Store>` (`state/core.rs:56`); `Store` owns `Project` by value. A borrowing `ProjectSnapshot` is tied to the guard (`state.store.lock().snapshot()` fails to compile, E0716), is not `Clone`, and cannot outlive its lock; planning happens under the guard, or a measured `Arc<Project>` copy-on-write alternative is used.
- **Receipts.** Digest determinism requires a field inventory (**O-16**); after restart every transaction is `Unknown` and the contract resynchronizes rather than claiming success or failure (**O-18**); the epoch is a fresh `Uuid::new_v4()` at `Store::new` and every project swap, never persisted, derived or reused.
- **Batch overlay.** Grounded: `reduce(project: &mut Project, cmd)` (`reduce.rs:25`), so an overlay cannot be passed without a trait-generic reducer. Incremental plan: Phase 0 suppresses publication on the live state and accumulates exact inverses; Phase 1 extends inverse families (keyframe, mask, transition, marker); Phase 2 (reducer abstraction) is a **REPLACE** decision outside Volume A.
- **Merge and slip.** Merge rejects mixed link groups instead of silently clearing the group (the 3.2 rule violated L3). Slip transition removal requires explicit user-confirmed approval and commits atomically with the slip.
- **`SourceMs`.** Half away from zero (existing `Tick::from_millis_f64`, `time.rs:36-38`), finite and overflow checks, exact round-trip only while `|tick| ≤ 2^53` (≈9.85 h), explicitly lossy beyond.
- Open additions O-16…O-19.

#### 4.18.2 Revision 3.5 — final acceptance corrections

- **Option B accepted** for batch isolation: a committed read state plus the working state. Option A alone was rejected because it isolates by denial and cannot serve preview, transport, save or VCS.
- `Store.project` becomes private; accessors `committed()`/`admit()`; owner identity is a `BatchId` (not a thread id); save/export/VCS/recovery read committed state; the committed copy is the existing `batch_before` clone repurposed, so no new peak memory; rollback is restoring committed.
- **29 production files that lock the store** inventoried by role, including `commands/vcs.rs` 16, `commands/dispatch.rs` 12, `state/transport.rs` 11, `commands/media.rs` 11, `commands/project.rs` 9, `commands/export.rs` 6. Mixed files still need per-site classification (**O-20**).
- **Nested batches:** one owner; an inner end never publishes; an inner failure poisons the whole batch; an inner cancel never closes the outer batch; inner `cancel(restore)` is unsupported in Phase 0.
- **`Project.ui` matrix:** 52 fields with independent columns (persisted, VCS identity, content revision, undoable, snapshot-restored, affects editing/rendering). Persistent preferences require undo masking (copy non-content UI from current state onto the restored snapshot). O-17 (marks), O-21 (VCS identity of preferences) and O-22 (consumer trace) remain open.
- **Transition approval becomes server-issued:** Rust registers a pending approval and returns only its id; confirmation revalidates the fence, operation, transition set and plan digest, then consumes it.
- Source-time boundary test register added. Verdicts: architecture not declared ready; implementation readiness not established; Gate 1 not passed.

#### 4.18.3 Revision 3.6 — correctness corrections

- **Transient mirroring.** The 3.5 mirror computed the next UI from committed state and assigned the whole `UiState` into working state, which could overwrite a batch owner's uncommitted fields (e.g. `mark_in`). Replaced by typed field-scoped `TransientUiDelta` variants applied to both states, with the preservation/cancel regression test.
- **`committed()` ownership.** `pub fn committed(&mut self) -> Result<&Project, BatchError>`: recovery mutates before the returned borrow, which is tied to the guard. Grounded correction: `AppState` uses `parking_lot::Mutex` (`state/core.rs:53-56`), which has **no poisoning**; the 3.5 poisoned-mutex claim is withdrawn. Abandoned batches are recovered at the next access.
- **Lifecycle interaction.** A table of reject/abort behaviour for load, replace, VCS restore, historical preview swap, recovery restore and shutdown. (3.7 corrects the rollback/lifecycle conflation.)
- **`SourceTick` bounds.** Grounded: `Tick(pub i64)` with `MAX = i64::MAX/4`, `MIN = i64::MIN/4` (`time.rs:26-33`), unused anywhere in `octavius-core`; `from_millis_f64` casts with `as i64`, which **saturates**. `SourceTick` shares the bounded domain `[Tick::MIN, Tick::MAX]`; conversion must reject before casting. Signed-magnitude half-tick matrix defined.
- **Approval atomicity.** The pending-approval map lives inside the same `Store` protected by the same mutex, so lookup, validation, consumption and commit are one critical section.
- Verdicts: architecture nearly ready for a Gate 1 decision; implementation readiness not established.

#### 4.18.4 Revision 3.7 — final rollback and publication consistency

- **Rollback vs lifecycle.** Two separate operations. `rollback_batch` (normal cancel, timeout, owner disconnect, poisoned rollback) restores the working state from committed and **preserves** epoch, content revision, history, valid pending approvals and mirrored transient changes. `replace_project_lifecycle` (load/new/replace, VCS restore, historical swap, recovery restore) **advances** the epoch, establishes the new lifecycle revision state, and clears history and approvals. The epoch identifies a project instance; a rollback returns to the same instance, so outstanding commands and approvals remain meaningful. User-initiated lifecycle operations while a batch is open are rejected with `BatchInProgress`; system/historical ones roll back first and then replace.
- **Panic/poison.** RAII `MemberGuard` poisons the batch during unwinding, independent of `catch_unwind`; poison is checked **before** the deadline on every `committed()`/`admit()`; a poisoned batch can never reach `end_batch` publication; `catch_unwind` is an optimisation, not the guarantee.
- **`SourceTick` conversion.** Check the **rounded** value in the `i128` integer domain against `Tick::MIN/MAX`; a float comparison would wrongly accept 2⁶¹ because `Tick::MAX as f64` rounds up. Boundary tests include values whose unrounded product is in range but whose rounding crosses the domain.
- **Approval finalization.** All fallible work (lookup, fence/operation validation, plan recomputation, transition-set verification, candidate and inverse construction, final validation) precedes one infallible finalization under the store lock (swap project, push history, bump revision, write receipt, remove approval). Capacity is reserved beforehand. An approval cannot be lost without a corresponding successful transaction; residual OOM in the finalization is process-fatal and documented.
- Verdicts: architecture **ready to be submitted for an explicit Gate 1 decision** (remaining blockers are decisions and measurements, not architecture); implementation readiness **not established**; Gate 1 **not passed**.

---

## 5. Volumes B–F

Pending. Each will follow the same structure (scope, existing map, target architecture, data
contracts, execution flows, reference implementation, invariants, failure handling, migration,
acceptance criteria, forbidden patterns, problem records, open items).

| Volume | Domain | Key questions it must settle |
|---|---|---|
| B | Media management | One authoritative library; content identity; metadata/indexing; relink/offline recovery; proxy lifecycle; cache invalidation and GC |
| D | Native infrastructure | Typed error envelope; worker supervision; shutdown coordination; cancellation/timeout semantics; resource ownership |
| C | Interchange | Canonical sequence representation; XMEML import; OTIO pilot; feature classification; round-trip fidelity |
| E | Packaging & security | One reproducible pipeline; runtime dependency resolution; WebView2; CSP; filesystem authority; upgrade/rollback |
| F | CI & release | Windows-native gates; engine/shell verification; integration tests; release artifact verification; clean-machine install |

---

## Appendix A — Benchmark programme (from the audit)

Legend: **Host A** = 8 GB / GTX 1650 machine (compatibility target); **Host B** = Tier B
workstation for competitive performance.

| ID | Octavius today (evidence) | Reference capability | How to measure | Host |
|---|---|---|---|---|
| TL-01 | trim/split/ripple/overwrite implemented; roll/slip/slide unreachable; insert no command | Resolve: 7 edit types + roll/ripple/slip/slide trim | 20 tracks / 500 clips / 1,000 keyframes / 120 ops; project-JSON diff + p50/p95/p99 latency | correctness A, perf B |
| TL-02 | undo/redo 120 steps / 64 MiB; snapshot cost ~0.8 MB/project; UI-only noise | Resolve/Premiere multi-track undo, linked clips | 120-op then full undo/redo exactness; memory peak; linked-clip invariants | A |
| TL-03 | rational time exists; model f64; float fps at edit boundaries; ~3.6 ms drift/hour | frame-exact at all broadcast rates | Cut positions at frame boundaries after 1 h and 10 h at 23.976/24/25/29.97/30/50/59.94/60 | A |
| TL-04 | structured keyframes; 13/7/ner_curves vocabularies; core sampler drops preset params, O(n log n) | Resolve keyframe/curve editor | Interpolation parity across vocabularies; 10k-key evaluation cost | A |
| MM-01 | strong ingest; duplicate rows; no index | Premiere Ingest / Resolve Clone | Import 1,000 mixed assets incl. duplicates, renamed/moved dirs, corrupt files | A (scale may need B) |
| MM-02 | ffprobe fields parsed then discarded; `probe: None` | Metadata panel | Probe accuracy vs raw ffprobe; unknown-value behavior | A |
| MM-03 | flat folders; filename search; ephemeral bins | Media Pool / Smart+Power Bins | Bin/search retrieval tasks on 1,000 assets | A |
| MM-04 | TS per-row upload-only relink; no native command | Locate/directory relink | Offline detection + relink 100 missing files incl. directory search | A |
| MM-05 | **absent** | Proxy generate/attach/toggle | 4K H.264/HEVC proxies at multiple resolutions; frame/timecode fidelity; toggle identity | pilot A, qualify B |
| MM-06 | no watcher, no hash verify, no GC, no cascade | Media management | Move/modify/delete/duplicate scenarios; storage reclaimed | A |
| IX-01 | XMEML export only | Resolve OTIO/AAF/EDL/XML; Premiere FCP XML/AAF/EDL | Export formats; import into real NLEs; OTIO round-trip | B (NLE required) |
| IX-02 | no round trip | Full round-trip fidelity | 10-min multi-track sequence w/ trims, speed, markers, transitions → NLE → back → diff | B |
| APP-01 | 272 commands; four error channels; dispatch correctness unit-tested | Professional command reliability | Dispatch correctness/errors/cancel/timeout matrix | A |
| APP-02 | lifecycle gaps; no shutdown; unguarded panics | App stability | Kill/restart/shutdown/leak probes; panic injection | A |
| PKG-01 | two paths; FFmpeg mismatch; no WebView2; dev CSP; unsigned | Professional installer | Clean Win10/Win11 VM install, offline launch, upgrade/downgrade/rollback | A (VM) |
| SEC-01 | strong path guards; SSRF redirect/authority bypass; dev CSP in release | Hardened desktop app | Traversal/junction, malformed IPC, SSRF redirect vectors, CSP verification | A |
| CI-01 | no Windows job; shell/engine/editor ungated | Reproducible release | Reproducible build + artifact hash + release gate | A |

Stress fixtures to build: 20-track/500-clip/1,000-keyframe/120-op timeline; 1,000-asset media set
with duplicates, renames, moves, unsupported and corrupt files; 4K originals + multi-resolution
proxies; 10-minute multi-track interchange sequence; malicious path/traversal/symlink/malformed
IPC/SSRF fixture set.

Rules: matching hardware and app versions for competitor scores; record published PugetBench
scores and their references; run the same workload in Octavius on Host B; separate
cold/warm/sustained; never invent professional latency numbers. Do not run Resolve's PugetBench
on Host A (below published minimums).

External reference status: the Resolve Edit capabilities and PugetBench's existence/host-app
methodology were verified live from official pages in this campaign. The PugetBench run-variation
percentages and the 4K Null Encoder detail are user-stated, not independently verified here.

---

## Appendix B — Aggregate decision register (from the audit)

| Decision | Subsystems / items |
|---|---|
| **KEEP** | Rust single-writer kernel; history design; epoch cancellation; bounded media lanes; scheduler/still lifecycles; watchdog; preview ring; ingest integrity; ffprobe parser; project-scoped source resolution; waveform cache; staging sweep; VCS media validation; capability-token I/O; path guards; credential vault; cargo-deny policy; GStreamer fail-closed discovery; bridge-wiring gate; vendored-deps gate; committed lockfiles; XMEML export; TransferPlan/manifest architecture; SRT captions; release-script preflight; cpal fork |
| **REPAIR** | No-op honesty; roll/slip/slide; `commit_trim`; `is_undoable`; keyframe sampler; bake boundary/groups/references/placeholder; classifier/writer contract; XMEML semantics; FCPXML relabel; EDL; connector runtime; test evidence; manifest honesty; probe metadata persistence; duplicate assets; cascade delete; media GC; relink; full-hash filenames; provider invalidation; smart bins; mediaAssets indexing; empty probe; kind classifier; probe debug/doc; thumbnail wiring; waveform LRU; shutdown token; holder shutdown; exit path; unguarded workers; panic visibility; resource sampler; dual invalidation; frame-stream accounting; spawn_blocking misuse; sync-heavy commands; render worker split; `media.rs` split; timeout semantics; raw-path policy; VCS error typing; duplicate `cfg`; FFmpeg layout; SSRF redirect/authority; CSP; WebView2; version/upgrade; HKCU keypath; capability grant; asset scope; FFmpeg licence; stale docs; PATH staging; frontend rebuild; editor typecheck; canonical-parity holes; perf budget; path filters; pinning; export lockfile; stale ignore path; CI hardening; baseline reconciliation; bare `#[ignore]` |
| **CONSOLIDATE** | timebase derivations; two rational types; TS/Rust reducers (long term); ripple-delete twins; keyframe sampler authorities; interpolation vocabularies; legacy keyframe/marker maps; one media library model; unwired `AssetRegistry`; search implementations; thumbnail pipelines; Pexels providers; one snapshot type; one export entry point; one packaging pipeline; one error envelope; one TS gesture-mirror primitive; one `install_project`; shell dispatch module split; three Cargo workspaces |
| **REMOVE** | `OverwriteClip` dead variant; `UiState` manual fallback; dead bake/naming/`wordLevel`/marker-placeholder surface; `filter_media_rows`; unused native thumbnail if not wired; Slint-era port (coordinator confirmation); hard-coded GStreamer dev path; 955 MB `packaging/output.msi`; `verify/` junk probes |
| **REPLACE** | TS per-row relink → native relink workflow; Ubuntu-only native CI model → Windows runner; shell-never-compiled → Windows compile+test |
| **ADOPT** | Exact `FrameRate` at edit boundaries; proxy media system; metadata model + search index; media consolidation/backup; timeline import (XMEML first); automated hash verification; code signing; release CI; real unwired gates |
| **PILOT** | Proxy generation on 4K; source Insert/Overwrite UI; engine CI subset; job-object extension; clean-VM release matrix; OTIO interchange hub |
| **DEFER** | f64-ms wire format migration; reducer deletion until parity harness + cutover; VCS product decision; dead command surfaces; resource governor ownership; timecode/waveform sync; multicam; persisted offline state; source-resolution unification; AAF/OMF; cross-OS packaging/signing purchase; archive scaling |

Decision integrity: no `PROPOSED` entry was promoted. R-12 (remove TS reducer twin), R-14 (OTIO),
R-15 (proxies), R-17 (CI gates) remain proposals; this audit supplies evidence for them but does
not approve them. No accepted decision (AD-01…AD-16) was reversed. FilmCraft-derived code,
RNNoise and other adopted components are not recommended for removal without provenance/usage
verification and human approval (AD-05).

---

## Appendix C — Campaign evidence limits

- No build, test, benchmark or clean-machine run was performed for the audit or this
  specification. Behaviour statements are source-derived.
- Premiere/Resolve acceptance of the generated XMEML is unproven.
- CSP enforcement inside a packaged WebView is inferred from configuration.
- The bake camelCase/snake_case mismatch is a static conclusion.
- No latency, memory or throughput number exists yet; Host B is required for competitive
  measurement.
- The 8 GB host cannot run the full playback suite single-process and cannot run Resolve's
  PugetBench configuration; it is a compatibility target, not the benchmark platform.
