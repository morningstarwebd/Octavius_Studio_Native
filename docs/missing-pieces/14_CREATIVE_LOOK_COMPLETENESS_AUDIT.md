# 14 — Creative Look completeness and rendering closure audit (Batch 4)

**Status: AUDIT COMPLETE. Stopped for review; Batch 5 is not authorized.**
This is an audit and gap-resolution phase, not an implementation phase. No
WGSL was rewritten, no duplicate colour math was added, no parity tolerance was
changed, and no keyframe, look-LUT or Lumetri-preset work was performed. No
commits or pushes.

---

## 1. Catalogue inventory

Authority: `apps/editor-ui/src/features/editor/engine/lumetri-types/model.ts`
`CREATIVE_LOOK_OPTIONS` (11 entries). Remaining CSS mirror strings were found
at `data/video-effects/categories/color.ts:491,494,497,500,503` and
`utils/video-effects-utils.ts:168,171,174,177,180` (the latter is an unused
mirror).

| Semantic id | CSS behaviour (audited) | Donor provenance | Native? | Recommendation |
|---|---|---|---|---|
| `none` | identity | `none` | identity by default | Keep |
| `cinematic` | contrast 1.15 → saturate 0.85 → sepia 0.12 | null (Octavius-owned) | **Yes** (Batch 2) | Keep |
| `vintage` | sepia 0.5 → contrast 0.9 → saturate 0.8 → brightness 1.05 | null (Octavius-owned) | **Yes** | Keep |
| `vibrant` | saturate 1.5 → contrast 1.15 | null (Octavius-owned) | **Yes** | Keep |
| `muted` | saturate 0.6 → contrast 1.1 | null (Octavius-owned) | **Yes** | Keep |
| `high-contrast` | contrast 1.4 → brightness 1.1 | null (Octavius-owned) | **Yes** | Keep |
| `bw` | grayscale 1 → contrast 1.1 | `monochrome` | No | Keep; adapt natively (simple, low risk) |
| `film` | sepia 0.15 → contrast 1.08 → saturate 0.85 | `warm_film` — **provisional** | No | Keep; resolve mapping first, then adapt |
| `warm` | sepia 0.4 → saturate 1.2 → hue-rotate −10deg | `golden_hour` — **provisional** | No | Keep; resolve mapping first, then adapt |
| `cool` | hue-rotate −20deg → saturate 0.9 → brightness 1.05 | `cool_blue` | No | Keep; adapt natively after review |
| `faded` | brightness 1.15 → contrast 0.75 → saturate 0.8 | `faded_matte` | No | Keep; adapt natively after review |

**Finding:** five of ten non-identity looks are real native rendering operations;
the other five are catalogue options with no native effect. They are not merely
"CSS fallbacks" — Phase A established that the CSS path has no live pixel
consumer, so those five options are currently inert in both preview and export.
This is the principal completeness gap.

No look is recommended for outright retirement: all eleven are established
product options and retiring one is a product decision, not a technical one.
The recommendation is a **smaller, coherent catalogue**: either implement the
remaining five natively or remove them from the authority with an explicit
migration note — never leave selectable options that do nothing.

---

## 2. Existing versus missing native implementations

- Existing: `ner_color::look` (`rust/export/crates/color/src/look.rs`) with five
  formulas, semantic mapping, and fail-closed identity; CPU stage in
  `renderer/src/lumetri.rs:499`; WGSL stage in `gpu/src/executor/effects/shader.rs:391-394`.
- Missing: native implementations for `bw`, `film`, `warm`, `cool`, `faded`.
  No native code reads those IDs; `ner_color::look::code` deliberately returns 0
  for them (as asserted by the drift-guard test in
  `integration-tests/tests/creative_look_contract_test.rs`).
- The donor's unrelated `teal_orange`, `bleach_bypass` and `night` remain
  deliberately unadopted; no duplicate looks were created to reach a count.

---

## 3. Semantic mapping assessment

Reviewed the actual transformations, not the names:

| Mapping | Octavius CSS | FilmCraft formula | Assessment |
|---|---|---|---|
| `film → warm_film` | `sepia(0.15) contrast(1.08) saturate(0.85)` — sepia matrix, contrast, desaturation | `crates/render/src/effects.rs:1064-1067`: `[c₀*1.06+.02, c₁*1+.01, c₂*.9]`, `mix(c,[l,l,l],.15)`, `v*.94+.04` — channel gains, luma mix, lift/compress; **no sepia matrix** | **Not equivalent.** Both are "warm and slightly desaturated", but the mechanisms and expected pixels differ. |
| `warm → golden_hour` | `sepia(0.4) saturate(1.2) hue-rotate(-10deg)` — sepia, saturation boost, hue rotation | `effects.rs:1072`: `[c₀*1.1+.03, c₁*1.02+.01, c₂*.82]`, `s_curve(·,0.15)` — channel gains and S-curve; **no hue rotation or saturation boost** | **Not equivalent.** Name similarity only. |

