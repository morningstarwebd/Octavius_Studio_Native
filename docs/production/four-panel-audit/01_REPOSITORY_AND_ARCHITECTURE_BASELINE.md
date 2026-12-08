# 01 — Repository and Architecture Baseline

Audit date: 2026-12-08. Repository: `D:/Octavius_Studio_Native`.

## 1. Repository state at audit start (verified, not assumed)

| Item | Value |
|---|---|
| Branch | `gstreamer` |
| HEAD | `c91a09312` |
| Dirty/untracked entries | 17 (12 modified/untracked seen in `git status --porcelain` head + concurrent test files) |
| Stashes | 2 (`stash@{0}` node-editor wip, `stash@{1}` no-branch wip, both 2026-11-29) |
| Worktrees | primary `D:/Octavius_Studio_Native` @ `c91a09312 [gstreamer]`; `p0-4-recovery-spec` @ `9e1a65e98 [work/native-vcs-bridge]` |

Rules applied for the whole audit: no commit, push, reset, clean, checkout, stash or branch
switch; no production source modification; concurrent work preserved.

## 2. Panel → implementation map

The editor shell is `apps/editor-ui/src/features/editor/editor.tsx`. Panel mounting:

- `layout/sidebar-panels.tsx`: `<SourceControlPanel />` (line 34), `<ProjectPanel />` (line 44)
- `layout/editor-areas.tsx`: `<Timeline />` (line 109)
- Preview: `player/` (native preview driver, transport, surface) + `scene/preview-transport.tsx`

| Panel | Entry point | State owner(s) |
|---|---|---|
| Project Media | `panels/project-panel.tsx` (~52 KB) | `store/upload-store.ts`, native asset store via `bridge/native-media-client.ts` |
| Source Monitor | `panels/source-control-panel.tsx` + `source-monitor-*` | `source-monitor-model.ts` / controller; engine store for insertion |
| Timeline | `timeline/timeline.tsx` (~38 KB) + `timeline/` | `engine/engine-core/reducer.ts` (~83 KB) + `commands.ts`; Rust store is authority in shell |
| Preview | `player/*`, `scene/preview-transport.tsx` | native preview driver/revision/scrub modules; Rust decoder windows |

## 3. State ownership model (as implemented)

Two stores coexist in the native shell:

1. **Rust store** (`octavius-app` `Store`): canonical in the shell. Commands dispatched over IPC.
2. **TS engine store** (`engine/engine-core`): mirror + optimistic leg. On native-authority
   gestures (undo/redo/paste/open) it is replaced by Rust truth via
   `bridge/native-authority-hydrate.ts` (`LOAD_PROJECT` + `skipHistory`, history reset,
   keyframe re-hydration, clock sync, audio staleness, history refresh, matte staging).
   A declined Rust command is reconciled by re-reading authoritative project truth
   (`reconcileNativeDecline`) because a decline publishes no `project-changed` event.

Known dual-store hazard (documented in PRA-09 investigation, not fixed by this audit):
rapid dispatch sequences can be momentarily applied in the native store and then
overwritten by the TS store sync (the "dual-store revert race" observed while
building the 34-clip fixture).

## 4. Persistence paths

| Path | Mechanism | Evidence |
|---|---|---|
| Session autosave | `localStorage["acs_project_v1"]`, 800 ms debounce, 5 s max wait, idle-callback write, pagehide/visibility flush, failed saves kept pending | `layout/editor-storage.ts`; `editor.tsx` lines 202–273 |
| Recovery copy | `localStorage["acs_project_v1_recovery"]` written only when stored project is unreadable; never overwritten | `editor-storage.ts` lines 84–99 |
| Native project file | `octavius_project_save/load/hydrate` with dialog capability tokens; atomic durable write (temp file → fsync → rename → dir fsync) | `bridge/native-persistence-client.ts`; `rust/engine/crates/octavius-app/src/persistence_ops.rs`; `rust/engine/crates/octavius-format/src/atomic.rs` |
| Crash recovery snapshots | VCS recovery session snapshots, revision-gated, debounce + max wait, triggered every 5 s from navbar when dirty; startup scan dialog offers Recover/Discard | `navbar.tsx` lines 93–107; `history/recovery-dialog.tsx`; `apps/desktop/src-tauri/src/commands/vcs.rs` lines 520–619 |
| Version saves | Ctrl+S → `nativeVcsClient.saveVersion` (VCS commit of project state) | `navbar.tsx` lines 112–141 |

