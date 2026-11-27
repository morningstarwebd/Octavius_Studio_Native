# 03 — Verification report

Every claim below rests on output observed in this working session. Commands
were run from `D:\Octavius_Studio_Native` unless noted. Full-suite console
output was captured to `verify/color_adoption_suite.log`.

## 1. Compilation

| Command | Result |
|---|---|
| `cargo check --manifest-path rust/export/Cargo.toml -p ner-color -p ner-evaluation -p ner-renderer` | `Finished dev profile`, **EXIT 0** |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-color -p ner-evaluation -p ner-renderer -j 2 --no-fail-fast` | **EXIT 0** |
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-core inventory_counts_match_generated_source -j 2` | **1 passed; 0 failed**, EXIT 0 |
| `pnpm typecheck` (`tsc --noEmit`) | **EXIT 0** |

## 2. Exact test counts (final full affected-crate run)

`cargo test -p ner-color -p ner-evaluation -p ner-renderer -j 2 --no-fail-fast`

| Binary / crate | Result |
|---|---|
| `ner-color` lib | **30 passed; 0 failed** |
| `ner-evaluation` lib | **365 passed; 0 failed** |
| `ner-evaluation --test evaluation_test` | **85 passed; 0 failed** |
| `ner-evaluation` other integration binaries | **2, 4, 14, 3 passed; 0 failed** |
| `ner-renderer` lib | **451 passed; 0 failed** |
| `ner-renderer` pipeline/backend binaries | **8 passed; 0 failed** |
| Remaining binaries | 0 tests, 0 failures |

No failures, no ignored tests from this work.

## 3. Targeted evidence for each adopted capability

| Capability | Command (abbreviated) | Result |
|---|---|---|
| Donor colour-science parity | `cargo test -p ner-color` | 30 passed (26 donor tests + 4 adoption tests) |
| String-select bridge | `cargo test -p ner-evaluation --test evaluation_test input_lut -j 2` | 1 passed |
| Real log→709 pixel path | `cargo test -p ner-renderer --lib tests::input_lut_tests -j 2` | 2 passed |
| Monotone-curve pixel path | `cargo test -p ner-renderer --lib tests::curve_adoption_tests -j 2` | 2 passed |
| UI option inventory consistency | `cargo test -p octavius-core inventory_counts_match_generated_source -j 2` | 1 passed |
| TypeScript types | `pnpm typecheck` | EXIT 0 |
| WGSL validity of the new curve shader | `cargo test -p ner-gpu every_effect_kind_generates_valid_wgsl -j 2` | 1 passed (naga parse + validate) |
| CPU↔GPU curve parity | `cargo test -p integration-tests --test golden_parity_test golden_lumetri_rgb_curve_cpu_gpu_parity -j 2 -- --nocapture` | 1 passed; `[GOLDEN] lumetri rgb-curve parity: mean=0.000 max=0` (byte-exact) |
| GPU crate after shader change | `cargo test -p ner-gpu -j 2 --no-fail-fast` | 17 + 48 passed; 0 failed |
| Full golden parity suite | `cargo test -p integration-tests --test golden_parity_test -j 1` | **9 passed; 0 failed** (curve gate expanded to 7 cases; see §9) |

## 4. Licence / provenance check

- `filmcraft-main/LICENSE-MIT` and `filmcraft-main/LICENSE-APACHE` exist.
- `crates/color/Cargo.toml` in the donor declares `license.workspace = true` under
  the dual-licensed workspace.
- Port is documented in `rust/export/crates/color/ADOPTION.md` with a file-by-file
  donor→target map and explicit "deliberately not adopted" list.

## 5. File-size compliance (Octavius ≤400 lines/file)

Measured line counts of every new crate source file:

```
343  src/lib.rs          330  src/spaces.rs
323  src/transform.rs    279  src/log.rs
211  src/lut/mod.rs      154  src/lut/tests.rs
143  src/lut/cube.rs     139  src/grade.rs
117  src/transform_tests.rs  103  src/curve.rs
101  src/lut/threedl.rs   83  src/builtin.rs
 52  src/spaces_tests.rs
```

Maximum **343 lines** — all files compliant. No architectural exception was
needed.

## 6. Fail-closed evidence (specific assertions)

- `input_lut_index("made-up") == 0`, `input_lut_index("") == 0`.
- `sony-slog2`/`red-log`/`red-log3g`/`fuji-flog` keep legacy slots but
  `input_lut_color_space(slot) == None`.
- Renderer test asserts an out-of-range index (999) and a legacy unsupported
  index produce **byte-identical** output to identity.
- Renderer test asserts alpha is unchanged in both LUT and curve paths.

## 7. Known issues observed — NOT caused by this work

These were recorded during verification and deliberately not "fixed" because
they are outside this task:

1. **Pre-existing stale certification manifest.** `integration-tests::typography_certification_fixture`
   fails with `artifact hash mismatch: project.snapshot.json` (left
   `1e607781…`, right `0f01c8ee…`). The snapshot shape changed in commit
   `8eb517beb` (2026-11-15) while `fixtures/certification/typography/manifest.json`
   was last regenerated 2026-10-26. This failure was present in the earlier
   time-remapping work and is unrelated to colour code.
2. **Flaky timing test.** `ner_renderer::tests::effects_tests::the_blur_family_cost_is_bounded_at_preview_resolution`
   failed once under heavy parallel load (9.26 s) and passed standalone in
   12.2 s. It passed in the final `-j 2` run.
3. **rustc ICE / `STATUS_STACK_BUFFER_OVERRUN`** occurred once while compiling
   several evaluation test binaries in parallel. Re-running with `-j 2`
   compiled and passed cleanly. This is a toolchain/memory-pressure issue, not
   a code error.
4. **Concurrent working-tree changes.** `rust/export/crates/runtime/src/lib.rs`,
   `baseline_recovery_tests.rs`, encoder/muxer/preflight/runtime `Cargo.toml`,
   GPU executor files, and `apps/editor-ui/src/features/editor/menu-adoption/*`
   were modified by another process during this session. They were not touched.
   An earlier `pnpm typecheck` failed on an untracked
   `menu-adoption/plan.ts` (`TS2322`, missing `trackId`); a later run passed
   after that external file was corrected.
5. **No GUI-driven UI E2E** was performed (the browser binary was not built).
   The independent re-audit and legacy-project E2E were subsequently run; see
   §9 and [`08_AUDIT_CLOSURE_VERIFICATION.md`](08_AUDIT_CLOSURE_VERIFICATION.md).

## 8. State claims (per repository reporting rules)

- Colour-science crate: **Implemented · Unit-tested**
- Input-LUT application: **Implemented · Unit-tested · Integration-tested**
- Monotone-cubic curves: **Implemented · Unit-tested · Integration-tested**
- Scopes / audio DSP phases: **Not implemented**
- GPU curve parity, user LUT loading, creative look: **Deferred** (parity itself verified; GPU Input LUT intentionally not implemented)
- Independent re-audit / legacy E2E / native export smoke: **Performed** — see §9
- GUI-driven UI E2E: **Not performed**

Post-audit remediation was verified separately with `-j 1` (the combined
parallel build repeatedly crashed the compiler with an OOM/stack-buffer error):
ner-color **30**, ner-gpu **17 + 48**, evaluation Input-LUT bridge **1**,
ner-renderer lib **451**, golden parity **8**, octavius-core inventory **1**,
`pnpm typecheck` EXIT 0, TS option-authority test **1**. Full detail, including
the inconclusive mutation check, is in
[`07_INDEPENDENT_AUDIT_AND_REMEDIATION.md`](07_INDEPENDENT_AUDIT_AND_REMEDIATION.md).

## 9. Audit-closure gates (final serial pass, `-j 1`)

Full console output: `verify/audit_closure_final.log`; independent full-suite
recheck: `verify/octavius_core_recheck.log`. Detail in
[`08_AUDIT_CLOSURE_VERIFICATION.md`](08_AUDIT_CLOSURE_VERIFICATION.md).

| Gate | Command | Result |
|---|---|---|
| colour crate | `cargo test -p ner-color -j 1` | 30 passed, EXIT 0 |
| GPU crate | `cargo test -p ner-gpu -j 1` | 17 + 48 passed, EXIT 0 |
| bridge tests | `cargo test -p ner-evaluation --test evaluation_test -j 1` | 85 passed, EXIT 0 |
| renderer lib | `cargo test -p ner-renderer --lib -j 1` | 451 passed, EXIT 0 |
| curve parity | `cargo test -p integration-tests --test golden_parity_test -j 1` | 9 passed, EXIT 0; 7 curve cases byte-exact (`mean=0.000 max=0`) |
| legacy E2E | `cargo test -p integration-tests --test input_lut_e2e_test -j 1` | 1 passed (5 fixture cases), EXIT 0 |
| export smoke | `cargo test -p ner-runtime color_lut_and_curve_export_matches_preview_and_forces_cpu -j 1` | 1 passed, EXIT 0; 112203-byte mp4, mean preview/export diff 2.422, `Backend::Cpu` asserted |
| TS types | `pnpm --dir apps/editor-ui typecheck` | EXIT 0 |
| TS option authority | `node --import tsx --test apps/editor-ui/tests/input-lut-option-authority.test.ts` | 1 passed, EXIT 0 |

`cargo test --manifest-path rust/engine/Cargo.toml -p octavius-core -j 1`
returned **231 passed / 2 failed / EXIT 101** — two failures, not the reported
one. Both are unrelated to colour (concurrently edited caption-template data
and a concurrently added keyframe D-001 regression test); they were left
visible, not skipped or re-baselined.

**No commits, pushes, PRs or external publishing were performed.**
