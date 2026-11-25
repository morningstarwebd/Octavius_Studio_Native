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
| Independently audited | yes - PASS with documented limitations (`09_PANEL_WORK/P01_media_bin/INDEPENDENT_AUDIT.md`) |
| Deferred | yes | row context menu (P10), pointer drag bin→timeline (P02), folder expand/rename UI, native file picker/import, colour-matte picker modal |
| Not implemented | — | — |

### Known limitations (honest)

- GPUI 0.2.2 has no text-input element: search uses a focused div with key handling — no caret, IME, or selection; recorded as an approximation.
- Folder creation uses a deterministic numbered name because `prompt("Folder name:")` has no GPUI equivalent.
- Grid thumbnails are glyph placeholders (real thumbnails are native-only, Deferred).
- Crop comparison uses manually matched logical surfaces because of the client-size offset; it does not prove ≤1 px geometry.

## P02 — Timeline core (selection-driven edit commands)

| Field | Value |
|---|---|
| Classification | **Near → Correct** for the three quick-bar commands (chrome unchanged) |
| CHECK | `04_CHECK_CARDS/P02_timeline_core_check.json` — class "Wrong model — commands dispatched with empty ids" |
| DATASET | React `UI_PARITY_ATLAS/captures/react/S202_timeline_core_dataset.png` + `measurements/S202_timeline_core_dataset.json`; captured before code changes |
| IMPLEMENT | `apps/native-gpui/src/ui/timeline_edit_model.rs` (typed command builder), `timeline_view.rs` (`bar_button_action`, real selection) |
| VERIFY | `verify/P02_timeline_test.txt` — RED (`1 failed`) on empty-id regression, GREEN (`4 passed`); full suite `82 passed; 0 failed`; build finished |
| SUPERIMPOSE | `measurements/p02_timeline_quickbar_compare.json`: MAE 12.017, 95.29% indicative, Δcolour 4.84 (logic-only change; pixels unchanged) |
| REGISTER | this row; detail in `09_PANEL_WORK/P02_timeline_core/README.md` |

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes — Delete/Split/Clone now carry real clip ids from the engine Store |
| Unit-tested | yes — 4 pure tests, mutation-checked |
| Contract-tested | yes — `EditorCommand` payload shape matches TS reducer expectations |
| Integration-tested | partial — handler → Store path exists; no automated click driver |
| E2E-tested | no |
| Independently audited | yes - PASS with documented limitations (`09_PANEL_WORK/P02_timeline_core/INDEPENDENT_AUDIT.md`) |
| Deferred | clip drag/trim/snap/ripple, context menus, keyboard shortcuts, waveforms |
| Not implemented | — |

### Honest limitation

A no-selection click is now an intentional guarded no-op (identical to React's `guardedSplitClip`
refusing an edge cut); it produces no user notice yet. React surfaces a notice for some of these
cases. That gap remains open.

## P03 — Effect Controls (real property dispatch)

| Field | Value |
|---|---|
| Classification | **Near** — appearance was already exact; the write path was absent and is now wired |
| CHECK | `04_CHECK_CARDS/P03_effect_controls_check.json` — class "Wrong model — rendered inspector, inert controls"; grounded in `effect-controls-inner.tsx` + 4 section files + `commands.rs`/`reduce.rs` |
| DATASET | React `UI_PARITY_ATLAS/captures/react/S001_base.png` + `measurements/S001_base.json` (panel `1283.2,56,316.8×844`); GPUI baseline `captures/gpui/G018_effect_controls_1600x900.png`; recorded before code |
| IMPLEMENT | new `ui/effect_controls_patch.rs` (305 lines, typed `PropertyPatch` + effect commands), new `ui/effect_controls_rows.rs` (161 lines, edit-capable row), thin adapter in `ui/panels.rs` (1314 → 1313 lines) |
| VERIFY | `verify/P03_effect_controls_test.txt` — scale `v/100 → v` RED (2 failed)/GREEN (7 passed) and audit-found Anchor X clobbering RED (2 failed)/GREEN (8 passed); Store contract covers revision, `scale_x`, opposite anchor axis and BYPASS round-trip; full suite `91 passed; 0 failed`; `Finished dev profile` |
| SUPERIMPOSE | `measurements/p03_effect_controls_compare.json`: MAE 11.107, 95.64% indicative, Δcolour 3.46 — logic-only change, no render geometry/colour/string altered |
| REGISTER | this row; detail in `09_PANEL_WORK/P03_effect_controls/README.md` and `INDEPENDENT_AUDIT.md` (initial verdict FAIL → all 7 findings remediated) |

