# ADR D-001 — Keyframe time domain

**Status:** Approved by owner with conditions (2026-11-27); implemented and unit-tested. No time representation migration or schema change performed. See `KEYFRAME_MODERNIZATION_CHECKLIST.md` for evidence.
**Date:** 2026-11-27
**Owner area:** keyframe system / time model
**Related:** `KEYFRAME_MODERNIZATION_SPEC.md` §13 D-001, `KEYFRAME_MODERNIZATION_CHECKLIST.md`

---

## 1. Decision in one paragraph

Adopt **clip-local composition time** as the single canonical clock for ordinary clip-attached keyframes, and keep its current wire representation (`f64` milliseconds measured from `clip.display.from`). Do **not** switch the universal keyframe clock to source-media time, timeline time, or integer ticks in this programme. `timeRemap` remains a **percent-speed track over clip-local time**; source-media time is a **derived evaluation output**, obtained by integrating that speed curve, and is never the stored clock for transform/opacity/effect/mask animation. Exact ticks and source-locked animation remain explicitly deferred with additive, opt-in fields only.

This formalizes existing behaviour. It requires **no project-file migration**, because no representation changes.

---

## 2. The three time domains

```text
TIMELINE TIME (absolute editing sequence)
   |  clip.display.from                     clip.display.to
   v  v                                     v
   +-----------------------------------------+------------------>
   |  CLIP-LOCAL COMPOSITION TIME  (canonical keyframe clock)
   |  0 .............. local 2000 ms ........| duration
   |                       ^                  ^
   |                       | key at local 2 s  |
   |                                          |
   |  derived at evaluation (source_time.rs):  |
   |    display_relative_ms  --timeRemap(%)----> SOURCE MEDIA TIME
   |                          --playbackRate---->
   |                          --reverse--------->
   |                          --trim.from offset>
   +-----------------------------------------+
```

| Domain | Definition | Used for |
|---|---|---|
| **A. Project / timeline time** | Absolute position in the sequence; `ctx.time_ms`, playhead, ruler | Timeline placement, transitions, project events |
| **B. Clip-local composition time** | `timeline_ms − clip.display.from`; clamped at 0. **Excludes `trim.from`.** | All ordinary keyframe tracks: transform, opacity, effect params, masks, `timeRemap` speed values |
| **C. Source-media time** | `trim.from + integral(speed over B)`; mirrored for reverse, clamped to `[trim.from, trim.to]` | Decoder seek, source-frame sampling, audio sample position |

Domain B is the only authored clock. Domain C is computed, never authored by ordinary keyframes.

---

## 3. Existing data structures and call-site evidence

### 3.1 Storage and wire

- `rust/engine/crates/octavius-core/src/keyframes.rs:74-107` — `Keyframe.time: f64`; no clock/tag field.
- `rust/export/crates/protocol/src/snapshot.rs:285-289` — export `Keyframe.time: f64`.
- `rust/export/protocol-schema/snapshot.schema.json:140-144` — schema pins `time` as number.
- `apps/editor-ui/src/features/editor/engine/keyframe-engine/part_01.ts:12-26` — comment: *"Times are clip-local milliseconds."*
- `apps/editor-ui/src/features/editor/engine/clip-time.ts:30-39` — *"the only valid timestamp domain for keyframes"*, `max(0, playhead − clip.display.from)`.
- `rust/engine/crates/octavius-app/src/keyframe_ops.rs:52-53` — *"`time_ms` MUST already be in the clip-local domain."*

### 3.2 Authoring sites (all domain B)

- Panels: `panels/components/effect-keyframe-control.tsx:141,155,166,174,187,209,237`; `transform-section.tsx:57-66`.
- Curve graph: `curves/graph/curve-tab.tsx:184-190` passes `timeMs` unchanged; graph x derives from key times (`curve-graph.tsx:265-266`).
- AI tools: `keyframe-tools.ts:101-109` validates against clip duration; `agent-tools.ts:133,171-195` builds speed ramps over `display.to − display.from`.
- Native IPC: `apps/desktop/src-tauri/src/commands/dispatch.rs:493-517` documents `timeMs` as clip-local.
- Store mirror: `use-keyframe-store.ts:488-514, 669-679, 768-790, 792-816`.

### 3.3 Evaluation sites (all domain B)

- Export: `rust/export/crates/evaluation/src/clip_eval.rs:158-175` — `clip_time_ms = ctx.time_ms − clip.display.from`, explicitly *without* `trim.from`; comment at `:160-168` warns that adding `trim.from` shifts every key on a trimmed clip.
- Effects: `effect_eval/bridges.rs:160,206`; transform: `clip_eval/transform.rs:21`; masks: `clip_eval/mask_anim.rs:39,43,121`.
- Audio automation: `rust/export/crates/audio/src/automation.rs:15-16,60-61` — *"Times are clip-local milliseconds."*
- Preview: `octavius-playback/src/scene/projection.rs:314,480-495,599-648` (`local_ms = time_ms − display.from` at `:637`), and `octavius-playback/src/keyframe_chain.rs:96-104` states preview and export use the same evaluator.

