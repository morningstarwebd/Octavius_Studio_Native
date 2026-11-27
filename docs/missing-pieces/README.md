# Missing Pieces — FilmCraft capability adoption audit

This folder is the durable record of a capability-gap audit between
**FilmCraft** (`filmcraft-main/`, dual MIT/Apache-2.0) and **Octavius Studio
Native** (this repository), and of the code adopted from FilmCraft to close
the highest-value gaps.

Everything here is **read-only audit plus implemented code**; no bridge,
subprocess, wrapper or external adapter is involved. Donor code was copied
into Octavius crates and compiled as part of the native engine.

## Documents

| # | Document | Contents |
|---|---|---|
| 01 | [`01_CAPABILITY_GAP_AUDIT.md`](01_CAPABILITY_GAP_AUDIT.md) | The original gap analysis: audio effects, colour grading, curves/graphs, scopes. What each repo had and didn't have, and which implementation was more mature. |
| 02 | [`02_COLOR_ADOPTION_IMPLEMENTATION.md`](02_COLOR_ADOPTION_IMPLEMENTATION.md) | Everything that was missing and is now implemented: the new `ner-color` crate, wiring into evaluation and renderer, data flow, design decisions and fail-closed behaviour. |
| 03 | [`03_VERIFICATION_REPORT.md`](03_VERIFICATION_REPORT.md) | Exact commands, exact test counts, provenance/licence check, line-limit compliance, and known pre-existing failures. |
| 04 | [`04_REMAINING_WORK.md`](04_REMAINING_WORK.md) | What is still missing, with priority and acceptance criteria. Includes scopes, audio DSP and deliberately deferred items. |
| 05 | [`05_FILE_MANIFEST.md`](05_FILE_MANIFEST.md) | Every changed/new file with its role, line count and status. |
| 06 | [`06_INTERCHANGE_COMPATIBILITY_ANALYSIS.md`](06_INTERCHANGE_COMPATIBILITY_ANALYSIS.md) | What each system exchanges, inlets/outlets, use cases, MOGRT decision and phased plan. |
| 07 | [`07_INDEPENDENT_AUDIT_AND_REMEDIATION.md`](07_INDEPENDENT_AUDIT_AND_REMEDIATION.md) | Independent audit findings (including silent edit-loss paths), every fix applied, and post-fix verification. |
| 08 | [`08_AUDIT_CLOSURE_VERIFICATION.md`](08_AUDIT_CLOSURE_VERIFICATION.md) | Independent re-audit, legacy-project E2E, F-07 disposition, native application export smoke, exact commands/counts, files changed and residuals. |
| 09 | [`09_CREATIVE_LOOK_ADOPTION_AUDIT.md`](09_CREATIVE_LOOK_ADOPTION_AUDIT.md) | Discovery only: donor Creative Look/preset architecture, Octavius audit, source mapping, gaps, dependencies, proposed architecture, tests and risks. |
| 10 | [`10_CREATIVE_LOOK_IMPLEMENTATION_PROGRESS.md`](10_CREATIVE_LOOK_IMPLEMENTATION_PROGRESS.md) | Batch 1 (canonical authority / semantic IDs): changes, exact tests, exit criteria, unresolved mappings and Batch 2 prerequisites. |
| 11 | [`11_CREATIVE_LOOK_NATIVE_EQUIVALENCE_AUDIT.md`](11_CREATIVE_LOOK_NATIVE_EQUIVALENCE_AUDIT.md) | Batch 2 Phase A: exact CSS definitions, consumer trace, colour domain, native operation map and planned tests. |
| 12 | [`12_CREATIVE_LOOK_NATIVE_IMPLEMENTATION_PROGRESS.md`](12_CREATIVE_LOOK_NATIVE_IMPLEMENTATION_PROGRESS.md) | Batch 2 results: five native looks, CPU/GPU parity, preview/export integration, regressions, limitations and files changed (plus a Batch 3 addendum). |
| 13 | [`13_CREATIVE_LOOK_PARAMETER_BRIDGE_VERIFICATION.md`](13_CREATIVE_LOOK_PARAMETER_BRIDGE_VERIFICATION.md) | Batch 3: parameter-flow audit, validation/default policy, backend consistency, compatibility evidence and Batch 4 prerequisites (plus a Batch 4 addendum). |
| 14 | [`14_CREATIVE_LOOK_COMPLETENESS_AUDIT.md`](14_CREATIVE_LOOK_COMPLETENESS_AUDIT.md) | Batch 4: catalogue inventory, provisional mapping assessment, colour-space contract, rendering closure audit, LUT+look interaction evidence and Batch 5 prerequisites. |

## Status summary (do not read past this without the evidence file)

| Subsystem | Status | Evidence |
|---|---|---|
| Colour science crate (log curves, spaces, transforms, LUT I/O) | **Implemented · Unit-tested** | 30 tests pass |
| Input LUT application in the real pixel path | **Implemented · Unit-tested · Integration-tested** | bridge + pixel tests pass |
| Monotone-cubic tone curves | **Implemented · Unit-tested · Integration-tested** | 2 renderer pixel tests pass |
| GPU parity for the new curve math | **Implemented · Integration-tested** | 7-case byte-exact CPU↔GPU golden test: mean 0.000, max 0 |
| Interchange / template / MOGRT compatibility analysis | **Documented** | `06_INTERCHANGE_COMPATIBILITY_ANALYSIS.md` |
| Scopes (HLS vectorscope, HDR axis, agent API) | **Not implemented** | next phase |
| Audio DSP gaps (ducking, full PEQ, sync, remix, loudness parity) | **Not implemented** | next phase |
| User `.cube` / `.3dl` LUT loading through UI | **Not implemented** | parser exists, no UI path |
| Independent audit of the adoption | **Performed — findings remediated** | `07_INDEPENDENT_AUDIT_AND_REMEDIATION.md` |
| Independent re-audit of the fixes | **Performed — 4 gaps found and closed** | `08_AUDIT_CLOSURE_VERIFICATION.md` §1 |
| Legacy-project export E2E | **Performed — 5 copied fixtures, evidence retained** | `08_AUDIT_CLOSURE_VERIFICATION.md` §2 |
| Native application-level export smoke | **Performed — 112203-byte mp4, mean diff 2.422, CPU path asserted** | `08_AUDIT_CLOSURE_VERIFICATION.md` §3 |
| F-07 numeric slot order | **Accepted residual, documented with migration condition** | `08_AUDIT_CLOSURE_VERIFICATION.md` §4 |
| GUI-driven browser E2E | **Not performed** | browser binary absent; native export path used instead |
| Full `octavius-core` suite | **Not green — 231 passed / 2 unrelated failures** | `verify/octavius_core_recheck.log`; see §5 of doc 08 |

**Closure verdict: CLOSED on the three required gates at native scope** — not a
claim of GUI E2E, full-workspace green, or mutation-test confirmation.

All changes are uncommitted in the working tree. Nothing was pushed or published.
