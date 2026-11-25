# P09 — Navbar + menus + shortcuts (partial adoption)

## 1. Read

`menu-bar.tsx:1-120`, `hooks/use-shortcuts.ts`, `editor.tsx:226-228`,
`menu-bar.tsx:716,765`, `layout/editor-context.tsx:32`.

## 2. Dataset (before implementation)

`navbar_compare.json`, `R02_navbar_compare.json`, `R03_menu_compare.json`,
`R04_menu_compare.json`, `R06_shortcuts_compare.json`, `S002_file_menu.json`.

## 3. Implemented

- New `ui/shortcut_model.rs` (118): typed registry of eight React combos; `resolve` builds the exact
  `EditorCommand` from engine truth (Undo, Redo, SetPlaying toggle, SplitClip with real clip id and
  playhead time, refusing non-positive times).
- `shell.rs::Render` builds a zero-size `gpui::canvas` element whose **paint** callback registers the
  window-scope `on_key_event` handler (GPUI requires the paint phase; calling it directly in `render`
  panicked at startup). The handler composes the combo from `KeyDownEvent` modifiers, handles only
  `DispatchPhase::Capture`, calls `stop_propagation()`, suppresses bare combos while a text field has
  focus, and dispatches through `EngineBridge`. The drag `on_mouse_event` listeners are registered in
  the same paint callback. No playback state is cached locally; the project snapshot is cloned only
  for the `c` combo.
- Pre-existing real actions retained: Undo/Redo, Window menu panel toggles, Agent X, Export popover,
  four workspace pills.

## 4. Verified

`../verify/P09_navbar_menus_test.txt` — model mutation RED/GREEN; `shortcut_model` 4 tests green.

## 5. Compared

No chrome changed; navbar/menu geometry from `R02`/`R03`/`R04` remains the recorded baseline.
Indicative only.

## 6. Independent audit

`INDEPENDENT_AUDIT.md` — initial FAIL (double dispatch, dead split shortcut, no text-input guard);
all three were remediated and mutation-checked (mutations B, D and F).

## 7. Deferred / limitations

React's portal dropdowns for File/Edit/Clip/Sequence/Markers/Graphics & Titles/View/Help and their
~50 disabled rows are still static labels — GPUI 0.2.2 has no portal/menu primitive in this codebase.
Dialog-only combos (`mod+f`, `mod+alt+k`, Escape) open no dialog. The static shortcuts-dialog rows
remain presentation-only. No GPUI key-event or click-driver E2E — the phase, propagation, focus and
target guarantees rest on source guards plus GPUI 0.2.2 dispatch semantics.