### Adopted behaviour (production call paths)

- All 16 property rows dispatch typed `UPDATE_CLIP` payloads: details key **and** transform key where
  React writes both (Position X/Y, Scale, Rotation, Anchor X/Y, Opacity).
- Percent→fraction conversion is exact (`Scale 85 → scaleX/scaleY 0.85`, `Anchor 50 → 0.5`,
  `Opacity 100 → 1.0`); clamping and `NaN → 0` reproduce `dispatchEdit`'s `safeValue`.
- Volume clamps to 0–200; crop and adjustment rows write details only. Anchor X/Y each write only
  their own `TransformPatch` axis (the other stays `None`) — the reducer applies every `Some` field.
- BYPASS writes one `UPDATE_CLIP` with every effect's `params.__muted` toggled, preserving order,
  ids and other params. Per-effect mute uses `UPDATE_EFFECT` with `params.__muted` (React's actual
  path, not `TOGGLE_EFFECT`); remove uses `RemoveEffect`; empty ids are declined, never dispatched.
- Property edits, BYPASS and remove iterate every id in `ui.selection`; effect ids are re-read from
  the engine at event time — no stale capture.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes — property rows, BYPASS, per-effect enable/remove wired to the Store |
| Unit-tested | yes — 8 tests (7 pure + 1 Store-backed), two mutation checks with RED→GREEN recorded |
| Contract-tested | yes — typed payload compared to React wire names; `Store` revision, transform, anchor-axis preservation and BYPASS round-trip asserted |
| Integration-tested | partial — handler → EngineBridge → Store path exists; no automated click driver |
| E2E-tested | no |
| Independently audited | yes — fresh-session audit initially FAILED; 7 findings remediated and re-verified (`09_PANEL_WORK/P03_effect_controls/INDEPENDENT_AUDIT.md`) |
| Deferred | slider drag, mask drawing, Time Remapping speed, adjustment-effect sync, audio-device volume, stopwatch keyframes (P11), effect reorder/copy-paste (P10) |
| Not implemented | — |

### Honest limitation

GPUI 0.2.2 has no text-input element on a plain div and exposes no per-element bounds for a click
on the slider track. Keyboard stepping (arrows / Home / End) on the focused numeric field is the
implemented edit path — it is behaviourally equivalent to React's `<Input onChange>` but not a
pointer-parity match. No GPUI click-driver E2E exists yet.

## P04 — Text tab (atomic details patches)

| Field | Value |
|---|---|
| Classification | **Near** — appearance unchanged; write path added for font size, presets, format and effect toggles |
| CHECK | `04_CHECK_CARDS/P04_text_tab_check.json` — class "Wrong model — rendered inspector, inert controls"; grounded in `text-properties-panel.tsx` + 3 component files + `per-word-effects.ts` |
| DATASET | React `UI_PARITY_ATLAS/captures/react/S004_text_tab.png` + `measurements/S004_text_tab.json`; GPUI baseline `captures/gpui/G015_text_tab_1600x900.png`; recorded before code |
| IMPLEMENT | new `ui/text_patch.rs` (294), `ui/text_patch_tests.rs` (144), `ui/text_tab_editable.rs` (320), `ui/text_tab_editable_tests.rs` (30); `ui/text_tab.rs` threaded `on_edit`; `ui/panels.rs` line count 1314 (one callback wired) |
| VERIFY | `verify/P04_text_tab_test.txt` — three mutations RED→GREEN (Subtitle color, style-glyph mapping, effect-layer wipe); full suite `102 passed; 0 failed`; `Finished dev profile` |
| SUPERIMPOSE | `measurements/p04_text_tab_compare.json`: MAE 14.614, 94.27% indicative, Δcolour 1.35 — logic-only change |
| REGISTER | this row; detail in `09_PANEL_WORK/P04_text_tab/README.md` and `INDEPENDENT_AUDIT.md` (initial FAIL, 8 findings remediated) |

