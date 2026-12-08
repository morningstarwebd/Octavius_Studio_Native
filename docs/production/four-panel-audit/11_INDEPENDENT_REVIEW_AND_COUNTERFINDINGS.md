# 11 — Independent Review and Counterfindings

The reviewer's job is to try to disprove the panel findings, not to approve them.
This review re-inspected the highest-severity claims directly in source. Lower-severity
items were accepted on their cited evidence and are marked as such.

## Claims independently re-verified (against source, by the reviewer)

| Claim | Verification | Outcome |
|---|---|---|
| TL-D1 (P1) Clear All bricks the project | `reducer.ts:700-720` sets `sequences: {}` while spreading `...state` (rootSequenceId unchanged); `reducer.ts:385-388` `ADD_TRACK` returns state when `sequences[rootSequenceId]` is missing; `adoption-dialogs.tsx:57` dispatches `clearAll()` from a real UI dialog | **UPHELD**. Reachable from the UI and mechanically confirmed. |
| TL-D4 (P1) Lock bypass + TS/Rust divergence | `rust/.../reducer/clips.rs` contains no lock check (only a `locked: false` field default); TS reducer has 12 lock-guard uses (partial); `dispatch-facade.ts:231` dispatches locally then `:247` mirrors to Rust unconditionally, never consulting the local result | **UPHELD**. The divergence mechanism is exact. |
| TL-D14 (P1) Persistence authority inversion + save not draining | `drainPendingNativeDispatches` has exactly one caller (`agent-tasks.ts:899`), none in the save/open path; boot loads localStorage into TS then `hydrateProject` overwrites the native store (`editor.tsx:95-99,129`); the reviewer independently found the same save/mailbox ordering gap (PR-2) before reading this report | **UPHELD**. Independently corroborated from two directions. |
| PV-D1 (P2) Pause leaves the transport mirror `playing:true` | `native-transport.ts:208` is the only `latest = transport` write (plus uninstall `:239`); no non-notifying record function exists; the driver applies the pause response without touching the mirror | **UPHELD** structurally. Runtime confirmation would need a paused-edit session; not executed. |
| PV-D2 (P3) `octavius://preview-frame` never emitted | grep over `apps/desktop/src-tauri/src/*.rs`: the literal appears only in doc comments (`preview_identity.rs:98`, `preview_loop.rs:33`) | **UPHELD**. |

## Claims the reviewer could not independently confirm (accepted on cited evidence)

- The remaining TL P2/P3 items (D3, D5–D13, D15–D36): accepted on the auditor's file:line
  evidence; not re-derived line by line in this review.
- SM-1–SM-15 and their severities: accepted on cited evidence. SM-4 (locked-track ripple)
  shares its root with TL-D4, which the reviewer did uphold.
- PM-1/PM-2 identity duplication: the mechanism is plausible from the cited code, but the
  reconciliation test uses a stub, and the reviewer did not execute a real double
  registration. Confidence: medium. The runtime observation (native import registers a
  `MediaAsset` without an upload row) is consistent with an identity split, not proof of
  a duplicate row.
- XP-1 decoder-window deferrals: independently observed at runtime by the reviewer
  (`decoder-cursor-capacity-exhausted` ×6, one 515 ms warm-up timeout).

## Counterfindings and corrections

1. **PV-1 severity context.** The auditor calls the pause-mirror defect P2. The reviewer
   notes the UI's own native driver is event-driven, so the user-visible impact is
   limited to consumers that gate on `getNativeTransport()?.playing` (paused stills,
   revision refresh, clip reveal). P2 is defensible but this is not a playback-stopping
   defect.
2. **TL-D1 "bricked" wording.** The project is not persisted-bricked: reloading restores
   the last saved project. It is bricked *in-session* until reload. The P1 label stands
   for "major existing functionality broken"; the wording "bricked" should be read as
   "unusable until reload".
3. **PM "web build may be broken" is a product question.** The reviewer agrees with the
   auditor's SUSPECTED classification. It is P1 only if the web build is a supported
   runtime; that must be decided by the owner, not assumed by the audit.
4. **The D3D crash was reproduced by the reviewer tonight** (`0xC0000005` in
   `igd12dxva64.dll`), strengthening XP-2 from documented-prior to reproducible-now,
   while remaining a pre-existing known limitation.

## Summary

No P1 claim was falsified. No severity was inflated beyond the documented rubric. The
main corrections are wording and confidence qualifiers, not conclusions. The audit's
weakest links are the unproven SUSPECTED items and the stub-backed reconciliation test;
they are recorded as such rather than promoted to facts.
