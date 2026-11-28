# 13 — Creative Look parameter bridge audit, stabilization and verification

**Status: BATCH 3 EXIT CRITERIA MET. Stopped for review; Batch 4 is not authorized.**
Batch 2 acceptance and limitations are recorded in
[`12_CREATIVE_LOOK_NATIVE_IMPLEMENTATION_PROGRESS.md`](12_CREATIVE_LOOK_NATIVE_IMPLEMENTATION_PROGRESS.md).
This batch audited the existing bridge rather than rebuilding it. No commit,
push, destructive Git operation, keyframe, look-LUT, preset or colour-audit
change was made.

---

## 1. Parameter-flow architecture

```
Project / Effect state (creative.* JSON)
  → TypeScript authority + defaults + validation
  → export snapshot (raw appliedEffects[].params copied verbatim)
  → native bridge (string → flat numeric keys)
  → EffectParams { lumetri_creative_look, lumetri_creative_look_intensity }
  → CPU renderer  ─┐
  → WGSL renderer ─┼─ identical effective parameters
  → native export ─┘
```

Evidence for each hop:

- **Authority:** `apps/editor-ui/src/features/editor/engine/lumetri-types/model.ts`
  `CREATIVE_LOOK_OPTIONS` (semantic `value`, donor provenance in `donor`) and
  `LUMETRI_DEFAULTS.creative` (`look: "none"`, `intensity: 100`, `enabled:
  true`, `colorSpace: "Rec.709"`).
- **Validation:** `engine/lumetri-types/validation-helpers.ts:29` clamps
  `creative.intensity` to 0..100. No TS validation rewrites `look`.
- **Serialization:** `render/export/snapshot.ts:136-141` copies
  `appliedEffects[].params` verbatim through `canonicalizeEffectMasks`;
  `connector/src/types/snapshot.ts:78` types params as generic JSON.
- **Bridge:** `evaluation/src/effect_eval/bridges.rs` resolves nested
  `creative.look` / `creative.intensity` / `creative.enabled` (with legacy flat
  `look` / `creativeIntensity`) into `__lumetri_creative_look` and
  `__lumetri_creative_look_intensity`.
- **Parameters:** `evaluation/src/types/effects/from_browser.rs` maps those keys
  into `EffectParams`; defaults in `types/effects/defaults.rs`.
- **Consumers:** `renderer/src/lumetri.rs` (CPU stage after curves),
  `gpu/src/executor/effects/params.rs` (uniform slots 70/71),
  `gpu/src/executor/effects/shader.rs` (`lc_apply_look`).
- **Export:** `runtime/src/job.rs:1033,1056` evaluates and renders through the
  same `RenderPipeline`; no CSS string enters the snapshot.

---

## 2. Canonical authority

There is one option authority (`model.ts::CREATIVE_LOOK_OPTIONS`). The generated
`rust/engine/crates/octavius-core/src/lumetri_registry.rs` is derived from it by
`extract-lumetri-inventory.cjs`; `ner_color::look::code` maps semantic IDs to an
**internal** shader selector. A new guard test
(`integration-tests/tests/creative_look_contract_test.rs`) reads the generated
registry and asserts, item by item, that:

- every `value` is a string (never a numeric identity);
- the donor provenance matches the reviewed Batch 1 mapping;
- the native selector for each semantic ID is the expected stable value;
- all selectors outside 1..5 fail closed to identity.

This prevents the registry and the native mapping from drifting independently.

---

## 3. Source files inspected and changed

**Inspected (read-only):** `model.ts`, `validation-helpers.ts`,
`render/export/snapshot.ts`, `connector/src/types/snapshot.ts`,
`lumetri_registry.rs`, `extract-lumetri-inventory.cjs`,
`evaluation/src/effect_eval/bridges.rs`,
`evaluation/src/effect_eval/params.rs`,
`evaluation/src/types/effects/{params,defaults,from_browser}.rs`,
`renderer/src/lumetri.rs`, `gpu/src/executor/effects/{params,shader}.rs`,
`runtime/src/{job,pipeline}.rs`, `baseline_recovery_tests.rs`,
`golden_parity_test.rs`.

**Changed:**

