# Native Implementation Memory (agent reread anchor)

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical build ledger; audio claims below are superseded or unverified as of this date:
> - "REMAINS: output routing (mixer/device winner + echo proof, needs on-device verification)" — still true: no on-device verification exists anywhere; the native `AudioSession` opens the default output device via cpal with `BufferSize::Default` and no MMCSS/SCHED_FIFO; hardware behavior is unverified.
> - "E2: audio rack DSP + WSOLA + loudness DSP (transport fades in scope, rack parked)" — rack DSP shipped (hand-written Rust, `ner-audio`), WSOLA remains TS-only/unadopted; fade ramps exist natively (`apply_fades`/`apply_fades_block`, `rust/export/crates/audio/src/rack/automation_helpers.rs`).
> - The live preview audio authority is the native `AudioSession`; "Web Audio preview" references are dev/test-only.
> - All performance figures in this file are single-capture measurements with hardware unrecorded; no dropout/underrun telemetry is archived; A/V drift has never been measured.

> Read this first whenever context is lost, then `NATIVE_MIGRATION_PLAN_V2.md`.
> Rule: update this file at the end of every implementation turn (statuses, files, gates).
> rust-core protocol binds all Rust work: no `unsafe` without approval + `// SAFETY:`;
> expression-oriented; type-driven enums; `thiserror` libs / `anyhow` app shell; iterators;
> `Option`/`Result` combinators; `tokio`; `cargo fmt --check` + Clippy `-D warnings`; private
> fields, `pub(crate)` inside, `pub` API-only.

## Where we are (one line)

End-to-end run, test-driven throughout. Phases 1–9 substantially implemented,
gates green. Phase 10 hardening complete: bridge-wiring gate PASS, memory
file written, Lock 6 exit pending Phase 11+ proof. Phase 11 (Native effects
execution) foundation in place: effect command builders exist in
`engine/commands.ts` (APPLY_EFFECT, UPDATE_EFFECT, REMOVE_EFFECT, TOGGLE_EFFECT,
plus Lumetri variants); the Rust effects crate (`effects/`), evaluation
(`effect_eval.rs`), renderer (`apply_effects`/`apply_css_fx`), and render-graph
builder exist. Facade (`dispatch-facade.ts`) routes effect commands through the
ONE boundary. Wire-next: connect effect UI calls to the facade, add Rust shell
handlers for the effect command types, and gate-verify. Phase 12–14 remain
unparked pending Phase 11 proof.

## Architecture (locks, condensed)

1. ONE dispatch facade; factories stay pure; single `invoke("octavius_dispatch")` literal lives in `native-content-driver.ts`.
2. Native = Rust writer / web = TS writer. Never two writers in native mode. Undo 120 native / 10 web.
3. Sync contract: revision + changed slices, never whole project per tick; transport-only ticks; cache invalidate on content edits.
4. Threading: clone-then-work, never hold Store lock over expensive ops; `parking_lot::Mutex` non-reentrant, one lock per statement.
5. Preview uses shared eval/render-graph/renderer/snapshot/decoder libs only — never encoder/muxer/export worker/protocol.
6. Preview toggle during migration; flip desktop default after proof (Phase 4/10 exit).
7. Fallback explicit (`not-in-shell` / `driver-not-installed` / `degraded:{reason}` / `failed:{msg}`), never silent in native.
8. Effect/transition state may travel; DSP/shader execution parked until Phases 11–12.

## Implemented log (newest first)

### 2026-09-20 — Phase 6 template routing + Phase 7 survey

* Text insert already facade-routed (doAddText: addTrack/addClip/selectClip).
  Template apply routed test-first (NEW `text-template-contract.test.ts`, failed
  pre-fix) via module-level facade binding in caption-template-apply.ts.
  Font identity: NO store change needed — inference runs at the snapshot
  boundary on both paths (export adapter + Rust face recovery), symmetric.
* Phase 7 survey: ZERO UI callers for probe/import/thumbnail/pick/get_media
  (verified by grep). Blob+OPFS path fully owns ingest today.

