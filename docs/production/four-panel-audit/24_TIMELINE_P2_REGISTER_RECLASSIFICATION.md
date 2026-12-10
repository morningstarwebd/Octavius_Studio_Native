# 24 — Timeline P2 register reclassification (evidence pass)

Status: **reclassification pass complete; confirmed batch 1 implemented (§4).** The
original 36 findings are in document 04; the three P1s (D1, D4, D14) were fixed
(documents 16–19) and are not re-audited here. No commit was made.

Method: each finding's claim was checked against CURRENT source (not the audit's
original line numbers). Runtime reproduction of UI-level findings was not possible:
the served frontend export is a 2026-12-04 build while source changed later (recorded
limitation since document 15 §5). Findings whose claim is a code fact are marked
CONFIRMED; those fixed since the audit are RESOLVED; the rest are REQUIRES FURTHER
EVIDENCE with the exact next check.

## 1. Register

| ID | Claim (doc 04) | Current evidence | Status |
|---|---|---|---|
| D2 | No Ctrl+C/V/X registered though menus advertise them | no `useShortcut("mod+c/v/x")` existed; clipboard menu commands do | **FIXED (batch 5)** — mod+c/x/v registered in `timeline.tsx` against the SAME selection- and native-clipboard-aware handlers the context menu uses. No React harness for a keyboard runtime test |
| D3 | Keyframe mirror desyncs on undo; clears clipboard | native undo re-hydrates via `hydrateFromNativeProject` → `hydrateFromProject`; web-mode undo not checked | FIXED (pass 5) - runtime repro: stale `_ours` identity skip; single last-reference check - see section 14 |
| D5 | `useEngineSelector` defaults `skipPlayhead: true` while sites read the playhead | `engine-provider.tsx:107` `opts?.skipPlayhead ?? true` | **CONFIRMED** (impact count not re-verified) |
| D6 | UI commands pollute history; `endBatch` records locally under native authority | `store.ts:307-311` excluded only SET_EXPORT_STATE/SET_SELECTION/SET_PLAYHEAD; `endBatch` pushed unconditionally | **FIXED (batch 2)** — generic ui-only rule + authority-controlled recording |
| D7 | Track-header resize compounds a cumulative delta | not checked | **FIXED (pass 4)** - the handle sends a cumulative delta; base heights are captured at drag start; 3 tests (§13) |
| D8 | Playhead clamp disagreement TS↔Rust | `factories.ts clampPlayheadToContent` and `reducer/helpers.rs:9-25` implement the identical rule | **RESOLVED** (reducer clamp); transport-level clamp not re-examined |
| D9 | Track delete mutates live objects, breaking undo | `reducer.ts REMOVE_TRACK` builds new maps (`{ ...state.tracks }`, new clips/keyframes/transitions) | **RESOLVED** in current source |
| D10 | Keyframe drags create dozens of native history entries | per-frame keyframe native writes documented (doc 04 perf risk 12) | **IMPLEMENTED + SHELL-CONFIRMED** - gesture-scoped native batch; native proof: 10 keyframe moves = 1 undo unit. Running-shell pointer drag: one drag = one undo/redo (doc 25 section 9) |
| D11 | Gesture batches leak on unmount | `timeline-drag-session.ts:430-456` cleanup removed listeners but never finalized/cancelled an open batch | **FIXED (batch 2)** — cleanup cancels an active session |
| D12 | Planner exception escapes and skips batch close/mirror | `finalizeDrag` ordering not fully read | **FIXED (pass 4)** - commit wrapped in try/finally; 2 source-shape tests (§13) |
| D13 | Three Delete owners | 4 context-scoped Delete handlers found (curve graph, audio workspace, markers, ripple actions); global conflict not established | **FIXED (pass 6)** - one ownership rule: Shift+Delete → ripple, plain Delete/Backspace → marker; 8 interaction tests (§15) |
| D15 | Drop onto locked lane returns success | `upload-store.ts addFileToTimeline` returned `success: true` unconditionally; on a locked lane the reducers refused but the UI reported success and selected a phantom clip | **FIXED (batch 7)** — the resolved lane's lock is checked before placement; the drop reports failure and the preview lane is removed |
| D16 | Commands serialized later can be mutated after dispatch | no specific instance identified | **FIXED (pass 6)** - runtime repro: the mailbox serializes later and captured the command by reference; the driver snapshots at dispatch time; 2 tests (§15) |
| D17 | Range effects bypass the facade, vanish on hydrate | `audio-range-ops.ts` `applyEffectToRange` dispatched locally only (never mirrored); `runAtomicOp` replays recorded commands through the router by design | **FIXED** — range effects dispatch through the facade (mirrored) and a failed/declined replay now reconciles the mirror from native truth. The documented ordered local-then-native atomic replay is kept. Reconcile branch is typecheck-verified; no harness exists for it |
| D18 | Subscription misses dispatches between render and effect | `engine-provider.tsx:124-127` subscribed inside `useEffect` | **FIXED (batch 4)** — `useEngineSelector` migrated to `useSyncExternalStore` (subscribe during commit + post-subscribe snapshot check); selector equality preserved. No React harness exists for the race test |
| D19 | Batch collapse to `param_diff` ignores other changes | `store.ts:376-434` collapsed when one clip changed, effects same length, one effect changed with same id/kind — it never verified nothing ELSE changed | **FIXED (batch 2)** — strict whole-project normalised comparison before collapsing |
| D20 | Linked A/V head trim is a no-op | `reducer/trim.rs:88-90` has link-group handling; behavior not re-tested | REQUIRES FURTHER EVIDENCE |
| D21 | `splitRange` can act on the wrong linked clip | not checked | REQUIRES FURTHER EVIDENCE |
| D22 | Boot load is an undo entry (P3) | `editor.tsx:99` dispatched LOAD_PROJECT without `skipHistory`; LOAD_PROJECT is not history-excluded | **FIXED (batch 3)** — boot dispatch is skipHistory; regression test added |
| D23 | Selection toggle-off removes only the clicked clip | `SET_SELECTION` is a plain replace; toggle logic lives in UI code | **FIXED (pass 6)** - toggle-off now removes the linked group like toggle-on adds it (`clip-selection.ts`); 4 tests (§15) |
| D24 | Snap hysteresis lock leaks across drags | not checked | **FIXED + SHELL-CONFIRMED** - hysteresis lock cleared at the drag boundary; runtime reproduction + 4 tests. Pointer qualification: consecutive drags snap to the new target, no stale lock (doc 25 section 9) |
| D25 | Partial paste on locked tracks | local `pasteTimelineLocally` had no locked-destination check and applied clip-by-clip; native loop ignored declines | **FIXED (batch 7)** — all-or-nothing pre-check (same policy as native paste) + native batch aborts on decline |
| D26 | Orphan clip on missing track (MOVE_CLIP) | `reducer.ts MOVE_CLIP` validates only `if (targetTrack)`, then dereferences `newT.clipIds` → a missing target track throws instead of writing a sane state | **CONFIRMED** |
| D27 | Keyframe commands create data for nonexistent clips, cost entries on no-ops | `reducer.ts SET_KEYFRAME_TRACK` writes `keyframesByClip[clipId]` unconditionally and returns a new object even when unchanged | **CONFIRMED** |
| D28 | Project Settings reads `s.fps ?? 30`; Project has no top-level fps | `readContext` (`useMenuAdoptions.tsx:85`) cast `(s as any).fps ?? 30`; the Project type has no `fps` (only Sequence does) | **FIXED (batch 3)** — reads the root sequence's fps |
| D29 | Three conflicting zoom domains | not checked | **RESOLVED (pass 7)** - `ui.zoom` is canonical: every live consumer converts with `zoomToPixelsPerMs` (= zoom/10); the legacy `TIMELINE_ZOOM_LEVELS` table had one dead import (removed) and the duplicate deep-import hook has no consumers (§16) |
| D30 | Disabled shortcut ref | not checked | **FIXED (pass 7)** - the effect gates registration on `options.disabled` but did not depend on it: mount-disabled shortcuts never registered, enabled-then-disabled ones kept firing. `options.disabled` added to the deps; 2 source-shape tests (§16) |
| D31 | Transition threshold bug | not checked | REQUIRES FURTHER EVIDENCE |
| D32 | Clamp edge | not checked | **NOT REPRODUCED (pass 7)** - all four clamp copies (TS canonical, TS ripple apply, Rust reducer, Rust ripple planner) agree at every edge; the original detail named no identifiable clamp (§16) |
| D33 | Toggle-all batching | not checked | **FIXED (pass 7)** - toggle-all video/audio dispatched one `updateTrack` per track through the facade (N history entries, N native dispatches); now one local batch + one native batch; 2 source-shape tests (§16) |
| D34 | Duplicate command union / dead modules | `engine-core.ts:18` declared its own `EditorCommand` union (220 lines) shadowing the canonical one it re-exported | **FIXED (batch 6)** — legacy union removed; `engine-core.ts` re-exports the canonical `./engine-core/commands` union (single owner). The scope-contract guard now derives from the canonical file (terminator fixed to the next top-level export). Typecheck 0 errors, full suite green |
| D35 | History selector re-render | not checked | **FIXED (pass 7)** - `useRecentHistory` set a freshly allocated array on every store notification; `useCanUndo`/`useCanRedo` set booleans (React bails out when unchanged). Entries are now kept when unchanged; 3 comparator tests (§16) |
| D36 | Shared memo cache | not checked | **NOT REPRODUCED (pass 7)** - no shared memo cache with a stale-key defect found: module caches are content-keyed (waveform window/resolution, FFT window size) or intentionally single-use (A/V split buffer); the claim cannot be mapped to a concrete cache without the auditor detail (§16) |

