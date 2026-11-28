# 08 — Colour pipeline audit closure and verification

This is the independent closure record for the remediation described in
[`07_INDEPENDENT_AUDIT_AND_REMEDIATION.md`](07_INDEPENDENT_AUDIT_AND_REMEDIATION.md).
It does **not** restate that report: the code was re-inspected from source by a
separate read-only session, legacy fixtures were exercised, and the native
application export path was run.

**Verdict: CLOSED on the three required gates (native scope).**
Not claimed: GUI-driven browser E2E, a green full `octavius-core` suite,
mutation-test confirmation, or GPU Input LUT support. Those residuals are
recorded in §7.

---

## 1. Independent audit findings

### Method

A fresh read-only session inspected the working tree *before* reading the
remediation report, then compared its findings against it. The first auditor
process died from memory pressure (`ENOMEM`, `uv_spawn`); a second, lighter
session with targeted file reads completed. This is a code-evidence audit, not
a repeat of the earlier author's claims.

The audit was adversarial about alternate paths: other option arrays, other
compositor entry points, and GPU export paths were searched, not just the
already-known call sites.

### Findings

| # | Area | Status | Evidence | Why |
|---|---|---|---|---|
| 1 | CPU ↔ WGSL curve canonicalization | **CLOSED** | `renderer/src/lumetri.rs:95-115`, `color/src/curve.rs:19-27,53-59`, `gpu/src/executor/effects/shader.rs:1060-1122` | Both drop `x <= 1e-6` / `x >= 1-1e-6` and near-duplicates (`< 1e-6`), cap count at 8, append `(1,1)`, clamp segment width with `1e-6`, and use the same Fritsch–Carlson tangent rules. The one structural difference — CPU returns an empty LUT when every point is filtered, GPU returns a two-point identity — produces the same rendered output (now covered by the `all-filtered` parity case). |
| 2 | Curve parity test coverage | **OPEN → CLOSED** | `integration-tests/tests/golden_parity_test.rs:1070,1112-1173` | Originally only an interior-point case existed. Expanded to seven cases: `interior`, `endpoints`, `duplicate-x`, `all-filtered`, `per-channel`, `over-eight`, `empty`. All are byte-exact after a clean serial rebuild (`mean=0.000 max=0`). |
| 3 | Active Input LUT routing | **CLOSED** | `renderer/src/pipeline.rs:input_lut_requires_cpu`; call sites in `render_frame`, preview and export paths | No alternate compositor entry point was found that bypasses `RenderPipeline`: a GPU-requested frame with an active transform resolves `last_backend() == Cpu`. Asserted independently by §2 and §3. |
| 4 | Shared `INPUT_LUT_OPTIONS` authority | **OPEN → CLOSED** | `panels/color-workspace/tools/basic-correction-card.tsx:5,55`; `engine/tools/migration/extract-lumetri-inventory.cjs:3,12,175` | A stale three-entry `<select>` was still present in the color-workspace card; it now maps the shared authority. The inventory generator still pointed at the retired `video-editor/.../lumetri-types.ts` path; its frozen-authority path and two emitted source labels were corrected. |
| 5 | Legacy values visible / not overwritten | **CLOSED** | `panels/components/lumetri-color/basic-section.tsx`, `evaluation/src/effect_eval/bridges.rs`, `color/src/builtin.rs` | Unsupported legacy strings resolve to a nonzero slot whose colour space is `None` (identity), while the persisted string itself survives the round-trip. Truly unknown strings fail closed to slot 0. Both behaviours are asserted in §2. |
| 6 | Donor licence / attribution | **OPEN → CLOSED** | `color/Cargo.toml`, `color/ADOPTION.md:20-26`, `color/{LICENSE-MIT,LICENSE-APACHE,NOTICE}` | The crate manifest now declares `license = "MIT OR Apache-2.0"` explicitly instead of relying on the workspace value; `ADOPTION.md` now records that the monotone-curve math came from FilmCraft's *render* crate and that `builtin.rs` is Octavius-authored. |
| 7 | Additional stale consumers / alternate paths | **CLOSED** | targeted searches across `apps/editor-ui/src/features/editor`, `rust/export/crates`, `rust/engine/tools/migration` | No other stale Input-LUT option array, direct GPU-executor export path, or alternate compositor entry point was found after the two fixes in items 4 and 6. |

### Bottom line on code evidence

The implementation is internally consistent and the known divergence paths are
covered by tests. One transient `endpoints` parity failure (`mean=16`) was
investigated with temporary diagnostics, traced to a stale GPU build artifact,
and disappeared after a clean serial rebuild; the diagnostics were removed.
This is **not** counted as a code defect, but neither is the earlier mutation
check (§7) counted as verification.

---

## 2. Legacy-project end-to-end verification

No repository project contained an Input LUT, so five **copies** of the real
export fixture `rust/export/tests/fixtures/simple-video.json` were used. The
original was never modified (SHA-256
`193ABD149FA3A3D28E778338972D1C3645712F6873AE51732198FBD1B5788724`, before and
after). Copies were patched to snapshot schema v2 (the original fixture is v1);
this patch exists only in `verify/fixtures/input-lut/`.