### 2026-09-20 — Phase 5: per-key/per-mask wiring, handle shapes, rect denominator

* Router legs test-first (NEW `tests/native-keyframe-mask-contract.test.ts`, all 5
  failed pre-fix): keyframeAdd/Update/Remove/Move + maskAdd/Update/Remove with
  gate-visible literals and camelCase args; off-shell nulls. Allowlist +7.
* use-keyframe-store mirrored: add/remove/move/value/interp via per-key legs
  (read-back from updated track; same-time-replace aware); handle/preset/paste/
  enable via whole-track SET_KEYFRAME_TRACK (no per-key native op exists);
  disable/removeClip via native command mirror. Single `mirrorKeyframeOp`
  helper + `reportMirrorError` (Lock 7).
* Mask handle wire shape fixed in Rust (real fidelity bug): TS writes `{x,y}`
  objects, Rust read only `[x,y]` arrays → curves silently flattened. NEW
  `handle_pair` accepts both (+ finite guard); failing-first test proves 128-pt
  flatten. Follows pat-*/option-combinator rules.
* Rect corner denominator fixed: `2*cr/w` → `2*cr/w_e` (TS expands first, then
  divides). Failing-first test (0.2 vs 0.1818). My earlier accidental assertion
  swap on the neighboring test caught + restored immediately.
* Mask commits: effect-controls-panel already routes via facade (UPDATE_CLIP
  carries bags) — state travels; per-mask endpoints API-ready without invented
  call sites. Per-effect fallback canvas done earlier (scene.rs real canvas).
* Gates: masks 19/19; TS contract green; tsc identical to baseline; gate PASS.

### 2026-09-20 — Phase 4 remainder: caption, crop, effect-mask canvas

* Caption nodes test-first (NEW `tests/caption-node-contract.test.ts`, 3 failed
  pre-fix): full transform tracks (scale/rotate/flip, not just x/y/opacity),
  dynamic state exposes them, layoutMode read from details.wordBehavior with
  union validation (default straight). Single-constructor types verified.
* Crop test-first (NEW `tests/crop-compile-contract.test.ts`, 3 failed pre-fix):
  new-style percent keys → fractions, legacy crop{} object via Rust formulas,
  NaN/clamp sanitized, absent → null. 4/4 green.
* Effect-mask canvas REAL BUG fixed in Rust (found via failing-first test):
  `snapshot_effects` passed the inner effectMasks object into
  `canonicalize_effect_masks` (which expects the whole params) → masks passed
  through RAW, and used a 1920x1080 DEFAULT fallback instead of scene canvas.
  Fix: whole-params call with real canvas; deleted the dead manual cdlMasks
  block (it dropped migrated masks) + `scene_canvas_for_clip`. NEW
  `effect_masks_canonicalize_against_scene_canvas_not_default` (failed pre-fix
  with raw passthrough, x≈0.14 vs 0.25). 79/79 playback tests green.
* Shape/mask SceneIR node emission DEFERRED with reason: live preview already
  renders both via details (composition renderable flag, getCombinedMaskStyle);
  SceneIR dynamic path feeds only parked export. Full node emission belongs to
  Phases 11–12, not Phase 4.
* rust-skills: whole-params call (no double borrow), doc comments, exhaustive
  structure kept, `let_unit_value` fixed, my regions fmt-clean.
* Gates: TS 89/89; cargo playback 79/79; tsc identical to baseline; gate PASS.

### 2026-09-20 — Phase 3 done + Phase 4 flip gap closed

* Phase 3 router completed test-first (27/27 transport contract): stop/setRate/
  setLoop/getTransport/syncFromStore + `syncStoreTruthToNativeClock` wired to
  navbar + AI undo/redo and AI rate tool. Deliberate non-changes recorded
  (applyNativeTransport stays local-only; no dead stop/loop intents; latch
  proven). Allowlist +5; gate 66/66, 23 callers, 21 surfaces.
