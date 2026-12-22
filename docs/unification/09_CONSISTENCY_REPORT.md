# 09 - Final Consistency Report

**Date:** 2026-12-21
**Scope:** `docs/unification/` - the whole-repository unification package.
**Result:** no unresolved contradictions remain within the reviewed package.

## 1. Checks performed

| # | Check | Method | Result |
|---|---|---|---|
| 1 | FilmCraft restoration/attribution/licensing tasks removed | Full-text search for `FilmCraft` across the package | Only policy statements, the contradiction log and the traceability matrix mention it. No task requires restoration. |
| 2 | CpalSink removal reconciled | Full-text search for `CpalSink`/`cpal_impl` | Every mention is conditional on proving no active caller or required device path depends on it (02 C7, 02 C7 revision, 04 W5). |
| 3 | Every register finding individually traceable | Extracted all IDs from `DEFECT_REGISTER.json` and matched them against the master checklist | 89/89 IDs present (43 registered + 46 new findings). |
| 4 | Completion vocabulary consistent | Read 03, 06 §14.1, 00 checklist | Verified requires post-change regression + applicable integration evidence; Superseded requires invalidation evidence; Accepted limitation requires approval, rationale, impact and remaining-risk tracking; an accepted limitation is never reported as fixed. |
| 5 | Verification ladder rewritten | Read 05 §1 | Evidence categories by kind; the deterministic acceptance check is defined as a repository-owned executable CI check; no hidden validator is claimed to exist. |
| 6 | Time-contract precision policy complete | Read 02 C1 + reconciliation additions | Wire error bound, rounding, tie-breaking, frame boundaries, speed/reverse, fractional rates, negative values and overflow are all specified. |
| 7 | Capability generation includes the full C4 schema and real executor verification | Read 02 C4 revisions + 04 S2 | Full schema fields listed; verification is against executor registration and dispatch paths, not against the generated table itself. |
| 8 | Rendering contract strengthened with colour definitions | Read 02 C3 + reconciliation additions | Alpha convention, compositing space, transfer functions, intermediate precision, HDR/SDR position and per-backend tolerances are defined. |
| 9 | Persistence/media migration acceptance complete | Read 02 C5 additions + 04 W4 | Old projects, older VCS snapshots, interrupted migration, missing media, recovery journals, duplicates and backup/rollback are covered. |
| 10 | Performance qualification reproducible | Read 06 §10 | Declared minimum hardware profile; committed or deterministically generated workloads with checksums and fixed settings. |
| 11 | Cross-references resolve | Extracted every `NN_*.md` reference and tested existence | All referenced documents exist. |
| 12 | No source code, tests, project data or Git state modified | `git status` review | Only untracked documentation under `docs/unification/` and pre-existing untracked artifacts. No staging, commit, branch change, reset, clean or stash. |

## 2. Corrections delivered

1. FilmCraft removed from all task lists; exclusion policy preserved (CL-02).
2. CpalSink removal made conditional everywhere (CL-03).
3. Master checklist expanded with §E: one row per register ID (89).
4. Completion vocabulary reconciled (CL-05).
5. Verification ladder replaced by evidence categories (CL-04).
6. Time precision policy completed.
7. Capability verification tied to real executors.
8. Colour model, HDR position and backend tolerances defined.
9. Migration acceptance for projects, VCS snapshots and recovery completed.
10. Performance qualification anchored to the minimum hardware profile and reproducible workloads.

## 3. Deliverables

1. **Updated documents** - `00_INDEX`, `00_MASTER_UNIFICATION_CHECKLIST`, `02_AUTHORITATIVE_CONTRACTS`, `03_UNIFIED_DEFECT_CATALOGUE`, `04_IMPLEMENTATION_PLAN`, `05_VERIFICATION_GATES`, `06_ENGINEERING_DELIVERY_AND_ARCHITECTURAL_BASELINE`.
2. **Contradiction log** - `07_CONTRADICTION_LOG.md` (16 conflicts, all resolved).
3. **Requirement traceability matrix** - `08_REQUIREMENT_TRACEABILITY_MATRIX.md` (36 requirements mapped to owner, findings and gates).
4. **This report.**