`Project` (Rust model, `octavius-core/src/model.rs:1067`) persists: id/name/version,
rootSequenceId, sequences, tracks, clips, effects, transitions, captions, keyframes,
markers, ui, uploads, folders, mediaAssets, fonts, keyframesByClip, background,
viewTimeline, timelineMarkers, globalGrading, masterVolume. Playhead lives in
`ui.playheadTime` but `SET_PLAYHEAD` is excluded from autosave (`editor.tsx:246`).

## 5. Test infrastructure

- **Editor UI (TS)**: `apps/editor-ui/tests/*.test.ts` — 352 test files, run with
  `node --import tsx --test tests/*.test.ts` (`npm test` in `apps/editor-ui`).
- **Rust workspace**: `rust/export` (decoder/export crates, GStreamer-based) and
  `rust/engine` (octavius-vcs / octavius-core / octavius-format / octavius-app / media).
- **Decoder integration**: `rust/export/crates/decoder/tests/gstreamer_provider_test.rs`
  (opt-in via `OCTAVIUS_GSTREAMER_TEST=1`, needs GStreamer `bin` on PATH).
- **Existing runtime harnesses**: `verify/gst-preview-live.mjs`, `verify/gst-clean-run.mjs`
  (CDP against the Tauri shell via WebView2 remote debugging).

## 6. Environment facts (recorded, not invented)

- Platform: Windows (`win32`), PowerShell shell.
- GStreamer SDK: `C:\Users\jishu\AppData\Local\Programs\gstreamer\1.0\msvc_x86_64\bin`.
- Known hardware-decoder teardown crash in the GStreamer D3D path (documented pre-existing
  at HEAD; see `docs/30_PREVIEW_PERFORMANCE/preview-performance/` §6.2 and PRA-09 record).
  Software decode is used for decoder tests; production decoder selection is not changed.
- Machine memory pressure was high during the PRA-09 work; absolute FPS values are
  environment-dependent and are reported as measurements, not targets.

## 7. Accepted prior evidence (not reopened)

- PRA-09 Gate 1 accepted/frozen.
- Snapshot reuse, source-range retention, EOS reader revival.
- Decoder-window consumer reassignment: targeted performance comparison passed
  (counterbalanced A/B, 0 vs 3–4 rebuilds, ~15% FPS improvement); gate-level status
  remains PARTIALLY ACCEPTED because the baseline/fixture were reconstructed and the
  D3D teardown qualification is unresolved.
- Record: `docs/production/playback/PRA09_34CLIP_PREVIEW_SCALABILITY_INVESTIGATION.md`
  §F item 3 acceptance record (2026-12-08).

## 8. Audit method

- Static code tracing by five workstreams (four panels + persistence/integration),
  each required to cite file:line evidence.
- Execution of existing suites; no new production tests were fabricated.
- Findings classified: CONFIRMED / STRONGLY SUPPORTED / SUSPECTED / NOT REPRODUCED /
  ENVIRONMENTAL / INVALID TEST ASSUMPTION / KNOWN LIMITATION.
- Independent reviewer pass over the compiled findings (document 11).
- No production source changes were made in this audit.

## 9. Evidence locations

- `docs/production/four-panel-audit/evidence/` (this package)
- `%TEMP%\opencode\fourpanel_editorui_suite.log` (full editor-ui suite output)
- `%TEMP%\opencode\pra09fixture\` (preserved PRA-09 A/B evidence)
