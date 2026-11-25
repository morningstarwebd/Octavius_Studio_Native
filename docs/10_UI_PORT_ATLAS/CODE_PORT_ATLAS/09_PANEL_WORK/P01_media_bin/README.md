# P01 — Media / Project bin (work index)

Categorised record for this panel. See `docs/10_UI_PORT_ATLAS/CODE_PORT_ATLAS/06_PARITY_LEDGER.md` for the
five-stage table and `03_FOLDER_CATEGORIES.md` for the folder convention.

## 1. Read (source actually opened)

- `apps/editor-ui/src/features/editor/panels/project-panel.tsx` — tabs, toolbar, list/grid, folders, Create New, add-to-timeline, context menus, drag payload.
- `apps/editor-ui/src/store/upload-store.ts` — `addFileToTimeline`, `addVideoWithAudioExtraction`, upload/folder actions.
- `apps/editor-ui/src/lib/format/bytes.ts` — binary file-size formatting.
- `rust/engine/crates/octavius-core/src/model.rs` — `UploadedFile`, `UploadType`, `ProjectFolder`.
- `rust/engine/crates/octavius-core/src/reducer/reduce.rs` — `ADD_UPLOAD` prepends; folder commands.
- `rust/engine/crates/octavius-app/src/timeline_ops/drop.rs` — canonical `commit_external_drop`.
- all 43 GPUI source files (reader agent report in `../02_CODE_CENSUS.md`).

## 2. Dataset (before implementation)

- React: `S201_media_bin_dataset.png` + `.json` (1600×900 DPR 1).
- GPUI baseline: `G200_p01_media_base_1600x900.png` — proved the bin showed only the empty state.
- Check card: `../04_CHECK_CARDS/P01_media_bin_check.json`.

## 3. Implemented (production call path)

| Concern | File | Path to engine |
|---|---|---|
| typed DTO / filter / metadata | `apps/native-gpui/src/ui/media_bin_model.rs` | pure functions |
| row / grid renderer | `apps/native-gpui/src/ui/media_bin.rs` | callbacks → `InteractivePanel` |
| panel state + actions | `apps/native-gpui/src/ui/panels.rs` | `EngineBridge` |
| bound search + view toggle | `apps/native-gpui/src/ui/media_panel.rs` | local UI state |
| engine drop wrapper | `apps/native-gpui/src/bridge.rs` | `commit_external_drop(&mut Store, &DropIntent)` |
| capture fixture | `apps/native-gpui/src/shell.rs` | `AddUpload` ×3 (reverse order because reducer prepends) |

## 4. Verified

- `verify/P01_media_bin_test.txt` — RED (`1 failed`) on broken metadata separator, GREEN (`5 passed`) after restore.
- Full suite: `78 passed; 0 failed`; `cargo build` finished dev profile.

## 5. Compared

- `UI_PARITY_ATLAS/measurements/p01_media_bin_final_compare.json` — MAE 9.917, 96.11% **indicative** parity, dominant-colour delta 0.07.
- GPUI client 1539×844 vs React 1600×900; crop parity is triage, not ≤1 px proof.

## 6. Deferred / limitations

- Row context menu and pointer drag bin→timeline (P02/P10).
- Folder expand/rename UI and Colour Matte picker modal.
- Native file picker/probe/import (native-only by user scope).
- Search is a focused div with key handling, not a true text element (no caret/IME).
- Folder creation uses a numbered name instead of `prompt("Folder name:")`.
- Engine decline is surfaced in-panel; negative path still needs a forced-decline test.