## 4. Preserved without change

- Every finding ID and evidence classification from the register.
- No finding removed; no verified finding downgraded; no hypothesis upgraded.
- Defect counts unchanged (43 registered + 46 new + 91 referenced; not asserted as unique).
- The one-continuous-programme model and parallel file ownership.
- All evidence documents in `analysis-output/`.

## 5. Remaining open items (not contradictions)

Evidence questions that stay explicitly open: TL-N01 resurrection reproduction; NEW-02/VCS-N2 root cause; live UI behaviour (no browser-level E2E harness); VFR magnitude; SSRF exploitability; caption accuracy; clean-machine install; full playback/shell/export suites on a qualified host.

## 6. Freeze statement

The package is internally consistent: every mandatory correction is reconciled, all references resolve, every register finding remains traceable, and the implementation and verification instructions no longer conflict. It is ready to be frozen as the binding specification once the engineering assessment approves this revision.

VERDICT: PASS - no unresolved contradictions within the reviewed package; open evidence questions are recorded as hypotheses, not conflicts.

## 7. Technical correction pass (second pass, 2026-12-21)

Three inconsistencies were found on review and corrected with executable evidence (Python 3.12 reference checks, executed this session):

| ID | Existing inconsistency | Corrected normative rule | Evidence |
|---|---|---|---|
| A (C1) | `floor(t × rate + 1e-7)`: at 24 fps the epsilon is ~0.000012 frames - smaller than the wire rounding it was meant to absorb. The 0.5 µs wire-error claim also fails across the i64 range (half-ULP reaches 1000 µs at 9.2×10¹⁵ ms). | Integer arithmetic `floor((w_µs + 1) × rate_num / (1_000_000 × rate_den))`; declared supported range `|t| ≤ 2^42 ms` where total wire error ≤ 1 µs; half-open frame intervals; documented ±1 µs ambiguity biased upward by at most 1 µs. | Old rule: **95/280** boundary cases fail. Corrected rule: **224/224** guaranteed cases pass. Concrete failure: 23.976 fps, n=1 boundary 41,708.333 µs → wire 41,708 µs → old rule returns frame 0. |
| B (C3) | sRGB and Rec.709 were grouped together under one sRGB EOTF. | Separate primaries (shared), transfer functions (sRGB EOTF, BT.709 inverse OETF, BT.1886), matrix coefficients (BT.709/BT.601), range (limited/full), alpha, working and delivery spaces. SDR scope preserved; no HDR implementation. | Encoded 0.5 → 0.2140 / 0.2596 / 0.1895 linear. Encoded 0.02 → 0.00155 / 0.00444. Limited-range neutral Y'=126 → 0.5023; white Y'=235 → 1.0. |
| C (C3) | Fixed "2 LSB" FP16 tolerance. | `|a - e| ≤ max(1e-5, ULP16(e))`; alpha exact at clamped 0/1; NaN/Inf/out-of-range are hard failures. | One ULP: 9.77e-4 at 1.0, 6.10e-5 at 0.1; subnormal floor 5.96e-8. |

**Re-run checks:** the 12 checks of §1 plus 3 correction checks. All document-level checks pass. One honest limitation: the RGBA8/FP16 tolerances are specified, not yet exercised against renderer output - no pixel test exists in the repository yet (D-17, REND-N1 remain open). The time-boundary rule is proven by a reference script, not yet by the Rust time module (S3 is not implemented).

**Document hashes (SHA-256, first 16 hex chars) after the correction pass** - `09` itself is excluded because this append changes it:

```
00_INDEX.md                                          eb879d77ce962441
00_MASTER_UNIFICATION_CHECKLIST.md                    fe0b9423ffdad82b
01_EVIDENCE_AND_CROSS_CHECKS.md                       38ed530c62b9e1c7
02_AUTHORITATIVE_CONTRACTS.md                         e068781c7fbe9cc3
03_UNIFIED_DEFECT_CATALOGUE.md                        c0a0d9cd475c68af
04_IMPLEMENTATION_PLAN.md                             16c658487a9688f0
05_VERIFICATION_GATES.md                              b598db8abf2f31c1
06_ENGINEERING_DELIVERY_AND_ARCHITECTURAL_BASELINE.md 33c3cf27eb3280eb
07_CONTRADICTION_LOG.md                               1be09210b9d32d94
08_REQUIREMENT_TRACEABILITY_MATRIX.md                 44eff3d715b7101a
```

**Repository status:** `docs/unification/` is untracked (`?? docs/unification/`); tracked changes = 0; HEAD `0402ce46d`. `git diff` cannot show changes in untracked files - the hashes above are the verifiable record. Nothing was staged, committed, reset or cleaned.

**Unresolved limitations:** the numerical rules are specifications plus reference checks - not engine implementations; the ambiguous ±1 µs boundary band is accepted and documented; HDR remains out of scope.

VERDICT: PASS for the documentation corrections; implementation of the corrected rules remains open work.

## 8. Technical correction pass 3 - complete numerical contracts (2026-12-21)

| ID | Remaining issue | Corrected normative rule | Executable evidence |
|---|---|---|---|
| A (C1) | The `+1 µs` bias was justified against the integer input only; the Rust cast was unchecked; representation, quantization and bias were not separated. | Complete wire-error decomposition `≤ 1.7383 µs` (quant 0.5 + repr 0.4883 + mul 0.25 + int-round 0.5); intentional bias `DELTA_US = 2` with effective shift `[0.2617, 3.7383] µs`; guaranteed region `frac(x) ≤ 1 − rate×3.7383e-6`; ambiguous only below a boundary, never a lower frame; `checked_add`/`checked_mul` + `i64::try_from`; negative preroll in an explicit domain. | Script part A - measured max wire error 0.5 µs over 420 samples, deviation ∈ {0,+1}, i64 fit verified. |
| B (C3) | Source decode, display EOTF and working space were still conflated; `BT.1886 = c^2.4` was presented as universal. | Separated source decode (sRGB still / BT.709 video / BT.601 SD), metadata-driven matrix/range with explicit fallback and rejection of invalid metadata, chroma siting, scene-referred linear working space, BT.1886 only as a display EOTF with `a,b` from black/white luminance, separated display and delivery outputs. SDR only. | Script part B - sRGB 0.2140 vs BT.709 0.2596 at 0.5; BT.1886 black 0.1/white 100 → 21.6, proving it is not `V^2.4`; BT.601 vs BT.709 differ by 0.0401. |
| C (FP16) | The acceptance function restricted values to `[0,1]`, ignored negatives and overshoot, did not validate the expectation and used an exponent formula for ULP. | Full contract: RGB domain `[-65504, 65504]`, alpha `[0,1]`; hard failures for NaN/Inf/out-of-range; RGB = absolute floor `1e-5` or same-sign ULP ≤ 2; alpha exact at 0/1 else ULP ≤ 1; ULP from actual FP16 bit patterns with monotonic ordering across ±0; RGBA8 remains an independent ≤ 1 LSB rule. | Script part C - 21 cases pass (exponent transition, subnormals, signed zero, negatives, >1, FP16 max, alpha endpoints, NaN/Inf). |

**Retained evidence:** `tests/check_numerics.py` and `tests/check_numerics_output.txt` (48 lines, final line `ALL CHECKS PASS`, exit 0). Run: `python docs/unification/tests/check_numerics.py`.

**Re-run consistency checks:** all document-level checks pass; no malformed contract rows remain (the outdated `+1 µs`, `2 LSB` and universal `c^2.4` statements were replaced in `02` and `05`).

**Document hashes (SHA-256, first 16 hex chars)** - `09` excluded because this append changes it:

```
00_INDEX.md                                          a61db9b386e1a732
00_MASTER_UNIFICATION_CHECKLIST.md                    fe0b9423ffdad82b
01_EVIDENCE_AND_CROSS_CHECKS.md                       38ed530c62b9e1c7
02_AUTHORITATIVE_CONTRACTS.md                         8a4f8f18e5fa2bb7
03_UNIFIED_DEFECT_CATALOGUE.md                        c0a0d9cd475c68af
04_IMPLEMENTATION_PLAN.md                             16c658487a9688f0
05_VERIFICATION_GATES.md                              7e2e6c9ac9f74eed
06_ENGINEERING_DELIVERY_AND_ARCHITECTURAL_BASELINE.md  33c3cf27eb3280eb
07_CONTRADICTION_LOG.md                               c8f94074c5ed7c3d
08_REQUIREMENT_TRACEABILITY_MATRIX.md                  5374f5b4cc2a5bdf
tests/check_numerics.py                               397615aac721e694
tests/check_numerics_output.txt                        43524fb5b49e1033
```

**Repository status:** `docs/unification/` untracked; tracked changes 0; HEAD `0402ce46d`. Nothing staged or committed.

**Unresolved limitations:** the contracts are proven by a reference script only - not implemented in the Rust time module, renderer or audio path; no pixel test yet exercises the RGBA8/FP16 rules (D-17, REND-N1 remain open); the ≤ 3.74 µs boundary ambiguity is accepted and documented; HDR is out of scope.

VERDICT: PASS for the numerical documentation contracts; engine implementation remains open.

## 9. Technical correction pass 4 - containment semantics and independent fixtures (2026-12-21)

This pass is the response to the review that rejected the previous PASS. It corrects real errors, not prose.

| ID | Issue found | Corrected rule | Evidence |
|---|---|---|---|
| A (C1) | The error bound did not separate the integer-µs → f64 step | That step is **exact** (max 4.398×10¹⁵ µs < 2^53), so the complete bound over the actual sequence is **1.7383 µs** = 0.5 quant + 0 + 0.4883 div + 0.25 mul + 0.5 round. Printed and asserted by the script. | Part A output line |
| B (C1) | The `+2 µs` bias silently redefined frame containment | Bias removed from the normative mapping. Exact rational containment `floor(t × rate)`; wire timestamps return `Certain(n)` or `Ambiguous { lower, upper }`; the true frame is always inside the set; uncertain timestamps are never silently advanced. The bias is now a **negative fixture** that must fail. | 420 samples (incl. negative preroll), 292 ambiguous, **0 violations**; biased rule fails just below a boundary |
| C (C1) | `debug_assert!` used as rate validation | Runtime `FrameRate::new` with typed errors (zero/negative/unsupported), checked arithmetic and `i64::try_from`. | Contract + Rust reference in 02 C1 |
| D (C3) | Full-range chroma divisor was 127 | `2^n−1` with centre `2^(n−1)`. | BT.601 JPEG primaries round-trip within 2/255 (red 0.996, green 1.001, blue 0.996); BT.709 red within 3/255 |
| E (C3) | Metadata fallback inferred from resolution; bit depth/chroma siting unspecified | Declared stream → container → codec convention → declared default with warning; contradictions rejected. 8/10/12-bit tables; siting from metadata/codec table; defined upsampling; unsupported rejected. | 10/12-bit white → 1.0; siting fixtures `[0.2,0.4,0.6,0.6]` centred vs `[0.2,0.2,0.6,0.6]` left |
| F (FP16) | Misleading test labels; 65505 described as rounding to inf | Tests generated from adjacent bit patterns with counted ULP distances; overflow threshold (65520 → inf) separated from the domain limit (65505 rejected). | 8 bit-pattern pairs pass; `65520` bits = 0x7C00 |
| G (FP16) | Tolerance could read as parity proof | Stated as a comparison policy only; oracle f64 error is far below one FP16 ULP; RGBA8 independent. | 02 C3 justification row |

**Retained evidence:** `tests/check_numerics.py` and `tests/check_numerics_output.txt` - 63 lines, **53 PASS, 0 FAIL**, exit 0. The script uses independently derived expected literals and negative fixtures (old epsilon rule, +2 µs bias, divisor-127 chroma, exponent-formula ULP); it does not merely assert that its own implementation satisfies itself.

