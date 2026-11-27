# 05 — File manifest

Everything below was changed or created for the colour adoption. All entries
are uncommitted in the working tree.

## New files

| Path | Lines | Role |
|---|---:|---|
| `rust/export/crates/color/Cargo.toml` | 8 | New `ner-color` crate manifest. |
| `rust/export/crates/color/ADOPTION.md` | 65 | Provenance, donor→target map, explicit non-adoption list. |
| `rust/export/crates/color/src/lib.rs` | 343 | Core colour types, transfers, YUV/HSL, re-exports, 5 donor tests. |
| `rust/export/crates/color/src/builtin.rs` | 83 | Input-LUT wire→`ColorSpace` authority, 3 tests. |
| `rust/export/crates/color/src/curve.rs` | 103 | Monotone-cubic + periodic hue LUT, 1 donor test. |
| `rust/export/crates/color/src/grade.rs` | 139 | SDR/PQ/HLG `GradeSpace`, 3 donor tests. |
| `rust/export/crates/color/src/log.rs` | 279 | 8 camera log curves, 3 donor tests. |
| `rust/export/crates/color/src/spaces.rs` | 330 | Gamuts, colour spaces, matrices, working spaces. |
| `rust/export/crates/color/src/spaces_tests.rs` | 52 | 3 donor parity tests for `spaces.rs`. |
| `rust/export/crates/color/src/transform.rs` | 323 | Decode tables, input/output transforms, BT.2390, gamut compression. |
| `rust/export/crates/color/src/transform_tests.rs` | 117 | 7 donor parity tests for `transform.rs`. |
| `rust/export/crates/color/src/lut/mod.rs` | 211 | `Lut1d`, `Lut3d`, `Lut`, `LutFormat`, tetrahedral interpolation. |
| `rust/export/crates/color/src/lut/cube.rs` | 143 | `.cube` parse/write. |
| `rust/export/crates/color/src/lut/threedl.rs` | 101 | `.3dl` parse/write. |
| `rust/export/crates/color/src/lut/tests.rs` | 154 | 5 donor LUT parity tests, incl. brute-force tetra oracle. |
| `rust/export/crates/renderer/src/tests/input_lut_tests.rs` | 39 | Real pixel-path and fail-closed evidence. |
| `rust/export/crates/renderer/src/tests/curve_adoption_tests.rs` | 32 | Real monotone-curve pixel-path evidence. |

## Modified files

| Path | Change |
|---|---|
| `rust/export/Cargo.toml` | Added workspace member `crates/color` and `ner-color` workspace dependency. |
| `rust/export/crates/renderer/Cargo.toml` | Added `ner-color.workspace = true`. |
| `rust/export/crates/evaluation/Cargo.toml` | Added `ner-color.workspace = true`. |
| `rust/export/crates/evaluation/src/types/effects/params.rs` | Added `EffectParams.lumetri_input_lut: f32` (keeps struct `Copy`). |
| `rust/export/crates/evaluation/src/types/effects/defaults.rs` | Default value `0.0` for the new field. |
| `rust/export/crates/evaluation/src/types/effects/from_browser.rs` | Reads `__lumetri_input_lut` numeric slot. |
| `rust/export/crates/evaluation/src/effect_eval/bridges.rs` | Encodes nested/flat `inputLut` string via `ner_color::builtin::input_lut_index`. |
| `rust/export/crates/evaluation/tests/evaluation_test/effect_canonicalization.rs` | New bridge test (nested + legacy flat + fail-closed). |
| `rust/export/crates/renderer/src/lumetri.rs` | Builds donor `InputTransform` per frame; builds monotone curve LUTs; replaced piecewise-linear evaluator; applies LUT before grading. |
| `rust/export/crates/renderer/src/vendor/color.rs` | sRGB/luma helpers now re-export from `ner-color`. |
| `rust/export/crates/renderer/src/tests/mod.rs` | Registered the two new test modules. |
| `rust/engine/crates/octavius-core/src/lumetri_registry.rs` | Option JSON corrected to 10 donor-backed curves; count 12→10. |
| `rust/engine/crates/octavius-core/src/lumetri.rs` | Inventory test asserts option count from the constant, not a literal. |
| `apps/editor-ui/src/features/editor/engine/lumetri-types/model.ts` | `INPUT_LUT_OPTIONS` lists only donor-backed curves; added LogC4/Apple Log. |
| `apps/editor-ui/src/features/editor/panels/components/lumetri-color/basic-section.tsx` | `<select>` options match the corrected list. |

## Audit documents (new)

`docs/missing-pieces/README.md`, `01_CAPABILITY_GAP_AUDIT.md`,
`02_COLOR_ADOPTION_IMPLEMENTATION.md`, `03_VERIFICATION_REPORT.md`,
`04_REMAINING_WORK.md`, `05_FILE_MANIFEST.md` (this file),
`06_INTERCHANGE_COMPATIBILITY_ANALYSIS.md`,
`07_INDEPENDENT_AUDIT_AND_REMEDIATION.md` and
`08_AUDIT_CLOSURE_VERIFICATION.md`.

