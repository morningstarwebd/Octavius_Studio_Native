# Octavius Studio VCS — Phase 3, Item 13: Markers — Implementation Report

**Date:** 2026-11-09 · **Scope:** Timeline markers (`Project.timeline_markers: Vec<TimelineMarker>`) — project-global scope; all fields owned here.
**Status:** IMPLEMENTED; **NOT independently audited** (Item 13 audit runs next). Acceptance remains the user's call. HEAD `189f806e`; uncommitted.

---

## 1. Ownership boundary (as required by the user)

1. **Marker identity & collection ownership:** `project.timeline_markers` — membership-presence keyed on `id`. Serialized order canonical: sorted by `(time_ms, id)` (tie-break fix added; `time_ms` equal entries previously ordered arbitrarily).
2. **Sequence vs project scope:** **Project-global is the only scope in the model** — `Sequence` carries no marker list. No Sequence-scoped ownership invented.
3. **Time representation:** `f64` milliseconds (`time_ms`, optional `end_time_ms` duration). NOT rational — deliberately not SequenceTimebase ticks.
4. **Duration, color, label, notes, metadata:** all fields owned here — `label`, `time_ms`, `end_time_ms` (optional), `color` (typed `MarkerColor` enum, color1..color10 — matches TS union exactly), `type` (free-form string in both model and fixture — `"comment"` appears there; TS `sequence|clip` union is UI-helper-only and deliberately NOT enforced), `notes`, `clip_id`.
5. **Identity & ordering:** id-keyed membership; output deterministic `(time_ms, id)`; no id is assigned by the engine.
6. **Merge behavior:** membership presence at entity level; per-field presence merge with typed `timeline_marker.<field>` conflicts; delete-vs-modify raises entity-level `ModifiedDeleted` conflict, contested marker OMITTED from merged candidate (publication blocked) — consistent with media assets behavior.
7. **Clip-linked markers — exist.** `clip_id: Option<String>` ties the marker to a clip. `clip_id` is owned HERE (clip record itself remains ClipAdapter territory). `MARKER_REFERENCE_DANGLING` (Error): marker referencing an absent clip fails publication. Deletion NEVER silently orphans a clip-linked marker. Cascade-deletion of user markers deliberately NOT implemented.
8. **Deletion and restoration:** delete-vs-modify = typed conflict; resolution via resolver arms (media_asset/timeline_marker paths, fail-closed for other kinds — F-12 unchanged). restore through the engine's snapshot path; `plan_restore` contract-only (F-4 ratified Option A).
9. **Dependencies:** markers depend on referenced clips — `dependencies()` now emits a `Custom("clip")` dependency with `path_or_uri = clips/<clip_id>` for each clip-linked marker.

`project.markers` — NOT owned. Dead/legacy `HashMap<String, Value>` the reducer clears on marker-clear actions but never writes and nothing reads. Preserved verbatim; no adapter claims it (matching folders/uploads/assets precedent).

## 2. What was built

**`MarkerAdapter`** (id `markers`, 8 owned paths) — 15th canonical adapter:

- `project.timeline_markers` (collection, OrderedEntityList)
- `timeline_marker.label time_ms end_time_ms color type clip_id notes` (7 scalar fields; presence merge)

**Gate validation (Error, publication blocked):** `MARKER_ID_EMPTY`, `MARKER_ID_DUPLICATE`, `MARKER_TIME_INVALID` (non-finite/NaN time; `end_time_ms` present must be finite and ≥ `time_ms`), `MARKER_REFERENCE_DANGLING` (clip-linked markers must reference an existing clip).

**Merge** (`merge/markers.rs`): membership presence; per-field `merge_scalar` at `timeline_marker.<field>` (mandatory fix — pre-13 notes/color/type/clip_id/end_time_ms diverged silently dropping theirs); output sorted `(time_ms, id)`; legacy `project.markers` unchanged (opaque, per F-4/F-12 policy); `timeline_marker.label`/`time_ms` paths and `MarkerColor` type are typed and unchanged for compatibility with existing merge tests (`merge/media_marker.rs` remains green).

## 3. Files created / modified

### New
`schema/markers_schema.rs` (~95), `merge/markers.rs` (~62), `adapter/markers.rs` (~250), `tests/marker_adapter_test.rs` (~200), `tests/durability_item13_test.rs` (~160)

### Modified
`schema/mod.rs`, `adapter/types.rs`, `adapter/mod.rs` (15th registration), `lib.rs`, `merge/mod.rs` (marker merge routed to module; TimelineMarker import dropped), `schema/project_schema.rs` (manifest-lite annotation), 9 adapter test files (registry pin 14→15)

## 4. Tests & exact results

| Command | Exit | Result |
|---|---|---|
| `cargo test -p octavius-vcs --test marker_adapter_test --test durability_item13_test` | 0 | **10 + 4 passed; 0 failed** |
| `cargo test -p octavius-vcs -p octavius-core -p octavius-format` | 0 | **617 passed; 0 failed** (vcs 386, core 219, format 12) |
| `python check_line_limits.py` | 0 | 180 scanned; 171 compliant; **9 warnings** (unchanged grandfathered set); **0 violations** |

## 7. Audit outcome (independent audit PASS WITH ADVISORIES, 2026-11-09) — corrections closed same-day

`PHASE_3_ITEM_13_INDEPENDENT_AUDIT.md`: **PASS WITH ADVISORIES** (no CRITICAL/HIGH). Same-day closure:
- **F-3** — merge conflict path for the marker `type` field corrected to `timeline_marker.type` (matches schema path + resolver arms); regression test added pinning the path.
- **F-4** — reverse delete-vs-modify direction now test-asserted (mirror of media behavior).
- **F-1** — manifest-lite comment corrected: values stay `FullySupported` (the coverage-report test pins `project.timeline_markers | **Fully Supported** |`); annotation now says descriptors live in MARKER_SCHEMA.
- **F-5** — `MARKER_REFERENCE_DANGLING` is enforced at TWO layers (relationships arm precedes adapter validation at the gate); adapter-level rule retained as defense-in-depth; re-audit scope noted.
- Registry-count pins unchanged (15); tier-10 ordering unchanged — A3 invariant intact (see audit doc).

Measured after corrections: **618 passed / 0 failed**; line scan **180/171/9/0**.

## 5. Known limitations (honest)

1. **Not independently audited yet.** `PHASE_3_ITEM_13_INDEPENDENT_AUDIT.md` runs next.
2. `MARKER_TIME_INVALID` NaN branch is defense-in-depth: non-finite floats cannot survive the typed/serde boundary undetected; the live gate errors fire on negative time/range inconsistencies (reachable and tested).
3. Marker delete-vs-modify follows the engine-wide fail-closed membership rule (contested marker omitted; publication blocked) — resolution flips it via resolver arms (`timeline_marker` flat whole-entity arm exists in `resolve_scope.rs`; nested marker fields are not separately resolvable — same class as media nested paths, by decision).
4. Marker identity: timeline markers are un-unique-keyed in user space; gate duplicate-id rule covers collisions. Timebase is f64-ms — sub-millisecond precision claims are not made.
5. `project.markers` stays un-owned by design; markers whose `clip_id` references a deleted-and-recreated-with-same-id clip are considered "still linked" (id-keyed references are VCS-stable).

## 6. Git state

HEAD `189f806e`; uncommitted; nothing staged, committed, pushed.