**Document hashes (SHA-256, first 16 hex chars)** - `09` excluded because this append changes it:

```
00_INDEX a61db9b386e1a732        06_BASELINE 33c3cf27eb3280eb
00_MASTER fe0b9423ffdad82b       07_CONTRADICTION c7fee393f2354180
01_EVIDENCE 38ed530c62b9e1c7     08_TRACEABILITY 427ac4356442831c
02_CONTRACTS 6476cf2de9f89330     tests/check_numerics.py a02e23f8bcdce516
03_CATALOGUE c0a0d9cd475c68af     tests/check_numerics_output.txt 3919db0ed75128fd
04_PLAN 16c658487a9688f0
05_GATES 0ac2f9f928e12ed4
```

**Repository status:** `docs/unification/` untracked; tracked changes 0; HEAD `0402ce46d`. Nothing staged or committed.

**Unresolved limitations:** the contracts are proven by a reference script only - not implemented in the Rust time module, renderer or audio path; no pixel test yet exercises the RGBA8/FP16 rules (D-17, REND-N1 remain open); wire-timestamp ambiguity is reported, not resolved, by design; HDR is out of scope.

VERDICT: PASS for the corrected numerical documentation contracts (containment semantics restored, complete error model, independent fixtures); engine implementation remains open.

## 10. Freeze - implementation-entry decision (2026-12-21)

The three final items are resolved in `02_AUTHORITATIVE_CONTRACTS.md`:

1. **Complete error-bound derivation** (C1 derivation 1) - every operation of `integer µs → f64 → ms → wire → f64 → integer µs` accounted; the integer→f64 step proved exact under `|t| ≤ 2^42 ms`; total `0.5 + 0 + 0.4883 + 0.25 + 0.5 = 1.7383 µs`. The bound is valid for the complete sequence, not a sum of assumed bounds.
2. **Universal uncertainty-set containment** (C1 derivation 2) - `lower ≤ F ≤ upper` proved by monotonicity of floor for every supported timestamp, rate and preroll value; endpoints `[lower, upper]` inclusive; frame intervals half-open `[n/r, (n+1)/r)`; negative timestamps, i128 overflow limits and unsupported rates specified. The 420-sample run is regression evidence only.
3. **FP16 tolerance scope** (C3) - RGB 2-ULP and alpha 1-ULP are representation-level comparison rules, not parity guarantees; permitted domain stated; operation-specific parity requires separate tests; no tolerance was widened.

**Correction found during this pass:** the uncertainty band still carried the pre-removal 3.7383 µs; it is now the proven `1.7383 µs × rate` (CL-28).

**Reference script:** `tests/check_numerics.py` → 64 lines, **54 PASS, 0 FAIL**, exit 0 (`tests/check_numerics_output.txt`).

**Documentation status: FROZEN** as the implementation baseline. Documentation-contract work is complete. It is reopened only if implementation exposes a demonstrable contradiction or mathematical defect.

**Document hashes (SHA-256, first 16 hex chars)** - `09` excluded because this append changes it:

```
00_INDEX a61db9b386e1a732        06_BASELINE 33c3cf27eb3280eb
00_MASTER fe0b9423ffdad82b       07_CONTRADICTION fb435c08d7deb102
01_EVIDENCE 38ed530c62b9e1c7     08_TRACEABILITY 427ac4356442831c
02_CONTRACTS 17e43244e2b2d9f9     tests/check_numerics.py 23f30d42734ea353
03_CATALOGUE c0a0d9cd475c68af     tests/check_numerics_output.txt 87011590b849861f
04_PLAN 16c658487a9688f0
05_GATES 14faf7526a8f2c40
```

**Repository status:** `docs/unification/` untracked; tracked changes 0; HEAD `0402ce46d`. Nothing staged or committed.

VERDICT: PASS - numerical documentation contracts frozen; implementation proceeds against them.