* Phase 4 flip tracks test-first (NEW `tests/flip-tracks-contract.test.ts`, all 3
  failed pre-fix): compileVideoNode emits flipX/flipY (bool→0/1, keyframeable via
  numeric tracks); NodeFrameState += flipX/flipY with evaluate-dynamic reads;
  EvaluatedTransform += flipX/flipY booleans via evaluateTransform; canvas
  renderer negates scale (Rust composite_block_transform_flip_x parity);
  diagnostic record string extended. Existing parity suite still green; single
  NodeFrameState/EvaluatedTransform constructors verified (no other builders).
* rust-skills: doc comments on new API, no unsafe, iterator/option patterns kept,
  no new deps; my code fmt+clippy clean.
* Gates: TS 81/81 contract tests; tsc set identical to baseline; gate PASS.

### 2026-09-20 — Phase 3: transport surface completed, clock coherence

* Router completed test-first (extended `native-transport-driver-contract.test.ts`,
  new tests failed pre-fix): `stop/setRate/setLoop/getTransport/syncFromStore`
  with exact literals + camelCase args (`rate`, `enabled/inMs/outMs`,
  `playheadMs/playing/rate`); gate-visibility list extended; off-shell nulls.
* `syncStoreTruthToNativeClock()` helper (reads engineStore, adopts response,
  reports errors) wired after local undo/redo in navbar + AI control-tools;
  AI `set_timeline_playback_rate` also drives native `rate` intent. 27/27 green.
* Deliberate non-changes: `applyNativeTransport` keeps LOCAL setPlaying (routing
  it natively per tick would add ~60 IPC/s); stop/loop/getTransport router-ready
  with NO drive intents (no UI producers exist — inventing none); TS clock
  follower already proven by latch tests (pushLivePlayhead suppression).
* Allowlist +5 (gate 66/66 cmds, 23 callers, 21 surfaces, PASS). tsc identical
  to baseline. No Rust changes (all five commands pre-existed).

### 2026-09-20 — Phase 2 remainder: lane single-pass, clipboard truth, redo resolved