| Path | Change |
|---|---|
| `rust/export/crates/evaluation/src/effect_eval/bridges.rs` | Narrow policy fix: a present-but-invalid `enabled` or `intensity` now fails closed to identity; absent controls keep canonical defaults. |
| `rust/export/crates/evaluation/tests/evaluation_test/effect_canonicalization.rs` | New contract-matrix test: five IDs × five intensities, missing/unknown/invalid/legacy cases. |
| `rust/export/tests/tests/creative_look_contract_test.rs` | **New** — authority ↔ native-selector drift guard. |
| `rust/export/tests/tests/golden_parity_test.rs` | Extended look parity intensities from 0/50/100 to 0/25/50/75/100 (51 cases total). |
| `rust/export/crates/runtime/src/baseline_recovery_tests.rs` | Added export of `vintage@25` and preview/export comparison. |
| `apps/editor-ui/tests/creative-look-parameter-contract.test.ts` | **New** — TS defaults and JSON serialization round trip for every canonical look ID. |
| `docs/missing-pieces/12_...md`, `docs/missing-pieces/13_...md`, `docs/missing-pieces/README.md` | Addendum and this report. |
| `verify/batch3_verification.log` | Exact serial verification evidence. |

No renderer math, shader math, uniform layout, export engine or option authority
was changed in this batch.

---

## 4. Validation and default policies

The policy is now explicit and tested; it is not a silent reinterpretation.

| Input condition | Effective result | Rationale |
|---|---|---|
| `creative` object absent | look 0 (identity), intensity 100 | Old projects get the canonical default |
| `look` absent / non-string | look 0 (identity) | Unknown shape cannot select a transform |
| `look` unknown or unimplemented (`bw`, `film`, `warm`, `cool`, `faded`, invented) | look 0 (identity) | Fail closed; no substitution of donor looks |
| `enabled` absent | true | Matches `LUMETRI_DEFAULTS` |
| `enabled: false` | look 0 (identity) | Explicit disable |
| `enabled` present but not bool | look 0 (identity) | Invalid configuration fails closed |
| `intensity` absent | 100 | Canonical default from `EffectParams` |
| numeric intensity outside 0..100 | clamped to 0..100 | Documented 0–100 contract; matches TS clamp |
| `intensity` present but not numeric / non-finite | 0 (identity) | Invalid configuration fails closed |
| legacy flat `look` / `creativeIntensity` | same mapping as nested | Existing projects remain loadable |
| `colorSpace` any value | copied as metadata only | No unapproved colour-space conversion |

Numeric selectors are internal only: produced by `ner_color::look::code`, carried
in `EffectParams` and the uniform, never written back to project JSON or shown
in UI.

---

## 5. Compatibility evidence

- Existing projects: legacy flat `look` / `creativeIntensity` resolve correctly
  (`test_creative_look_parameter_contract_matrix`).
- Existing effects: full renderer, evaluation and golden suites unchanged and
  green (see §7).
- LUT behaviour: `input_lut_e2e_test` (1 passed) and the existing colour
  LUT+curve export smoke (1 passed) remain green.
- No keyframe or look-LUT code was added; the uniform struct was not modified
  (slots 70/71 were already allocated in Batch 2).
- The full `octavius-core` suite was **not** re-run here. Its previously
  recorded 231 passed / 2 unrelated failures (caption data and keyframe D-001
  work) remain visible and untouched.

---

## 6. Backend consistency evidence

- **Effective parameters:** `EffectParams` values are asserted for all five IDs
  and all five intensities in the native bridge test; the same fields are read
  by CPU (`renderer/src/lumetri.rs`) and written to WGSL slots 70/71
  (`gpu/src/executor/effects/params.rs`).
- **Pixel parity:** 51 golden cases (`golden_creative_look_cpu_gpu_parity`) at
  intensities 0/25/50/75/100 plus the required sample classes. Tolerance
  unchanged: mean ≤ 1 LSB, max ≤ 7 LSB. **Observed maximum: 1 LSB; many cases
  exactly 0.**