### 3.4 `timeRemap` representation

- `octavius-core/src/keyframes.rs:293-300` — `timeRemap`, label "Speed", default 100, range 0–1000, unit `%`.
- `engine/property-registry.ts:96` — same definition.
- `agent-tools.ts:171-176` — *"speed values are percentages (100 = 1x); sourceTime(t) = integral of speed/100 over display time."*
- `rust/export/crates/evaluation/src/keyframe_eval.rs:151-237` — `compute_source_time_at_frame_structured` integrates `value/100` over display-relative ms.
- `clip_eval/source_time.rs:24-50,52-155` — the single production mapper; `:77-101` integrates a keyframed speed LUT, `:103-119` applies static `playbackRate`, `:122-148` mirrors for reverse.
- TS twin: `keyframe-engine/part_02.ts:154-245`; golden fixture `rust/export/tests/fixtures/source-time-easing-golden.json`.

**Conclusion:** source time is an output of integration, never a stored keyframe value.

---

## 4. Worked examples (current and proposed behaviour — identical)

Clip `c` has `display = [10 000, 20 000)` ms, `opacity` key at local 2 000 ms, `trim.from = 0`, `playbackRate = 1`, no reverse.

| Operation | Key storage after | When it fires (timeline) | Media source under it |
|---|---|---|---|
| Create at playhead 12 s | `time = 2000` | 12 s | source 2 000 ms |
| Move clip to 20 s | `2000` unchanged | 22 s | source 2 000 ms |
| Trim left edge +1 s | `2000` unchanged | 13 s | source shifts by trim; key does not |
| Split at 15 s (local 5 s) | left keeps `2000`; right none | 12 s | — |
| Split at 11 s (local 1 s) | right half's key becomes `1000` | 11 s | — |
| Ripple-delete 12–13 s | key `2000` dropped; survivors shift by −3 000 | — | — |
| Merge next clip at 20 s | second clip's keys `+10 000`; first's `2000` unchanged | 12 s | — |
| Unmerge | key `2000` returns to child 1 | 12 s | — |
| `playbackRate = 2` | `2000` unchanged | 12 s | source 4 000 ms |
| `reverse = true` | `2000` unchanged | 12 s | source mirrored in trim window |
| `timeRemap` ramp | speed keys at local times, values in % | unchanged | source = integral of speed |
| Hold / transition pre-roll | `2000` unchanged; sampled time clamped to 0 | — | — |
| Overwrite that carves a new tail | new clip id gets **no** keyframe bag — known loss path | — | — |

Evidence: `reducer/clips.rs:589-636` (move), `reducer/trim.rs:8-85` + `clips.rs:145-151` (trim), `reducer/clips.rs:342-442` + `reducer/keyframes.rs:152-207` (split), `reducer/keyframes.rs:6-150` (merge/unmerge), `ripple_delete/planner.rs:126-172,520-576` (ripple), `commands.rs:1181-1186` (rate), `source_time.rs:77-148` (speed/reverse), `keyframe_eval.rs:100-113` (hold), `timeline_ops.rs:160-221` (overwrite loss path).

**Rule to preserve:** only split, overwrite-partition, merge, unmerge and ripple-delete rewrite `Keyframe.time`. Every other edit — including connector bake pruning — leaves it verbatim: rebasing the clip's `display.from` already shifts the clip-local domain, and subtracting the window origin again makes automation fire early (A-04).

---

## 5. Decision details

1. **Canonical clock:** clip-local composition time, `f64` ms from `clip.display.from`, excluding `trim.from`. No tag field needed; the meaning is a property of the field, not per-key metadata.
2. **`timeRemap`:** percent-speed track in domain B. Domain C is derived in `clip_eval/source_time.rs` only. Never reinterpret `timeRemap` keys as source timestamps.
3. **Retiming policy:** ordinary animated properties (transform, opacity, effects, masks) follow domain B and do not follow media retiming automatically. Source-locked animation, if ever required, must be an **explicit opt-in property** with an additive `clock` field (default `clip-local`); it is not part of this decision.
4. **Exact ticks:** deferred. `octavius-core/src/time.rs:9-42` defines `Tick`/`from_millis_f64`, but no keyframe path consumes them (`from_millis_f64` appears only inside `time.rs`). Switching would break subframe fixtures (`octavius-vcs/tests/relationships/keyframe_precision.rs:9-65` pins `1000.50025` and `3333.333333`), ms-based same-time epsilon (`keyframe_ops.rs:64-68`), frame-grid snapping (`keyframe-engine/part_02.ts:140-144`) and connector xmeml timebase conversions. Revisit only with a separate ADR and an explicit interchange requirement.
5. **Freeze frames / poster frame:** not a clock. `hold|step` interpolation holds the value; transition pre-roll clamps the *sampled* time to 0 (`clip_eval.rs:169-175`, `source_time.rs:71-75`). No stored time changes.
6. **Transport `ui.playbackRate`:** a separate playback clock (`engine/commands/part_03.ts:387-390`); never restamps keyframes.

