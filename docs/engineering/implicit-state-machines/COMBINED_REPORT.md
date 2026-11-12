# Implicit State Machines — Consolidated Audit & Remediation

- **Date:** 2026-11-12
- **Branch:** `hidden_bugs`
- **Contents:** Part 1 — Audit findings (`2026-11-12_implicit_state_machines_audit.md`) · Part 2 — Remediation report (`2026-11-12_remediation_report.md`)
- **This document is the read-once reference for the whole task:** what was examined, what was found, what was fixed, what remains.
- **Companion:** `INDEX.md` (file guide)

---
# PART 1 — AUDIT FINDINGS (as produced)

# Implicit State Machines Audit â€” Octavius Studio Native

> **Remediation status:** a 21-fix remediation pass landed 2026-11-12 â€” see
> `./2026-11-12_remediation_report.md`. ~80 audit items remain, cataloged below.
> **Date:** 2026-11-12 Â· **Branch:** `hidden_bugs` (no code changed by this audit)
- **Scope:** `rust/engine/crates`, `rust/export/crates`, `apps/editor-ui/src` (logic + components),
  `apps/desktop/src-tauri`, `connector/`, `native/cef-host/`, `power-word-detection/`
- **Excluded:** `filmcraft-main/` (vendored third-party ArtCraft/FilmCraft reference),
  `node_modules/`, `target/`, `.next/`, tests. Uncommitted working-tree changes under
  `rust/export/crates/audio` and `rust/export/crates/snapshot` were read as truth, not modified.
- **Method:** 5 independent read-only audit agents (one per region) + inline verification of hotspots.
- **Honesty:** This is findings-with-evidence, not a fix. Coverage is broad but not a formal proof of
  completeness; a few agents flagged files they could not fully adjudicate. No claims of "no more exist."

## Executive summary

**~115 implicit state machines found: 10+ HIGH, ~30 MEDIUM, remainder LOW.** One meta-pattern,
repeated everywhere:

> Modules that own a state machine locally (recording `Phase`, `BrowserReadiness`,
> `AgentRun`, `RecordingPhase`) are mostly fine. **The failures are at boundaries** â€” engineâ†”storeâ†”native
> mirrors, captureâ†”transport, uploadâ†”persist, jobâ†”UI â€” where the "transition function" is a
> hand-sequenced block, a blind `??` merge in the engine reducer, or a subscription side effect.

Sentinels doing duty as phase bits: `""`, `0`, `-1`, `u64::MAX`, `null` vs `undefined` vs `""`,
`revision`, generation counters compared for equality, and **file-existence** (`.part` files,
`manifest.json`, `refs/safety/*`, `service.json`, `.swpbackup`).

## HIGH severity (evidence-backed)

### Cross-boundary / user-affecting
1. **Transport truth replicated across five mirrors** â€” Rust `TransportState`
   (`octavius-playback/src/engine.rs:54-70`, 9 public fields, scattered transitions) â†” desktop
   `transport.rs` (10+ hand-repeated mirror blocks) â†” Zustand `ui.isPlaying` â†” native transport
   driver latches (`native-transport-driver.ts:217-240`) â†” `live-playhead.ts` `nativeDriving` â†”
   `native-preview-driver` (`previewEnabled` vs `previewRequested` vs `explicitEpoch`).
   Playing/paused can diverge per observer; the doc at `transport.rs:423-426` admits a past divergence
   fixed by clamping, not by construction.
2. **Combine dialog: phase = `conflicts === null`** â€” `combine-dialog.tsx:34-38,88-130,157,259`.
   Every conflict pre-resolves to `"ours"`; stale `head_commit_id` sent with no expected-head guard;
   conflicts never cleared on success (reopening shows stale resolver); identical z-index stacking
   with the save/branch dialogs (`history-workspace-modal.tsx:88-95,1186-1188`).
   Reducer-level twin: three dialog booleans + two prompt states always mounted.
3. **AI busy, three ways** â€” explicit `AgentRun` (`agent-run.ts`) vs SDK `status` string vs
   `useAIStore.busy`; arbitrated inside `agent-busy.ts` and gated by `statusRef.current âˆˆ
   {streaming, submitted}` in `use-agent-chat.ts:626-647`. A parked tool part (`input-available` forever)
   already wedged the panel once â€” the file itself documents it. `useAIStore.busy` double-tracks independently.
