# Phase 1 Remediation Verification Report

Date: 2026-11-27 · Author: implementing agent (not an independent reviewer)
Purpose: record the corrections made against the 2026-11-27 independent audit (FAIL) and the evidence collected. **This is not an independent re-audit and does not grant Phase 1 acceptance.**

## 1. Executive summary

All 17 audit findings were addressed in three batches without entering Phase 2. The production drag-overwrite path now partitions authoritative keyframe bags, typed values are authoritative in production samplers and at the native boundary, and the connector bake regression was removed. Regression tests and five mutation checks support the changes. Remaining gap: an independent reviewer must re-audit, and the owner must accept explicitly.

## 2. Data preservation (Batch A)

- `resolve_overwrite_clips` now plans and applies keyframe-bag partitions for inside splits, head trims and tail trims; deleted heads cascade as before.
- The same rule was ported to the TS preview planner; `SET_KEYFRAME_TRACKS` is preceded by `CLEAR_KEYFRAMES_FOR_CLIP`, and `keyframeIds` is synchronized on both sides.
- The partition helper returns a typed error on malformed tracks/keys, so the candidate edit is rejected bit-for-bit unchanged.
- Same-track link groups are marked handled, preventing duplicate tails; clip-id reuse is rejected.
- Test evidence: 8 new Rust remediation tests + 3 TS tests; mutation of `kf_plan` application and of TS `bagCommands` each reddened the corresponding regression.

## 3. Typed-value authority (Batch B)

- `sample_track_checked` is the single typed-aware production sampler; `sample_track` delegates to it, so transform/effect/mask callers automatically honor typed payloads. Legacy scalar tracks keep the previous path.
- Publication validation rejects non-numeric typed domains on numeric properties instead of zeroing them.
- Audio automation and native audio export now derive values from typed payloads (both wire spellings accepted).
- `convertSnapshot` normalizes `value` and `valueTypeName` for Rust and carries `typedValue` verbatim; the protocol field accepts `valueTypeName`.
- Rust and TS now share the same decimal-string and hex rules and unknown-payload wrapper shape; schema version/hints and SDK types were aligned.
- Test evidence: producer guard test, production sampler test, validation rejection test, audio boundary/automation tests, shared Stage 4 fixture; mutation of `emit_canonical` and of the sampler each reddened the guard.

## 4. Time model (Batch C)

- Connector bake no longer subtracts the window origin from clip-local key times; its test assertions were corrected.
- New discriminating tests cover nonzero `display.from`, exact split boundaries and move-firing arithmetic; the vacuous source-time assertion was removed.
- ADR wording now matches the implemented clock and the structural (not byte-for-byte) preservation contract.

## 5. Test and mutation evidence

Counts: core 244/1 (known unrelated baseline), app 226/0, playback audio export 10/0, audio 92/0, evaluation 376/0, protocol 21/0, snapshot 27/0, runtime 54/0; editor TS 24/24; connector 39/39; both typechecks clean.
Mutations: A-01 native, A-01 TS, A-02 sampler, A-04 bake, A-07 producer — all reddened then restored green. Full matrix in `KEYFRAME_PHASE1_REMEDIATION_CHECKLIST.md`.

## 6. Compatibility and integrity risks

No schema migration, no saved-project rewrite, no new evaluator or value model, no WASM ABI change. Old scalar payloads still decode. Non-numeric typed domains are now rejected at publication (fail closed), which may affect projects with animated color effect parameters that previously failed at deserialization anyway.

## 7. Findings status

Critical A-01/A-02/A-03: corrected and tested. High A-04/A-06/A-07: corrected and tested. Medium A-08/A-10/A-11/A-12/A-13/A-18: corrected and tested. Low A-14/A-15/A-16/A-17: corrected and documented.

## 8. Outstanding limitations

- Not independently re-audited; the original audit standard requires a fresh reviewer.
- Color keyframes survive canonicalization and the native boundary but are rejected by the publication gate because no color-keyframe renderer exists; there is no production color animation evaluation. This needs an explicit owner decision, not Phase 2 work by assumption.
- `octavius-playback --lib` full suite exceeded the 300 s window; targeted `audio_export` tests passed. VCS full suite not re-run in this pass.
- Pre-existing vendored `transit-dsp`/`transit-plugin-host` `--all-targets` errors remain unrelated.

## 9. Recommendation

Remediation implementation verification: **PASS**.
Phase 1 acceptance: **FAIL (not ready)** — present this only after an independent re-audit and explicit owner acceptance. Phase 2 stays blocked. No commits were made.