---

## 6. Existing-project compatibility analysis

- Project files are bare JSON with `version`; `CURRENT_SCHEMA_VERSION = 1`, `OLDEST_SUPPORTED_SCHEMA = 1`, `MIGRATIONS = &[]` (`octavius-format/src/lib.rs:28-40,139-223`). There is **no keyframe migration**.
- Both maps are `#[serde(default)]`: `project.keyframes` (legacy) and `keyframes_by_clip` (`model.rs:970,986`). Old files missing either still load.
- Legacy `project.keyframes` is preserved verbatim and never migrated (`octavius-vcs/src/adapter/keyframe.rs:1-16,137-143,239-260`), with byte-identical tests (`octavius-vcs/tests/keyframe_adapter_test.rs:151-250`).
- Fixtures assume domain B: `core/src/fixtures.rs:101-117,365-379`; `verify/parity/native-project.json:329-348` (clip display 3500–6300, keys at 0 and 1500); `rust/export/tests/fixtures/regression_project.json:287-334`.
- Serialization keeps `time` verbatim at every boundary (`emit_canonical` `keyframes.rs:717`; TS `snapshot-canonicalize.ts:106-109`; `audio_export.rs:354`).

**Therefore:** formalizing domain B changes no bytes and breaks no saved project. Reinterpreting stored values as domain C or ticks would break VCS byte tests, all fixtures, preview/export parity and the connector bake rebase.

---

## 7. Migration and rollback behaviour

- **Migration:** none. This ADR changes documentation and test intent, not serialized data.
- **Rollback:** not applicable — no code or data change is authorized by this ADR.
- **Future source-locked animation (out of scope):** add an optional additive `clock` field with default `clip-local`; readers that do not understand it fall back to domain B; never reinterpret existing keys. Any project rewrite must go through the candidate-project pipeline with fail-closed validation and a recoverable migration.

---

## 8. Tests that distinguish the proposed semantics from alternatives

Existing guards (already passing) that would fail if the clock were changed to timeline, source media, or ticks:

| Semantic | Test | Would fail if… |
|---|---|---|
| Authoring boundary | `apps/editor-ui/tests/clip-time.test.ts:93-165,181-287` | creator stored playhead time instead of local |
| Verbatim reducer storage | `reducer/tests/keyframe_mask_tests.rs:142-193` | a second `display.from` subtraction were added |
| Native conversion | `keyframe_ops.rs:342-384`; `time.rs:379-392` | clip-local ↔ timeline mapping changed |
| Trim leaves keys alone | `reducer/tests/trim_tests.rs`, `engine/trim-logic.ts:11-14` | trim rebased key times |
| Split partition | `reducer/tests/edit_ops_tests.rs:272-353` | split used source time |
| Speed integration | `evaluation/tests/evaluation_test/temporal.rs:121-232`, `source_time_tests.rs:86-143`, golden fixture `source-time-easing-golden.json` | speed keys were treated as source timestamps |
| Reverse mirror | `source_time_tests.rs:145-213`, `matte_pts_parity_tests.rs:196-245` | reverse rebase key times |
| Subframe precision | `octavius-vcs/tests/relationships/keyframe_precision.rs:9-65,83-100` | times became integer ticks |
| Preview/export shared clock | `projection.rs:637` + `clip_eval.rs:168`, easing/source-time golden tests | either side changed domain independently |

Required **new** tests before any clock-related change is allowed (none written yet):

1. Explicit "move clip → key stays local → fires at 22 s" assertion at the evaluation layer, not just storage.
2. Explicit "trim → key stays local; source seek shifts" pair of assertions in one test.
3. Explicit "playbackRate 2× → key still fires at local 2 s; source seek is 4 s" assertion.
4. Explicit "reverse → key time unchanged; source mirrored" assertion.
5. Explicit "transition pre-roll clamps sampled time only; stored time unchanged" assertion.
6. A sampled-value harness comparing TS `sampleKeyValue`, Rust `sample_track` and export evaluation on the same real project (already listed as Phase 6, not implemented).

---

## 9. Consequences and non-goals

**Accepted:** one consistent meaning for `Keyframe.time`; no migration; preview/export parity preserved; existing compatibility tests remain valid.

**Rejected:** source-media time as universal clock; integer ticks as canonical keyframe representation; automatic source-locking of animation.

**Deferred:** exact tick projection for interchange; source-locked properties; per-key clock tags.

**Known loss path unrelated to clock:** overwrite that carves a new tail does not copy the keyframe bag (`timeline_ops.rs:160-221`). Track separately; do not fold into D-001.

---

## 10. Approval gate

Approved and applied as executable policy tests (no representation change). Implementation of any clock-tag field, tick conversion or source-locked property still requires a new/superseding ADR and the tests in §8. Phase 2 remains blocked pending acceptance of the typed-keyframe round trip and overwrite-tail fix.