Counts: **12 confirmed** (D2, D5, D6, D11, D17, D18, D19, D22, D26, D27, D28, D34),
**2 resolved** (D8 reducer, D9), **2 partially addressed / verify** (D15, D25),
**17 requiring further evidence**.

## 2. Severity reassessment of the confirmed set

- D19 (undo restores only effect params after a mixed batch) can silently lose an
  edit on undo → keep P2, highest of the batch.
- D26 (missing target track) now throws in the reducer → P2.
- D6 (history pollution + endBatch under authority) → P2.
- D11 (batch leak on unmount) → P2.
- D17, D18 → P2/P3 as originally.
- D27, D28, D2, D5, D34 → P3 (no data loss; D27 is a no-op cost + phantom data).

## 3. Root causes (confirmed set)

1. History policy is a three-item allowlist (`isNonTimelineUI`) plus an
   authority-agnostic `endBatch` (D6, D19, D22).
2. Reducer arms trust their inputs (target track, clip existence) instead of
   validating (D26, D27).
3. UI subscription/lifecycle gaps: batch not finalized on unmount (D11), subscribe
   after paint (D18), playhead default (D5).
4. Two parallel command contracts / dispatch paths (D34, D17).
5. Unwired affordances (D2) and a misread field (D28).

## 4. Confirmed batch 1 (implemented in this pass)

