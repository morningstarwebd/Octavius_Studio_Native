# Implicit State Machines Audit — Octavius Studio Native

> **Remediation status:** a 21-fix remediation pass landed 2026-11-12 — see
> `./2026-11-12_remediation_report.md`. ~80 audit items remain, cataloged below.
> **Date:** 2026-11-12 · **Branch:** `hidden_bugs` (no code changed by this audit)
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
> `AgentRun`, `RecordingPhase`) are mostly fine. **The failures are at boundaries** — engine↔store↔native
> mirrors, capture↔transport, upload↔persist, job↔UI — where the "transition function" is a
> hand-sequenced block, a blind `??` merge in the engine reducer, or a subscription side effect.

Sentinels doing duty as phase bits: `""`, `0`, `-1`, `u64::MAX`, `null` vs `undefined` vs `""`,
`revision`, generation counters compared for equality, and **file-existence** (`.part` files,
`manifest.json`, `refs/safety/*`, `service.json`, `.swpbackup`).

## HIGH severity (evidence-backed)

### Cross-boundary / user-affecting
1. **Transport truth replicated across five mirrors** — Rust `TransportState`
   (`octavius-playback/src/engine.rs:54-70`, 9 public fields, scattered transitions) ↔ desktop
   `transport.rs` (10+ hand-repeated mirror blocks) ↔ Zustand `ui.isPlaying` ↔ native transport
   driver latches (`native-transport-driver.ts:217-240`) ↔ `live-playhead.ts` `nativeDriving` ↔
   `native-preview-driver` (`previewEnabled` vs `previewRequested` vs `explicitEpoch`).
   Playing/paused can diverge per observer; the doc at `transport.rs:423-426` admits a past divergence
   fixed by clamping, not by construction.
2. **Combine dialog: phase = `conflicts === null`** — `combine-dialog.tsx:34-38,88-130,157,259`.
   Every conflict pre-resolves to `"ours"`; stale `head_commit_id` sent with no expected-head guard;
   conflicts never cleared on success (reopening shows stale resolver); identical z-index stacking
   with the save/branch dialogs (`history-workspace-modal.tsx:88-95,1186-1188`).
   Reducer-level twin: three dialog booleans + two prompt states always mounted.
3. **AI busy, three ways** — explicit `AgentRun` (`agent-run.ts`) vs SDK `status` string vs
   `useAIStore.busy`; arbitrated inside `agent-busy.ts` and gated by `statusRef.current ∈
   {streaming, submitted}` in `use-agent-chat.ts:626-647`. A parked tool part (`input-available` forever)
   already wedged the panel once — the file itself documents it. `useAIStore.busy` double-tracks independently.
4. **Export job lifecycle (TS)** — `use-download-state.ts` + `engine-core/types/part_01.ts:380-391`:
   `exporting`, `displayProgressModal`, `exportStage: string` (incl. `""` seed and unknown-native→"preparing"
   silent remap at `:50-54`), `exportOutput`, `progress`, plus module globals `activeJobId`/`activeStager`/
   `activeCancelToken`, plus navbar `exportLockRef`, plus `DownloadProgressModal` inferring completion from
   `progress === 100 && !!output.url` instead of stage. Blind `?? fallback` merge in reducer (`reducer.ts:1433`).
   Error path leaves modal open; cancel resets stage to `"preparing"`.
5. **Export job lifecycle (Rust), three copies** — `JobManager.active_job` / `Session.active_job` /
   `ExportService.jobs` with disjoint busy-checks; connector jobs bypass all of them; two stage taxonomies
   (`JobState`, `Stage`) with hand-computed percents (10/80/82/85/100).
   `RuntimeState` never transitions (`WarmingUp` forever, `set_status` has zero callers — every
   `HelloOk` claims `capabilities: []`).
6. **Effect-mute triplicated; pixel path drops it** — `Effect.enabled` vs magic-key `params.__muted`
   vs dead `EffectParams.muted`. `clip_eval.rs:240` filters on `enabled` only → **user-muted effects
   rendered in pixels**; audio and preflight see a third behavior. (`protocol/src/snapshot.rs:208-221`,
   `evaluation/src/clip_eval.rs:240-244`, `preflight/src/lib.rs:110-126,278-297`.)
7. **Desktop side of play: preroll + dual audio engines** — `PlaybackPreroll` armed against
   `preview_generation` discarded by *any* generation bump incl. edits; `audio_session` vs legacy
   `PreviewAudioSink` driven in parallel at every transport site; drift-correction aware of only one.
   (`state/core.rs:120-158,235,460-494`, `playback_clock.rs:73-110`, `transport.rs:159-167 et al.`)
8. **Native preview module: ~8 module-global correlated variables** — `gateOpen`, `installed`, `unlisten`,
   `generation`, `streamGeneration`, `streamState`, `latest`, `flushScheduled`; `PreviewSurfaceState`
   derived at read time; `"off"` documented unreachable yet still a live union member.
   (`player/native-preview.ts:263-391,418-466`.) Touching sibling: `native-seek-session.ts` — a leaked
   module-global seek session suppresses playhead writes app-wide (playhead.tsx unmount path).
