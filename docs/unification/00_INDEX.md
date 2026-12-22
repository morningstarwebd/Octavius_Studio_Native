# Octavius Studio - Whole-Repository Unification Specification

**Status:** PROPOSED - engineering evidence package and implementation plan. Not an approved release decision.
**Date:** 2026-12-21
**Repository:** `D:/Octavius_Studio_Native` · branch `production-readiness` · HEAD `0402ce46d`
**Supersedes:** the phase-oriented framing in `analysis-output/RENDERING_ARCHITECTURE_UNIFICATION_SPEC.md` (kept as evidence source). The defect facts are the same; the contracts and the programme model here are newer.

## What this is

One specification for one continuous unification programme: the architecture Octavius must converge to, the defects blocking it, the exact implementation plan, and the gates that prove equality. It is not a phase plan - workstreams are parallel where file ownership and dependencies allow, and shared contracts are agreed before either side of a duplicate is replaced.

## Sections

| File | Contents |
|---|---|
| `00_MASTER_UNIFICATION_CHECKLIST.md` | **Operational authority.** One continuous checklist (contracts, workstreams, cross-contract integration, whole-application qualification), per-defect item template, master register fields, coordination rules. |
| `01_EVIDENCE_AND_CROSS_CHECKS.md` | How the evidence was gathered, the evidence classes, every live source cross-check, corrections to earlier claims, preserved hypotheses, and what remains unverifiable. |
| `02_AUTHORITATIVE_CONTRACTS.md` | The seven ownership contracts (Time, Media, Rendering, Capability, Persistence, Dispatch, Audio) with invariants, boundary types and the accepted contract revisions. |
| `03_UNIFIED_DEFECT_CATALOGUE.md` | The full cross-checked defect set, by severity, with locations and evidence class, plus the master-register requirements. |
| `04_IMPLEMENTATION_PLAN.md` | The continuous programme: shared foundations, integration ownership, workstreams with file ownership, exact changes with code, caller migration, consolidation rules, multi-agent operating model. |
| `05_VERIFICATION_GATES.md` | The equality gates: analytical oracle, golden fixtures, cross-backend parity, cross-language parity, negative fixtures, integration and CI - with the revision-2 usage rules. |
| `06_ENGINEERING_DELIVERY_AND_ARCHITECTURAL_BASELINE.md` | The normative delivery baseline: final architecture, exact subsystem outcomes, defect-closure standard, end-to-end acceptance scenarios and programme-wide acceptance criteria. |
| `07_CONTRADICTION_LOG.md` | Every document-to-document conflict found, with its resolution and evidence. |
| `08_REQUIREMENT_TRACEABILITY_MATRIX.md` | Each normative requirement mapped to owning document, workstream, finding IDs and verification gate. |
| `09_CONSISTENCY_REPORT.md` | Final consistency pass: checks performed, results, and the freeze statement. |

Supporting evidence: `tests/check_numerics.py` (reference script for the time, colour and FP16 contracts) and `tests/check_numerics_output.txt` (its exact last output - `ALL CHECKS PASS`). Run with `python docs/unification/tests/check_numerics.py`; this is documentation evidence, not an engine implementation test.

## Programme model (fixed interpretation)

- S1-S6 are **shared foundations**, not six sequential milestones. A checklist item defines the contract, implements the correction, creates the regression test, migrates callers and tests integration - and stays open until all of it passes.
- W1-W8 are **parallel implementation streams**, not eight phases.
- "One programme" does not mean editing everything simultaneously: work runs in parallel where file ownership and interfaces allow, with shared contracts agreed first.
- A defect may turn out obsolete, duplicated, invalidated or an intentional limitation - it is still individually resolved and documented, never silently dropped.

## Accepted corrections (from the engineering assessment, 2026-12-21)

These are incorporated throughout, not optional:

1. **Kdenlive does not prove a GUI without its own project model.** Kdenlive keeps its editing/project representation; MLT is the rendering basis and Kdenlive-specific metadata extends it. Octavius precedent: one authoritative semantic representation, an editing-oriented model is allowed, but no second authority that can silently disagree.
2. **The CPU renderer is not the unquestionable oracle.** It stays the reference only for operations whose correctness is established. Every operation gets an independent semantic oracle (analytically calculated fixture) before either backend is called correct.
3. **Compound clips preserve group semantics.** Parent opacity, transform, mask and effects apply to the combined result. Where required, a compound is a nested render subgraph with an explicit group-composite boundary - never a blind flatten.
4. **The capability table carries the full capability model**, not just a backend label: backend, profile, formats, alpha, masks, keyframes, preview/export availability, hardware requirements, fallback, determinism/cacheability.
5. **Media identity is three-level:** `MediaBlob` (content hash, physical path, byte length) / `MediaAsset` (asset id, blob id, metadata, provenance, derivation) / `MediaReference` (project, asset, owner). Two assets may share one blob.
6. **Export validation compares against the authoritative render specification**, not against "some expected source pixels": decoded frame vs expected frame with explicit lossy-encode tolerance; audio vs expected samples, timing and channel layout - never a blanket non-silence test.
7. **The oversized-frame policy is explicit:** one validated oversized frame is admitted only when the queue is empty, must be acknowledged/released before another, an absolute memory budget rejects anything larger, and the normal in-flight limit resumes afterwards.

## Evidence qualifications that stay attached

- `[package]` line references were captured at `e0e39ab8d` and reconciled at `4f826cbe9`; the tree has since moved. Every inherited location is re-checked immediately before editing.
- `TL-N01` and `NEW-02` remain STRONG HYPOTHESIS until their reproduction tests pass.
- The "34 s audio prep" figure is withdrawn - it has no repository evidence. Only the historical 2.4-3.5 s instrumentation remains, and it has not been re-measured.

## Relationship to existing documents

- `analysis-output/forensic-2026-12-21/` - the evidence package (defect register, exact code evidence, duplication map, benchmark baseline).
- `analysis-output/RENDERING_ARCHITECTURE_UNIFICATION_SPEC.md` - the first specification draft (phase-oriented).
- `analysis-output/PROFESSIONAL_ARCHITECTURE_VERIFICATION.md` - the professional-reference comparison.
- This folder - the binding draft of the unification contracts and plan, once the team accepts it.