### Adopted behaviour (production call paths)

- `dispatchEdit` semantics: `UPDATE_CLIP { details: { [property]: safeValue } }` for every selected
  id, integers emitted as integer literals for byte-stable wire JSON.
- All 11 presets carry React's exact keys; effects presets use shallow `mergeEffects` so untouched
  groups survive. Format toggles write `fontWeight`/`fontStyle`, `textDecoration`, `textAlign` and
  `textTransform` with React's values; the 4th align glyph stays inert (React has 3).
- Font size ± clamps to 1..1000 and rounds; Text Shadow/Glow/Stroke toggles preserve existing layers
  and create React's exact default layer when a group has none. Fill/Gradient stay inert (Deferred).
- Commands are rebuilt from the engine snapshot at event time; the 4 style glyphs map B/I/U/S exactly.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes — font size, presets, format and 3 effect toggles wired to the Store |
| Unit-tested | yes — 11 tests, three mutation checks with RED→GREEN recorded |
| Contract-tested | yes — exact React preset keys, glyph mapping, layer preservation and wire types; Store revision asserted |
| Integration-tested | partial — handler → bridge → Store exists; no automated click driver |
| E2E-tested | no |
| Independently audited | yes — fresh-session audit initially FAILED; 8 findings remediated (`09_PANEL_WORK/P04_text_tab/INDEPENDENT_AUDIT.md`) |
| Deferred | textarea editing, font picker/favourites/loadFonts, Fill/Gradient pickers, background/transform sections, image effects |
| Not implemented | — |

## P05 — Subtitle tab (typed dispatch + galleries)

| Field | Value |
|---|---|
| Classification | **Near** — appearance unchanged; edit controls and galleries now write typed caption details |
| CHECK | `04_CHECK_CARDS/P05_subtitle_tab_check.json` — class "Wrong model — galleries and edit controls change local selection only" |
| DATASET | React `S005_subtitle_edit.png` + `S005_subtitle_edit.json`; GPUI baseline `G016_subtitle_tab_1600x900.png` |
| IMPLEMENT | new `ui/subtitle_patch.rs` (260), `ui/subtitle_editable.rs` (226); `ui/subtitle_tab.rs` (309), `ui/panels.rs` (1309) wired |
| VERIFY | `verify/P05_subtitle_tab_test.txt` — animation reverse + preset colour mutations RED→GREEN; full suite `109 passed; 0 failed`; `Finished dev profile` |
| SUPERIMPOSE | `measurements/p05_subtitle_edit_compare.json`: MAE 11.281, 95.58% indicative — logic-only change |
| REGISTER | this row; `09_PANEL_WORK/P05_subtitle_tab/{README,INDEPENDENT_AUDIT}.md` |

### Adopted behaviour

- All 12 animations carry React's exact duration/stagger/loop/reverse; None clears animations.
- Mode writes `wordBehavior` with lowercase `layoutMode`/`mode` (preserving other behaviour keys).
- Preset apply writes `appliedTemplateId` and React's `colors.text` (not the card accent).
- Case cycles through React's four options; format B/I/U/S and align map distinctly; effect toggles
  preserve layers. Commands are broadcast to every selected caption id from event-time state.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes |
| Unit-tested | yes — 12 tests, two mutation checks |
| Contract-tested | yes — exact animation metadata/payload and React colour table asserted |
| Integration-tested | partial — handler → bridge → Store exists; no click driver |
| E2E-tested | no |
| Independently audited | yes — initial FAIL, 8 findings remediated |
| Deferred | full template expansion, per-word selection UI, textarea, font loading, Fill/Gradient |
| Not implemented | — |

