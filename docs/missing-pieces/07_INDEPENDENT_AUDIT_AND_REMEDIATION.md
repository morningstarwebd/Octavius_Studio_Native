# 07 — Independent audit and remediation

An independent auditor (separate session, no implementation context, read-only)
reviewed the colour adoption while treating every earlier claim as unverified.
Its verdict was: **"Not safe to build on as-is."** This document records the
findings and the remediation actually applied.

The audit did **not** run tests; it inspected source and computed algorithm
differences directly. The findings below are therefore evidence-backed source
observations, not test-derived claims.

---

## 1. Findings and current status

| ID | Severity | Finding | Status after remediation |
|---|---|---|---|
| F-01 | blocker (parity claim) | CPU `curve_lut` sorts+dedups x and removes endpoint duplicates; WGSL kept a zero-width duplicate segment, changing tangents. Auditor computed ~±14–21 LSB divergence on ordinary curves. | **Fixed.** Identical canonicalization in CPU (`rgb_curve_lut`) and WGSL (`lc_rgb_curve`): skip x ≤ 1e-6, x ≥ 1−1e-6, and near-duplicate x. Golden test now samples the curve interior. |
| F-02 | major | `lumetri_input_lut` is never packed to GPU; WGSL has no LUT stage, so GPU exports silently ignore the selected camera LUT. | **Mitigated, not GPU-implemented.** `pipeline.rs::input_lut_requires_cpu` routes any frame with an active, transform-bearing Input LUT to the CPU compositor. GPU path no longer silently differs; it is bypassed. |
| F-03 | major | A fourth, stale 5-option Input-LUT list in `color.ts` was rendered by the generic effect rack, offering `red-log` (identity) and hiding LogC4/Apple Log. | **Fixed.** `color.ts` imports the shared `INPUT_LUT_OPTIONS` from `model.ts`. |
| F-04 | major | Legacy persisted values no longer in any `<option>` rendered as a blank select with no warning; `basic-correction.tsx` wrote `undefined` for "none", deleting the key. | **Fixed.** `basic-section.tsx` renders a disabled "Legacy: … (identity)" option and a tooltip; `basic-correction.tsx` writes the literal `"none"`. |
| F-05 | minor | Docs overclaimed byte-exactness while the test asserted a tolerance and used a uniform frame at a control point; `ADOPTION.md` still said GPU parity was not implemented. | **Fixed here and in §03/§04.** The corrected test uses interior control points and still reports byte-exact results; claims now state what was measured. |
| F-06 | minor | Donor MIT/Apache notices not vendored. | **Fixed.** `LICENSE-MIT`, `LICENSE-APACHE` and `NOTICE` copied into `rust/export/crates/color/`. |
| F-07 | minor | `builtin.rs` slot order differs from the UI option order for the two new curves. | **Open (accepted).** Only wire strings cross the boundary, so numeric order cannot currently select a wrong curve. Recorded to prevent future reuse of raw indices as a public contract. |
| F-08 | minor | Comments claimed unsupported legacy values "fail closed to index 0"; code returns a nonzero slot resolving to `None`. | **Fixed.** Comments in `bridges.rs` and `params.rs` now describe the nonzero-slot → `None` → identity behaviour. |
| F-09 | nit | Generated registry header still said "12 input LUT options". | **Fixed.** Header says 10. |
| F-10 | minor | `curve_lut` divided by `(n-1)` for `n<2`; `sample_lut` underflowed for `len<2`. | **Fixed.** Both return identity for degenerate inputs. |
| F-11 | minor | Renderer indexed the point store using an unclamped `count`. | **Fixed.** `rgb_curve_lut` clamps `count` to 8. (`from_browser` already clamped.) |
| F-12 | nit | Stale "piecewise-linear" call-site comment in WGSL. | **Fixed.** Now says monotone cubic. |
| F-13 | minor | `basic-section.tsx` hardcoded its option list. | **Fixed.** Imports the shared `INPUT_LUT_OPTIONS`. |
| F-14 | minor | No UI test for legacy preservation / option authority. | **Fixed.** Added `tests/input-lut-option-authority.test.ts`. |
| F-15 | nit | Mis-indented `defaults.rs` field; unrelated changes bundled in the GPU diff. | **Fixed** for the indentation. Unrelated concurrent changes were not touched by this work. |

## 2. Silent edit-loss paths (auditor's highest-priority section)

The auditor traced a stored legacy value such as `basicCorrection.inputLut =
"sony-slog2"` through save → hydrate → store → UI → export:

- **No automatic overwrite or deletion of the stored value was found.** The
  reducer deep-merges params without whitelisting, `Effect.params` is an opaque
  JSON map, and the VCS `ColorGradingAdapter` explicitly does not own clip
  effect params.
- **The real defects were display and render semantics:** the select rendered
  blank; the renderer resolved the legacy slot to identity with no UI warning;
  the generic effect rack could visibly select an unsupported curve.
- After remediation the legacy value is displayed as a disabled labelled
  option, the rack shares the authoritative list, and the identity behaviour
  is stated in code comments and in the panel tooltip. The value is still
  preserved bit-for-bit.

**Honest limitation:** an old project using a legacy value still exports with
no LUT transform. That is intentional fail-closed behaviour, not a conversion
to a different curve — but it is a visible behaviour change from the TS
preview that the project may have been authored against.

## 3. Verification after remediation

| Command | Result |
|---|---|
| `cargo test -p ner-color -j 1` | **30 passed; 0 failed** |
| `cargo test -p ner-gpu -j 1` | **17 + 48 passed; 0 failed** (includes naga WGSL validation) |
| `cargo test -p ner-evaluation --test evaluation_test input_lut -j 1` | **1 passed** |
| `cargo test -p ner-renderer --lib -j 1` | **451 passed; 0 failed** |
| `cargo test -p integration-tests --test golden_parity_test -j 1` | **8 passed; 0 failed** |
| `cargo test -p integration-tests --test golden_parity_test golden_lumetri_rgb_curve_cpu_gpu_parity -j 1 -- --nocapture` | `[GOLDEN] lumetri rgb-curve parity: mean=0.000 max=0` |
| `cargo test -p octavius-core inventory_counts_match_generated_source -j 1` | **1 passed** |
| `pnpm typecheck` | **EXIT 0** |
| `node --import tsx --test tests/input-lut-option-authority.test.ts` | **1 passed** |

**Mutation check (attempted, inconclusive):** I temporarily reintroduced the
old GPU point-copy to confirm the strengthened golden test would fail. The
recompile hit a toolchain `LLVM ERROR: out of memory` /
`STATUS_STACK_BUFFER_OVERRUN`, so no trustworthy mutation result was obtained.
The file was restored from a verified backup and the test passed again with
`-j 1`. The audit's analytic divergence calculation plus the interior-point
test remain the evidence; do not claim a completed mutation test.

`-j 1` was required throughout: a combined parallel run repeatedly crashed the
compiler with the same OOM/stack-buffer error. This is an environment limit,
not a code failure.

## 4. Verdict now

The specific defects the auditor found are fixed or explicitly mitigated, and
all listed verification passed. What is **still not true**:

- There is no GPU implementation of the Input LUT (the frame is CPU-routed).
- F-07 (internal numeric slot order) remains an accepted, documented limitation.
- No independent re-audit of the *remediation* has been performed.
- No manual UI E2E with a real legacy project has been performed.

State: **Implemented · Unit-tested · Integration-tested · Independently audited
(findings) · Remediation verified by tests · NOT re-audited · NOT E2E-tested.**
