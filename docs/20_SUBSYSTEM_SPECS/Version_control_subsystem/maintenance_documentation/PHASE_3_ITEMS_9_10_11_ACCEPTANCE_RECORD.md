# Octavius Studio VCS — Items 9/10/11 Formal Acceptance Record

**Date:** 2026-11-09 · **Decision authority:** user. This document records the user's formal rulings at the acceptance gate. It is the acceptance record, not an argument for it.

## Accepted at engine and persistence level

| Item | Status |
|---|---|
| 9 — Captions | **Accepted** (engine + persistence) |
| 10 — Text | **Accepted** (engine + persistence) |
| 11 — Color Grading | **Accepted** (engine + persistence) |

**Scope of acceptance:** the Rust VCS engine implementation and persistence behavior — ownership, merge/validation semantics, durability proofs (fresh-process sha256), and the fail-closed publication path. **Explicitly out of scope:** certification of TypeScript editor workflows and native rendering paths; those remain separate integration responsibilities.

**Superseding statements:** earlier documents' "Items 9/10/11 not accepted / acceptance pending" statuses are superseded by this record. Consolidated audit (`PHASE_3_ITEMS_9_10_11_CONSOLIDATED_INDEPENDENT_AUDIT.md`) and remediation re-audit (`PHASE_3_ITEMS_9_10_11_REMEDIATION_REAUDIT.md`) stand as the audit history; neither constitutes acceptance.

## Formal rulings

| ID | Subject | Ruling | Status |
|---|---|---|---|
| — | Items 9–11 acceptance | Accept at engine + persistence level | Decided 2026-11-09 |
| F-4 | adapter `merge()`/`plan_restore()` production status | **Option A — retain and document as contract-only.** Central merge engine is the production merge authority; immutable snapshot restoration is the production restoration mechanism; capability declarations must not be described as proof of registry dispatch into production. No production wiring just to make architecture look complete; revisit when the registry execution architecture is deliberately consolidated | Decided 2026-11-09 (narrowed from the three options: production wiring — Option B — requires its own design + tests) |
| F-13/A3 | write_order-10 tier ordering | **Accept documented invariant.** Tier may remain unchanged. **A3 closed by conditional acceptance** — reopen if any future adapter (i) reads another adapter's `write()` output, (ii) writes a path owned by another adapter, (iii) introduces ordering-sensitive reconstruction, or (iv) adds a cross-adapter dependency making registration order observable; the invariant must be tested when such a change lands. Conditional closure, not a claim ordering can never matter | Closed (conditional) 2026-11-09 |
| F-12 | relationship-scope conflict resolution (project.relationships DanglingReference etc.) | **Explicitly unsupported — fail closed.** No relationship-scope resolution arms authorized until a separate design establishes: entity impact per relationship conflict; dependent-entity reconstruction; authoritative vs derived projection reconciliation; deletion and resurrection handling; candidate validation before publication. Until then, explicit rejection is the correct behavior | Open by design 2026-11-09 |
| — | fail-closed resolution behavior (product-visible change) | Accepted | Decided 2026-11-09 |
| — | Item 12 — Media | Authorized with the ownership boundary below | Authorized 2026-11-09 |

## Recorded UX requirement (not implemented here — for the UI integration milestone)

The editor must not present a fail-closed resolution as a successful merge. On unsupported-scope resolution the UI must:

1. Identify that the selected conflict resolution is unsupported.
2. Explain that no merge was published.
3. Preserve the working project and branch references.
4. Allow the user to cancel or return to the conflict-resolution workspace.
5. Avoid losing the user's other valid resolution choices.

Additionally noted: `combine.rs` currently maps resolution failures to a generic `CombineResult::Conflict`, discarding the specific `ResolutionError` (e.g. `UnsupportedResolutionScope` with conflict id + path). **Error specificity must be preserved in the application-facing diagnostics when that integration is addressed** — the re-audit advisory F-10. This does not block Item 12.

## Deferred / pending (not acceptance blockers)

- F-12 (design deferred, fail-closed), LUT dependency model (Item 15), warning-tier files (8, incl. the 366-line `resolution_scope_test.rs` — do not split for the counter), TS UI and native rendering integration, `commit` authorization (HEAD `189f806e`; NOTHING IS COMMITTED).