## P06 — Transitions panel + timeline chips

| Field | Value |
|---|---|
| Classification | **Near** — browser appearance unchanged; real apply/resize/remove command paths added |
| CHECK | `04_CHECK_CARDS/P06_transitions_check.json` — class "Wrong model — empty outgoingClipId declines every apply" |
| DATASET | `verify/superimpose/{react,gpui}_transitions_panel.png`; `measurements/R18_transitions_compare.json` + `transitions_list_compare.json` (recorded before code) |
| IMPLEMENT | new `ui/transition_patch.rs` (315), `ui/transition_types.rs` (47), `ui/transition_catalog.rs` (141), `ui/transition_apply.rs` (133), `ui/timeline_transitions.rs` (151); `ui/panels.rs` 1295, `timeline_view.rs` 764 |
| VERIFY | `verify/P06_transitions_test.txt` — seven mutations RED, one vacuous GREEN rebuilt; full suite `124 passed; 0 failed`; `Finished dev profile` |
| SUPERIMPOSE | `measurements/p06_transitions_compare.json`: MAE 8.084, 96.83% indicative, Δcolour 3.03 |
| REGISTER | this row; `09_PANEL_WORK/P06_transitions/{README,INDEPENDENT_AUDIT}.md` |

### Adopted behaviour

- Visual target resolution, same-track neighbour, placement, duplicate/overlap/no-handle guards and
  exact React toast strings; duration stays unclamped until the authoritative reducer.
- Caller-owned id is minted from the immutable (out, in, kind, placement) tuple and adopted by the
  Store; the stored transition is verified before selection and the success notice.
- Donor ids map to React `hostKind` for all 111 available rows; typed default params are sent.
- Applied chips use React's geometry; click selects the transition; ±100 ms stepping stands in for
  pointer drag; Delete removes every selected transition and deletes selected clips in one click.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes — apply, verify, select, resize, remove all reach the Store |
| Unit-tested | yes — 14 tests, seven mutation checks (one vacuous guard rebuilt) |
| Contract-tested | yes — wire shape, toast strings, donor→hostKind table, default params, chip geometry |
| Integration-tested | partial — panel/timeline → bridge → Store exists; no automated click driver |
| E2E-tested | no |
| Independently audited | yes — initial FAIL, 8 findings remediated |
| Deferred | chip pointer-drag batching, pending-kernel status model, GPUI click-driver E2E |
| Not implemented | — |

## P07 — Source monitor + insert-to-timeline

| Field | Value |
|---|---|
| Classification | **Near** — empty-state appearance byte-identical; real timecodes and insert command path added |
| CHECK | `04_CHECK_CARDS/P07_source_monitor_check.json` — class "Wrong model — correct empty strings but no source DTO or insert path" |
| DATASET | `UI_PARITY_ATLAS/measurements/R07_check.json` + `source_content_compare.json` (recorded before code) |
| IMPLEMENT | new `ui/source_monitor_model.rs` (310), `ui/source_monitor.rs` (315); `ui/panels.rs` 1249, `ui/mod.rs` registered |
| VERIFY | `verify/P07_source_monitor_test.txt` — nine mutations RED/GREEN; final suite `133 passed; 0 failed`; `Finished dev profile` |
| SUPERIMPOSE | `measurements/p07_source_monitor_compare.json`: MAE 1.459, 99.43% indicative — logic-only, empty-state render tree restored verbatim |
| REGISTER | this row; `09_PANEL_WORK/P07_source_monitor/{README,INDEPENDENT_AUDIT}.md` |

### Adopted behaviour

- Source is bound from the single selected engine clip with a non-blob `details.src`; no source,
  a blob source, multi-selection or non-positive duration keeps the exact React empty state.
- `format_frame_timecode` mirrors React `Math.max(1, Math.round(fps))`; timecodes, frame counter and
  current position are frame-derived from the authoritative playhead and clip marks.