Isolated, smallest fixes with regression tests:

- **D26** `MOVE_CLIP`: refuse a target track that does not exist (previously threw
  while updating the track's clip list).
- **D27** `SET_KEYFRAME_TRACK`: refuse a missing clip; return the SAME state for a
  no-op track write (no phantom keyframe bag, no history entry).

Rust parity check: an initial assumption that Rust already validated these was WRONG.
`octavius-core/reducer/clips.rs move_clip` skipped validation for a missing lane
and wrote the orphan `track_id`; `reduce.rs SetKeyframeTrack` created the bag for any
id and always returned true. Both reducers were fixed together (a fix honoured by
only one side is not a fix, because the facade mirrors commands even when TS
declines).

Results: see §5.

## 5. Batch 1 verification

| Check | Result |
|---|---|
| `node --import tsx --test tests/reducer-input-validation.test.ts` | **3 passed, 0 failed** (missing-track move leaves state intact; missing-clip keyframe write refused; identical write is a no-op) |
| `npm run typecheck` (editor-ui) | exit 0 |
| `cargo test -p octavius-core` | **289 passed, 0 failed** (287 + 2 new Rust regressions) |

One existing Rust test failed after the D27 change and was classified, not weakened:
`keyframe_batch_tests::tracked_clip_project` seeded keyframes for a clip that did not
exist (it depended on the phantom-write behavior). Its setup now creates a real clip;
the channel-isolation assertions are unchanged.

## 6. Batch 2 verification (D19, D6, D11)

| Check | Result |
|---|---|
| `node --import tsx --test tests/history-integrity.test.ts` (new) | **4 passed** � mixed batch undoes as a whole; pure param batch still collapses; UI-only commands do not pollute history; `endBatch` does not grow local history when native authority owns it |
| All history/undo-related test files (73 files) | **590 passed, 0 failed**, twice (see note) |
| Full editor-ui suite | **4,185 passed, 0 failed**, exit 0 |
| `npm run typecheck` | exit 0 |

Implementation notes:
- D19: before collapsing a batch to a `param_diff` entry, the store now normalises the changed effect's params out of both the batch snapshot and the current state and requires the ENTIRE serialized project to be identical. Any other difference (another clip, track, transition, keyframe, ui) falls back to a full snapshot entry. Conservative by construction: a difference can only disable the shortcut, never corrupt it.
- D6: history recording is now a store property wired at boot from `isNativeAuthority()`; a dispatch that changes only `ui` state is never recorded (covers zoom/tool/marks beyond the original three-item list). `endBatch` honours the same property.
- D11: the drag-session listener cleanup now cancels an active session (restores the batch snapshot) before removing the listeners. It cancels rather than commits: an unmounted half-drag must not become an edit. This is verified at source + typecheck level; no React test harness exists for hook unmounts (recorded limitation).
- Note: one intermediate history-file run (before the cast fix) showed a single truncated assertion failure that could not be identified from the retained output; two subsequent complete runs passed 590/590. Recorded as non-reproducible, not as proven-stable.

## 7. Batch 3 verification (D22, D28)

| Check | Result |
|---|---|
| `tests/history-integrity.test.ts` (boot load is not an undo entry added) | **5 passed, 0 failed** |
| `npm run typecheck` | exit 0 (D28's sequence-fps read is type-checked; it has no unit harness in a .tsx hook) |

Remaining confirmed findings: D2, D5, D17, D18, D34. D34 needs its own pass: the
legacy union in `engine-core.ts` is imported by many modules, so replacing it with the
canonical command type must be validated by the full typecheck and suite.

## 8. Batch 4 verification (D18)

| Check | Result |
|---|---|
| `npm run typecheck` | exit 0 |
| Full editor-ui suite | **4,186 passed, 0 failed**, exit 0 |

Two failures appeared in the first full run and were classified, not dismissed:
1. `editor-dispatch-authority` allow-list: D17's migration lowered the direct
   `engineStore.dispatch()` count in `audio-range-ops.ts` from 3 to 2; the guard
   itself asks for the number to be lowered after a migration. Allow-list updated.
2. `legacy-adapter-snapshot-cost-u3`: a timing measurement (large sample measured
   4x faster than small) in a non-React adapter that D18 cannot affect; it passed
   on an isolated rerun. Classified environmental timing flake; the assertion was
   not weakened.

D18's regression test (dispatch between render and subscription) is NOT
implementable in this repository: no DOM/React test infrastructure exists (same
limitation recorded for D11). The migration is verified by typecheck and the full
suite, not by a lifecycle test.

## 9. Batch 7 verification (D15, D25)

| Check | Result |
|---|---|
| `npm run typecheck` | exit 0 |
| Full editor-ui suite | **4,186 passed, 0 failed**, exit 0 |

D15 and D25 were verified against the current lock implementation, which covers the
mutation itself (both reducers) but not the REPORTING around it:
- D15: the clip was correctly not added, but `addFileToTimeline` still returned
  success, selected a nonexistent clip and kept the preview lane. Fixed with an
  explicit locked-lane refusal at the resolved target.
- D25: the native paste path was already all-or-nothing (TL-D4), but the local paste
  path pasted unlocked destinations while refusing locked ones, and ignored native
  declines. Fixed with the same all-or-nothing pre-check plus batch abort.

Both are verified by typecheck and the full suite; neither has a dedicated unit
harness (media fixtures + React drop paths).

## 10. Evidence pass 2 on the pending findings (partial)

Checked in source (recorded order), no speculative fixes:

| ID | Claim | Evidence found | Status |
|---|---|---|---|
| D10 | Keyframe drags create dozens of native history entries | `panels/components/keyframe-timeline-lane.tsx:95-121`: every pointer move calls `applyKeyframeMove`, which dispatches a native keyframe write; no rAF throttle in that path | **CONFIRMED (source)** |
| D21 | `splitRange` can act on the wrong linked clip | `engine/audio-range-ops.ts splitRange` scans `newClipIdsSince(...)` and matches by display range only - never by track - so with a linked A/V split the first matching id can be the companion on the other track | **CONFIRMED (source)** |
| D24 | Snap hysteresis lock leaks across drags | `engine/subsystems/snap-engine.ts`: the lock auto-releases past the unlock threshold (line ~307) and clears whenever snapping is disabled; no cross-drag leak is visible in source | **NOT REPRODUCED in source** - needs a runtime repro before any change |
| D7 | Track-header resize compounds a cumulative delta | no header-resize implementation matched the claim in current source | REQUIRES FURTHER EVIDENCE (original detail needed) |
| D20 | Linked A/V head trim is a no-op | `reducer/trim.rs` link-group handling exists; the head-trim behavior was not established in this pass | REQUIRES FURTHER EVIDENCE |
| D3, D12, D13, D16, D23, D29, D30, D31, D32, D33, D35, D36 | as recorded | not yet established | REQUIRES FURTHER EVIDENCE |

This pass did not close the pending set: each remaining finding still needs the check
recorded in section 1 before any implementation.

### Evidence pass 2 follow-up

- **D21 - FIXED.** `splitRange` now matches minted split segments by the source clip's
  track as well as display range, so a linked A/V split can no longer hand the range
  operation a companion on another track. `npm run typecheck` exit 0; the 21 tests in
  the range/audio-workspace/clipboard files pass. No dedicated splitRange harness exists.
- **D10 - CONFIRMED, evidence refined, NOT fixed.** The drag opens only a LOCAL batch
  (`beginKeyframeEdit` -> `engineStore.beginBatch()`); native keyframe writes are
  interactive-coalesced in the mailbox but run OUTSIDE any Rust batch, so repeated
  native history entries are plausible. The exact entry count needs a runtime drag
  measurement before choosing between rAF throttling and a native batch around the
  gesture - not guessed here.
- **D24** - unchanged: not reproduced in source; keep until a runtime repro.

### D10 measurement (TS side, executed)

| Scenario | Enqueued | Native executions | Superseded |
|---|---|---|---|
| 100 synchronous moves (burst) | 100 | **1** | 99 |
| 30 serialized moves (one IPC round trip per pointer move - the real drag shape) | 30 | **30** | 0 |

Conclusion so far: the mailbox coalescer already collapses bursts; it does NOT help a
real drag, where each pointer move executes individually. The dispatch count is
inherent to pointer input. The defect is therefore HISTORY FRAGMENTATION: the drag
opens only a local batch, so each executed native keyframe move is its own Rust
history entry while the TS side records one entry. Undo is not coherent across the
gesture.

Still required before the fix: count the actual Rust history entries for N moves
(and confirm the batch makes it one). Provisional fix direction (evidence-supported,
NOT implemented): open/close a native batch in beginKeyframeEdit/endKeyframeEdit,
with a guaranteed close on cancel/unmount, then verify one-press undo.

## 11. D10 resolution record (transaction boundary)

**Finding:** keyframe drags create dozens of native history entries.
**Root cause (measured, not inferred):** the TS gesture opened only a LOCAL batch
(`beginKeyframeEdit` -> `engineStore.beginBatch()`). Native keyframe writes ran
outside any Rust batch, so each executed move was its own history entry. The
mailbox coalescer collapses a burst (100 synchronous -> 1) but not a real drag
(one IPC round trip per pointer move: 30 -> 30), so dispatch frequency was NOT the
defect and rAF throttling was never introduced.

**Native primitive proof** (`octavius-app` dispatch tests, permanent regression):
- 10 unbatched `KeyframeMove`s -> history depth +10; one undo steps back ONE move (time 90, not 0).
- The same 10 inside `begin_batch`/`end_batch` -> depth +1; one undo restores the
  pre-gesture track (time 0), redo restores the final state (time 100).

**Implementation:**
- `store/use-keyframe-store.ts`: `beginKeyframeEdit` / `endKeyframeEdit` now drive a
  dedicated `createGestureBatch()` instance, so the gesture opens BOTH the local and
  the native transaction (`octavius_batch_begin` / `octavius_batch_end` through the
  shared mailbox). A dedicated instance keeps keyframe edits from closing a
  slider/tool gesture's batch.
- `panels/components/keyframe-timeline-lane.tsx`: the drag arms a ref on
  pointerdown, disarms on click/end, and an unmount cleanup closes an armed gesture
  - a lane torn down mid-drag never received `onEnd` and would leak an open batch
  forever (the D11 class). `pointercancel` already routes to `onEnd`.
- All non-drag begin/end call sites already used try/finally (verified).

**Tests (exact results):**
- `cargo test -p octavius-app --lib`: **278 passed, 0 failed, 1 ignored** (includes the two D10 proof tests).
- `tests/native-gesture-batch.test.ts` (new): 5 passed - begin idempotent, end/cancel close once,
  rejected native legs swallowed and still closed, web build never touches native.
- `tests/native-content-driver-contract.test.ts`: ordering `batch_begin -> move -> move -> batch_end`
  preserved by the mailbox (serialized drag shape; two pending moves for the same key coalesce by design).
- `animation-gestures.test.ts`: the pinned drag-lifecycle source assertions still pass unchanged.
- `npm run typecheck`: exit 0.
- Full editor-ui suite: **4,192 passed, 0 failed** (baseline was 4,186; +5 gesture tests, +1 ordering test).
- One intermediate full run failed `diff-based-undo`'s 100-param-undo budget (11.8 ms vs <10 ms); the file
  passes alone twice (2.36 ms, 1.07 ms). Known loaded-machine timing flake, unrelated path.

**Remaining limitation:** no DOM/React harness exists, so the real one-drag/one-undo
behavior in the running shell is not runtime-verified; it is verified at the store
(Rust) and mailbox (contract) levels plus the source-shape lifecycle test. D10 is
IMPLEMENTED with native proof complete; gesture-level runtime confirmation remains.

## 12. Evidence pass 3: D24, D20, D31 (runtime-established and fixed)

| ID | Established | Fix | Test |
|---|---|---|---|
| D24 | REPRODUCED at runtime: the hysteresis lock lives on the shared SnapEngine singleton and is never reset at drag start, so a lock from one drag was maintained in the next drag - even after the boundary it pointed at (the playhead) had moved ~500 ms away | `snapEngine.clearLock()` at `beginClipDrag` (gesture boundary) | `tests/snap-engine-hysteresis.test.ts` (4): repro, fix primitive, within-gesture hysteresis still holds, source-shape wiring |
| D20 | REPRODUCED in a Rust test: the linked-companion block used the TAIL delta, which is zero for a head trim, so a linked A/V head trim moved only the primary | `compute_trim_edge` uses the HEAD delta for the companion when trimming the left edge | `trim_edge_syncs_linked_audio_on_head_trim` in `reducer/tests/trim_tests.rs`; all 12 trim tests pass |
| D31 | CONFIRMED in source: the junction search iterates a globally sorted list of all video clips, so two clips on DIFFERENT tracks can be treated as a junction - the reducer refuses cross-track transitions, making the drop a silent no-op. Also recorded: the 3000 hit radius is in absolute ms, so it is zoom-dependent (product decision, not changed) | same-track check before a pair can become a junction | `tests/transition-drop-junction.test.ts` (2) |

`npm run typecheck` exit 0. These were runtime/unit-level proofs; the UI pointer paths still have no DOM harness.

## 13. Evidence pass 4: D12 and D7 (fixed), D3/D13 (status recorded)

| ID | Established | Fix | Test |
|---|---|---|---|
| D12 | CONFIRMED structural: `finalizeDrag` commits through a planner + several dispatches with no try/finally. Any throw there skipped `endBatch` (permanent local batch leak = all later history suppressed), the preview commit, the UI reset and the native mirror. `resolveOverwrite` itself is a pure constructor; the reducer/dispatch legs are the throwable part. | Commit body wrapped in `try`; `finally` closes the batch, commits the preview, resets the UI and mirrors whatever was applied to native. | `tests/timeline-drag-session-contract.test.ts` (2, source-shape - no DOM harness) |
| D7 | CONFIRMED: the resize handle sends the CUMULATIVE delta from pointer-down, but the consumer added it to the LIVE height (`prev[g] + d`) - compounding on every rAF flush into the clamp. `onSegmentResizeStart` was a no-op even though the producer's comment assumes it captures the base. | Base heights captured at drag start; `applySegmentResize` computes `base + cumulative` and clamps once. | `tests/segment-resize.test.ts` (3): cumulative-vs-compounding math, clamp, uncaptured-group fallback |
| D3 | Both undo paths re-adopt engine truth today: native undo -> `hydrateFromNativeProject` -> `hydrateFromProject`; web-mode undo -> `engineStore.undo()` -> the keyframe store's subscription. The clipboard clear on adoption is documented and intentional. LEAD (not yet proven): the subscription's `_ours` identity check may skip re-hydration when undo restores a map object that was adopted earlier - needs a runtime test before any change. | none this pass | - |
| D13 | Multiple context-scoped Delete owners exist (curve graph, audio workspace, timeline markers, ripple actions) plus the menu/shortcut system. No runtime conflict established without a DOM harness; the guards are context-specific. | none this pass | - |

`npm run typecheck` exit 0.

## 14. Evidence pass 5: D3 reproduced and fixed; D13 ownership mapped

### D3 - keyframe mirror desyncs on undo

**REPRODUCED at runtime** (`tests/keyframe-undo-rehydration.test.ts`, failed before the fix):
1. engine map A is adopted by the keyframe store and marked "ours";
2. an edit produces map B, which the subscription adopts;
3. undo restores the EXACT pre-edit state object (local history stores state by
   reference: `past.push({ before, after })`), so the restored map is A;
4. the `_ours` WeakSet still contained A from step 1, so the subscription skipped
   it and the store kept showing the undone B.

**Root cause:** "ours" was an ever-growing set of every map ever pushed/adopted,
but provenance is only meaningful for the CURRENT value.

**Fix:** `_ours` is now the single last pushed/adopted reference; the subscriber
skips only that exact map. Older maps are re-adopted when the engine returns to
them (undo/redo), which is always safe because engine truth is authoritative.
The clipboard clear on adoption stays as documented (a keyframe swap invalidates
a half-finished paste).

**Verified:** the test now covers undo -> A, redo -> B, undo -> A. Full editor-ui
suite 4,204 passed.

### D13 - multiple Delete owners

Ownership map established from source:
- curve graph: element-scoped `onKeyDown` on a focusable node, `stopPropagation`.
- audio workspace: window keydown in CAPTURE phase; stops the event when a range
  context exists, so no bubble handler runs.
- timeline markers: window bubble handler when a marker is selected.
- ripple actions: window bubble handler for Shift+Delete on a clip selection.
- menu entries label Delete for Clear and Delete Marker; no TS matcher for those
  labels was found (they are display shortcuts).

No duplicate command for a normal single-context Delete. One ambiguous overlap is
established by reading: with a marker selected, Shift+Delete reaches BOTH the
marker handler and the ripple handler (neither stops the other). Resolving that
needs a product decision on which owner wins, and a DOM harness to prove it - not
a speculative consolidation. D13 remains open with this evidence.

## 15. Evidence pass 6: D13, D16 and D23 (fixed)

### D13 - overlapping Delete owners

One ownership rule now lives in `timeline/timeline-delete-ownership.ts` and is
consulted by both window-level handlers:

- **Shift+Delete -> ripple actions** (the canonical ripple delete; the modifier
  selects the timeline operation, so a selected marker is not also removed).
- **Plain Delete/Backspace -> marker layer** when a marker is selected.

Before the fix neither handler stopped the other, so Shift+Delete with a marker
selected removed the marker AND ran ripple delete. The other Delete owners never
overlapped: the curve graph is element-scoped with stopPropagation, and the
audio workspace is a capture-phase handler that stops the event when it owns a
range. No handlers were consolidated.

Tests: `tests/timeline-delete-ownership.test.ts` (8). No DOM implementation is
available in the repo (jsdom/happy-dom absent), so the interaction is exercised
through a minimal event-bus harness over the real shared rule, plus a source
check that both components call it.

### D16 - commands mutated after dispatch

**REPRODUCED at runtime** with the real router over an injected invoke
(`tests/native-command-snapshot.test.ts`, failed before the fix): dispatch a
command, mutate its payload array before the mailbox microtask drains - the
native IPC leg serialized the MUTATED payload while the local reducer had
already applied the original. Same for `batchCommands`.

Root cause: the mailbox stores closures; the command was captured by reference
and serialized at drain time. Fix: `native-content-driver.ts` snapshots the
command with `structuredClone` when it enters the mailbox; a non-cloneable
payload keeps the old reference instead of failing the edit.

### D23 - toggle-off removed only the clicked clip

**CONFIRMED**: modifier-click ADD selected the whole linked group
(`getLinkedClipIds`), but toggle-OFF filtered only the clicked id, leaving the
linked companion selected. Fix: `timeline/clip-selection.ts`
(`toggleLinkedSelection`) - both directions operate on the same group.

Tests: `tests/clip-selection.test.ts` (4), including a source check that the
click handler uses the shared toggle.

### Gates

- `npm run typecheck`: exit 0.
- Full editor-ui suite: **4,218 passed, 0 failed** (was 4,204; +14).

Register after this pass: **27 Timeline findings fixed**. Remaining: D5
(blocked), D21 evidence note, D29, D30, D32, D33, D35, D36; D10 and D24 carry
their running-shell / DOM qualification caveats.

## 16. Evidence pass 7: D29-D36 classified

| ID | Invariant checked | Result |
|---|---|---|
| D29 | one zoom domain | **RESOLVED.** `ui.zoom` is the canonical domain (pixelsPerMs = zoom / 10 via `zoomToPixelsPerMs`); timeline, ruler, markers, scene drop, audio transport and the AI view tool all convert through it. `TIMELINE_ZOOM_LEVELS` had exactly one dead import (header.tsx, removed); `utils/timeline.ts` now has no consumers. The duplicate deep-import `useEngineZoom` in engine-hooks.ts has no consumers (the barrel exports the provider hook). No conflicting domain remains. |
| D30 | disabled shortcuts | **CONFIRMED + FIXED.** The `useShortcut` effect gates registration on `disabledRef.current`, but `options.disabled` was not a dependency: a shortcut mounted disabled never registered when enabled; one enabled at mount kept firing after being disabled. Added `options.disabled` to the deps. `tests/shortcut-disabled-deps.test.ts` (2, source-shape - no React renderer in the repo). |
| D32 | clamp edge | **NOT REPRODUCED.** Four clamp implementations exist: TS canonical (`factories.ts`), a TS copy in `ripple-delete/apply.ts`, Rust reducer (`helpers.rs`) and Rust ripple planner (`state.rs`). All agree: same 10 s sequence fallback, same natural-end max, same empty/zero free-movement branch, same min(seq, content) upper bound and max(0) floor. No edge disagreement found. The original detail named no specific clamp, so a different reading cannot be recovered without the auditor log. |
| D33 | toggle-all batching | **CONFIRMED + FIXED.** `handleToggleAllVideoOutput` / `handleToggleAllAudioOutput` dispatched one `updateTrack` per track through the facade: N undo entries and N native dispatches for one toolbar gesture. Both now delegate to `toggleAllOutput` with one local batch and one native batch (same pattern as track deletion in the same file). `tests/toggle-all-batching-contract.test.ts` (2, source-shape). |
| D35 | history re-render | **CONFIRMED + FIXED.** `useRecentHistory` called `getRecentHistory` on every store notification and always allocated a new array, re-rendering the history panel even when nothing changed. It now keeps the previous array when `recentHistoryEqual` says the entries are identical. `useCanUndo`/`useCanRedo` were checked and do NOT re-render on unrelated changes: they set booleans and React bails out on an unchanged value. `tests/recent-history-equality.test.ts` (3). |
| D36 | shared memo cache | **NOT REPRODUCED.** Every module-level cache in editor src was reviewed: waveform peaks (keyed by path + window + resolution), FFT window (keyed by size), matte bitmaps (budgeted, keyed by set/frame), A/V split buffers (single-use by URL, consumed), curve sample caches (WeakMap by track). No shared cache returns a stale value for a different key. The claim cannot be mapped to a concrete cache without the auditor detail. |

### Gates

- `npm run typecheck`: exit 0.
- Full editor-ui suite: **4,225 passed, 0 failed** (was 4,218; +7).

Register after this pass: **31 Timeline findings fixed/resolved**.
Remaining: D5 (blocked - original auditor log), D32 and D36 (not reproduced;
unrecoverable without the auditor detail), plus the running-shell / DOM
qualification caveats on D10 and D24.
