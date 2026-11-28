# Phase 1 Remediation — Independent Re-Audit

Date: 2026-11-27 · Reviewers: three fresh-context independent reviewers (data preservation, typed authority, time model/conformance) plus coordinator evidence verification. No source file was modified except five reversible, hash-verified mutations that were fully restored. No commits, no cleanup, no Phase 2 work.

## 1. Executive summary

The original six blocking defects are resolved in production code: the live `RESOLVE_OVERWRITE` path partitions keyframe bags in both Rust and TypeScript, production evaluation honors typed values, the TS→native boundary accepts real editor output, connector bake timing is correct, audio export parses typed payloads, and the producer has a genuine guard test. All five reported mutations were independently reproduced and restored byte-for-byte.

Four residual issues were found that were not disclosed in the remediation report: a malformed top-level keyframe bag is still silently discarded in Rust (Medium), Rust and TS still disagree on bare-hex inference (Medium), the audio production writer never emits typed payloads so the new parsing branch is effectively dead (Low–Medium), and the schema/SDK still over-accepts wire values and under-declares fields (Low). Stale documentation claims also remain (Low).

Recommendation: **CONDITIONAL PASS** — no blocking data-loss defect remains on authored data, but the owner must decide the color-keyframe policy and either accept or schedule the listed residuals before granting acceptance. This report does not accept Phase 1.

## 2. Finding-by-finding traceability (all 17)

| ID | Verdict | Evidence | Residual |
|---|---|---|---|
| A-01 | RESOLVED | `timeline_ops.rs::resolve_overwrite_clips` builds/applies `kf_plan` for inside/head/tail branches; TS `timeline-overwrite.ts` emits CLEAR+SET commands; 4 Rust + 3 TS regressions | — |
| A-02 | RESOLVED | `keyframe_eval::sample_track_checked` is called by `sample_track` used at transform/effect/mask call sites; validation blocks non-numeric domains | Low: error fallback returns `track.default_value`; native preview (`projection.rs:552`) bypasses validation |
| A-03 | RESOLVED | `part_02.ts::nativeTrack` emits numeric `value`, `value_type_name`, preserves `typedValue`; protocol accepts both spellings | — |
| A-04 | RESOLVED | `bake-helpers.ts:67-75` copies bags verbatim; corrected test + conformance test | — |
| A-06 | PARTIAL | `audio_export.rs` parses `typedValue`; `automation.rs::numeric` prefers typed values | Low–Medium: persisted `octavius_core::Keyframe` has no `typedValue`, so the live audio path still supplies none; unsupported typed payload falls back to `value` |
| A-07 | RESOLVED | `remediation_a07_emit_canonical_produces_typed_payload_not_number_projection`; mutation confirmed | — |
| A-08 | PARTIAL | decimal grammar aligned | Medium: bare hex without `#`/hint → Rust `Color`, TS `Number`/`Text`; hex-looking string with boolean hint → Rust `Color`, TS `Bool` |
| A-10 | PARTIAL | version const 2, open typed `type`, SDK updated | Low: schema over-accepts `value` types Rust rejects, `interpolation` enum too narrow, `value_type_name` undeclared, SDK lacks `typedValue` camelCase |
| A-11 | PARTIAL | track/key-level malformation fails closed before mutation | Medium: non-object top-level bag returns `Ok((None,None))` (`timeline_ops.rs:55-57`) and is then removed — silent loss |
| A-12 | RESOLVED | nonzero-origin test, exact-boundary test, move-firing test, real source-time assertions | Low: one explicitly-disclaimed tautology remains at `source_time_tests.rs:254` |
| A-13 | RESOLVED | `handled` sets in both Rust paths and TS planner; regression yields 2 tails not 4 | Low: no `resolve_overwrite_clips` link-peer test |
| A-14 | PARTIAL | Rust partition paths rebuild `keyframe_ids`; TS sets them via extended UPDATE_CLIP | Low: Rust `UpdateClip` does not carry the field; live path unaffected |
| A-15 | RESOLVED | id collision rejected before mutation | — |
| A-16 | RESOLVED in docs | ADR D-003 reworded to structural preservation | Low: stale "byte-for-byte" comment in one test |
| A-17 | RESOLVED | ADR D-001 no longer lists bake pruning as time rewriter | Low: other stale ADR lines remain |
| A-18 | RESOLVED | undo test captures tail id from the run under test | — |

## 3. Production call-path verification

- `RESOLVE_OVERWRITE` → `reducer/reduce.rs:140-158` → `resolve_overwrite_clips` is the editor's drag-commit path (`timeline-drag-session.ts:383-396`). Every overlapping branch now partitions bags; generated tails are created before `kf_plan` is applied. Full cover cascades deletion.
- TS local preview uses `planOverwriteCommands`, whose `bagCommands` performs CLEAR then SET (SET alone merges at `reducer.ts:1670-1677`); this was verified, with the qualification that replacement depends on the command pair.
- Every production sampler path (`clip_eval/transform.rs:21`, `effect_eval/bridges.rs:199,245`, `mask_anim.rs:39,43,121`) reaches `sample_track`, which delegates to the typed-aware resolver. Discrete hold and unknown-payload errors were verified in `lerp_typed`.
- Audio production reads through `numeric()` and accepts both typed wire spellings, but no production writer currently supplies `typedValue`.
- No Phase 2 mathematical change was found in easing/handle/tuple code; diffs are additive or test-only.