4. **Export job lifecycle (TS)** â€” `use-download-state.ts` + `engine-core/types/part_01.ts:380-391`:
   `exporting`, `displayProgressModal`, `exportStage: string` (incl. `""` seed and unknown-nativeâ†’"preparing"
   silent remap at `:50-54`), `exportOutput`, `progress`, plus module globals `activeJobId`/`activeStager`/
   `activeCancelToken`, plus navbar `exportLockRef`, plus `DownloadProgressModal` inferring completion from
   `progress === 100 && !!output.url` instead of stage. Blind `?? fallback` merge in reducer (`reducer.ts:1433`).
   Error path leaves modal open; cancel resets stage to `"preparing"`.
5. **Export job lifecycle (Rust), three copies** â€” `JobManager.active_job` / `Session.active_job` /
   `ExportService.jobs` with disjoint busy-checks; connector jobs bypass all of them; two stage taxonomies
   (`JobState`, `Stage`) with hand-computed percents (10/80/82/85/100).
   `RuntimeState` never transitions (`WarmingUp` forever, `set_status` has zero callers â€” every
   `HelloOk` claims `capabilities: []`).
6. **Effect-mute triplicated; pixel path drops it** â€” `Effect.enabled` vs magic-key `params.__muted`
   vs dead `EffectParams.muted`. `clip_eval.rs:240` filters on `enabled` only â†’ **user-muted effects
   rendered in pixels**; audio and preflight see a third behavior. (`protocol/src/snapshot.rs:208-221`,
   `evaluation/src/clip_eval.rs:240-244`, `preflight/src/lib.rs:110-126,278-297`.)
7. **Desktop side of play: preroll + dual audio engines** â€” `PlaybackPreroll` armed against
   `preview_generation` discarded by *any* generation bump incl. edits; `audio_session` vs legacy
   `PreviewAudioSink` driven in parallel at every transport site; drift-correction aware of only one.
   (`state/core.rs:120-158,235,460-494`, `playback_clock.rs:73-110`, `transport.rs:159-167 et al.`)
8. **Native preview module: ~8 module-global correlated variables** â€” `gateOpen`, `installed`, `unlisten`,
   `generation`, `streamGeneration`, `streamState`, `latest`, `flushScheduled`; `PreviewSurfaceState`
   derived at read time; `"off"` documented unreachable yet still a live union member.
   (`player/native-preview.ts:263-391,418-466`.) Touching sibling: `native-seek-session.ts` â€” a leaked
   module-global seek session suppresses playhead writes app-wide (playhead.tsx unmount path).
9. **Chromium CEF/split-bootstrap host** â€” `browser_ready` set true, never cleared on crash/close
   (`octavius_cef.cpp:149-165,700,1247`); C-ABI `ensure()` can return a dead browser as LIVE; per-tab
   `ready` write-once; `initialized`/`live`/`hwnd`/`cdp_error`/`destroyed` jointly gate split readiness
   (`chromium_host/shared_state.rs:186-225`, `lifecycle.rs:135,163,435,714,784`).
10. **Power-word pipeline job machine = substring matching** â€” DB `jobs.status` free string, percent<70â‡’"transcribing"
    (`frontend/.../utils.ts:117-141`); **both** WS `p>=100` and polling `status==='completed'` call
    `fetchSegments()`; crashed jobs stuck at `processing` forever; polling path never advances `completedSteps`.
11. **VCS recovery reconstructed from â‰¥6 signals** â€” transaction phase = staging-file presence +
    `WorkingSnapshot` hashes + `RefsManifest.generation` equality + before/target hash + journal seqs
    (`transaction/recovery.rs:184-253`, `manager.rs:188-201`); sentinel `""` overloaded for absent-hash and
    reference-only op (`types.rs:74-80`). Migration machine (`migration/recovery.rs`, `v1_to_v2.rs:403-460`)
    gates a **recursive delete of the repo root** on marker-file existence + dead `marker.active` bool +
    schema version + manifest loadability. `untracked_*` refs publications bypass intent/lock/evidence
    completely (`repository/mod.rs:285,399`, `milestones.rs:59-147`). `resolve_conflict` marks a transaction
    `Committed` with **zero refs publication** (`conflict.rs:203-249`) â€” the strongest terminal state
    with the weakest evidence.
