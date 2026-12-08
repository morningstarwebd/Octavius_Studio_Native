# 04 — Timeline Handling Audit

Read-only audit of the Timeline (React UI + engine reducers + native authority). No
production source was modified. `E` = `apps/editor-ui/src/features/editor`,
`R` = `rust/engine/crates/octavius-core/src`, `D` = `apps/desktop/src-tauri/src`.

## Executive summary

The Timeline is feature-rich and mostly deterministic, but the audit found **36
confirmed defects including three P1s**: (D1) "Clear All"/New Project empties
`sequences` while keeping `rootSequenceId`, after which `ADD_TRACK`/`SET_CANVAS`/
`SET_FPS` bail in both TS and Rust — the project is bricked until reload; (D4) track
locking is enforced only in a handful of TS reducer cases and not at all in the Rust
reducer, and a locally declined command is still sent natively, so locked content can
be edited and resurrected on hydrate; (D14) boot/autosave invert authority (localStorage
overwrites the native store at boot; autosave persists the optimistic TS preview) and
File Save does not drain the native mailbox before serializing. Several P2s affect
undo/redo integrity, keyframe mirroring, batch lifecycle and locked-track editing.

## Operation inventory (verified against code, not the UI)

| Operation | Status | Note |
|---|---|---|
| Select / multi-select | EXISTS | shift/ctrl toggle, linked-group add; toggle-off removes only the clicked clip (D23) |
| Insert | EXISTS | paste-insert, track insert, source-monitor exact placement |
| Move | EXISTS | `MOVE_CLIP`; overlap allowed until drop; missing target track writes an orphan (D26) |
| Delete | EXISTS (conflicted) | three global Delete handlers (D13) |
| Duplicate | PARTIAL | menu Duplicate creates a new track below; `CLONE_CLIP_TO_NEW_LANE` unused |
| Trim | EXISTS | linked A/V head trim is a no-op (D20) |
| Split | EXISTS | lock checked only on the anchor clip |
| Track add/remove/order | PARTIAL | no drag reorder; delete mutates live state (D9); `REMOVE_TRACK` has no lock check |
| Visibility / mute / solo / lock | EXISTS | audio speaker hides rather than mutes (export drops hidden tracks) |
| Zoom / scroll | EXISTS/PARTIAL | three conflicting zoom domains (D29) |
| Playhead | EXISTS | inconsistent clamping between TS store and native transport (D8) |
| Snapping | EXISTS | hysteresis lock leaks across drags (D24) |
| Overlap / overwrite | PARTIAL | overwrite on clip drop; media drops can overlap |
| Transitions / effects / keyframes / captions / audio | EXISTS | keyframe dual-store defects (D3/D10), transition threshold bug (D31) |
| Undo / redo | EXISTS/PARTIAL | TS history 10 vs Rust 120; UI commands pollute both stacks (D6) |
| Copy / paste | EXISTS/PARTIAL | no Ctrl+C/V/X registered though menus advertise them (D2); partial paste on locked tracks (D25) |
| Drag / drop / context menus | EXISTS | native drop client unused |
| Save / restore | PARTIAL | autosave authority inversion (D14); VCS disabled in dev builds |

## State owners

1. TS `EngineStore` singleton (`engine/engine-core/store.ts`; reducer 2,148 lines; a
   second duplicate `EditorCommand` union exists in `engine-core.ts` vs `commands.ts`).
2. React subscriptions (`engine-provider.tsx:81-148`, one listener per hook call).
3. Rust `Store` (`octavius-app/src/dispatch.rs`) via `dispatch-facade.ts` /
   `native-content-driver.ts` / `command-mailbox.ts`.
4. Keyframe mirror (`store/use-keyframe-store.ts`), hydrated one-way from the project.
5. UI-local stores (clipboard, scroll, track preview, keyframe selection).

## Command flow

UI handler → command factory (plain mutable object) → facade: local reducer first
(history push unless excluded/batched) → native leg through the mailbox → Rust store
(Rust history 120). `project-changed` events feed the revision mirror but never
re-read the project; full hydration happens only at gesture boundaries.

## Performance risks (file:line)

1. Store cascade: every dispatch wakes all mounted `useEngineSelector` listeners (289 call sites). `engine-provider.tsx:124-145`.
2. `SET_PLAYHEAD` is O(N) and allocates new state; clamped over all clips. `factories.ts:178-192`, `reducer.ts:1557-1565`.
3. Timeline root selectors O(N)/O(T log T) per dispatch (`selectors/part_01.ts:388-402,486-496,283-299`).
4. Whole-state subscriptions wake on every playhead tick (`engine-hooks.ts:17-47`).
5. Drag frame cost: O(N) snap, O(N) linked lookup, 1+N `MOVE_CLIP` dispatches each cloning the clips map (`timeline-drag-session.ts:139-205`).
6. Overwrite is O(N²) (`timeline-overwrite.ts:164-248`); ripple plan O(T×N); media drop track choice O(T×N).
7. Dragover work not rAF-throttled (`timeline.tsx:669-680`).
8. Mailbox capacity scans make enqueue O(n) with O(queue) scans in `pickNext` (`command-mailbox.ts:156-179,292-346`).
9. `Math.max(...array)` spreads over all clips (RangeError at ~100k clips) (`factories.ts:183` etc.).
10. Autosave serializes the whole project on every non-playhead command including selection/zoom (`editor.tsx:245-256`).
11. Native history refresh: two uncoalesced IPCs per project-changed event (`native-revision-mirror.ts:138-157`).
12. Per-frame native keyframe writes during keyframe drags, no rAF throttle (`keyframe-timeline-lane.tsx:105-125`; `use-pointer-drag.ts:90-103`).

