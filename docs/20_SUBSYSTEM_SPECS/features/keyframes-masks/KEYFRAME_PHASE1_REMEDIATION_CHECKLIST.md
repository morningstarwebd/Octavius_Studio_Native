# Phase 1 Audit Remediation Checklist

Created 2026-11-27 after the independent Phase 1 audit returned **FAIL**.
Authoritative backlog: `PHASE1_INDEPENDENT_AUDIT_REPORT.md` findings A-01…A-18 (the audit delivered in conversation on 2026-11-27).
Phase 1 is **not accepted**. Phase 2 remains blocked until an independent re-audit passes and the owner accepts explicitly.

## Finding-to-fix traceability

| ID | Severity | Batch | Fix (file:symbol) | Regression test | Verified |
|---|---|---|---|---|---|
| A-01 | Critical | A | `timeline_ops.rs::resolve_overwrite_clips` now builds/applies `kf_plan` using `partition_keyframes_around_overwrite`; TS `timeline-overwrite.ts::planOverwriteCommands` emits matching keyframe commands | `remediation_a01_resolve_overwrite_preserves_generated_tail_bag`, `remediation_a01_resolve_overwrite_head_and_tail_trims_partition_bags`, `timeline-overwrite-keyframes.test.ts` | PASS + mutation |
| A-11 | Medium | A | Partition helper returns `Result` and rejects malformed track/key data; empty-key tracks retain metadata | `remediation_a11_malformed_keyframe_track_rejects_the_edit`, TS malformed-track test | PASS |
| A-13 | Medium | A | `handled` set added to `overwrite_clip` | `remediation_a13_same_track_link_peers_do_not_duplicate_tails` | PASS |
| A-18 | Medium | A | Undo test captures the tail id from the run under test | `overwrite_inside_preserves_generated_tail_keyframe_bag` | PASS |
| A-14 | Low | A | `keyframe_ids` rebuilt from partitioned bags in Rust and TS (UPDATE_CLIP patch extended) | `remediation_a14_keyframe_ids_track_the_partitioned_bag`, TS tail assertions | PASS |
| A-15 | Low | A | Overwrite rejects clip-id collisions | `remediation_a15_reusing_a_clip_id_is_rejected` | PASS |
| A-02 | Critical | B | `keyframe_eval::sample_track_checked` makes production `sample_track` typed-aware; publication gate rejects non-numeric typed domains; audio `numeric()` prefers typed payload | `remediation_a02_production_sampler_prefers_typed_values`, `remediation_a02_validation_rejects_non_numeric_typed_domain`, `remediation_a02_audio_automation_prefers_typed_values`, Stage 4 fixture test | PASS + mutation |
| A-03 | Critical | B | `native-export-adapter/part_02.ts::nativeTrack` normalizes `value`/`valueTypeName`, preserves `typedValue`; protocol field gains `valueTypeName` alias | `typed-boundary-conformance.test.ts` + shared Rust fixture test | PASS |
| A-06 | High | B | `audio_export.rs::keyframe_track_from_json` parses both typed spellings and derives numeric projection | `remediation_a06_audio_export_preserves_typed_payload` | PASS |
| A-07 | High | B | Producer-level guard test in `keyframes.rs` | `remediation_a07_emit_canonical_produces_typed_payload_not_number_projection` | PASS + mutation |
| A-08 | Medium | B | Shared plain-decimal grammar and optional-`#` hex rules; unknown wrapper aligned Rust↔TS | A-07 test (bare hex), `keyframe-typed-roundtrip.test.ts` | PASS |
| A-10 | Medium | B | Schema `const: 2`, typed payload type no longer closed enum, SDK types updated | schema/SDK inspection + suite pass | PASS |
| A-04 | High | C | Connector bake copies keyframe bags verbatim | `bake-helpers.test.ts`, `typed-boundary-conformance.test.ts` | PASS + mutation |
| A-12 | Medium | C | Nonzero-origin source-time test, exact-boundary split test, move-firing test; tautology removed | `remediation_a12_*` | PASS |
| A-16 | Low | C | ADR wording changed from byte-for-byte to structurally verbatim | doc inspection | PASS |
| A-17 | Low | C | ADR D-001 no longer lists bake pruning as a time-rewriting operation | doc inspection | PASS |

## Stage 4 cross-language conformance

Shared fixture: `rust/export/tests/fixtures/typed-boundary-snapshot.json`.
Rust: `stage4_cross_language_typed_conformance` deserializes it, validates, samples scalar/boolean typed values, checks nonzero display origin and save/reload.
TS: `typed-boundary-conformance.test.ts` feeds the same snapshot through `convertSnapshot` and `buildPrunedSnapshot`, including a color typed payload up to the native boundary.
Color keyframes are deliberately rejected by the publication gate: no color-keyframe renderer exists, and fabricating a number would violate the no-coercion rule. This is documented as an outstanding limitation, not claimed as rendered.

## Verification log

- Mutations performed and restored: A-01 (`kf_plan.clear()` in `resolve_overwrite_clips`), TS A-01 (`bagCommands` returning `[]`), A-02 (sampler forced to scalar), A-04 (bake time subtraction reinstated), A-07 (`emit_canonical` forced to `Number(number_value(...))`). Each mutation reddened its regression test; each restoration returned to green.
- Rust: `cargo check --workspace --all-targets` (export workspace) clean; engine workspace clean apart from pre-existing vendored `transit-dsp`/`transit-plugin-host` errors.
- Tests: `octavius-core --lib` 244 passed / 1 known unrelated baseline failure (`caption_template_patch_is_generated_source_exact`, untouched); `octavius-app --lib` 226/0; `octavius-playback` audio_export tests 10/0; `ner-audio` 92/0; `ner-evaluation` 376/0; `ner-protocol` 21/0; `ner-snapshot` 27/0; `ner-runtime` 54/0.
- TypeScript: editor keyframe/overwrite/conformance suites 24/24; connector 39/39; editor `tsc --noEmit` and connector tsconfig typecheck clean.
- No commits. Unrelated dirty tree untouched.

## Recommendation

Remediation verification: **PASS for the implementation work**. Phase 1 acceptance: **NOT GRANTED** — an independent re-audit and explicit owner acceptance are mandatory.