* Destination-lane single pass (plan: "fix both to destination-lane"):
  Rust `commit_move_full` already single-pass — pinned by NEW
  `commit_move_full_snaps_on_destination_lane_in_one_pass` (m on v1→v2 snaps to
  d1's end 1455, ignores origin neighbor, 1 history entry; my lines fmt-clean).
  TS `runDragFlush` restructured test-first (NEW region-3 contract test, failed
  pre-fix): lane resolved first into `moveLane`, snap on `snapLane`
  (= moveLane ?? origin), ONE `moveClip(id, newStart, moveLane)` commit.
  Fixed my own brace bug (consumed the visual-only `if`'s `} else if`) — caught
  by tsc, not by text-scanning tests; lesson recorded.
* Clipboard truth test-first: NEW `tests/native-clipboard-contract.test.ts`
  (3 tests, all failed pre-fix). Router `copyToClipboard` with gate-visible
  literal; all 4 TS buffer writes (menu-bar onCopy/onCut, timeline
  handleCopy/handleCut) push EXISTING ids natively (stale-id filter added);
  allowlist +1 (`octavius_clipboard_copy`; gate still PASS).
  Paste construction deliberately stays client-side (batch-mirrored) — native
  `octavius_clipboard_paste` switch is a separate semantic migration.
* Redo-future edge RESOLVED: suspected divergence was wrong — TS `endBatch`
  (engine-core.ts:1102) clears future ONLY when changed, exactly like Rust.
  Pinned by NEW `empty_batch_preserves_redo_future` (Rust). No code change.
* rust-skills: test-*/pat-let-else avoided (kept style), own-borrow (refs, no
  clones in selectors path), num-total_cmp kept, doc comments on new(
  -ish) items, no unsafe, no new deps.
* Gates: TS 51/51; cargo core+app+shell green incl. new tests; tsc set identical
  to baseline; gate PASS (66/66 cmds, 16 surfaces).

### 2026-09-19 — End-to-end run: undo caps, intents, batch endpoints, duration, timeline regions

* Undo caps pinned test-first: NEW `tests/history-depth-contract.test.ts` (web 10;
  failed pre-fix on missing export) + `export const MAX_HISTORY` in engine-core.ts.
  Rust 120 already pinned (`history_caps_at_120_per_plan`). Sweep: no UI copy
  states a depth (only "Undo ⌘Z" label).
* `use-timeline-events.ts` via facade: NEW `tests/timeline-events-facade-contract.test.ts`
  (2 tests, failed pre-fix); 4× `engineStore.dispatch(setPlaying…)` → module-level
  `dispatchIntent` (facade over engineStore.dispatch). Transport mirrors already
  classified non-cache-invalidating in `octavius_dispatch`.
* Batch endpoints (paste = 1 native entry): NEW `tests/native-batch-contract.test.ts`
  (4 tests, all failed pre-fix). Rust `octavius_batch_begin/end/cancel` in lib.rs +
  handler registration + NEW `batch_endpoint_contract_gesture_costs_one_entry_with_rollback`
  test (49/49 shell tests pass). TS router `batchBegin/End/Cancel` with gate-visible
  literals (helper indirection rejected: blinds the gate). Allowlist +3 (gate 66/66,
  17 callers, 15 surfaces, PASS). menu-bar onPaste replays SAME command objects in a
  native batch with cancel(true)+report on failure (Lock 7).
* Duration aligned test-first: `selectDuration` = max display.to (was stale
  sequence.duration, never maintained by reducer), empty → sequence ?? 10000.
  Canvas: same-when-present pinned; fallbacks kept per side (TS 1920x1080 paintable,
  Rust (0,0) derive-signal) + recorded in Parked. Impact checked: zoom-fit now fits
  real content; debug overlay/mini-timeline display-only; useEngineDuration unused.
* Timeline regions 1+2 via NEW `tests/timeline-facade-contract.test.ts` (6 tests,
  region-2 3 failed pre-fix): context-menu commits, bake transient, paste batch,
  trim/drag native gesture batches (begin on gesture-start, end on mouse-up;
  FIFO IPC preserves order; end safe no-op), drop/apply/selection/track/upload/roto
  commits via facade, transition-drop mirrors removed. timeline.tsx now has ZERO
  `mirrorCommandToNative` calls and only 2 intentional local paste legs.
* rust-skills applied: err-thiserror anyhow boundaries kept (infallible batch wrappers
  return (), no fake Results); doc-all-public on new commands; num-float-compare
  (total_cmp); anti-unwrap/anti-clone patterns kept; my code fmt+clippy clean
  (repo pre-existing drift untouched).
* Gates: TS 47/47; cargo core+app 345+, shell 49/49; tsc set identical to baseline;
  gate PASS. Harness UUID churn reverted twice.
* NOTED GAPS: TS endBatch clears redo even when unchanged vs Rust conditional push
  (redo-future edge divergence); per-move/per-flush native IPC + cache-clear each
  gesture frame (perf watch, matches local invalidation).

### 2026-09-19 — Selector parity, test-driven (Phase 1)

* TDD: wrote failing-first parity tests BOTH sides BEFORE the fix —
  `apps/editor-ui/tests/selector-parity.test.ts` (5 tests; latest-start FAILED pre-fix
  with `'c1' !== 'c2'`) and 4 Rust tests in `selectors.rs` tests module
  (all 4 FAILED pre-fix, proving transition-steal, order-only sort, stray inclusion).
* FIX Rust `octavius-core/src/selectors.rs`: `select_ordered_tracks` = sequence
  track_ids + group rank (video0/audio1/text2/subtitle3) + order; `select_track_clips`
  = `clip_ids` membership + from-sort + id tie-break; `select_clip_at_playhead` =
  skip `Transition` + latest-start + id tie-break, `total_cmp` (no NaN panic).
  Deliberate: rank from `group` only (TS `||` type-fallback dead on real data).
* FIX TS `engine/selectors.ts selectClipAtPlayhead`: first-hit loop -> collect +
  latest-start + id tie-break (transition skip already existed).
* Verified callers safe: `track_forward_selection`, `commit_external_drop` run on
  reducer-maintained membership (`reducer.rs` pushes clip_ids/track_ids).
* Gates: cargo 345+ pass (core+app); new code fmt-clean (repo has pre-existing fmt
  drift in commands/keyframes/masks/model/reducer — untouched); zero clippy warnings
  in selectors.rs (26 pre-existing elsewhere); TS 22/22; tsc set identical to baseline;
  gate PASS. Reverted harness UUID churn in `verify/parity/native-project.json`.
* FOUND (not fixed, recorded): TS `selectDuration` reads `sequence.duration`
  (Rust computes max display.to); TS canvas defaults 1920x1080 (Rust (0,0)).
  Needs a parity decision — see Parked.

### 2026-09-19 — Lock 1 collapse (mirror sites onto facade)

* REMOVED redundant `mirrorCommandToNative` (was double native dispatch now that
  `engineDispatch` is facade-backed): `transition-panel.tsx` x3, `effects-tab.tsx`
  x2, `timeline-toolbar.tsx`, `editing-toolbar.tsx`, `menu-bar.tsx` x2,
  `timeline.tsx` resize handles x2. Unused imports removed (timeline import stays).
* KEPT mirrors where dispatch bypasses the facade via `engineStore.dispatch`:
  `timeline.tsx` drop handlers x2 (L1749/1790), `droppable.tsx`, `ai/transition-tools.ts` x3.
* EDIT `tests/native-content-driver-contract.test.ts`: site-list test rewritten to
  enforce the new invariant (facade sites must NOT mirror; direct-store sites MUST).
* Gates: 17/17 contract tests; gate PASS; `tsc` error set identical to baseline
  (only line-number shifts of pre-existing TS2345/TS7006; none in touched files).
* NOTED GAP (out of slice): `menu-bar` onPaste + `timeline` misc paths use
  `engineStore.dispatch` directly with no mirror — future Phase 1/2 work.

### 2026-09-19 — Lock 1 facade + Amendment A

* `NATIVE_MIGRATION_PLAN_V2.md`: added Amendment A (Phases 11–14, 7-step ownership rule,
  kill-switch standard) + status corrections (track-forward, js_round, circ easings,
  effect clipboard already in Rust).
* NEW `apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts`:
  `createEditorDispatcher(dispatchLocal, deps?)` — local sync first, native via content
  router only in-shell, failures to `onNativeError` else console reporter, resolves null.
* EDIT `engine/engine-provider.tsx`: `useEngineDispatch` bound to facade via `useMemo`;
  returns `void` (kept old signature; Promise return broke 2 `Draggable onStop` handlers).
* NEW `apps/editor-ui/tests/editor-dispatch-facade-contract.test.ts`: 7 tests green.
* Gates: facade+driver suites 17/17; `bridge-wiring-gate.mjs` PASS (97/63/63/14/12);
  `tsc --noEmit` error set byte-identical to baseline (89 pre-existing, none in touched files).

### Before (inherited, verified 2026-09-19)

* Gate PASS; `track_forward_selection` + tests (`timeline_ops.rs:1258`); `js_round`
  (`time.rs:13`, used snap/razor/trim); circ easings (`easing_catalog.rs`, `keyframes.rs`);
  effect clipboard in Store (`dispatch.rs:99-117,207`) + shell cmds `:623-635`;
  transport/WebGL-per-kind/media-drop commits landed (see `git log` a308752/f3f3631/8f31e80).

## Phase checklist

* [x] Phase 0 — harness/gates (gate PASS, contract-test pattern set)
* [x] Phase 1 — facade, collapse, selector parity, undo caps, timeline-events,
  paste batch (menu-bar), duration aligned. REMAINS only: Lock 3 revision-event
  mirror (hydration beyond gesture-boundary get_project).
* [x] Phase 2 — commits, gesture batches, drops, lane single-pass, clipboard
  truth, redo resolved. REMAINS only: ai/transition-tools + droppable stay
  direct-store+mirror (non-React modules, by design); native
  `octavius_clipboard_paste` switch (semantic migration, needs offset/track
  mapping parity proof first).
* [ ] Phase 2 — timeline commits via facade; TS clipboard view-only; drop resolver destination-lane
* [x] Phase 3 — router completed (stop/rate/loop/transport/sync), sync wired to
  undo/redo + AI rate, latch verified. REMAINS only: native-history undo cutover
  (needs Lock 3 hydration: octavius_undo + get_project + LOAD_PROJECT + depth
  mirror) — recorded as its own slice.
* [~] Phase 4 — flip, caption, crop, effect-mask canvas done. Shape/mask SceneIR
  nodes deferred to 11–12 (live paths already render via details; IR feeds only
  parked export). REMAINS: preview proof + Lock 6 default flip (needs measured
  parity evidence, not just unit gates).
* [x] Phase 5 — per-key/per-mask legs + store mirrors; handle shapes + rect denominator fixed.
* [x] Phase 6 — template apply routed; font identity symmetric by design.
* [~] Phase 7 — ingest API complete (pick/probe/import/media/thumb) + allowlisted.
  REMAINS: M1 blob-vs-native cutover decision (blocks pipeline rerouting).
* [x] Phase 8 — File Save/Save As/Open live on native store; cache diagnostics
  API complete. Autosave stays localStorage (recorded decision).
* [~] Phase 9 — audio transport API complete (7 legs). REMAINS: output routing
  (mixer/device winner + echo proof, needs on-device verification); fade ramps.
* [ ] Phase 10 — hardening per phase; memory files; Lock 6 flip
* [ ] Phase 11 — native effects execution (unpark; needs 1–2)
* [ ] Phase 12 — native transitions execution (unpark; needs 2)
* [ ] Phase 13 — keyframe→pixel proof per property (needs 5, 11–12)
* [ ] Phase 14 — full-chain playback proof (needs all)

Legend: [x] done [~] partial [ ] not started. Mark [x] only with gates green.

## Parked (never forget)

* M1 (OPEN): `blob:`+OPFS vs native paths cutover — parallel paths now, decision later.
* E1: video effect DSP/CSS/WebGL execution (until Phase 11).
* E2: audio rack DSP + WSOLA + loudness DSP (transport fades in scope, rack parked).
* T1: transition shaders/families/easing pixels (until Phase 12).
* X1: export encode/muxer/queue-drain/protocol (already built, untouched).
* TS `keyframe-engine.ts:212` circ linear-fallback: finalize-or-record.
* 120-undo: adopted for native; UI copy update pending.
* Duration RESOLVED 2026-09-19: TS now max display.to like Rust; empty → sequence
  ?? 10000. Canvas: same-when-present; fallbacks intentionally differ (TS 1920x1080
  paintable vs Rust (0,0) derive-signal) — pinned by parity tests, not debt.
* Redo-future edge RESOLVED 2026-09-20: no divergence — both sides clear redo
  only when the batch changed state (pinned by `empty_batch_preserves_redo_future`).
  Earlier note was based on a stale doc comment, corrected by reading the code.
* Perf watch (2026-09-19): per-move/per-flush native IPC + frame-cache clear each
  gesture frame. Matches local invalidation today; revisit with batching/coalescing
  if gestures stutter (Lock 3 transient-motion work).

## What stays TS/Python (not debt)

React UI/panels/menus/overlays/visuals; `connector/` XMEML/SRT/package; `power-word-detection`
sidecar; web IDB/OPFS/localStorage/blob; Remotion fallback when native preview off.

## Gates per turn (must all hold)

`cargo test` (touched crates) · `cargo fmt --check` · `cargo clippy -- -D warnings` ·
`node verify/bridge-wiring-gate.mjs` · new Rust + `native-*-contract.test.ts` tests ·
seeded parity where state moves · manual cold-open→edit→play→scrub→save→reload.
No Rust touched this turn → cargo steps N/A (record as such).

## Resume pointer

Next slice: Phase 10 hardening (per-phase gate sweep, stale checklist prune),
then 11–14 unpark phases (need product decisions + measured proof, not just
unit gates). Open product decisions owned by user: M1 blob cutover, Lock 6
default flip, audio output routing, native-history undo cutover.
Lesson 2026-09-20: text-scanning contract tests cannot catch syntax breaks —
always close with tsc (it caught a real brace bug tests missed).
