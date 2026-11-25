# GPUI frontend map — what we have and what we don't

This folder holds the complete map of the native frontend. Every entry conforms to
`../01_SCHEMA/analysis.schema.json` and is backed by the per-file read record in
`../01_READ_LOGS/reader_gpui.jsonl`.

## Files to be produced

| File | Map |
|---|---|
| `component-inventory.json` | Every GPUI struct/render module: fields, constants, render functions, tests |
| `dispatch-sites.json` | Every `EditorCommand` dispatch call site with exact arguments |
| `stub-inventory.json` | Every present-but-nonfunctional control (must be preserved) |
| `verify-state-map.json` | Every `OCTAVIUS_GPUI_VERIFY` state and what it activates |
| `gap-analysis.json` | Web element → GPUI status: present / stub / missing / deferred / approximation |
| `REFERENCE.md` | Human-readable "this is what the native side actually does" |

## Status vocabulary

`present` (real behaviour) · `stub` (visible, no behaviour, preserve) · `missing` (absent, needs
implementation) · `deferred` (out of scope by user decision) · `approximation` (GPUI 0.2.2 has no
equivalent). Never report `deferred` as `missing` and never report `stub` as `present`.

## Known GPUI 0.2.2 constraints (documented, not defects to hide)

No `backdrop-blur`, `clip-path`, FLIP primitive, or text-input element. Search uses a focused div
with key handling. Window client is 1539×844 for a 1600×900 request (titlebar chrome) — geometry
proof requires manual rect measurement, not pixel crops.

## Standing stub inventory to preserve (from the read report)

Media Record shares Import callback; view toggles inert; search inert; Effects catalogue fully
static; Create New items only close menu; all Effect Controls property rows read-only; timeline
trim handles visual-only; quick snap/marker inert; Generate Captions is a documented stub; keyframe
strip tools only `cx.notify()`; context-menu rows only close/toggle submenu; navbar File/Edit/Clip/
Sequence/Markers/Graphics & Titles/View/Help are labels; Export Now only closes popover; menu rails
static; preview is a placeholder; Color/Audio/Agenting workspaces and AI chat are static mockups;
Recording tab static; curve panel empty with inert Reset/Revert/Apply.
