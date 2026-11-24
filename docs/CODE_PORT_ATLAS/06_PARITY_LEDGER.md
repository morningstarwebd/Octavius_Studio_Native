# Code-port parity ledger — five-stage evidence rows

Eight states: `Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested ·
Independently audited · Deferred · Not implemented`. Implementation class is reported separately.

## P01 — Media / Project bin

| Field | Value |
|---|---|
| Classification | **Near** (chrome exact; behaviour adopted; native-only edges Deferred) |
| CHECK | `04_CHECK_CARDS/P01_media_bin_check.json` — class "Placeholder — data binding and actions missing", all 12 fields filled from `project-panel.tsx` + `S201_media_bin_dataset.json` |
| DATASET (before implementation) | React `UI_PARITY_ATLAS/captures/react/S201_media_bin_dataset.png` + `measurements/S201_media_bin_dataset.json`; GPUI baseline `captures/gpui/G200_p01_media_base_1600x900.png` proved the empty-state gap |
| IMPLEMENT | `apps/native-gpui/src/ui/media_bin_model.rs` (typed DTO, group partition, metadata formatting), `ui/media_bin.rs` (rows/grid renderer), `ui/panels.rs` (state + actions), `ui/media_panel.rs` (bound toolbar), `bridge.rs` (`drop_media`), `shell.rs` (`media_assets` verify state) |
| VERIFY | `verify/P01_media_bin_test.txt` — RED on `parts.join(" · ") → " - "` (1 failed), GREEN after restore (`5 passed; 0 failed`). Full suite: `78 passed; 0 failed`. `cargo build` finished dev profile. |
| SUPERIMPOSE | `captures/gpui/G203_p01_media_final_1600x900.png` vs React S201; `measurements/p01_media_bin_final_compare.json`: MAE 9.917, **96.11% indicative**, dominant-colour delta 0.07. GPUI client 1539×844 vs React 1600×900 — offset recorded; crop parity is triage, not ≤1 px proof. |
| REGISTER | this row |

### Adopted behaviour (production call paths)

- Uploads/folders are read from the engine `Store` snapshot — no parallel data owner.
- `formatAssetMeta` reproduces `M:SS · W×H · fps` with binary file-size fallback; strings pinned by tests.
- Group order Videos / Images / Audio / Adjustment Layers / Color Mattes, uppercase with counts; folders first (folder model present, folder rows Deferred).
- Search field: click focuses, character keys/backspace/Escape edit `media_search`; filter is case-insensitive substring; `No assets match "{search}"` exact.
- List/grid toggle writes local view state; grid cards render with `+ Add`.
- Row click selects; double-click and hover `+` call `EngineBridge::drop_media` → `commit_external_drop` (the same engine operation as `octavius_drop_media`): one batch, lane creation, selection, playhead.
- Create New dispatches real `AddFolder` / `AddUpload` commands with React's names/defaults (5 s, 1920×1080, `#3b82f6`).
- A declined engine drop is surfaced in-panel with the engine's own error string (no silent failure).

### Eight-state report

| State | Status | Evidence |
|---|---|---|
| Implemented | yes | production handlers above |
| Unit-tested | yes | 5 model tests, mutation-checked |
| Contract-tested | yes | `DropIntent` built from typed `AssetRowDto`; `commit_external_drop` engine contract exercised by GPUI handler |
| Integration-tested | partial | GPUI → engine Store → capture shows 3 rows; no automated click harness for double-click yet |
| E2E-tested | no | no full user-flow driver in GPUI |
| Independently audited | no | see `README_AUDIT.md` (checklist completed, audit pending second session) |
| Deferred | yes | row context menu (P10), pointer drag bin→timeline (P02), folder expand/rename UI, native file picker/import, colour-matte picker modal |
| Not implemented | — | — |

### Known limitations (honest)

- GPUI 0.2.2 has no text-input element: search uses a focused div with key handling — no caret, IME, or selection; recorded as an approximation.
- Folder creation uses a deterministic numbered name because `prompt("Folder name:")` has no GPUI equivalent.
- Grid thumbnails are glyph placeholders (real thumbnails are native-only, Deferred).
- Crop comparison uses manually matched logical surfaces because of the client-size offset; it does not prove ≤1 px geometry.