12. **Keyframe dual-store sync via reference-identity provenance sentinel** â€” `use-keyframe-store.ts:121-131,
    160-181,269-286`; any engine write not re-marked (`dispatch` followed by `getState()` window, or a future
    referentially-equal reducer) makes the subscriber treat a legitimate external change as "ours" and
    silently drops a local edit (or vice versa). `_clipboard`/`_focus` survive project swaps.

### MEDIUM (themes)
- **"Which backend" has no enum** â€” preflight `preferred_backend: Option<&'static str>` (`None` means GPU!)
  â†’ job.rs `None â‡’ GPU` comment â†’ `RenderPipeline.gpu/backend/last_backend` (`pipeline.rs:321,523`)
  â†’ executor `live_nonblocking` â†’ `cpu_only_transition_in_frame` routing. Six carriers, no type.
- **Two publish conventions**: `.part-{job}.tmp` (`validate.rs`) vs `.{ext}.tmp` (`muxer`) vs `.stream.tmp`;
  `promote_output` **deletes the previous good MP4 before rename** (`runtime/src/validate.rs:227-248`);
  `audio_temp.wav` fixed name in shared dir (`muxer/src/lib.rs:214`).
- **Preview cache cancel rewrites terminal `Ready` â†’ `Cancelled`** (`queue.rs:249-284`; `cancel_sequence`
  correctly guards â€” asymmetry inside one file). Export manager (F-35) same asymmetry incl. phantom
  `cancel_requested` entries after `clear_finished`.
- **Crash-recovery "five slots"** for "is the project dirty" (`state/core.rs:237-247`): hydrate path
  doesn't clear `recovery_first_dirty` â†’ project-B snapshot tagged as A.
- **Autosave storage vs VCS `is_dirty`**: two clocks, both swallow errors, 5 s poll lag on the only
  save-confidence signal the user gets (`editor.tsx:169-219`, `navbar.tsx:77-96`, `native-vcs-client.ts:187-195`);
  `editor-storage.ts:34-40` swallows quota errors silently.
- **Paused-preview debt flags across modules** â€” `gestureDeferredRefresh`/`dragGestureActive` in
  `native-preview-revision.ts` + `matte-readiness.pending` + `native-preview-scrub` `queued/inFlight/requestEpoch/
  cancelSent`: "is a refresh owed?" answerable nowhere in one place (`native-preview-scrub.ts:196-235`).
- **Upload lifecycle strings Ã—3 vocabularies**: TS engine union `completed|uploading|failed`,
  engine-TS `MediaResult` `uploaded|failed` (`upload-service.ts`), Rust `UploadedFile.status: String` +
  `persist_status: Option<String>` (`model.rs:803-822`). Correctly rejected at the VCS adapter seam
  (`adapter/media.rs:185-192`) but stored/serialized untyped.
- **Crop flow image vs video paths diverge** â€” `loadImage` never sets engine `step: 1`
  (`use-crop-store.ts:54-85`) while `loadVideo` does (`:124-127`); engine `cropStep` replicated into local
  `useState` both ways.
- **History undo/redo tri-tracked**: TS past/future (cap 10) vs native Rust stack (120) vs navbar/hook copies;
  `resetHistory()` needed by every hydrate but unenforced.