- Insert builds a typed `DropIntent` from the source range and calls
  `EngineBridge::drop_media` -> `commit_external_drop`; React guard strings are exact and engine
  decline is surfaced as a notice, never silently swallowed.
- Audio insertion is allowed for audio or video sources; video extraction is video-only.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes — timecodes, guards, insert, marks, play and mute reach engine truth |
| Unit-tested | yes — 133 tests, nine mutation checks |
| Contract-tested | yes — exact empty strings, guard strings, timecode arithmetic, `DropIntent` wire shape |
| Integration-tested | partial — panel -> bridge -> Store exists; no automated click driver |
| E2E-tested | no |
| Independently audited | yes - initial FAIL, 7 findings remediated |
| Deferred | real WAV/WebM extraction, pointer-drag full-source insert, GPUI click-driver E2E |
| Not implemented | — |
## P08 - Program monitor transport

| Field | Value |
|---|---|
| Classification | **Near** - chrome unchanged; real seek/step/volume command paths added |
| CHECK | `04_CHECK_CARDS/P08_program_transport_check.json` |
| DATASET | `UI_PARITY_ATLAS/measurements/program_content_compare.json` (recorded before code) |
| IMPLEMENT | new `ui/program_transport_model.rs` (222); `transport.rs` (275); `ui/mod.rs` registered |
| VERIFY | `verify/P08_program_transport_test.txt` - four mutations RED/GREEN (frame-snap guard rebuilt after vacuous GREEN); `140 passed; 0 failed`; `Finished dev profile` |
| SUPERIMPOSE | `measurements/p08_program_transport_compare.json`: MAE 17.513, 93.13% indicative - logic-only |
| REGISTER | this row; `09_PANEL_WORK/P08_program_transport/{README,INDEPENDENT_AUDIT}.md` |

### Adopted behaviour

- Duration resolution: natural end (rounded max display.to) > sequence duration > 10 s; fps falls
  back to 30 when the sequence is invalid.
- Progress click maps the pre-existing 120 px fill to a normalised SetPlayhead target clamped to
  0..total. Frame stepping is React-exact (`round(playhead/1000*fps)` then clamp to >=0).
- Volume is clip-level (`set_volume`, 0-200 percent) broadcast to audible targets with extracted-audio
  companion redirection and dedup. Mute remembers the last non-zero value and never writes the master fader.
  An empty target set displays 100 and dispatches nothing, matching React.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes - seek, step, volume and mute reach engine truth |
| Unit-tested | yes - 7 new tests, 4 mutation checks |
| Contract-tested | yes - duration precedence, frame snapping, target redirection, volume clamp |
| Integration-tested | partial - transport -> bridge -> Store exists; no automated click driver |
| E2E-tested | no |
| Independently audited | pending |
| Deferred | native transport/audio drivers, real preview frames, display-mode/guides/quality/scale bodies |
| Not implemented | - |
## P13 - Screen recording UI

| Field | Value |
|---|---|
| Classification | **Near** - chrome unchanged; local tool selection adopted |
| CHECK | `04_CHECK_CARDS/P13_recording_ui_check.json` |
| DATASET | `UI_PARITY_ATLAS/measurements/S008_recording_tab.json`, `R17_recording_compare.json` |
| IMPLEMENT | `ui/recording_tab.rs` (118), `ui/recording_tab_model.rs` (48), `ui/panels.rs` local section state |
| VERIFY | `verify/P13_recording_ui_test.txt` - one mutation RED/GREEN; `141 passed; 0 failed` |
| SUPERIMPOSE | `measurements/p13_recording_ui_compare.json`: MAE 12.604, 95.06% indicative - logic-only |
| REGISTER | this row; `09_PANEL_WORK/P13_recording_ui/{README,INDEPENDENT_AUDIT}.md` |

### Adopted behaviour

- All four rail tools are clickable; the selected section drives both the tool highlight and the
  header label through `section_label`/`is_selected`, mirroring React's `useState<SectionId>`.
- No engine command is dispatched; Recordly clip bridge, recorder commands and the generated
  keyframe/camera/cursor/annotation bodies remain Deferred.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes - local selection with per-tool click |