**Decision: retain both mappings as provisional.** No reliable visual oracle
exists: the CSS mirror was dead code, so there is no functioning browser preview
to compare against, and no per-look golden image was found in the donor for
these looks. Approving by name would repeat the F-07 class of error.

Evidence required to resolve: (a) an agreed reference image or numeric target
per look, produced by an approved renderer, and (b) a side-by-side comparison of
the CSS formula and the donor formula on neutral, saturated, skin-tone and
highlight samples. If that evidence shows the CSS behaviour is what Octavius
users expect, the correct action is to author a native Octavius-equivalent
transform (as in Batch 2) and set `donor: null`; if the donor appearance is
preferred, rename the semantic IDs with a documented project migration. Neither
action is taken in this audit.

The same caution applies to the other mapped-but-unimplemented looks
(`bw`, `cool`, `faded`): their donor entries are provenance, not verified
appearance. The registry drift guard records them exactly as reviewed.

---

## 4. Colour-space assessment

`creative.colorSpace` originates in the Lumetri model
(`model.ts:72,229,354-360`), is exposed in the panel
(`creative-section.tsx:50-51`) and effect rack
(`categories/color.ts:268`), and is copied verbatim into snapshots via
`grading-bridge.ts:87,136` and `render/export/snapshot.ts:136-141`. The native
bridge ignores it — `EffectParams` has no colour-space field for it, and no
renderer consumes it.

- **Purpose:** effect-local metadata inherited from the Lumetri panel model.
  It is distinct from the export-configuration `colorSpace`
  (`render/export/export-config.ts:59,294`) and from the media metadata field
  (`media/types.ts:205`); those are separate surfaces.
- **Type:** metadata. It is not a working-space selector and not an output
  transform. Current processing does not require a conversion.
- **Applying a conversion would change existing pixel output**, because no
  such conversion exists today; doing so without a product decision would
  silently alter every project that selects a non-default space. **Not done.**
- **Defect found (documented, not fixed here):** the canonical default in
  `model.ts:229` is the label `"Rec.709"`, while `COLOR_SPACE_OPTIONS` values
  are wire strings (`rec709`, `rec2020`, …) and the panel fallback is
  `"rec709"`. A new effect created from defaults can therefore present a select
  value that matches no option. Impact: UI-only; native render is unaffected.
  Minimum correction: use the wire value `rec709` as the default and accept
  `"Rec.709"` as a legacy alias. This touches the Batch 1 authority/defaults
  and belongs to the Batch 5 UI alignment work; it is not applied in this audit.

**Recommendation:** keep `creative.colorSpace` as metadata in Batch 5, label it
clearly as non-operational, and fix the default/option mismatch there. Do not
introduce conversion in this milestone.

---

## 5. Rendering architecture assessment

| Check | Finding | Evidence |
|---|---|---|
| Stage ordering | Basic → Curves → Creative Look → remaining creative. CPU at `renderer/src/lumetri.rs:499`; WGSL at `gpu/src/executor/effects/shader.rs:391-394`. Same logical position. | Source inspection; curve+look integration cases |
| CPU/WGSL logical equivalence | Same operations, order and clamp policy; 51 parity cases, tolerance unchanged (mean ≤1, max ≤7 LSB), max observed 1 LSB | Docs 12–13; `verify/batch3_verification.log` |
| Disabled identity | Bridge forces selector 0 when `creative.enabled=false`; byte-identical to `none` on both backends | Batch 2/3 tests |
| Intensity blending | `c + (look(c)-c) × intensity/100` in display domain; 0/25/50/75/100 verified in bridge and parity tests | `ner_color::look::apply_code`; contract matrix test |
| Unknown selector | `code()` returns 0; all selectors 6..255 verified identity | `creative_look_contract_test.rs` |
| Uniform-slot ownership | Selector and intensity live in previously free `l_hsl_d.z/.w` (floats 70/71); no struct growth; other slots untouched | `gpu/.../params.rs:89-90`; `shader.rs:392` |
| Preview/export consistency | Both use `RenderPipeline`; export MP4 decoded and compared to preview at 100 and 25 intensity | Batch 2/3 runtime smoke (1.971 / 2.208 mean) |
| Interaction with curves | Look applied after curves; parity cases use a curve + look snapshot | `golden_parity_test.rs` |
| Interaction with LUTs | **New coverage:** active Input LUT + look both apply; CPU routing preserved | new test in `input_lut_e2e_test.rs` |
| Interaction with creative adjustments | Creative adjustments remain after the look; no new math overlaps. Existing full-Phase-B parity remains green (mean 0.610 / max 7). | `golden_lumetri_phase_b_cpu_gpu_parity` |
| Invalid configuration fail-closed | Invalid `enabled`/`intensity` resolve to identity; missing values keep canonical defaults | Doc 13; contract matrix test (87 evaluation tests) |