## 4. Cross-language conformance

Shared fixture `rust/export/tests/fixtures/typed-boundary-snapshot.json` is consumed by Rust `stage4_cross_language_typed_conformance` and TS `typed-boundary-conformance.test.ts`. Observed values: `display.from = 10000`; typed scalar keys at local 0/1000 with data 100/300; TS emits scalar `value` 100/300 and preserves `typedValue`; Rust samples 200.0 at local 500; boolean typed track holds 0.0 at 500 and 1.0 at 1000; save/reload preserves typed payload and `value_type_name`. Connector bake produced key times `[0,1000]` unchanged. These are evaluated values, not just matching types.

## 5. Mutation verification (independent)

Each file was SHA-256 hashed before mutation, mutated with a single targeted edit, the corresponding test was run, the edit was reverted, and the hash was re-checked:

| # | Mutation | Test result | Hash restored |
|---|---|---|---|
| 1 | `kf_plan.clear()` in `resolve_overwrite_clips` | `remediation_a01_resolve_overwrite_preserves_generated_tail_bag` FAILED | exact match |
| 2 | TS `bagCommands` returns `[]` | 2 of 3 TS overwrite keyframe tests FAILED | exact match |
| 3 | sampler forced to scalar path | `remediation_a02_production_sampler_prefers_typed_values` FAILED | exact match |
| 4 | bake time subtraction reinstated | connector-bake conformance test FAILED | exact match |
| 5 | `emit_canonical` forced to `Number(number_value(...))` | `remediation_a07` FAILED | exact match |

Repo-wide search found no `REAUDIT-MUTATION`/`MUTATION CHECK` markers.

## 6. Test execution results

- `octavius-core --lib`: 244 passed / 1 failed — known unrelated `caption_template_patch_is_generated_source_exact` baseline, untouched
- `ner-evaluation` 376/0; `ner-audio` 92/0; `ner-snapshot` 27/0; `ner-protocol` 21/0
- editor keyframe/overwrite/conformance suites 18/18; connector 39/39; both TypeScript typechecks clean (from implementation verification; re-run TS suites confirmed green)
- Three reviewer-attributed targeted runs: timeline_ops 15/15; typed tests 8/8 + TS 7/7; stage4 fixture Rust 1/1 and TS 3/3

## 7. Compatibility assessment

No schema migration, no saved-project retiming, no new required field (`serde(default)` throughout), legacy scalar snapshots still decode, no WASM ABI change, no second evaluator or value model. Non-numeric typed domains now fail publication deterministically. Working-tree isolation cannot be proven from an uncommitted tree with 805 dirty paths, but no evidence connects unrelated files to this remediation.

## 8. Color-keyframe limitation assessment

Rejection is deterministic (`ValidationError::NonNumericTypedPayload` → `from_snapshot` bail), takes `&ExportSnapshot`, and surfaces through `ExportFailed.message`. No silent conversion occurs before rejection; the authoritative typed payload is preserved in the input. The limitation is documented and no preview/export parity is claimed for color. Two weaknesses: the error label says "numeric property" even for genuine color properties, and the rule rejects all non-numeric typed domains without consulting the declared domain. Owner decision required: Option A (documented limitation, fail-closed gate) or Option B (renderer, outside this milestone). This re-audit recommends Option A and does not implement a renderer.

## 9. Remaining defects and severity

- Medium — A-11 residual: non-object top-level keyframe bag silently discarded by Rust partition; TS rejects it. Correction: return a typed error for non-object bags and add a `resolve_overwrite_clips` regression.
- Medium — A-08 residual: bare-hex inference divergence between Rust and TS. Correction: apply the same hint gate in Rust or drop the gate in TS; add cross-language cases.
- Low–Medium — A-06 residual: no production writer emits `typedValue` into audio keyframe bags; unsupported typed domains fall back to scalar `value`. Correction: emit typed payload from the core producer into the audio path or document that audio automation is numeric-only.
- Low — A-10 residual: schema/SDK field and enum drift.
- Low — documentation staleness (checklist bake-rebase claim, ADR lines, one test comment).
- Low — A-14 residual: `UpdateClip` cannot carry `keyframeIds`; live drag path unaffected.

## 10. Recommendation

**CONDITIONAL PASS.** All blocking data-integrity defects from the original audit are resolved and mutation-verified, so Phase 1 is not FAIL. Before owner acceptance the owner must explicitly:
1. choose Option A or B for the color-keyframe limitation (recommended: Option A);
2. accept or schedule the two Medium residuals (malformed top-level bag, bare-hex inference) and the Low residuals listed above;
3. require a short follow-up verification if any Medium residual is fixed.

Phase 1 acceptance is **not granted by this report**. Phase 2 remains blocked.