- **Drift guard:** generated registry ↔ native selector mapping test passes.
- **Export:** real native export of `cinematic@100` produced 110966 bytes with
  preview/export mean difference **1.971**; `vintage@25` produced a real mp4
  with mean difference **2.208**. Disabled look is byte-identical to `none` and
  an active look changes pixels. This is evidence that the intensity value, not
  only the look identity, survives to export.

---

## 7. Tests executed and results

All Rust commands used `-j 1`; full evidence in `verify/batch3_verification.log`.

| Command | Result |
|---|---|
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-evaluation --test evaluation_test -j 1` | 87 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p integration-tests --test creative_look_contract_test -j 1` | 1 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p integration-tests --test golden_parity_test -j 1 -- --nocapture` | 10 passed (51 look cases), EXIT 0; max 1 LSB |
| `cargo test --manifest-path rust/export/Cargo.toml -p integration-tests --test input_lut_e2e_test -j 1` | 1 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-color -j 1` | 35 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-gpu -j 1` | 17 + 48 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-renderer --lib -j 1` | 451 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-runtime creative_look_export_matches_preview_and_changes_pixels -j 1 -- --nocapture` | 1 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-runtime color_lut_and_curve_export_matches_preview_and_forces_cpu -j 1` | 1 passed, EXIT 0 |
| `node --import tsx --test apps/editor-ui/tests/creative-look-parameter-contract.test.ts` | 2 passed, EXIT 0 |
| `node --import tsx --test apps/editor-ui/tests/creative-look-option-authority.test.ts` | 3 passed, EXIT 0 |
| `node --import tsx --test apps/editor-ui/tests/input-lut-option-authority.test.ts` | 1 passed, EXIT 0 |
| `pnpm --dir apps/editor-ui typecheck` | EXIT 0 |

**Completion claim basis:** these are behavioural tests of project data →
bridge → both renderers → exported file, not compilation-only evidence.

---

## 8. Remaining limitations (explicitly preserved)

- Only the five Batch 2 looks are implemented natively; the rest of the
  catalogue remains unimplemented. Dead CSS look strings remain in the TS
  mirror for those looks.
- `film → warm_film` and `warm → golden_hour` remain **provisional** mappings
  awaiting visual review; the registry drift guard records them as reviewed
  *provenance*, not as verified appearance.
- `creative.colorSpace` is metadata-only; selecting it does not perform a
  conversion.
- Intensity is static; no keyframe integration.
- `look_lut` support remains deferred.
- Equivalence is mathematical to the audited CSS operations, **not** visual
  equivalence to a functioning browser preview (that preview path is dead).
- The numeric selector is internal; the drift guard is the defence against it
  becoming a public identity.

---

## 9. Batch 4 prerequisites

The programme plan names Batch 4 "WGSL and CPU/GPU parity", but Batch 2 already
delivered the WGSL stage and a 51-case parity gate. Before authorizing the next
batch, review and re-scope it explicitly. Suggested prerequisites:

1. Confirm whether Batch 4 should instead cover the remaining catalogue looks,
   provisional-mapping visual review, or HDR/edge-case parity.
2. Provide a visual oracle or documented acceptance criteria for
   `film` and `warm` before changing those mappings.
3. Keep all Batch 1–3 authority, bridge and parity gates green; do not expand
   the uniform structure or introduce keyframes/look LUT in that work.
4. Do not move to Scopes until an independent Creative Look closure audit is
   performed after Batch 7, as agreed.

---

## Batch 4 addendum

Batch 4 was an audit of completeness and rendering closure. It did not change
WGSL, colour math, the uniform layout or any parity tolerance. One new test was
added (`creative_look_and_active_input_lut_both_apply`) proving that an active
Input LUT and a Creative Look both apply on the same CPU-routed frame. The audit
found that five catalogue looks remain inert, that the `film`/`warm` donor
mappings are not equivalent and remain provisional without a visual oracle, and
that the `creative.colorSpace` default (`"Rec.709"`) disagrees with its option
wire values (`rec709`) — a UI-only defect deferred to Batch 5. Full findings,
evidence and decisions are in
[`14_CREATIVE_LOOK_COMPLETENESS_AUDIT.md`](14_CREATIVE_LOOK_COMPLETENESS_AUDIT.md).
The Batch 1–3 conclusions above remain unchanged.
