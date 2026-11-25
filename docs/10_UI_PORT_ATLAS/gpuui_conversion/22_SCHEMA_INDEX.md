# 22 — Schema index: the structural contract for the GPUI port

The React component tree is complex enough that prose alone loses elements. These
JSON files make the structure **checkable**. Every GPUI panel implementation must
satisfy the matching spec; a spec change requires a source citation.

## Files

| Path | Purpose |
|---|---|
| `schema/panel-spec.schema.json` | JSON Schema (draft 2020-12) for one panel: geometry, tabs, recursive element tree, states, animations, commands, acceptance checks |
| `schema/editor-topology.schema.json` | JSON Schema for the four workspaces, the panel list and the resizable split tree |
| `schema/editor-topology.json` | Concrete topology instance (Edit split tree `25/55/20`, 8px handles, etc.) |
| `schema/panels/*.json` | 19 concrete panel specs — the per-panel checklist |
| `schema/validate.py` | Validates all instances; uses `jsonschema` when installed, otherwise a built-in structural validator |

Run: `python docs/10_UI_PORT_ATLAS/gpuui_conversion/schema/validate.py` → `PASS [..] — 19 panel specs + topology validated`.

## The element model

Each panel is a tree. Every node has a stable `id` (derive the GPUI element id from
it) and a `kind` from the schema enum: `container`, `row`, `column`, `grid`,
`overlay`, `scroll`, `list`, `separator`, `toolbar`, `text`, `label`, `button`,
`icon`, `input`, `textarea`, `slider`, `numeric`, `toggle`, `select`, `checkbox`,
`tab`, `collapsible`, `canvas`, `image`, `popover`, `menu`, `menuitem`, `drawer`,
`handle`, `progress`, `badge`.

A node may carry:

- `classes` — **verbatim Tailwind classes** from the React source (do not paraphrase).
- `geometry` — logical px: `x/y/w/h`, `min_*`/`max_*`, `pad*`, `gap*`, plus `raw`
  (the original class string) and `source` (`file:line`).
- `label` / `text` / `icon` / `icon_size_px` — exact visible strings and Lucide names.
- `state` — `default_open`, `default_selected`, `selected_index`, `checked`,
  `disabled`, `hidden`, `hover_reveal`, `value`.
- `options` / `min` / `max` / `step` / `value` / `unit` — control value model.
- `colors` — token hex values from `design_tokens.rs`.
- `actions` — EditorCommand / handler names (see `research/09_BACKEND.md`).
- `animations` (panel level) — `duration_ms`, `delay_ms`, `easing`, `trigger`,
  `ui_chrome` (true = recreate as GPUI motion, false = video-content data).
- `acceptance` — `text`, `pixel`, `behavior`, `state`, `command`, `order` checks that
  must be verified against a fresh capture before the panel can be marked done.
- `spec` — cross-reference to another panel spec (e.g. timeline → media_toolbar).

## Status semantics

`implemented` → `partial` → `not_implemented` → `deferred`. `partial` means the
chrome exists but some actions/animations/data are still missing; it is never used
to imply pixel parity.

## Spec inventory

| Spec | Covers |
|---|---|
| `navbar.json` | 48px header, 4 workspace pills, VCS, Agent X, Export |
| `window_menu.json` | 260px dropdown, 9 items, right checkmark |
| `source_monitor.json` | Source header, empty state, timecodes, scrubber, transport |
| `program_monitor.json` | Program Monitor label + native video surface |
| `media_project.json` | Media/Effects tabs, search, empty state, Create New |
| `media_toolbar.json` | 10 buttons incl. Keyframes toggle |
| `editing_toolbar.json` | 44px tool rail, 8 tools, 2 separators |
| `timeline.json` | Header, quick bar, ruler, playhead, lanes, clips, waves, scroll |
| `effect_controls.json` | 4 tabs, 8 sections, PropertyRow geometry |
| `text.json` | 8 sections, textarea, font controls, min/max/default |
| `subtitle.json` | 3 tabs, word effects, mini-preview, boxOpacity trap |
| `keyframe_panel.json` | Transitions/Keyframes/Curve, edit controls |
| `keyframe_strip.json` | 210px strip, 176px gutter, header/ruler/lane math |
| `video_scopes.json` | 600×500 window, 2×2 grid, scope math, defaults |
| `agent_x.json` | 280px dock |
| `menu_rails.json` | Vertical/horizontal rails, 9 side panels, stubs |
| `color_workspace.json` | Viewer, tool rail, gallery, scopes, grade stack, spline, mini-timeline |
| `audio_workspace.json` | Mixer, automation, console rack, inspector tabs |
| `agenting_workspace.json` | Conversation + composer |

## Adding or changing a spec

1. Read the React file(s) in full and the matching `research/*.md`.
2. Add every visible element to `tree` with exact strings, px and state.
3. Add `acceptance` entries that are objectively checkable in a capture.
4. Cite `source` (`file:line`) for any geometry or string.
5. Run `validate.py` — it must pass before the GPUI code is touched.
6. Implement in GPUI, capture, verify acceptance, then update `status`.