9. **Chromium CEF/split-bootstrap host** — `browser_ready` set true, never cleared on crash/close
   (`octavius_cef.cpp:149-165,700,1247`); C-ABI `ensure()` can return a dead browser as LIVE; per-tab
   `ready` write-once; `initialized`/`live`/`hwnd`/`cdp_error`/`destroyed` jointly gate split readiness
   (`chromium_host/shared_state.rs:186-225`, `lifecycle.rs:135,163,435,714,784`).
10. **Power-word pipeline job machine = substring matching** — DB `jobs.status` free string, percent<70⇒"transcribing"
    (`frontend/.../utils.ts:117-141`); **both** WS `p>=100` and polling `status==='completed'` call
    `fetchSegments()`; crashed jobs stuck at `processing` forever; polling path never advances `completedSteps`.
11. **VCS recovery reconstructed from ≥6 signals** — transaction phase = staging-file presence +
    `WorkingSnapshot` hashes + `RefsManifest.generation` equality + before/target hash + journal seqs
    (`transaction/recovery.rs:184-253`, `manager.rs:188-201`); sentinel `""` overloaded for absent-hash and
    reference-only op (`types.rs:74-80`). Migration machine (`migration/recovery.rs`, `v1_to_v2.rs:403-460`)
    gates a **recursive delete of the repo root** on marker-file existence + dead `marker.active` bool +
    schema version + manifest loadability. `untracked_*` refs publications bypass intent/lock/evidence
    completely (`repository/mod.rs:285,399`, `milestones.rs:59-147`). `resolve_conflict` marks a transaction
    `Committed` with **zero refs publication** (`conflict.rs:203-249`) — the strongest terminal state
    with the weakest evidence.
12. **Keyframe dual-store sync via reference-identity provenance sentinel** — `use-keyframe-store.ts:121-131,
    160-181,269-286`; any engine write not re-marked (`dispatch` followed by `getState()` window, or a future
    referentially-equal reducer) makes the subscriber treat a legitimate external change as "ours" and
    silently drops a local edit (or vice versa). `_clipboard`/`_focus` survive project swaps.

### MEDIUM (themes)
- **"Which backend" has no enum** — preflight `preferred_backend: Option<&'static str>` (`None` means GPU!)
  → job.rs `None ⇒ GPU` comment → `RenderPipeline.gpu/backend/last_backend` (`pipeline.rs:321,523`)
  → executor `live_nonblocking` → `cpu_only_transition_in_frame` routing. Six carriers, no type.
- **Two publish conventions**: `.part-{job}.tmp` (`validate.rs`) vs `.{ext}.tmp` (`muxer`) vs `.stream.tmp`;
  `promote_output` **deletes the previous good MP4 before rename** (`runtime/src/validate.rs:227-248`);
  `audio_temp.wav` fixed name in shared dir (`muxer/src/lib.rs:214`).
- **Preview cache cancel rewrites terminal `Ready` → `Cancelled`** (`queue.rs:249-284`; `cancel_sequence`
  correctly guards — asymmetry inside one file). Export manager (F-35) same asymmetry incl. phantom
  `cancel_requested` entries after `clear_finished`.
- **Crash-recovery "five slots"** for "is the project dirty" (`state/core.rs:237-247`): hydrate path
  doesn't clear `recovery_first_dirty` → project-B snapshot tagged as A.
- **Autosave storage vs VCS `is_dirty`**: two clocks, both swallow errors, 5 s poll lag on the only
  save-confidence signal the user gets (`editor.tsx:169-219`, `navbar.tsx:77-96`, `native-vcs-client.ts:187-195`);
  `editor-storage.ts:34-40` swallows quota errors silently.
- **Paused-preview debt flags across modules** — `gestureDeferredRefresh`/`dragGestureActive` in
  `native-preview-revision.ts` + `matte-readiness.pending` + `native-preview-scrub` `queued/inFlight/requestEpoch/
  cancelSent`: "is a refresh owed?" answerable nowhere in one place (`native-preview-scrub.ts:196-235`).
- **Upload lifecycle strings ×3 vocabularies**: TS engine union `completed|uploading|failed`,
  engine-TS `MediaResult` `uploaded|failed` (`upload-service.ts`), Rust `UploadedFile.status: String` +
  `persist_status: Option<String>` (`model.rs:803-822`). Correctly rejected at the VCS adapter seam
  (`adapter/media.rs:185-192`) but stored/serialized untyped.
- **Crop flow image vs video paths diverge** — `loadImage` never sets engine `step: 1`
  (`use-crop-store.ts:54-85`) while `loadVideo` does (`:124-127`); engine `cropStep` replicated into local
  `useState` both ways.
- **History undo/redo tri-tracked**: TS past/future (cap 10) vs native Rust stack (120) vs navbar/hook copies;
  `resetHistory()` needed by every hydrate but unenforced.