Verdict on "does one clip edit re-render all clips?": clip bodies are memoized
(`items/timeline-clip.tsx:78-194`), but the wrapper chain re-renders and reconciles all
N clips per edit, plus O(N) derivations. Not O(1), not a full repaint.

## Confirmed defects (36)

P1:

| ID | Defect | Location |
|---|---|---|
| D1 | `CLEAR_ALL` empties `sequences` but keeps `rootSequenceId`; `ADD_TRACK`/`SET_CANVAS`/`SET_FPS` bail when the root sequence is missing (TS and Rust) → New Project/Clear All bricks the project | `reducer.ts:700-720,385-388,1611-1639`; `adoption-dialogs.tsx:57-59`; `header.tsx:170-175`; `R/reducer/reduce.rs:172-188,26-33` |
| D4 | Lock enforcement incomplete in TS and absent in Rust; declined-local command still applied natively and resurrected on hydrate | TS `reducer.ts:1154-1183,399-433,1336-1493,723-839,...`; Rust `R/reducer/clips.rs:591-636` |
| D14 | Boot/autosave authority inversion (localStorage overwrites native at boot; autosave persists optimistic TS preview); Save does not drain the native mailbox | `editor.tsx:95-99,129,245-256`; `native-persistence-client.ts:109-112,142-145`; `dispatch-facade.ts:156-160`; `navbar.tsx:191-214` |

P2 (grouped):

- **Undo/redo integrity**: D6 UI commands pollute history (zoom/tool/marks) and `endBatch` records locally under native authority; D3 keyframe mirror desyncs on undo and clears clipboard; D10 keyframe drags create dozens of native history entries; D19 batch collapse to `param_diff` ignores other changes; D22 boot load is an undo entry (P3).
- **Locked-track gaps**: D4 above; D15 drop onto locked lane returns success.
- **Batch/gesture lifecycle**: D11 gesture batches leak on unmount/outside mouseup; D12 a planner exception escapes and skips batch close/mirror.
- **State divergence TS↔Rust**: D8 playhead clamp disagreement; D16 commands serialized later can be mutated after dispatch; D17 range effects bypass the facade and vanish on hydrate; D26 orphan clip on missing track.
- **Keyframes**: D3, D10 above; D27 keyframe commands create data for nonexistent clips and cost entries on no-ops.
- **UI correctness**: D5 `useEngineSelector` defaults `skipPlayhead: true` while 11 sites read the playhead → stale sliders/split-at-playhead; D7 track-header resize compounds a cumulative delta; D9 track delete mutates live objects, breaking undo; D13 three Delete owners; D18 subscription misses dispatches between render and effect; D20 linked A/V head trim no-op; D21 `splitRange` can act on the wrong linked clip; D28 Project Settings reads `s.fps ?? 30` (Project has no top-level fps).
- P3 remainder: D23–D36 (selection toggle, snap lock leak, partial paste, MOVE validation, keyframe no-ops, zoom domains, disabled shortcut ref, transition threshold, clamp edge, toggle-all batching, duplicate command union/dead modules, history selector re-render, shared memo cache).

Full per-defect evidence is recorded in the auditor log for this document.

## State correctness checks

Confirmed correct in the exercised runtime workflow (this audit): move, trim, split,
delete, undo, redo produced exactly the expected clip ranges, trims and track
membership. Confirmed incorrect: locked-track paths (D4/D15), playhead clamping (D8),
batch leaks (D11), keyframe mirror after undo (D3).

## Test inventory (all green in the 4154-test suite)

Engine store/history (`engine-store`, `reducer-immutability`, `reducer-noop-and-batch`,
`diff-based-undo`, `batch-history-retention-f10`, `history-depth-contract`,
`redo-authority`, `store-listener-attribution`), selectors/time, locked-track
enforcement (TS only; it even applies a transition to a locked track to set up an
assertion), ripple/overwrite/ruler geometry, facade/native bridge/mailbox, persistence,
keyframes and agent undo. Coverage gaps recorded by the auditor: keyframe mirror after
undo, UI-command history pollution, `CLEAR_ALL` then `ADD_TRACK`, Rust lock
enforcement, autosave authority inversion and save draining, segment-resize delta math,
track-header mutation, unmount batch leaks, and the `skipPlayhead` default at the 11
listed sites.

## Acceptance assessment

Timeline: **WORKING WITH LIMITATIONS**. Core editing operations are deterministic and
undoable in the exercised paths, but three P1 defects (project bricking after Clear
All, lock bypass with TS/Rust divergence, persistence authority inversion) and a large
P2 set prevent a production-ready verdict without remediation.
