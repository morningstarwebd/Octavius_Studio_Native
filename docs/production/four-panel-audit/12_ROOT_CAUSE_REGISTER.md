# 12 — Root-Cause Register

Issue IDs: `PM-n` Project Media · `SM-n` Source Monitor · `TL-n` Timeline ·
`PV-n` Preview · `PR-n` Persistence/Recovery · `XP-n` Cross-panel.
Classification: CONFIRMED / STRONGLY SUPPORTED / SUSPECTED / NOT REPRODUCED /
ENVIRONMENTAL / INVALID TEST ASSUMPTION / KNOWN LIMITATION.

## Persistence and recovery

### PR-1 — Autosave failures never reach the user
- Severity: P2 · Classification: CONFIRMED · Confidence: high
- Symptom: localStorage autosave can fail (quota, storage unavailable) and the user is never told; edits continue to look saved for the rest of the session.
- Evidence: `layout/editor-storage.ts:60-63` returns `{ok:false}` and logs to console; `editor.tsx:220-225` keeps the edit pending and retries; no `showEditorNotice` path exists for autosave (grep of editor tsx files shows notices only for native save).
- Root cause: the failure contract is implemented for the caller but no UI subscriber was wired.
- Fix: surface a rate-limited editor notice on the first failure of a streak; keep retry behavior.

### PR-2 — Project Save can race in-flight edit commands
- Severity: P2 · Classification: STRONGLY SUPPORTED (not reproduced) · Confidence: medium-high
- Symptom: saving immediately after an edit can persist the pre-edit native state while the TS mirror holds the newer state.
- Evidence: `commands/project.rs:148-161` clones and serializes the store at execution time; dispatch commands are serialized by `command-mailbox.ts` but persistence invokes directly (`native-persistence-client.ts`), so no ordering barrier exists between them.
- Root cause: two independent IPC producers onto one authoritative store with no barrier.
- Fix: enqueue Save on the mailbox as a critical command, or await mailbox drain before saving.

### PR-3 — Playhead-only movement is not persisted
- Severity: P3 · Classification: CONFIRMED · Confidence: high
- Evidence: `editor.tsx:246` skips `SET_PLAYHEAD`; `ui.playheadTime` is part of `Project` (`octavius-core/src/model.rs` UiState).
- Impact: reopening restores the playhead from the last non-playhead edit, not the user's last position. Deliberate write-storm avoidance; a pagehide flush would close it.

### PR-4 — Autosave substrate is localStorage
- Severity: P3 · Classification: KNOWN LIMITATION · Confidence: high
- Evidence: `editor-storage.ts:8-11`; native autosave-to-file is explicitly deferred (`native-persistence-client.ts:29-30`).
- Impact: ~5–10 MB ceiling; failure handled but not recoverable in-session (see PR-1).

### PR-5 — Legacy volume migration is ambiguous
- Severity: P3 · Classification: CONFIRMED · Confidence: medium
- Evidence: `editor-storage.ts:194-199` multiplies any `details.volume` in `(0, 2]` by 100. A genuinely new-scale value of 1.5 becomes 150.
- Fix: schema-version the project and migrate only legacy payloads.

### PR-6 — Dual-store migration debt at save time
- Severity: P2 (design risk) · Classification: SUSPECTED · Confidence: medium
- Evidence: `native-persistence-client.ts:17-30` documents that unmirrored TS-only edits are "migration debt, never silently merged"; the PRA-09 dual-store revert race and this audit's runtime observation (localStorage held a different project than the native store after direct-IPC edits) show the two stores can diverge.
- Impact: under normal facade use both converge; a divergence at Save time would save the older side.

## Cross-panel

### XP-1 — Decoder window capacity defers requests during multi-clip playback
- Severity: P2 · Classification: CONFIRMED (runtime) · Confidence: high
- Evidence: shell log `decoder-cursor-capacity-exhausted: 2 live source windows are open; request for N ms was DEFERRED` (six deferrals in ~1.5 s) and one `gpu.media-warming-timeout … layer left empty` after a 515 ms wait; underruns 17, overruns 22, dropped-stale 51 in the same interval (software decode, 8 GB machine).
- Root cause: bounded live-window pool sized by design; a second clip of the same source needs a second window, leaving no headroom for prefetch/priming.
- Fix direction: evaluate window budget vs consumer count, or reuse a window across consumers of the same source when the cursor can serve both (post-PRA-09 alias model already allows sharing); must not weaken freshness guarantees.