| Unit-tested | yes - 2 tests, 1 mutation check |
| Contract-tested | yes - exact section order/labels and fallback |
| Integration-tested | partial - panel host binding exists; no click driver |
| E2E-tested | no |
| Independently audited | pending |
| Deferred | Recordly data/overlays, recorder commands, generated keyframes |
| Not implemented | - |
## P12 - Video scopes (chrome; analysis Deferred)

| Field | Value |
|---|---|
| Classification | **Near** - chrome exact; native frame analysis Deferred by user scope |
| CHECK | `04_CHECK_CARDS/P12_video_scopes_check.json` |
| DATASET | `UI_PARITY_ATLAS/measurements/R27_scopes_compare.json`, capture `S084_video_scopes_window.png` |
| IMPLEMENT | `ui/scopes_model.rs` (63) - typed 2x2 grid geometry |
| VERIFY | `verify/P12_video_scopes_test.txt` - one mutation RED/GREEN; `156 passed; 0 failed` |
| SUPERIMPOSE | `measurements/p12_video_scopes_compare.json`: MAE 6.057, 97.62% indicative - no geometry changed |
| REGISTER | this row; `09_PANEL_WORK/P12_video_scopes/README.md` |

### Adopted behaviour

- Exact title, four card titles/tags in React order, 6px padding/gap, and a typed 2x2 grid mapping
  for the measured 600x500 window. Body placeholders are explicit; no fake analysis is claimed.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes - chrome contract and grid geometry typed |
| Unit-tested | yes - 3 tests, 1 mutation check |
| Contract-tested | yes - title/cards/grid assertions |
| Integration-tested | partial - shell overlay uses the constants; no click driver |
| E2E-tested | no |
| Independently audited | pending |
| Deferred | waveform/RGB parade/vectorscope/histogram computation, shader rendering |
| Not implemented | - |
## P11 - Keyframes + curves + strip

| Field | Value |
|---|---|
| Classification | **Near** - chrome unchanged; keyframe commands wired |
| CHECK | `04_CHECK_CARDS/P11_keyframes_check.json` |
| DATASET | `UI_PARITY_ATLAS/measurements/p11_keyframes_compare.json` (R19/R20 reused) |
| IMPLEMENT | new `ui/keyframes_actions.rs` (259); `keyframes_panel.rs` 173 (was 438); `keyframes_model.rs` 242; `keyframe_strip_model.rs` 82; `panels.rs` 1270 |
| VERIFY | `verify/P11_keyframes_test.txt` - five mutations RED/GREEN; `171 passed; 0 failed`; `Finished dev profile` |
| SUPERIMPOSE | `measurements/p11_keyframes_compare.json`: R19 97.48%, R20 95.96% indicative - no chrome change |
| REGISTER | this row; `09_PANEL_WORK/P11_keyframes/{README,INDEPENDENT_AUDIT}.md` |

### Adopted behaviour

- Real clip/property/time/value for `KeyframeAdd`/`KeyframeRemove`; frame-rounded, range-clamped,
  deduplicated property paths; prev/next keyframe seek; `SetKeyframeTrack(s)` Reset/Revert/Apply as
  one atomic dispatch with a staged draft. Disabled/stub controls dispatch nothing.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes - wired panel controls reach the Store |
| Unit-tested | yes - 6 model tests, 5 mutation checks |
| Contract-tested | yes - property paths, rounding, clamps, dedup |
| Integration-tested | partial - no automated click driver |
| E2E-tested | no |
| Independently audited | yes - initial FAIL (12 findings) remediated; final PASS |
| Deferred | curve graph handles, strip tool callbacks, keyframe detail editing |
| Not implemented | - |

## P14 - Color / Audio / Agenting workspaces (state)

