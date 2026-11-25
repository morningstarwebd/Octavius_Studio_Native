# Scenario evidence notes

One note per major workflow, linking the React capture, the GPUI capture, the measurement JSON
and the superficial result. The full 126-scenario catalog is
[`../02_SCENARIO_MATRIX.md`](../02_SCENARIO_MATRIX.md); this folder holds the **executed** subset
with evidence.

| Scenario | React capture | GPUI capture | Measurement | Note |
|---|---|---|---|---|
| S001 base edited project | `../captures/react/S001_base.png` | `../captures/gpui/G000_base_1600x900.png` | `../measurements/S001_base.json` | [S001_base.md](S001_base.md) |
| S002 File menu | `../captures/react/S002_file_menu.png` | `../captures/gpui/G001_file_menu_1600x900.png` | `../measurements/S002_file_menu.json` | dropdown open, 9 items |
| S003 Media ▸ Effects catalogue | `../captures/react/S003_media_effects.png` | — | `../measurements/S003_media_effects.json` | catalogue tabs |
| S004 Text tab | `../captures/react/S004_text_tab.png` | `G006_no_right_*` (tab absent) | `../measurements/S004_text_tab.json` | data-bound target WP-1 |
| S005 Subtitle ▸ Edit | `../captures/react/S005_subtitle_edit.png` | — | `../measurements/S005_subtitle_edit.json` | caption clip selected |
| S006 Subtitle ▸ Animations | `../captures/react/S006_subtitle_animations.png` | — | `../measurements/S006_subtitle_animations.json` | [S006_subtitle_animations.md](S006_subtitle_animations.md) |
| S007 Subtitle ▸ Presets | `../captures/react/S007_subtitle_presets.png` | — | `../measurements/S007_subtitle_presets.json` | 24+ templates |
| S008 Recording tab | `../captures/react/S008_recording_tab.png` | — | `../measurements/S008_recording_tab.json` | empty state |
| S009 Keyframes tab | `../captures/react/S009_keyframes.png` | `G013_keyframe_strip_*` | `../measurements/S009_keyframes.json` | 7 fields target WP-4 |
| S010 Curve tab | `../captures/react/S010_curve.png` | — | `../measurements/S010_curve.json` | presets collapsed by default |
| S011 Clip context menu | `../captures/react/S011_clip_context.png` | `../captures/gpui/G009_clip_context_1600x900.png` | `../measurements/S011_clip_context.json` | [S011_clip_context.md](S011_clip_context.md) |
| S012 Expand timeline | `../captures/react/S012_expand_timeline.png` | `G008_expand_timeline_*` | `../measurements/S012_expand_timeline.json` | approximation WP-7 |
| S014 Window menu | `../captures/react/S014_window_menu.png` | — | `../measurements/S014_window_menu.json` | panel visibility toggles |
| S015 Track context menu | `../captures/react/S015_track_context.png` | `G011_track_context_*` | `../measurements/S015_track_context.json` | 4 items target |
| S016 Applied effect row | `../captures/react/S016_lumetri_panel.png` | — | `../measurements/S016_lumetri_panel.json` | custom panel WP-8 |

Notes:
- GPUI verify states are limited to the 14 hooks in `shell.rs::apply_verify_state` and
  `timeline_view.rs::apply_verify_state`; scenarios without a hook are `manual/none` in the matrix.
- A React capture is only paired with a GPUI capture when the same logical state can be reached in
  the native port. Unpaired scenarios are still valid React evidence and drive the work order.
