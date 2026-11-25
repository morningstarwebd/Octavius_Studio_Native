# Code census — all source files, read status

The user explicitly required reading the actual code files (TS/TSX/JS/Rust), not only docs.
This file is the coverage ledger. Counts measured 2026-11-24 with recursive file enumeration.

| Scope | TS/TSX | Rust | JS/MJS/CJS | Python | Reader | Status |
|---|---:|---:|---:|---:|---|---|
| `apps/editor-ui/src/**` | 1132 | 0 | 0 | 0 | 4 parallel agents (engine+bridge, panels+layout, timeline+scene+player, remaining) | reading |
| `apps/native-gpui/src/**` | 0 | 43 | 0 | 0 | dedicated agent (all 43 files) | reading |
| `apps/desktop/src-tauri/src/**` | 0 | 241 | 0 | 0 | dedicated agent | reading |
| `rust/engine/crates/octavius-core/**` + `octavius-app/**` | 0 | included in 473 below | 0 | 0 | dedicated agent | reading |
| `rust/engine/crates/**` (all) | 0 | 473 | 0 | 1 | dedicated agent (remaining crates) | reading |
| `filmcraft-main/**` | 0 | 749 | 2 | 8 | dedicated agent (census + grouped read) | reading |
| `connector/**` | 40 | 0 | 17 | 0 | React-remaining agent + Rust-remaining agent | reading |
| `power-word-detection/**` | 19 | 0 | 2 | 36 | Rust-remaining agent (boundary only; out of scope) | reading |
| `tools/**`, `scripts/**`, `verify/**` | 1 | 0 | 7 | 8 | Rust-remaining agent | reading |
| `docs/**` documentation | — | — | — | — | documentation agent | reading |

Excluded from behavioural conclusions (still counted above): `node_modules`, `.next`,
binary captures, VCS internals, power-word detection, connectors.

## Evidence extracts

### Read status (2026-11-24, all reader agents reported)

| Scope | Status | Coverage note |
|---|---|---|
| `apps/editor-ui/src/**` | done | 4 agents: engine/bridge/store/hooks/lib/app; panels/layout/toolbars/curves; timeline/scene/player/drag; all remaining source + connector. Exports, state, commands, exact strings and constants extracted. |
| `apps/native-gpui/src/**` | done | all 43 `.rs` files read in full, per-file report with dispatch sites and stub inventory. |
| `apps/desktop/src-tauri/src/**` | done | 241 `.rs` files inventoried by command/IPC subsystem. |
| `rust/engine/crates/octavius-core/**` + `octavius-app/**` | done | model, reducer, commands, fixtures, timeline math, dispatch, snapshots. |
| remaining Rust crates + filmcraft + tools | done | census + grouped read; out-of-scope subsystems noted at boundaries. |
| `docs/**` | done | 322 Markdown files censused; all bearing on this work read or targeted-grepped. |

### Extracts governing P01 (exact source facts, not assumptions)

- `features/editor/panels/project-panel.tsx:717-1080`: `uploads` from `useUploadStoreWithActions`; case-insensitive `fileName` filter; groups Videos/Images/Audio/Adjustment Layers/Color Mattes; folders first; list and 2-column grid; double-click → `handleAddToTimeline`; hover `+`; per-row context menu.
- `features/editor/panels/project-panel.tsx:63-73`: `formatAssetMeta` = floor(seconds) `M:SS`, `W×H`, rounded fps, join `" · "`, fallback `formatBytesBinary(fileSize)`.
- `src/lib/format/bytes.ts:23-27`: `512B`, `1000.0KB` for 1,024,000 bytes, `2.0MB`.
- `engine/reducer/reduce.rs`: `ADD_UPLOAD` prepends (`project.uploads.insert(0, upload)`); `ADD_FOLDER` appends; `RenameFolder`/`MoveFileToFolder` return true even when target missing (quirk).
- `octavius-app/src/timeline_ops/drop.rs:95-127,395`: canonical add-to-timeline is `commit_external_drop(&mut Store, &DropIntent)`; builds one batch, creates missing lane, selects clip, sets playhead.
- `features/editor/store/upload-store.ts:290-697`: TS `addFileToTimeline` builds the Clip with `display`/`trim`, identity transform, `details.src`, `volume:100`, then one `[addTrack?, addClip]` batch.

Agent reports will be appended below by subsystem with exact file paths and quoted constants.
No behaviour claim will be recorded unless its source file appears in this census with read status
`done`.

## Reading protocol

- One agent per scope; every file in the assigned scope is opened.
- Report format: file path → exported symbols → state/logic → commands/IPC → exact strings/constants.
- Conflicts are recorded in `07_DECISIONS.md`; the built export and green tests win.