| Field | Value |
|---|---|
| Classification | **Near** - workspace state wired; bodies Deferred by user scope |
| CHECK | `04_CHECK_CARDS/P14_workspaces_check.json` |
| DATASET | `UI_PARITY_ATLAS/measurements/R15_cards_compare.json`, `R16_cards_compare.json` |
| IMPLEMENT | new `ui/workspace_model.rs` (49); `navbar.rs` 320 dispatches `set_workspace` |
| VERIFY | `verify/P14_workspaces_test.txt` - two mutations RED/GREEN; `161 passed; 0 failed` |
| SUPERIMPOSE | `measurements/p14_workspaces_compare.json` - logic-only |
| REGISTER | this row; `09_PANEL_WORK/P14_workspaces/{README,INDEPENDENT_AUDIT}.md` |

### Adopted behaviour

- The four React workspace pills now emit the exact `SET_LAYOUT {workspace: name}` patch through
  `EngineBridge` while keeping the local render latch. Grading/audio/agenting bodies stay Deferred.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes - workspace state reaches engine truth |
| Unit-tested | yes - 4 tests, 2 mutation checks |
| Contract-tested | yes - exact SET_LAYOUT patch and pill names |
| Integration-tested | partial - no automated click driver |
| E2E-tested | no |
| Independently audited | pending |
| Deferred | grading wheels/curves, audio mixer, Agent X chat bodies |
| Not implemented | - |

## P15 - Chrome motion (documented approximations)

| Field | Value |
|---|---|
| Classification | **Documented approximation** - exact geometry, instant state swap |
| CHECK | `04_CHECK_CARDS/P15_chrome_motion_check.json` |
| DATASET | `R12_motion_compare.json`, `R21_expand_compare.json`, `S012_expand_timeline.json` |
| IMPLEMENT | `ui/expansion_model.rs` (21), `geometry.rs:32-39`; no new chrome |
| VERIFY | `verify/P15_chrome_motion_test.txt` - EXPAND_MAX_W mutation RED/GREEN; `171 passed; 0 failed` |
| SUPERIMPOSE | reuses `R21_expand_compare.json` - no geometry changed |
| REGISTER | this row; `09_PANEL_WORK/P15_chrome_motion/{README,INDEPENDENT_AUDIT}.md` |

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes - exact expansion geometry/state machine preserved |
| Unit-tested | yes - 1 geometry guard, 1 mutation check |
| Contract-tested | yes - measured constants |
| Integration-tested | partial - shell overlay uses constants |
| E2E-tested | no |
| Independently audited | pending |
| Deferred | FLIP, backdrop-blur, clip-path genie and easing (GPUI 0.2.2 has no primitives) |
| Not implemented | - |
## P09 - Navbar + menus + shortcuts (partial)

| Field | Value |
|---|---|
| Classification | **Partial** - typed shortcuts wired; React portal dropdowns Deferred |
| CHECK | `04_CHECK_CARDS/P09_navbar_menus_check.json` |
| DATASET | `R02_navbar_compare.json`, `R03_menu_compare.json`, `R06_shortcuts_compare.json` |
| IMPLEMENT | new `ui/shortcut_model.rs` (92); `shell.rs::Render` window-scope key handler; `navbar.rs` 318 |
| VERIFY | `verify/P09_navbar_menus_test.txt` - Space toggle mutation RED/GREEN; 4 model tests green |
| SUPERIMPOSE | no chrome changed; reuses R02/R03 baselines |
| REGISTER | this row; `09_PANEL_WORK/P09_navbar_menus/README.md` |

### Adopted behaviour

- Eight React combos are typed in one registry. `shell.rs` composes the combo from `KeyDownEvent`
  at window scope, resolves it through the model and dispatches Undo/Redo/SetPlaying/SplitClip with
  real engine truth. Dialog-only combos resolve to no command and are Deferred.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes - shortcut model + window handler |
| Unit-tested | yes - 4 tests, 1 mutation check |
| Contract-tested | yes - exact React combos and command shapes |
| Integration-tested | partial - no click/key driver E2E |
| E2E-tested | no |
| Independently audited | yes - two audit rounds (10 findings) remediated; final PASS |
| Deferred | File/Edit/Clip/etc portal dropdowns (~50 stub rows), shortcuts dialog rows |
| Not implemented | - |
## P10 - Context menus (clip / label / track) — 100% gate

