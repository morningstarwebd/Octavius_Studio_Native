# Keyframe Modernization Checklist

Created 2026-11-27. Governing docs: `KEYFRAME_AUTONOMOUS_EXECUTION_PROMPT.md` and `KEYFRAME_CURVE_MODERNIZATION_SPEC.md` in this folder.

Status vocabulary: Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented.

## Decisions

```text
D-001 | Phase 1 | Canonical keyframe time domain | APPROVED · IMPLEMENTED + EXECUTABLE TESTS: canonical clock = clip-local composition time, f64 ms from `clip.display.from`, excluding trim. `timeRemap` is percent-speed over that clock; source time is derived at evaluation only. Source-media time as universal clock and integer ticks rejected. No schema change, no migration. Clock semantics documented on Rust/TS keyframe types. | Every writer/authoring site, evaluator, connector bake and VCS byte test already assumes this domain; reinterpretation would break saved projects, subframe precision fixtures and preview/export parity. Evidence and worked examples in `ADR_D001_KEYFRAME_TIME_DOMAIN.md`. | ADR_D001_KEYFRAME_TIME_DOMAIN.md; octavius-core/src/keyframes.rs, timeline_ops.rs, timeline_ops_tests.rs; evaluation/src/clip_eval/source_time_tests.rs
D-002 | Phase 3 | D2 graph node dragging | Proposed: value drag in the curve graph; time drag stays in the timeline lane; add a numeric time field in the graph for precision later. | Time drag already exists in the timeline lane. Adding a second time-authority path risks divergent snapping and undo behaviour. | features/editor/curves/graph/curve-graph.tsx, panels/components/keyframe-timeline-lane.tsx
D-003 | Phase 1 | Non-scalar keyframe representation in export | APPROVED · IMPLEMENTED: additive `TypedKeyValue` + `typedValue` field and `#[serde(flatten)] extra` bag on protocol `Keyframe`; `value: f64` retained as scalar projection; `SNAPSHOT_VERSION = 2` unchanged with documented presence-based compatibility; no second value model, no WASM ABI change, no project migration. Typed values authoritative; unknown types/payloads preserved verbatim; unsupported evaluation fails closed. Rust/TS/connector shipped in this single change. | Widening `value` would change canonical hashes and break old snapshots. Evidence, owner chain and tests in `ADR_D003_TYPED_KEYFRAME_VALUES.md`. | ADR_D003_TYPED_KEYFRAME_VALUES.md; protocol/src/snapshot.rs, snapshot/src/project_state.rs, evaluation/src/keyframe_eval.rs, typed_keyframe_tests.rs, octavius-core/src/keyframes.rs, editor snapshot-canonicalize.ts/types.ts, connector/src/types/snapshot.ts
D-004 | Phase 1 | D4 legacy duplicate timestamps | Proposed: preserve legacy duplicates verbatim with a warning; reject new duplicate writes; never silently deduplicate. | Old projects may legitimately contain them; silent dedup is data loss. | octavius-core/src/keyframes.rs, octavius-vcs/src/adapter/keyframe_merge.rs
D-005 | Phase 1 | D5 strictness for unknown interpolation | Proposed: sampler keeps linear fallback for legacy data; publication gate warns on legacy and rejects unknown interpolation on new writes. | Hard rejection on read would make old projects unopenable; silent acceptance is the current defect. | curves/src/sampler.rs, octavius-vcs/src/adapter/keyframe.rs, reducer/reduce.rs
D-006 | Phase 3 | D6 component test harness | Proposed: do not add a new DOM harness in this phase; test pure staging reducers and record UI checks as manual/unverified. Revisit only if a staging bug escapes. | No component harness exists today; adding one is a tooling decision outside the data-math scope. | apps/editor-ui/tests
```

D-001 and D-003 were **approved by the owner with conditions** and are now implemented with executable tests. No project schema migration was performed. D-002, D-004, D-005 and D-006 remain proposals. Phase 2 remains blocked pending acceptance of the typed-keyframe round trip and overwrite-tail fix; this document records evidence, not an acceptance claim.

## Phase 0 — Call-path triage

- [x] Unit-tested | Bug 1 wrong incoming-handle fallback owner is dormant; live sampler reads `b.in_handle` | test: `keyframes::tests::phase0_core_segment_progress_reads_left_key_in_handle`, `sampler::tests::phase0_production_sampler_uses_right_key_in_handle` | verdict: dormant, promoted to Phase 2
- [x] Unit-tested | Bug 2 auto-Bézier units mismatch is dormant until auto UI is wired | test: `keyframes::tests::phase0_auto_handles_are_in_raw_ms_not_normalized` (1000ms → out_dx 333.33; 100ms → 33.33) | verdict: dormant, Phase 2 before auto UI
- [x] Unit-tested | Bug 3 preset params dropped in test-only core sampler | test: `keyframes::tests::phase0_core_sampler_drops_preset_params` (with/without spring params identical; non-linear guard prevents vacuity) | verdict: dormant, Phase 2
- [x] Unit-tested | Bug 4 helper overwrote a real id with an id derived from SOURCE time; shipping reducer preserved id | original characterization `phase0_move_helper_replaces_foreign_id_with_source_time_id` (2026-11-27) replaced by Phase 1 guard `phase1_move_helper_preserves_existing_id`; shipping guard `phase0_shipping_keymove_preserves_keyframe_id` still passes | verdict: dormant helper, fixed in Phase 1
- [x] Unit-tested | Bug 5 legacy tuple reads next key's interpolation; only used in tests | test: `keyframe_eval::tests::phase0_legacy_tuple_uses_next_key_interpolation` (legacy 0.0 vs structured 25.0) | verdict: dormant, Phase 2 delete/correct
- [x] Unit-tested | Bug 6 unknown interpolation silently becomes linear — LIVE | test: `sampler::tests::phase0_unknown_interpolation_currently_falls_back_to_linear` | verdict: live, Phase 1; mutation-checked (changed `_ => u` to `_ => 1.0`, test reddened, restored, green)
- [x] Unit-tested | Bug 7 duplicate timestamp policy conflict — LIVE | test: `adapter::keyframe_merge::tests::phase0_duplicate_time_is_a_warning_not_an_error` | verdict: live, Phase 1
- [ ] Not implemented | Live issue: malformed track silently seeded empty | evidence: `keyframes.rs:99-110`, `reducer/helpers.rs:60-98` | next: characterization test, fix in Phase 1
- [x] Implemented · Unit-tested · Integration-tested | Live issue: non-scalar values collapse to 0 — FIXED by D-003 | `emit_canonical` now produces an authoritative typed payload; color/bool/enum values survive protocol → runtime → typed sampler; mutation of `typed_value: k.typed_value` → `None` reddened `d003_typed_color_survives_every_boundary_and_is_sampled_component_wise`, restored green
- [ ] Not implemented | Live issue: connector bake does not rebase keyframe time | evidence: `connector/src/package/bake-helpers.ts:58-73` | next: Phase 1
- [ ] Not implemented | Live issue: curve add/delete bypasses staging | evidence: `curve-tab.tsx:184-204` | next: Phase 3
- [ ] Not implemented | Live issue: fire-and-forget native mirror | evidence: `use-curve-staging.ts:78-88` | next: Phase 5

### Phase 0 verdict table (fill after tests run)

| # | Verdict (live / dormant / removed) | Test evidence | Promoted action |
|---|---|---|---|
| 1 | Dormant | `phase0_core_segment_progress_reads_left_key_in_handle` fails on correct owner; `phase0_production_sampler_uses_right_key_in_handle` passes; mutation of `k0.handles` → `k1.handles` reddened the core test | Fix in Phase 2 with regression test |
| 2 | Dormant | `phase0_auto_handles_are_in_raw_ms_not_normalized`: out_dx = 333.33 for 1000ms, 33.33 for 100ms | Fix units in Phase 2 before enabling auto UI |
| 3 | Dormant | `phase0_core_sampler_drops_preset_params`: identical values with and without spring params | Carry params in Phase 2 |
| 4 | Dormant helper, live invariant intact | helper test shows real id replaced with `nanoid_like(source_time)`; shipping `KeyframeMove` test shows id preserved | Fix helper in Phase 2; keep invariant guard in Phase 1 |
| 5 | Dormant | `phase0_legacy_tuple_uses_next_key_interpolation`: legacy 0.0 vs structured 25.0 | Delete or correct in Phase 2 |
| 6 | **Live** | `phase0_unknown_interpolation_currently_falls_back_to_linear` passes at 0.5; mutation `_ => 1.0` reddened it, restored green | Controlled compatibility in Phase 1 |
| 7 | **Live** | `phase0_duplicate_time_is_a_warning_not_an_error`: DUPLICATE_KEYFRAME_TIME present with Warning severity | Single policy in Phase 1 |

## Phase 1 — Data integrity

- [x] Implemented · Unit-tested · Integration-tested | Typed keyframe values with wire-compatible conversion | D-003 | 5 Rust round-trip tests + 4 TS writer/JSON tests; old scalar and new typed payloads both pass; unknown payload/fields preserved; incompatible payloads error explicitly
- [x] Implemented · Unit-tested | Canonical clip-local keyframe time | D-001 | 3 core policy tests + 1 evaluation source-time test; move/trim/speed/reverse/freeze preserve stored times, split offsets only the tail, subframe f64 precision retained
- [x] Implemented · Unit-tested · Integration-tested | Overwrite-tail keyframe-bag loss (destructive defect) | `partition_keyframes_around_overwrite` in `timeline_ops.rs`; regression pins ids, boundary policy, rebased times, save/reload, canonical evaluation and undo/redo; mutation of tail-bag insertion reddened the regression, restored green
- [x] Implemented · Unit-tested | Stable ID invariant in `move_keyframe_in_track` and shipping `KeyframeMove` | `phase1_move_helper_preserves_existing_id`, `phase0_shipping_keymove_preserves_keyframe_id`; mutation check reddened then restored green
- [x] Implemented · Unit-tested | Malformed authored track fails closed in `KeyframeAdd/Update/Remove/Move` | `authored_keyframe_track_is_malformed` in `reducer/reduce.rs`; `phase1_malformed_track_is_not_silently_replaced`; mutation check reddened then restored green
- [x] Implemented · Unit-tested | Duplicate timestamp single policy (legacy preserved + warned, new writers never create duplicates) | comment fixed in `adapter/keyframe_merge.rs`; `phase0_duplicate_time_is_a_warning_not_an_error` still passes
- [x] Implemented · Unit-tested | Unknown interpolation controlled compatibility | `is_known_interpolation` in `octavius-core/src/keyframes.rs`; reducer rejects unknown on new writes, sampler keeps legacy linear fallback, VCS warns via `UNKNOWN_KEYFRAME_INTERPOLATION`; 3 tests; mutation check reddened then restored green
- [x] Implemented · Unit-tested | Connector keyframe fixes | `bake-helpers.ts` rebases keyframe times, `snapshot.ts` interpolation union + preset fields, XMEML comment no longer claims emitted keyframes; connector suite 39/39

## Phase 2 — Mathematical correctness

- [ ] Not implemented | Incoming handle fallback fix | — | after Phase 1
- [ ] Not implemented | Auto-Bézier normalized units | — | after Phase 1
- [ ] Not implemented | Preset params through core sampler | — | after Phase 1
- [ ] Not implemented | Legacy tuple corrected or removed | — | after Phase 1
- [ ] Not implemented | Sampler consolidation into `ner-curves` | — | after Phase 1
- [ ] Not implemented | Rust/WASM parity tolerance measured | — | after Phase 1

## Phase 3 — Curve interaction

- [ ] Not implemented | Graph add/delete through staging | D-006 | after Phase 2
- [ ] Not implemented | Node value drag in graph; time drag stays in lane | D-002 | after Phase 2
- [ ] Not implemented | Snapping, zoom, precision controls | — | after Phase 2

## Phase 4 — Motion visualization

- [ ] Not implemented | Derived velocity and acceleration from authoritative sampler | — | after Phase 3

## Phase 5 — Integration

- [ ] Not implemented | Whole-track authority via `octavius_dispatch` verified | — | after Phase 4
- [ ] Not implemented | Preview cache identity verified | — | after Phase 4
- [ ] Not implemented | Native mirror failures surfaced | — | after Phase 4

## Phase 6 — Conformance

- [ ] Not implemented | Rust/WASM/React/export sampled-value harness on real properties | — | after Phase 5
- [ ] Not implemented | E2E save → merge → restore → fresh process → export | — | after Phase 5

## Acceptance matrix

| Capability | Implemented | Unit-tested | Contract-tested | Integration-tested | E2E-tested | Independently audited | Deferred | Not implemented |
|---|---|---|---|---|---|---|---|---|
| Typed keyframe values | ✓ | ✓ | ✓ | ✓ | — | — | — | — |
| Canonical clip-local time | ✓ | ✓ | — | — | — | — | — | — |
| Overwrite-tail keyframe preservation | ✓ | ✓ | ✓ | ✓ | — | — | — | — |
| Stable ID invariant | ✓ | ✓ | — | — | — | — | — | — |
| Malformed/fail-closed handling | ✓ | ✓ | — | — | — | — | — | — |
| Preset params through sampler | — | — | — | — | — | — | — | ✓ |
| Auto/continuous tangents | — | — | — | — | — | — | — | — |
| Graph node drag + staging | — | — | — | — | — | — | — | — |
| Velocity/acceleration view | — | — | — | — | — | — | — | — |
| React ↔ Rust authority | — | — | — | — | — | — | — | — |
| Connector fidelity (partial: types/rebase/comment) | ✓ | ✓ | — | — | — | — | — | — |
| Preview ↔ export parity | — | — | — | — | — | — | — | — |

## Blockers

Phase 2 (mathematical correctness) remains intentionally blocked. The known unrelated baseline failure `text::tests::caption_template_patch_is_generated_source_exact` (expected glow radius 12, working-tree caption registry yields 10) is documented and untouched. Pre-existing vendored `transit-dsp` missing `tests` module is unrelated to this work.

## Milestone log

- 2026-11-27 — Phase 0 started. Decisions D-001…D-006 recorded as proposals. No source code changed yet.
- 2026-11-27 — Phase 0 complete. Added 9 characterization tests (3 core, 2 app, 1 vcs, 2 curves, 1 evaluation). `cargo check` passed on octavius-core, octavius-app, octavius-vcs, ner-curves, ner-evaluation. Targeted `phase0_` tests: 9 passed / 0 failed across five crates. Two mutation checks reddened and were restored green. First failed test was root-caused (helper derives id from SOURCE time, not new time) and the vacuous assertion replaced. nerd-evaluation full-target build hit OS paging-file limit under parallel load; re-run with `--lib` alone succeeded. No production behaviour changed. No commits.
- 2026-11-27 — Phase 1 non-schema slice complete. Added `is_known_interpolation` authority + reducer guards, malformed-track fail-closed, stable-id fix in the helper, VCS unknown-interpolation warning, duplicate-policy comment alignment, connector keyframe rebase/type/comment fixes. Targeted tests: core 3/3, app 1/1, vcs 1/1; connector 39/39. Three mutation checks reddened and were restored green (`linearX`, `|_| false`, source-time id). Full affected suites: octavius-app 247 passed 0 failed (226+11+7+1+2); octavius-vcs 588 passed 0 failed across 77 result lines; octavius-core 231 passed / 1 failed — `text::tests::caption_template_patch_is_generated_source_exact` at `text.rs:406` expects glow radius 12 but the already-modified working-tree caption registry yields 10. `text.rs` and the caption registry were not touched by this work; failure is unrelated user work, root-caused, left alone per scope. No commits.
- 2026-11-27 — Phase 1 gate still OPEN: typed keyframe values and canonical time are designed but unimplemented. Phase 2 must not start until D-001/D-003 are approved by the owner and the Phase 1 schema work is accepted.
- 2026-11-27 — D-001/D-003 design investigation complete (read-only). Produced `ADR_D001_KEYFRAME_TIME_DOMAIN.md` and `ADR_D003_TYPED_KEYFRAME_VALUES.md` with data structures, call-site evidence, time-domain diagram, worked trim/split/speed/reverse/freeze examples, compatibility analysis, migration/rollback behaviour and discriminating tests. No source code changed, no commits. Baseline reminder: full `octavius-core` suite is 231 passed / 1 known unrelated failure (caption template glow radius 12 vs 10); it stays visible and is not attributed to the keyframe work.
- 2026-11-27 — Owner approved D-001 and D-003 with conditions; overwrite-tail loss elevated into implementation scope. Implementation performed: (1) D-001 clock comments on Rust core/protocol and TS connector types + 3 core policy tests (`d001_*`) and one evaluation source-time test; (2) D-003 additive `TypedKeyValue` in protocol with custom Deserialize/Serialize that preserves unknown type tags and payloads verbatim, `extra` flatten bag, runtime projection carries `typed_value` + `value_type_name`, `emit_canonical` produces typed payloads, fail-closed `sample_typed_track` with discrete hold and component-wise color/vector/curve/path lerp, TS writer/types and connector mirror updated in the same change, protocol schema updated; (3) overwrite-tail fix partitions each authoritative bag around the overwritten interval, rebases generated-tail times and preserves ids. Changed files: `rust/export/crates/protocol/src/{lib.rs,snapshot.rs,typed_value.rs}` (typed-value model extracted into its own owner module to avoid pushing the wire contract past the 400-line limit), `rust/export/protocol-schema/snapshot.schema.json`, `rust/export/crates/snapshot/src/{lib.rs,project_state.rs}`, `rust/export/crates/evaluation/src/{lib.rs,keyframe_eval.rs,typed_keyframe_tests.rs,clip_eval/source_time_tests.rs}`, `rust/engine/crates/octavius-core/src/{keyframes.rs,timeline_ops.rs,timeline_ops_tests.rs}`, `apps/editor-ui/src/features/editor/render/export/{types.ts,snapshot-canonicalize.ts}`, `apps/editor-ui/tests/keyframe-typed-roundtrip.test.ts`, `connector/src/types/snapshot.ts`, plus mechanical additive-field insertions in existing keyframe literals across export/engine crates. Verification: `cargo check --workspace --all-targets` green for both export and engine workspaces except pre-existing vendored `transit-dsp` missing `tests` module; `ner-evaluation --lib` 372/0; `ner-protocol` 21/0, `ner-snapshot` 27/0, `ner-runtime` 53/0; `octavius-core --lib` 235 passed / 1 known unrelated caption-template failure; `octavius-app --lib` 226/0; `octavius-vcs --lib` 42/0; editor-ui `tsc --noEmit` clean, connector `tsc -p connector/tsconfig.json` clean; connector tests 39/39; TS keyframe tests 11/11. Two mutation checks reddened then restored green (tail-bag insertion, runtime typed-value propagation). No commits; unrelated user work untouched.
