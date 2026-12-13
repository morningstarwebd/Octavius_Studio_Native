# Post-Phase-1 handoff validation

Validation date: 2026-12-12 IST. Scope: read-only repository and evidence audit. **No implementation or runtime reproduction was performed.**

## Repository state and handoff files

- Repository: `D:\Octavius_Studio_Native`
- Branch: `chore/batch-457-commits`
- HEAD: `c09a46015e17e8a53a7efb339ca8c28a63762b44` (`add: verify/integrated-substage-live.mjs`, 2026-12-12 02:52:06 +0530)
- Phase 1 investigation revision: same commit. `git rev-list --count c09a460..HEAD` returned **0**. There are no later commits and no tracked or staged diffs. Current source does not differ from the Phase 1 revision.
- Working tree is **not clean**: 18 untracked top-level paths. Four Phase 1 overview reports and `rca/` are among them. Other pre-existing untracked paths are `apps/desktop/src-tauri/gstreamer-runtime/bin/`, `lib/`, `libexec/`, `dist/`, `kalakar-preset-research/`, `specs/capish-replica/`, and `verify/integrated-d10/`, `integrated-d24/`, `integrated-dialog/`, `integrated-persist/`, `integrated-qual/`, `integrated-source/`, `integrated-stress/`. No untracked path was deleted, moved or modified by this validation.
- Read complete contents of `ROOT_CAUSE_INVESTIGATION_INDEX.md`, `REPRODUCTION_RESULTS.md`, `ARCHITECTURE_AND_DEPENDENCY_MAP.md`, `PROPOSED_REPAIR_SEQUENCE.md`, and all ten `rca/*.md`.
- **`CURRENT_PROJECT_STATE.md` was not found** in the repository or supplied attachments. Its contents were not reconstructed. The four overview reports and ten RCAs are present but untracked, so they are not Git-frozen yet.

## Preserved baseline

The original UAT project and cache were read/hashed only. No app was launched, export run, bake requested, build installed, or project/cache file changed.

| Artifact | SHA-256 observed now |
|---|---|
| Installed `C:\Program Files (x86)\OctaviusStudio\OctaviusStudio.exe` | `65D606EAB0E8607916A2316F28FE0CE9BE2C73F147A2F9B76D3E277196DB9876` |
| `Documents\Octavius_Independent_UAT_001\Projects\UAT001_Baseline.octavius` | `8814C4F039061EC6ED968C706035AE49AFB2DCBC35615AA6A0264B738FDD0CA5` |
| `%LOCALAPPDATA%\OctaviusStudio\cache\preview-render\v1\index.json` | `5551C9F6C2A7F5459CEABBEBFC957A292CB96977E1F53B285F03331D829DFBC0` |

The executable hash identifies the installed artifact for future comparison; it **does not** establish its source commit. The pre-install candidate `010c4505...` remains a timestamp inference.

## Confirmed cause A: Color Matte

Current source still has the Phase 1 mechanism:

1. `project-panel.tsx:902-929` `handleCreateColorMatte` creates an `UploadedFile` with `color`. `buildDragPayload` at :309-378 serializes `color: file.color` at :362 and also puts it in `details.color` at :371.
2. `timeline.tsx:77` `getDragPayload` and :490 `handleDrop` pass the payload into `timeline-media-drop.ts:50` `prepareMediaDrop`.
3. `prepareMediaDrop` builds `mockUpload` at :182-199 and omits both `dragData.color` and `dragData.details.color`.
4. `timeline.tsx:504` passes the resulting upload to `placeMediaDrop`; `upload-store.ts:1100` routes to `addFileToTimeline` at :368. Its clip constructor at :640-657 writes `details.color: upload.color` for a `colormatte`. Here that value is undefined.
5. `upload-store.ts:696-706` dispatches the clip to local and native command paths. Session autosave serializes the project in `layout/editor-storage.ts:84-119`; native Save As uses `native-persistence-client.ts:151-178` and Tauri `commands/project.rs:124-185`. The preserved UAT JSON's matte clip lacks `details.color`.
6. Native export `ProjectState::from_snapshot` in `rust/export/crates/snapshot/src/project_state.rs:211,266-270` reads `details.color` through `parse_hex_color`. `rust/export/crates/render-graph/src/builder.rs:879-883` falls back to opaque black when `colormatte_color` is absent, then constructs `SolidColor`.

This source path explains the historical black matte frame and is unchanged at HEAD. It is **source-level confirmation**, not a new installed-binary runtime test. The standalone Adjustment Layer remains a separate contract question.

## Confirmed cause B: project name

Current source still has the Phase 1 mechanism:

1. `menu-adoption/dialogs.tsx:51,84` defines `NewProjectDialog` and `ProjectSettingsDialog`. `adoption-dialogs.tsx:38,60,74` calls `onProjectNameChange` after confirming either dialog.
2. `useMenuAdoptions.tsx:380-389` passes the callback through; `navbar.tsx:405-406` supplies its `setProjectName` prop.
3. `editor.tsx:356` supplies `projectName: "Untitled video"` and `setProjectName: () => {}` to every rendered Navbar path. Thus the dialog name stops at the callback. `navbar.tsx:68` also initializes a local title from the hardcoded prop; the displayed name is not a canonical project selector.
4. A working action exists: `engine/commands/part_02.ts:193` `setProjectName`; `engine/engine-core/reducer.ts:1684-1688` handles `SET_PROJECT_NAME`. Native commands map `SET_PROJECT_NAME` in `octavius-core/src/commands.rs:316-317` and update `project.name` in `reducer/reduce.rs:536-541`. The dialog route never dispatches that command.
5. The project factory sets `name: "Untitled Project"` at `factories.ts:39`. `editor-storage.ts:84-119` saves the project via `JSON.stringify` to `acs_project_v1`; `loadProjectFromStorage` at :182 restores it. Native Save As serializes the native project through `commands/project.rs`. The preserved UAT project has `name: "Untitled Project"`.

Ownership clarification: `editor-storage.ts:8-11` explicitly calls localStorage the cross-launch session authority and the native store the in-process mutation authority. Native Save As/reopen is another persistence route. Both must be verified after repair; Phase 1's architecture map compressed this distinction.

## Change and evidence limits

No tracked source has changed since Phase 1, so no RCA is invalidated by an intervening commit. Current source includes export changes made before Phase 1 but after the installed executable's recorded mtime; the installed build's exact revision remains unknown. The UAT crashes and exported frames are historical evidence, not reproduced in this validation.

See [current findings register](CURRENT_FINDINGS_REGISTER.md) for every status and [repair readiness matrix](REPAIR_READINESS_MATRIX.md) for verification gates. The next authorized work could implement the two confirmed source corrections, starting with project name, only after a separate Phase 2 instruction. This audit does not authorize implementation.