### XP-2 — Hardware-decoder crash family (known limitation)
- Severity: P1 · Classification: KNOWN LIMITATION (reproduced)
- Evidence: `0xC0000005` in `igd12dxva64.dll`, Windows Application Error, PID 6508, 2026-12-08 00:17:23Z, immediately after a hardware-decoded window was opened for the imported clip. Independently documented pre-existing at HEAD (`PREVIEW_PLAYBACK_CORRECTNESS_IMPLEMENTATION_REPORT.md` §6.2; verification matrix §4.6).
- Impact: the app can crash on this machine with hardware decoding; soft decode is stable. Not attributed to any change in this audit.

### XP-3 — VCS disabled in development builds
- Severity: P3 · Classification: ENVIRONMENTAL
- Evidence: `apps/desktop/src-tauri/src/state/core.rs:43-46` (`VCS_ENABLED` true only under `cfg(all(test, feature = "vcs-test"))`); runtime `octavius_vcs_save_version` rejected with "Octavius built-in VCS is disabled in this build."
- Impact: version/recovery runtime flows cannot be exercised in this build; Rust suites cover them. The comment claims UI calls become silent no-ops, but direct IPC rejects; the UI catches these.

### XP-4 — Native-only writes bypass the TS mirror
- Severity: P3 · Classification: CONFIRMED (runtime observation), design consequence
- Evidence: after direct-IPC edits the native project had 2 clips while `localStorage["acs_project_v1"]` still held the previous 37-clip project (306 832 bytes).
- Impact: normal UI operation dispatches through the facade so both sides converge; any native-only mutation is lost on next boot hydrate. Reinforces PR-6.

## Panel findings

Panel issue registers (PM/SM/TL/PV) are maintained in documents 02–05 and reference
these shared items where the root cause is common.

| Panel | Confirmed | Highest severity | Document |
|---|---|---|---|
| Project Media | 15 (PM-1…PM-15) + 9 suspected | no P0/P1 confirmed; PM-1…PM-4 P2 | 02 |
| Source Monitor | 15 (SM-1…SM-15) + 12 suspected | 6 × P2 (SM-1…SM-6) | 03 |
| Timeline | 36 (TL-D1…D36) | **3 × P1** (D1 Clear All bricks the session, D4 lock bypass TS/Rust divergence, D14 persistence authority inversion + save not draining) | 04 |

Status update 2026-12-08: TL-D1 fixed and runtime-verified (document 16); TL-D4 fixed,
runtime-verified and unit-tested on both reducers (document 17); TL-D14 / B1 (Save
ordering) implemented and unit-verified (document 18); TL-D14 / B7.1 authority policy
approved and B7.2 project-switch barrier implemented and unit-verified (documents 18-19).
| Preview | 10 (PV-1…PV-10) + 11 suspected | PV-1 P2 (pause mirror stale blocks paused-edit refresh) | 05 |

## Cross-cutting root causes (shared by several issues)

1. **Dual-store authority without a barrier or outcome comparison.** The TS mirror and
   the Rust store can diverge whenever the local reducer declines but the command is
   still mirrored (TL-D4), when Save runs before queued commands settle (PR-2, TL-D14),
   when boot hydrates native from localStorage over real native state (TL-D14), or when
   native-only writes bypass the mirror (XP-4, PR-6). Every one of these traces to the
   same architectural seam.
2. **Lock enforcement is not layered.** Partial in the TS reducer, absent in the Rust
   reducer, absent in ripple planners (TL-D4, TL-D15, SM-4).
3. **Identity is minted per operation instead of per content.** (PM-1, PM-2, PM-14,
   SM-1, SM-6.)
4. **History is polluted by UI/transient commands and gesture batches leak.** (TL-D6,
   TL-D10, TL-D11, TL-D12, TL-D19.)
5. **Playhead/time clamping disagrees between the TS store and the native transport.**
   (TL-D5, TL-D8.)
6. **The keyframe mirror is a second store with one-way sync.** (TL-D3, TL-D10.)
7. **The compressed decoder-window pool saturates under multi-clip playback.** (XP-1.)