- **Resolver UI stacking (z-[600] × 5 always-mounted dialogs)** — combine/save/branch/milestone modal
  class (#2); delimiter: `export-progress-modal` completion by `progress===100` (#4); modal close ≠ cancel
  for export (X button hides modal, export keeps running).
- **Diagnostic machines that report healthy-by-default or failed-always**: `DiagReached` 11 bools with
  `gpu_enter/gpu_exit` never assigned → every report prints FAILED (`runtime/src/job.rs:130-143,168-202`);
  `DIAGONOSTIC_PER_JOB` never resets; first-job-wins `OnceCell` channels.
- **Audio graph**: `bypassAll` local bool vs per-effect `__muted` (`applied-effects-section.tsx:30,116-138`) —
  "Bypass All" shows ON for clips whose effects are not written, OFF while audio stays muted; and
  `StaticWaveformGraph` stores "done" as `"idle"` (`audio-effect-graph.tsx:838`).
- **Preflight/forensic stringly statuses**: `PairResult{passed,skipped}` two-bool tri-state; `StageStatus::Skipped`
  never constructed; `TraceStatus` enum `Ord` doubles as display + severity (`forensic/`).
- **Selector latch pairs**: `useCanUndo` subscribes twice + hook-local state copies; `interval` polls of
  VCS-owned files as an unsaved-work guard (R2-class).
- **Media-search run machine**: 9-state union, `failProvider` poisons whole run to FAILED; dead states
  `PREPARING/IMPORTING/IDLE`; mirrored `latestResults` twin.
- **`agent-tasks` redo stack wiped by any dispatch** (`agent-tasks.ts:100-103`) — undo jumps further back
  than the user expects after an agent task.
- **Piste sentinels**: sliders/panels — `isDragging`+`isDraggingRef` triplicates in ~8 color panels;
  `pointercancel` unhandled in `use-pointer-drag.tsx` (shared primitive!) and part_04 color panel.

### LOW / design hygiene (selected)
- VCS: hand-computed journal seqs (`next_seq_for` vs `view.last_seq+1` inconsistency), dead serialized
  fields (`WorkingSnapshot.dirty`/`journal_seq` always false/1), `PublicationStage` "Prepared" journaled
  before write exported as state to the shell, `HeadRef` two-`Option` tuple instead of sum type,
  `SafetyRef` legacy `reason`-prefix authorization bit, untracked reflog append outside the funnel,
  `.swpbackup` never swept at open, `abandon_<id>` phantom transactions, `resolve_conflict` accepts any
  validated `Project` bytes regardless of `intent.target_project_hash`.
- Fan out in dialogs: persistent inputs across opens (save-version name/desc, branch name), modal close
  ≠ reset, `clip-context-menu` `activeSubmenu` object vs `dragIndex/dragOverIndex` collisions,
  marker editing on `editingMarker` snapshot never re-syncs.
- `use-keyframe-selection`: `_selectedProperty` survives deselect-all; `_focus` never consumed.
- Upload rows: `"failed"` is dead (UI drops failures silently; track-routing if-chain defaults to video).
- `normalized_snapshot` silently coerces `fps ≤ 0` → 30 (`snapshot/src/normalize.rs` — dead code, but the
  shape invites misuse); `preview_waker`/`preview_generation`/`preview_cancel` are three coupled counters.
- `NativePreviewStreamState`/`MattePreviewState`/`RecordingPhase` are typed and fine; RT paths on
  `SyncExternalStore` show the good pattern (`pointer-media-drag.ts` singleton session works but uses
  `activeTargetId` as a shadow of phase).

## Explicit & enforced (counter-examples — copy these)
`TransactionStatus` (journal-folded view) · `PublicationStage` · `RecordingPhase` with
`recordingActions` table and wire-validation refusing unknown phases · `AgentRun` `TRANSITIONS` ·
`BrowserReadiness` (total, tested) · `AcquisitionState` · `PersistStatus`/`DecodeStrategy` unions in
`media/types.ts` · recordly recording UI. **All share: one enum + total transition table + boundary validation.**

## Remediation order (suggested)
1. One `TransportState` owner on the engine; editor/native/desktop subscribe via events; delete mirrors (#1, desktop #1, F-25, TS-logic #2).
2. Discriminated-union phases: `ExportJob`, `CombinePhase`, `AgentBusy`, `PreviewSurfaceState` — replace
   tuple-of-booleans; engine reducer must reject invalid phase-typed commands, not merge blindly.
3. Keyframe sync: single writer path + store-internal revision counter; delete provenance sentinel (#12).
4. Mute semantics: one `is_enabled()` everywhere; delete `__muted` magic key & `params.muted` (E-1).
5. VCS: persist `Phase` at each durable boundary; kill `untracked_*`; funnel `resolve_conflict`;
   migration `MigrationPhase` enum (F-01/02/03/11).
6. File-existence → journaled staging ledger; sweep `.swpbackup` at open.
7. Convert the HIGH boundaries with regression tests first (crash/completion/cancel paths), per
   gravitas-highstakes rules — these are data-loss surfaces.
8. Delete or gate dead states (`WarmingUp` forever, `StageStatus::Skipped`, `PREPARING`, `.kind?` optional
   discriminant, `(string & {})` escape hatches) — they teach the compiler to lie.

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