| Field | Value |
|---|---|
| Classification | **Near** - all enabled rows command-backed; dialog/CustomEvent rows explicit stubs |
| CHECK | `04_CHECK_CARDS/P10_context_menus_check.json` |
| DATASET | `R24_menu_compare.json`, `R25_submenu_compare.json`, `R26_menu_compare.json` |
| IMPLEMENT | new `ui/context_menu_actions.rs` (164), `ui/context_menu_actions_tests.rs` (171), `ui/PANEL_48_menu_patch.rs` (296); `ui/context_menus.rs` 273; `shell.rs` 2133 (grandfathered, net reduced) |
| VERIFY | `verify/P10_context_menus_test.txt` - seven mutations RED/GREEN; `181 passed; 0 failed`; `Finished dev profile` |
| SUPERIMPOSE | reuses R24/R25/R26 metrics (indicative only); rows/geometry/glyphs unchanged |
| REGISTER | this row; `09_PANEL_WORK/P10_context_menus/README.md` |

### Adopted behaviour

- Every enabled row resolves to a typed command from a captured context clip id: Cut/Copy/Paste,
  Clear, Ripple Delete (two-step preview/confirm), Enable, Link toggle, Group/Ungroup/Merge,
  Select Track Clips, Scale/Fit (cover/contain), Rotoscope, all 14 `SetClipLabel` swatches and both
  track output toggles. Disabled and dialog/CustomEvent rows dispatch nothing.
- Rows/geometry preserved: clip 220x624, label submenu 140x355 with `z=110`, track 160x115.

### Eight-state report

| State | Status |
|---|---|
| Implemented | yes - production handler -> bridge -> Store verified |
| Unit-tested | yes - 21 P10 tests, seven mutation checks |
| Contract-tested | yes - commands, canonical label keys, allowlist, two-step ripple gate |
| Integration-tested | partial - no automated click driver |
| E2E-tested | no |
| Independently audited | yes - initial FAIL (9 findings) remediated; final PASS |
| Deferred | dialog/CustomEvent rows, native modal/Cancel for ripple, right-click clip capture |
| Not implemented | - |
## P16 - End-to-end wiring audit

| Field | Value |
|---|---|
| Classification | **Audit complete — not sign-off ready** |
| CHECK | all panel READMEs + `09_AUTONOMOUS_IMPLEMENTATION_PROMPT.md` §6-§9 |
| DATASET | all per-panel superimposition artifacts (indicative only) |
| IMPLEMENT | n/a (audit panel) |
| VERIFY | `09_PANEL_WORK/P16_end_to_end/INDEPENDENT_AUDIT.md`; `181 passed; 0 failed`; build green |
| SUPERIMPOSE | every artifact labelled indicative; no <=1 px proof |
| REGISTER | this row; `09_PANEL_WORK/P16_end_to_end/{README,INDEPENDENT_AUDIT}.md` |

### Audit summary

- Real production paths in 12/15 panels; P12/P13/P15 static or Deferred by scope.
- 18 real `EditorCommand` gaps remain (effects apply, markers, track effects, scroll/canvas/fps,
  segment cache, shape add, clip clone/unmerge, playback rate, timeline visibility).
- Seven §8 gates open: <=1 px geometry, R05 crop 89.21%, Label submenu re-measure, no-selection
  notices, dual-bag logs, click-driver E2E, right-click menu open path.
- HEAD unchanged (`b4de35c38`); all work uncommitted; no push.

### Eight-state report

| State | Status |
|---|---|
| Implemented | n/a |
| Unit-tested | n/a - aggregate evidence from P01-P15 |
| Contract-tested | yes - 112 command variants enumerated, 67 unmet classified |
| Integration-tested | partial - 12/15 production paths verified |
| E2E-tested | no |
| Independently audited | yes - this report |
| Deferred | prompt §5 surfaces |
| Not implemented | 7 open §8 gates + 18 real command gaps |