## Phase 4 additional changes

| Path | Change |
|---|---|
| `rust/export/crates/gpu/src/executor/effects/shader.rs` | `lc_rgb_curve` WGSL switched from piecewise-linear to Fritsch–Carlson monotone cubic; no binding changes. |
| `rust/export/tests/tests/golden_parity_test.rs` | Added `golden_lumetri_rgb_curve_cpu_gpu_parity`; later expanded to 7 cases (interior, endpoints, duplicate-x, all-filtered, per-channel, over-eight, empty), all byte-exact. |

## Audit remediation changes

| Path | Change |
|---|---|
| `rust/export/crates/renderer/src/lumetri.rs` | Point canonicalization + `count` clamp in `rgb_curve_lut`. |
| `rust/export/crates/gpu/src/executor/effects/shader.rs` | Matching WGSL point canonicalization; corrected curve comment. |
| `rust/export/crates/renderer/src/pipeline.rs` | `input_lut_requires_cpu` routes active Input-LUT frames to the CPU compositor. |
| `rust/export/crates/evaluation/src/types/effects/params.rs` | Corrected fail-closed documentation comment. |
| `rust/export/crates/evaluation/src/effect_eval/bridges.rs` | Corrected fail-closed comment. |
| `rust/export/crates/evaluation/src/types/effects/defaults.rs` | Indentation fix. |
| `rust/export/crates/color/src/curve.rs` | Degenerate-input guards for `curve_lut` and `sample_lut`. |
| `rust/export/crates/color/{LICENSE-MIT,LICENSE-APACHE,NOTICE}` | Vendored donor notices. |
| `rust/engine/crates/octavius-core/src/lumetri_registry.rs` | Corrected generated header count (12 → 10). |
| `apps/editor-ui/src/features/editor/data/video-effects/categories/color.ts` | Replaced stale 5-option Input-LUT list with the shared authority. |
| `apps/editor-ui/src/features/editor/panels/components/lumetri-color/basic-section.tsx` | Imports shared options; disabled legacy option + tooltip. |
| `apps/editor-ui/src/features/editor/panels/color-workspace/basic-correction.tsx` | Writes `"none"` instead of `undefined`. |
| `apps/editor-ui/tests/input-lut-option-authority.test.ts` | New cross-UI option-authority test. |

## Audit-closure changes

| Path | Change |
|---|---|
| `rust/export/tests/tests/golden_parity_test.rs` | Shared parity helper + 7 curve cases; temporary diagnostics removed. |
| `rust/export/tests/tests/input_lut_e2e_test.rs` | **New:** 5 copied legacy fixtures, round-trip / bridge / routing / frame evidence. |
| `rust/export/tests/Cargo.toml` | Added `ner-color.workspace = true`. |
| `rust/export/crates/runtime/src/baseline_recovery_tests.rs` | **New:** native export smoke test with Input LUT + RGB curve, preview/export frame comparison and CPU-routing assertion. |
| `rust/export/crates/runtime/Cargo.toml` | Added `image.workspace = true`. |
| `apps/editor-ui/src/features/editor/panels/color-workspace/tools/basic-correction-card.tsx` | Replaced the stale three-option Input-LUT `<select>` with the shared authority. |
| `rust/engine/tools/migration/extract-lumetri-inventory.cjs` | Corrected frozen-authority and emitted source paths to `apps/editor-ui/.../lumetri-types/model.ts`. |
| `rust/export/crates/color/Cargo.toml` | Explicit `license = "MIT OR Apache-2.0"` instead of workspace inheritance. |
| `rust/export/crates/color/ADOPTION.md` | Added donor map rows for the render-crate curve math and Octavius-authored `builtin.rs`. |
| `verify/fixtures/input-lut/*.json`, `verify/fixtures/input-lut/out/*.png` | Copied fixtures (originals untouched) and retained rendered frame evidence. |
| `verify/audit_closure_final.log`, `verify/octavius_core_recheck.log` | Final serial verification and independent full-suite recheck evidence. |

## Not part of this work

The following were modified concurrently by another process in the same
working tree and were deliberately left untouched:

- `rust/export/crates/runtime/src/lib.rs`, `rust/export/crates/runtime/src/baseline_recovery_tests.rs`
- `rust/export/crates/{encoder,muxer,preflight,runtime}/Cargo.toml`
- `rust/export/crates/gpu/src/executor/effects/{mod.rs,params.rs}`
- `rust/export/crates/renderer/src/vendor/transitions/motion.rs`
- `apps/editor-ui/src/features/editor/menu-adoption/*`,
  `apps/editor-ui/src/features/editor/timeline/{clip-context-adoption.ts,useClipAdoptionActions.tsx}`,
  `apps/editor-ui/tests/menu-adoption.test.ts`,
  `docs/10_UI_PORT_ATLAS/CODE_PORT_ATLAS/12_MENU_ADOPTION_PLAN.md`

No commits, pushes, PRs or publishing were performed.