Evidence: `rust/export/tests/tests/input_lut_e2e_test.rs:30,49-113`,
frame PNGs in `verify/fixtures/input-lut/out/`.

| Fixture | Stored wire value | Slot | Real transform? | Backend chosen | Evidence |
|---|---|---:|---|---|---|
| `no-lut.json` | *(absent)* | 0 | no | `Gpu` | `out/no-lut.png` |
| `recognized.json` | `sony-slog` | 3 | yes | **`Cpu`** | `out/recognized.png` |
| `unsupported-legacy.json` | `sony-slog2` | 4 | no (identity) | `Gpu` | `out/unsupported-legacy.png` |
| `unknown-value.json` | `invented-log` | 0 | no (identity) | `Gpu` | `out/unknown-value.png` |
| `active-gpu-requested.json` | `arri-logc4` | 12 | yes | **`Cpu`** | `out/active-gpu-requested.png` |

For every case the test asserts:

1. the stored string survives a snapshot serialize → parse cycle
   (save/reload at the snapshot boundary);
2. `input_lut_index` and `input_lut_color_space` resolve it as documented;
3. the value reaches `EffectParams.lumetri_input_lut` after evaluation;
4. `RenderPipeline::last_backend()` is `Cpu` exactly when a real transform is
   active, even though `Backend::Gpu` was requested;
5. a real 64×64 frame is written to disk.

**Preservation vs transform — explicitly distinguished.** `sony-slog2` keeps
legacy slot 4 (so it is not silently rewritten to "none") but its colour space
is `None`, so rendering is identity. A truly unknown string (`invented-log`)
resolves to slot 0: its *text* is preserved on disk, but it is not given a
distinct legacy slot. Neither case applies a colour transform. UI display of
the legacy state was verified in code (disabled option with tooltip); it was
not clicked in a browser (§7).

---

## 3. Application-level export result

Executed the native application export runtime end-to-end, not isolated colour
functions: `baseline_recovery_tests.rs:461-535` builds a real timeline with a
Lumetri effect (`inputLut: "sony-slog"` plus a master RGB curve), runs the
canonical `run_export_job` (preflight → provider map → per-frame render →
encode → mux → atomic promotion), decodes frame 0 with ffmpeg, and compares it
against the same frame rendered through the preview entry point.

Observed:

```
[PHASE0] color-lut-export.mp4: 30 frames in 3.1128498s -> 112203 bytes
[COLOR-E2E] exported 112203 bytes -> ...\color-lut-export.mp4
[COLOR-E2E] mean preview-vs-export byte difference: 2.422
[COLOR-E2E] pipeline.last_backend() == Backend::Cpu
```

The CPU-routing assertion is on the preview path with GPU explicitly
requested; the export uses the same evaluated params and routing decision.
Project state preservation was established at the snapshot boundary in §2; a
fresh GUI process reopen was not performed.

*Harness note for honesty:* the first version of this smoke test omitted the
source frame provider, so the preview was transparent and the difference was
126.217. The test was corrected by attaching the same `VideoProvider` the
export pipeline uses — it was a test-harness error, not a colour defect, and no
assertion threshold was changed.

**GUI-level browser E2E was not run.** The gstack browse binary is not built in
this environment and its one-time setup requires approval. The evidence above
is the real native export path, not a GUI click-through; it is reported as
such.

---

## 4. F-07 risk disposition

- **Implementation and consumers.** `ner-color::builtin` assigns internal
  numeric slots; `evaluation/src/effect_eval/bridges.rs` is the only production
  consumer, converting a wire string to a slot. The E2E test also reads the
  mapping directly. The UI uses `INPUT_LUT_OPTIONS` string values.
- **Why it cannot currently select the wrong curve.** No numeric slot crosses
  the UI/bridge boundary and no user can enter a slot. The string is the only
  wire contract; the bridge maps string → slot once, inside one authority.
- **What would make it dangerous.** Any future code that persists a raw slot,
  exposes it in a DTO/API, or reorders slots independently of the UI label
  table would turn the internal order into an implicit contract and could bind
  a label to a different transform.
- **Migration strategy (not performed).** Make the stable string ID the
  serialized/wire identity and keep the numeric slot strictly internal and
  derived from it; add a single lookup function used by UI, bridge and tests.
- **Regression tests required for that migration.** A table-driven test
  asserting each semantic ID → expected colour space/identity and CPU-routing
  decision; and a test that reorders internal slots and proves no exported
  pixel or UI label changes.

F-07 stays an **accepted, documented residual risk**; no broad migration was
done because it is not required for current correctness.

---

## 5. Exact commands and test counts

