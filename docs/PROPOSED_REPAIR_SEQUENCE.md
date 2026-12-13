# Proposed Phase 2 repair sequence — pending authorization

This is a dependency plan, **not implementation approval**. Each gate requires an evidence-supported cause and an isolated regression test before code changes.

1. **Preserve/build-identify the UAT binary.** Record executable hash and packaging source revision; create a separate diagnostic project and cache root so the UAT baseline stays untouched.
2. **Resolve the crash first.** Capture faulting module/stack and synchronized drop → extraction IPC → worker trace for both original long files. Repair the exact failing owner and verify no crash, companion correctness, rollback and resource bounds.
3. **Repair confirmed Color Matte metadata loss.** Keep RGBA through drag payload and canonical clip details; compare preview/export pixels and save/reopen. Independently define and test Adjustment Layer over-footage behavior.
4. **Establish and repair sequence/export timing and range.** Capture authoritative sequence rate, marks and native submission payload. Address FPS and In/Out at the proven boundary; verify frame count, timestamps, audio sync and boundary frames together.
5. **Repair confirmed project-name callback.** Dispatch into project state, then verify native mirror, save/reopen and rename.
6. **Resolve sequence controls and keyboard undo.** Capture actual input/key events, focus target and command results; correct the failing gate while retaining one history owner.
7. **Resolve cache generation/consumption/invalidation.** Add read-only telemetry first. Compare projection keys and pixels across each edit class, profile, restart and cancellation; change cache behavior only where mismatch is demonstrated.
8. **Resolve Program overlay and drop contract.** Correlate stream/presentation state with DOM; clarify collision policy for drops and verify coordinate mapping with zoom/scroll.
9. **Run integrated desktop regression and then resume performance qualification.** Cover original media, project persistence, preview/export parity, timebase/range, cache, editing shortcuts and light-to-high density timeline load.

Dependencies: crash resolution unlocks meaningful long-media stress; sequence state feeds FPS, export range and cache profiles; matte metadata feeds preview/export parity; stable preview/cache telemetry is needed before interpreting buffering behavior. Existing UAT coverage remains partial until the 458 untested inventory records receive separate qualification.