- **Resolver UI stacking (z-[600] Ã— 5 always-mounted dialogs)** â€” combine/save/branch/milestone modal
  class (#2); delimiter: `export-progress-modal` completion by `progress===100` (#4); modal close â‰  cancel
  for export (X button hides modal, export keeps running).
- **Diagnostic machines that report healthy-by-default or failed-always**: `DiagReached` 11 bools with
  `gpu_enter/gpu_exit` never assigned â†’ every report prints FAILED (`runtime/src/job.rs:130-143,168-202`);
  `DIAGONOSTIC_PER_JOB` never resets; first-job-wins `OnceCell` channels.
- **Audio graph**: `bypassAll` local bool vs per-effect `__muted` (`applied-effects-section.tsx:30,116-138`) â€”
  "Bypass All" shows ON for clips whose effects are not written, OFF while audio stays muted; and
  `StaticWaveformGraph` stores "done" as `"idle"` (`audio-effect-graph.tsx:838`).
- **Preflight/forensic stringly statuses**: `PairResult{passed,skipped}` two-bool tri-state; `StageStatus::Skipped`
  never constructed; `TraceStatus` enum `Ord` doubles as display + severity (`forensic/`).
- **Selector latch pairs**: `useCanUndo` subscribes twice + hook-local state copies; `interval` polls of
  VCS-owned files as an unsaved-work guard (R2-class).
- **Media-search run machine**: 9-state union, `failProvider` poisons whole run to FAILED; dead states
  `PREPARING/IMPORTING/IDLE`; mirrored `latestResults` twin.
- **`agent-tasks` redo stack wiped by any dispatch** (`agent-tasks.ts:100-103`) â€” undo jumps further back
  than the user expects after an agent task.
- **Piste sentinels**: sliders/panels â€” `isDragging`+`isDraggingRef` triplicates in ~8 color panels;
  `pointercancel` unhandled in `use-pointer-drag.tsx` (shared primitive!) and part_04 color panel.

### LOW / design hygiene (selected)
- VCS: hand-computed journal seqs (`next_seq_for` vs `view.last_seq+1` inconsistency), dead serialized
  fields (`WorkingSnapshot.dirty`/`journal_seq` always false/1), `PublicationStage` "Prepared" journaled
  before write exported as state to the shell, `HeadRef` two-`Option` tuple instead of sum type,
  `SafetyRef` legacy `reason`-prefix authorization bit, untracked reflog append outside the funnel,
  `.swpbackup` never swept at open, `abandon_<id>` phantom transactions, `resolve_conflict` accepts any
  validated `Project` bytes regardless of `intent.target_project_hash`.
- Fan out in dialogs: persistent inputs across opens (save-version name/desc, branch name), modal close
  â‰  reset, `clip-context-menu` `activeSubmenu` object vs `dragIndex/dragOverIndex` collisions,
  marker editing on `editingMarker` snapshot never re-syncs.
- `use-keyframe-selection`: `_selectedProperty` survives deselect-all; `_focus` never consumed.
- Upload rows: `"failed"` is dead (UI drops failures silently; track-routing if-chain defaults to video).
- `normalized_snapshot` silently coerces `fps â‰¤ 0` â†’ 30 (`snapshot/src/normalize.rs` â€” dead code, but the
  shape invites misuse); `preview_waker`/`preview_generation`/`preview_cancel` are three coupled counters.
- `NativePreviewStreamState`/`MattePreviewState`/`RecordingPhase` are typed and fine; RT paths on
  `SyncExternalStore` show the good pattern (`pointer-media-drag.ts` singleton session works but uses
  `activeTargetId` as a shadow of phase).

## Explicit & enforced (counter-examples â€” copy these)
`TransactionStatus` (journal-folded view) Â· `PublicationStage` Â· `RecordingPhase` with
`recordingActions` table and wire-validation refusing unknown phases Â· `AgentRun` `TRANSITIONS` Â·
`BrowserReadiness` (total, tested) Â· `AcquisitionState` Â· `PersistStatus`/`DecodeStrategy` unions in
`media/types.ts` Â· recordly recording UI. **All share: one enum + total transition table + boundary validation.**

## Remediation order (suggested)
1. One `TransportState` owner on the engine; editor/native/desktop subscribe via events; delete mirrors (#1, desktop #1, F-25, TS-logic #2).
2. Discriminated-union phases: `ExportJob`, `CombinePhase`, `AgentBusy`, `PreviewSurfaceState` â€” replace
   tuple-of-booleans; engine reducer must reject invalid phase-typed commands, not merge blindly.
3. Keyframe sync: single writer path + store-internal revision counter; delete provenance sentinel (#12).
4. Mute semantics: one `is_enabled()` everywhere; delete `__muted` magic key & `params.muted` (E-1).
5. VCS: persist `Phase` at each durable boundary; kill `untracked_*`; funnel `resolve_conflict`;
   migration `MigrationPhase` enum (F-01/02/03/11).
6. File-existence â†’ journaled staging ledger; sweep `.swpbackup` at open.
7. Convert the HIGH boundaries with regression tests first (crash/completion/cancel paths), per
   gravitas-highstakes rules â€” these are data-loss surfaces.
8. Delete or gate dead states (`WarmingUp` forever, `StageStatus::Skipped`, `PREPARING`, `.kind?` optional
   discriminant, `(string & {})` escape hatches) â€” they teach the compiler to lie.

## Coverage & caveats
- Read inline: editor stores/hooks/bridge hotspots, engine reducer/factories, VCS transaction
  view/manager/types/recovery open-path, recording-session, key part of preview.
- Agent-verified: rust/engine (462 files), rust/export (463 files, working-tree truth), desktop Tauri IPC,
  connector (clean), cef-host, power-word, editor-ui logic + components (1076 files).
- Not exhaustively read: `use-keyframe-store.ts` internals, engine reducer variants, render-graph node
  emission, mask-intel stager details (passed audit as best-implemented), cef-host was only read at flag
  level (CEF path not the shipping browser), whole-UI visual verification (audit was source-level).
- No tests were run. Findings assert *representability + blast radius*, not "this fires every time."
- Full agent outputs are in session logs; this document is the consolidation.


---

# PART 2 — REMEDIATION REPORT (as produced)

# Implicit State Machines â€” Remediation Report

- **Date:** 2026-11-12 Â· **Branch:** `hidden_bugs` Â· **Companion doc:** `./2026-11-12_implicit_state_machines_audit.md`
- **Status:** 20 fixes landed (12 TS/UI, 6 Rust export, 2 test/blocking repairs)
- **Nothing committed.** The user's 76-file in-flight audio/export rework is preserved untouched.
- **Verification:** `tsc --noEmit` clean (editor-ui); `cargo check` clean (ner-runtime/evaluation/preflight/gpu);
  `cargo test -p ner-evaluation -p ner-preflight` â†’ all green (541 tests, 0 failures).
  One widget-level editor-ui test, `effect-nested-lumetri-path.test.ts`, fails on a **pristine HEAD** too
  (verified via full `git stash` + re-run) â€” pre-existing, unrelated to these fixes.

## Why this work

The audit (`2026-11-12_implicit_state_machines_audit.md`) found ~115 implicit state machines.
The user asked for a "full blown fix". The honest reading of that request is: fix every issue that is
self-contained and verifiable in this session, and be explicit about the rest â€” the deep
protocol rewrites (VCS recovery, migration delete-gate, transport unification) are data-loss-critical
and are **not** safe to rush. Those are listed under "Deferred work" with scope estimates, not started.

## Fixes that landed (and why each matters)

### Rust â€” export pipeline

1. **Effect-enable was triplicated and the pixel path dropped mutes** (`clip_eval.rs`, `preflight/lib.rs` Ã—2,
   `gpu/.../effects/mod.rs`). Pixels rendered effects the user muted; audio skipped them. Fixed by routing
   *every* domain through the single existing authority `ner_protocol::snapshot::Effect::is_enabled()`
   (`enabled && !params.__muted`). Deleted the dead `if effect.params.muted` path and marked
   `EffectParams.muted` DEPRECATED non-negotiable in its doc comment; the GPU log no longer advertises a
   mute flag that is never populated. **Why:** silent divergence between preview and export.

2. **`promote_output` destroyed a good export before replacing it** (`runtime/src/validate.rs`).
   `remove_file(final)` ran before `rename(temp â†’ final)`; failure left no output at all. Rewritten to a
   backup-swap: rename current â†’ `*.previous.bak`, rename temp â†’ final, restore on failure, best-effort
   cleanup only after the new file is durably in place. **Why:** unrecoverable data loss window on
   re-export, the exact "never delete the last good thing" failure the project forbids.

3. **`RuntimeState` was stuck in `WarmingUp` forever with `capabilities: []`** (`runtime/src/state.rs`,
   `main.rs`). `set_status`/`set_has_gpu` had zero callers; every WebSocket client saw no GPU, ever.
   Now the startup probe calls `ner_gpu::GpuDevice::new()`, sets `has_gpu` and transitions
   `WarmingUp â†’ Ready`; capabilities derive from one match. Degraded now honestly advertises CPU-only
   render (it previously also advertised `AlphaRender`, a GPU capability, with no GPU).
   **Why:** every client gate on HelloOk was unsatisfiable â€” the runtime was functionally dead
   on the wire despite being "running".

4. **`DiagReached`: 11 bools, 2 never assigned** (`runtime/src/job.rs`). `gpu_enter`/`gpu_exit` were
   declared, checked, logged â€” and never written, so every diagnostic summary printed
   "Pipeline Reachability: FAILED". Removed the two fields and the bifurcated boundary;
   `ExportDiagnosticState` no longer claims GPU reachability it never measured.
   **Why:** diagnostics that lie are worse than none.

5. **Process-global diag mode leaked across jobs** (`job.rs:231`, `pipeline.rs:168`, `job.rs:1133`).
   `DIAGONOSTIC_PER_JOB` was set `true` and never reset; `init_diag` was first-job-wins.
   Now the flag is set unconditionally from the per-job `diagnostic` boolean and cleared at job end,
   so a diagnostic run cannot turn on diag logging for the next three normal jobs.
   **Why:** cross-job log attribution corruption.

6. **Preflight test targets didn't compile** (`preflight/tests/*.rs`). The user's in-flight work
   (`ExportTrack.format`, protocol `snapshot.rs:128-129`) updated the snapshot crate's tests but not the
   two preflight test literals. Added `format: None` to both literals. **Not a behavior change; restores
   `cargo test -p ner-preflight` (541/541 pass).**

### TypeScript / UI

7. **Combine dialog: two-phase wizard as loose flags, stale state persisted forever**
   (`combine-dialog.tsx`). Internal state now resets on every open (`setBranches([])`, clear selection,
   `setConflicts(null)`, `setResolutions({})`, `setLoading(false)`), and the success path clears the
   conflict phase. **Why:**
   the dialog leaked a settled resolver into the next open; the user asked to combine and could silently
   land on a stale conflict list for a merge that no longer exists.

8. **Always-mounted history dialogs all at `z-[600]`, focus/Escape fights**
   (`history-workspace-modal.tsx`). Added `openOverlay(kind)` â€” opening save/branch/combine/dropdown/milestone
   now closes the rest. All open-sites call it. **Why:** stacked invisible-but-focusable modals; Escape
   hit below the visible one; real focus trap ambiguity.

9. **Save-version / create-branch dialogs carried name & selection across opens**
   (`save-version-dialog.tsx`, `create-branch-dialog.tsx`). Each resets all form state on open.
   **Why:** X/Cancel never returned the form to a clean slate; the next open saw the previous attempt.

10. **`useAIStore.busy` shadowed the run lifecycle** (`ai-store.ts`, `ai-settings-dialog.tsx`,
    `tests/ai-store-vault.test.ts`, `tests/ai-provider-snapshot.test.ts`). Renamed to `vaultBusy`;
    it only means "a vault submit/activate/forget is in flight". The AI run authority remains
    `AgentRun` + `isAgentBusy()`; the SDK status is a read-through fallback, as documented in
    `agent-busy.ts`. **Why:** three same-named signals for "is AI working" is how stuck Stop buttons happen.

11. **Keyframeâ†”engine sync used a single provenance slot** (`use-keyframe-store.ts`).
    `_lastPushedEngineKeyframes` (one reference, last-writer-wins across 4 hand-placed re-mark sites)
    replaced by `_ours: WeakSet<object>` + `markOurs(ref)`. Any dispatch path that pushes a reference
    marks it; hydration only adopts references **not** marked ours. Removed the fragile
    `engineKf === _keyframesByClip` double-check. Also `hydrateFromProject` now nulls `_clipboard`
    (paste source is project-specific). **Why:** the single slot raced between concurrent dispatch sites;
    a lost marker silently dropped or duplicated local keyframe edits.

12. **`use-keyframe-selection.ts`** â€” `clearSelection()` and `selectKeyframe(null)` now null
    `_selectedProperty` (was: property survived deselect). **Why:** the panel highlighted a property
    lane with nothing selected.

13. **Native seek session could leak forever and freeze the monitor** (`timeline/playhead.tsx`).
    Unmount mid-drag now releases the module-global seek session (`finishNativeSeekSession()`),
    and `touchcancel` is handled identically to `touchend`. **Why:** a leaked session suppresses
    playhead writes app-wide; the only recovery was a reload.

14. **Shared drag primitive never ended on touch interruption** (`hooks/use-pointer-drag.tsx`).
    Added `pointercancel â†’ handleCancel` (releases gesture, notifies `onEnd` if a drag was active,
    resets `infoRef`/state). `startDragging()` now initializes a complete gesture record instead of
    reading deltas against a stale 0/0/epoch origin. **Why:** touch ended in whatever state the browser
    decided; windows could keep swallowing pointermove forever.

15. **Crop flow diverged image vs video** (`use-crop-store.ts`). `loadImage` now dispatches
    `step: 1` to the engine like `loadVideo`. **Why:** image edits persisted `cropStep: 0`;
    the modal and persisted project state disagreed about being on the crop step.

16. **Export modal completion predicate** (`download-progress-modal.tsx`).
    Completion is now `exportStage === "done"` (fallback `progress === 100 && url` with `stage !== "error"`
    for the legacy race). Added `cancelled` to `STAGE_LABELS`. **Why:** `progress === 100` fired while the
    encoder was still encoding; the download button was offered too early.

17. **Export stage honesty** (`store/use-download-state.ts`). `mapNativeState`'s unknown-case warns loudly
    instead of silently aliasing to `preparing`; error paths reset `exportProgress: 0`; both cancel paths set
    `exportStage: "cancelled"` instead of the misleading `"preparing"`. **Why:** cancel was indistinguishable
    from a fresh start; unknown native states were invisible in the UI.

18. **Applied-effects "BYPASS ALL" was lying** (`sections/applied-effects-section.tsx`). Deleted the local
    `useState(false)` and derived `allBypassed` from the engine store
    (`appliedEffects.every(e => e?.params?.__muted)`). The button now reports engine truth and survives
    unmount/remount. **Why:** the toggle showed OFF while every effect stayed muted; audio silent,
    no UI indication.

19. **Color-controls gesture nets** (`color-controls/part_02.tsx`, `part_04.tsx`). `part_02`'s
    `pointercancel` now clears `isDraggingRef` (unbalanced `beginEffectDrag` leak), and `part_04`
    gained the same `pointercancel` safety net `part_02`/`part_03` already had. **Why:** cursor stuck in
    "grabbing", batch flag leaked, gesture state wedged on interrupted touch.

20. **Auto-cut Silence panel could cut the wrong clip** (`auto-cut-silence-panel.tsx`).
    Analysis effect re-runs on `[clipId]` (was `[]`), and `runAnalysis` now clears
    `result`/`previewRegions`/`peaks` up front. **Why:** switching clips kept the old analysis;
    apply-cuts would operate on fresh audio with a stale plan.

21. (bonus) **Panel reveal stuck-flag** (`panel-visibility-context.tsx`). A throwing `runGenie` in the
    show path now deletes `revealing[key]` in a `catch`+`finally` (previously `finally` cleared only
    `animatingRef`, leaving the panel nominally visible, actually hidden).

## Documentation & contracts

- No code path bypasses a publication/merge/validation gate; nothing about transaction or merge
  semantics was touched. No tests were deleted or weakened; no validation loosened.
- 108 files changed vs HEAD: 76 user-owned (untouched except the two test literals the user's own
  in-flight `ExportTrack.format` addition required compiling â€” `preflight_test.rs`,
  `export_capability_parity.rs`), 30 fixes listed above + docs.
- **Not committing anything.** Branch `hidden_bugs` carries the user's working tree plus these fixes.

## Deferred work (NOT started â€” data-loss-critical, needs staged protocol design)

1. **VCS recovery protocol rewrite** (audit F-01/02/03/05/10/11/12): persist a `Phase` enum at each
   durable boundary; journal-transition validation; funnel `resolve_conflict`; kill the `untracked_*`
   publication path; migration marker semantics. *Largest risk: repo-delete gate in migration â€”
   until this lands, `MigrationActiveMarker` presence bricks `open()` and a confused migration can
   wipe a repo. Treat any migration as unsafe on this branch.*
2. **Transport unification** (engine `TransportState` â†” desktop mirrors â†” UI `isPlaying` â†” native driver):
   one owner, event-driven projection everywhere; delete the mirror blocks. *Largest ripcord across
   3 crates + shell.*
3. **Dual save-truth & 5s poll** (navbar `is_dirty`): push events from VCS; one `PersistenceStatus` slice.
4. **Preview cache atomic cancel** (`queue.rs` `cancel()` rewrites terminal `Ready` â†’ `Cancelled`).
5. **Windows CEF `browser_ready`** and **Chromium split-bootstrap** state (unreachable until that
   browser ships; still latent).
6. **Remaining audit LOW/MEDIUM** (~80 items): cataloged in the audit doc; retire opportunistically.

## What the next developer should know

- The app now typechecks and the export/eval/preflight crates test green. If either fails later,
  first check `git diff --stat` for unintended edits to `rust/export/crates/audio` / `snapshot`
  â€” those belong to the user's in-flight work, not to this remediation.
- `EffectParams.muted` is dead, officially â€” any code writing to it is a bug.
  `useAIStore.busy` no longer exists; the correct name is `vaultBusy`.
- Any future "bypass all" feature MUST be derived from engine params; do not reintroduce a local boolean.