Final serial pass (`-j 1` throughout; parallel builds repeatedly OOM'd). Full
console output: `verify/audit_closure_final.log`.

| Command (from `D:\Octavius_Studio_Native`) | Result |
|---|---|
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-color -j 1` | 30 passed, **EXIT 0** |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-gpu -j 1` | 17 + 48 passed, **EXIT 0** |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-evaluation --test evaluation_test -j 1` | 85 passed, **EXIT 0** |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-renderer --lib -j 1` | 451 passed, **EXIT 0** |
| `cargo test --manifest-path rust/export/Cargo.toml -p integration-tests --test golden_parity_test -j 1` | 9 passed (7 curve cases + 2 others), **EXIT 0** |
| `cargo test --manifest-path rust/export/Cargo.toml -p integration-tests --test input_lut_e2e_test -j 1` | 1 passed (5 fixture cases), **EXIT 0** |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-runtime color_lut_and_curve_export_matches_preview_and_forces_cpu -j 1` | 1 passed, **EXIT 0** |
| `pnpm --dir apps/editor-ui typecheck` | **EXIT 0** |
| `node --import tsx --test apps/editor-ui/tests/input-lut-option-authority.test.ts` | 1 passed, 0 failed, **EXIT 0** |

### Independent full-suite recheck — not green

`cargo test --manifest-path rust/engine/Cargo.toml -p octavius-core -j 1`
(log: `verify/octavius_core_recheck.log`) → **231 passed; 2 failed; EXIT 101**.
This differs from the reported "231 passes + 1 unrelated failure" baseline: a
*second* failure is present in the current tree.

| Failing test | Assertion | Classification |
|---|---|---|
| `text::tests::caption_template_patch_is_generated_source_exact` | `left: Number(10)`, `right: 12` | Unrelated to colour: caption template data files are concurrently deleted/edited in the working tree (`apps/editor-ui/src/features/editor/data/caption-templates-motion-*.ts`). |
| `timeline_ops::tests::overwrite_inside_preserves_generated_tail_keyframe_bag` | `left: 0.5`, `right: 50.0` | Unrelated to colour: a newly added, concurrently-modified keyframe regression test (`timeline_ops_tests.rs`, labelled `D-001 / data integrity`). The keyframe track was explicitly dropped from this milestone. |

Neither failure was fixed, skipped or re-baselined. `octavius-core` does not
depend on the new `ner-color` crate directly, and the failing sources were not
touched by this work.

---

## 6. Files changed in this closure session

| Path | Role |
|---|---|
| `rust/export/tests/tests/golden_parity_test.rs` | Expanded the curve parity gate to 7 cases via a shared helper. |
| `rust/export/tests/tests/input_lut_e2e_test.rs` | **New** — 5-fixture legacy E2E with routing and evidence assertions. |
| `rust/export/tests/Cargo.toml` | Added `ner-color.workspace = true` dependency. |
| `rust/export/crates/runtime/src/baseline_recovery_tests.rs` | **New** native export smoke test (Input LUT + curve, preview-vs-export, CPU routing). |
| `rust/export/crates/runtime/Cargo.toml` | Added `image.workspace = true` for frame comparison. |
| `apps/editor-ui/src/features/editor/panels/color-workspace/tools/basic-correction-card.tsx` | Replaced stale Input-LUT options with the shared authority. |
| `rust/engine/tools/migration/extract-lumetri-inventory.cjs` | Corrected frozen-authority and emitted source paths. |
| `rust/export/crates/color/Cargo.toml` | Explicit dual licence declaration. |
| `rust/export/crates/color/ADOPTION.md` | Corrected donor provenance for curve math and `builtin.rs`. |
| `verify/fixtures/input-lut/*.json`, `verify/fixtures/input-lut/out/*.png` | Copied fixtures (originals untouched) and retained frame evidence. |
| `verify/audit_closure_final.log`, `verify/octavius_core_recheck.log` | Serial verification and independent full-suite evidence. |

All changes remain uncommitted. No push, PR, commit, reset, stash, clean or
other destructive Git operation was performed.

---

## 7. Remaining risks and recommended next action

| Risk | Status |
|---|---|
| GUI-driven browser E2E | **Not run** — browse binary absent; one-time setup needs approval. Native export path is verified instead. |
| Full `octavius-core` suite | **Not green** — 231 passed / 2 unrelated failures; keep visible. The reported 1-failure baseline is stale for this tree. |
| Mutation testing | **Inconclusive** — compiler `LLVM ERROR: out of memory` / `STATUS_STACK_BUFFER_OVERRUN`. Not a failure of the implementation and not successful verification. |
| GPU Input LUT | **Intentionally not implemented.** Active LUT frames are CPU-routed; do not claim GPU support. |
| F-07 numeric slot order | **Accepted residual** (§4), with a concrete migration and regression-test condition. |
| Creative look / scopes / audio / interchange / user `.cube` UI | Deferred until after closure. MOGRT is absent from the donor and remains a separate decision. |

**Recommended next action:** treat the colour foundation as verified at native
scope and resume feature work in the agreed order — Creative Look → Scopes →
Audio → Interchange — reusing `ner-color` and the shared option authority
rather than introducing a second colour-transform implementation. Before any
release claim, run GUI E2E and resolve the two unrelated `octavius-core`
failures in their own workstreams (keyframe D-001/D-003 only if explicitly
re-requested).
