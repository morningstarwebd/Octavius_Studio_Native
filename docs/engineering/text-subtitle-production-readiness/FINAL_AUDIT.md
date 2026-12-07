# Final Audit (this session)

Honest status against the programme's definition of done. Not production-ready.

| Requirement | Status |
|---|---|
| 1. Every feature accounted for | Inventory delivered (Phase 0 report); runtime behaviour not verified |
| 2. Canonical property ownership | Designed and documented; not implemented |
| 3. Typed, versioned domain models | Proposed only; blocked on shared state contract |
| 4. All editable properties validated | Not started; gap documented (6 of 21+ maps) |
| 5. All mutations on the command layer | Partially: facade exists and is used by newer paths; legacy paths remain |
| 6. Transactional, undoable operations | Existing facade/batch mechanism preserved; caption gestures not fully migrated |
| 7. Presets preserve clip identity | Not fixed (delete/recreate paths remain) |
| 8. Multi-selection correct | Broadcast works; mixed-value display not fixed |
| 9. Word/line identity reliable | Not implemented |
| 10. Preview/export same semantics | Three DOM resolvers remain; no parity test added |
| 11. Existing projects survive migration | No migration written; no project opened |
| 12. SRT/VTT interchange | SRT export preserved; import not implemented |
| 13. Offline text functionality | Remote font URLs remain |
| 14. Known defects fixed or blocked | 9 repaired, 7+ documented as open/blocked |
| 15. Regression/integration tests pass | 122 TS caption tests pass; Rust suites not run |
| 16. No unresolved critical architectural defects | Not met |
| 17. All work documented | This ledger |
| 18. No commits or pushes | Confirmed |

## What was actually changed

Six UI files in the text/caption workstream (see EXECUTION_LOG.md). No shared contract, Rust model, VCS, preview or docs owned by other workstreams was modified.

## Independent review notes

- The repairs are static-verified and typechecked but not runtime-exercised; they should be treated as fixed-on-inspection until a UI test exists.
- The largest risks remain the index-keyed word overrides and the delete/recreate preset paths; both require the canonical model first.
- A localhost REST layer was deliberately not added (see ARCHITECTURE.md).

## Final status (2026-12-07)

`INVESTIGATION COMPLETE — AWAITING G9 OWNER DECISION — INTEGRATION NOT AUTHORIZED — NOT PRODUCTION-READY.`

- The ten required decisions are in `G9_DECISION_REQUEST.md`; none is implicitly approved.
- The GStreamer/Cargo verification task is a separate workstream with separate evidence and gates; it does not change this status.
- No parallel caption store, destructive migration or premature integration is authorized.
- Next sequence after approval: `G9 APPROVED → CONTRACT FROZEN → DUAL-READ ADAPTER → VERTICAL SLICE → PERSISTENCE VERIFICATION → PREVIEW/EXPORT PARITY`.
- Open async UX gap (2026-12-07): `caption-words.tsx` fire-and-forgets `dispatchEditorCommands`; a native decline is reconciled by the facade but never surfaced to the user. This is an interaction defect, not data corruption or an undo failure. Owner: the dispatch-facade contract. The noop local-state side effect was fixed by classifying the edit before `setData`.