No rendering defect was found that requires a code correction. The only
production change in this batch is the new test; no shader or colour math changed.

---

## 6. Existing evidence reused

- Batch 1 authority and drift guard: 3 TS authority tests, generated registry
  consistency, stable semantic IDs (doc 10, doc 13).
- Batch 2 native math: 35 `ner-color` tests including exact CSS-formula checks;
  41-case look parity gate; WGSL validity; native export 110966 bytes (doc 12).
- Batch 3 parameter bridge: 87 evaluation tests, 1 drift-guard test, 51-case
  parity gate (max 1 LSB), export at 100 and 25 intensity, TS serialization
  round trip (doc 13).
- Colour closure (doc 08) and Input LUT E2E remain valid and were not reopened.

---

## 7. New tests and their results

One genuine coverage gap was found and closed: no test exercised an active
Input LUT together with a Creative Look.

**New test:** `creative_look_and_active_input_lut_both_apply` in
`rust/export/tests/tests/input_lut_e2e_test.rs`. It derives a snapshot from the
real copied fixture `recognized.json`, converts the clip to a lit colour matte
with a canvas-appropriate transform, applies `cinematic@100`, and asserts:

- GPU-requested rendering is still CPU-routed (active Input LUT);
- pixels differ from the same frame with the LUT only;
- pixels differ from the same frame with the look only.

Observed: `backend=Cpu`, both comparisons true. `input_lut_e2e_test` now has
**2 passed; 0 failed**.

Batch 4 verification (`verify/batch4_verification.log`, `-j 1`):

| Command | Result |
|---|---|
| `cargo test --manifest-path rust/export/Cargo.toml -p integration-tests --test input_lut_e2e_test -j 1 -- --nocapture` | 2 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p integration-tests --test golden_parity_test -j 1` | 10 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-evaluation --test evaluation_test -j 1` | 87 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-color -j 1` | 35 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-gpu -j 1` | 17 + 48 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-renderer --lib -j 1` | 451 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-runtime creative_look_export_matches_preview_and_changes_pixels -j 1 -- --nocapture` | 1 passed, EXIT 0; 1.971 / 2.208 mean |

A combined run initially reported a single `muted@75` divergence of 152 LSB and
a build-lock stall. No code changed between that run and the rerun; the isolated
case then reported `mean=0.000 max=0` and the full gate passed 10/10. This is
recorded as a transient GPU/build artifact, consistent with earlier episodes in
this programme, **not** as evidence of a new defect. No tolerance was adjusted.

The full `octavius-core` suite was not run here; its previously recorded
231 passed / 2 unrelated failures remain visible and untouched.

---

## 8. Remaining product decisions

1. **Catalogue:** implement the five remaining looks natively, or retire them
   from the authority with a migration note. Do not leave inert options.
2. **Mappings:** supply a visual/numeric oracle for `film` and `warm`; otherwise
   their `donor` entries stay provisional and cannot be used as evidence of
   appearance. Same caution for `bw`, `cool`, `faded`.
3. **Colour space:** confirm the metadata-only contract and fix the
   `"Rec.709"` / `rec709` default mismatch in Batch 5.
4. **Scope discipline:** the 18 presets remain Batch 6; MOGRT remains separate;
   no keyframes or look LUT in this subsystem.

---

## 9. Recommended UI integration prerequisites (Batch 5)

- Five native looks are verified and ready to expose; five catalogue entries
  are not — Batch 5 must not advertise them as functional.
- Single option authority already in place; panel, effect rack and LUT tool all
  consume it. Do not reintroduce hardcoded lists.
- Show `creative.colorSpace` as metadata with no conversion claim; fix the
  default mismatch and add a legacy alias.
- Add a visible intensity control bound to the verified 0–100 contract; no
  animation control.
- Preserve disabled identity and fail-closed behaviour in UI actions.
- Re-run the authority, parity and export gates after any UI change.

---

## 10. Updated completion assessment

| Area | Assessment |
|---|---|
| Five implemented looks | **Complete** — native math, CPU/WGSL parity, export evidence |
| Parameter contract and bridge | **Complete** — verified in docs 10 and 13 |
| Rendering architecture | **Complete for the implemented five** — ordering, identity, blending, uniform ownership and interactions verified |
| Full catalogue | **Not complete** — five looks remain inert; decision required |
| Provisional donor mappings | **Unresolved** — no visual oracle |
| Colour-space semantics | **Metadata-only confirmed**; UI default defect documented, not fixed |
| Independent Creative Look closure audit | **Pending** — after Batch 7, as agreed |

**Batch 4 verdict:** the current five-look implementation is internally
coherent and render-verified, but the Creative Look subsystem is **not yet
complete at product level**. The next batch should resolve catalogue scope and
the documented UI/colour-space issues before expanding UI exposure. Stop here
for review.
