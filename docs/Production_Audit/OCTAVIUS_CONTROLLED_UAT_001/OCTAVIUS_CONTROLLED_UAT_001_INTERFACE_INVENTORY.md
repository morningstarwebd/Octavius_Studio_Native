# OCTAVIUS_CONTROLLED_UAT_001 — INTERFACE INVENTORY

Complete hierarchical inventory of discovered controls (`1540×844` CDP viewport).  
For the full 141-control breakdown, see also the prior exploratory inventory; below are all discovered controls with unique IDs and verified statuses from `OCTAVIUS_CONTROLLED_UAT_001`.

| Control ID | Panel | Section | Control Name | Type | Status | Evidence |
|---|---|---|---|---|---|---|
| NAV-01..04 | Top Bar | Workspaces | `Edit`, `Agenting`, `Color`, `Audio` | Buttons | PASS | `07_color_ws_with_media.png` |
| NAV-05..06 | Top Bar | Actions | `Agent X`, `Export` | Buttons | PASS | `05_basic_export_result.png` |
| NAV-07 | Top Bar | History | `Undo`, `Redo` | Buttons | FAIL | `08_timeline_undo.png` (prior) |
| MNU-01..09 | Menu Bar | Top Menus | `File`, `Edit`, `Clip`, `Sequence`, `Markers`, `Graphics & Titles`, `View`, `Window`, `Help` | Menus | PASS | `03_menu_graphics_open.png`, `04_clip_menu_enabled.png` |
| MNU-01a | File | New | `Project…`, `Sequence…`, `Add Track…` | Submenu | PARTIAL | `01_baseline_created.png` |
| MNU-01c | File | Project I/O | `Open Project…`, `Save As…` | Menu Items | BLOCKED | Non-interactive Window Station |
| MNU-03a..b | Clip | Dialogs | `Speed/Duration…`, `Audio Gain…` | Menu Items | PASS | `04_clip_speed_duration.png`, `04_clip_audio_gain.png` |
| MNU-04a | Sequence | Settings | `Sequence Settings…` | Menu Item | FAIL | No dialog opened |
| MNU-04b | Sequence | Pre-bake | `Render Previews In-to-Out` | Menu Item | INCONCLUSIVE | `02_prebake_after7s.png` (`index.json` unchanged) |
| MNU-05a | Markers | Actions | `Add Marker` | Menu Item | PASS | `04_markers_added.png` |
| MNU-06a | Graphics | Captions | `Add Caption at Playhead` | Menu Item | PASS | `03_after_add_caption.png` |
| MNU-07a | View | Overlays | `Show/Hide Guides` | Menu Item | PASS | `04_view_guides_on.png` |
| MNU-08a | Window | Panels | `Video Scopes` | Menu Item | PARTIAL | `04_window_video_scopes.png` (window opens, scopes blank) |
| MNU-09a..b | Help | Info | `Keyboard Shortcuts`, `About` | Menu Items | PARTIAL | `03_help_about.png` (`About` no-op) |
| CTX-01 | Timeline | Clip Context | 21 items (`Cut`, `Copy`, `Paste`, `Clear`, `Ripple Delete`, `Render Previews In-to-Out`, `Enable`, `Link`, `Group`, etc.) | Context Menu | PASS (discovered) | `03_ctx_timeline_clip.png` |
| CTX-02 | Timeline | Track Context | `+ Add Track`, `Delete Track`, `Toggle Video Output`, `Toggle Audio Output` | Context Menu | PASS (discovered) | `03_ctx_track_header.png` |
| MED-01..10 | Media | Bin | `Search`, `Import` (BLOCKED), `Record`, `≡` menu, `List/Grid`, `+` button (FAIL), Context Menu | Mixed | PARTIAL | `04_media_*` |
| SRC-01..09 | Source | Monitor | Viewport, `M`, `[`, `]`, `Go to In/Out`, `Prev/Next Frame`, `Play/Pause`, `×`, `Insert`/`Overwrite` (FAIL) | Mixed | PARTIAL | `05_source_*` |
| PRG-01..04 | Program | Monitor | `Play/Pause`, `Prev/Next Frame`, `View v`, `Guides`, `Mute/Volume` | Mixed | PARTIAL | `02_playback_after_3s.png` |
| TIM-01..07 | Timeline | Controls | `Clear`, `Delete`, `Split`, `Duplicate`, `Zoom In/Out/Fit`, `Quick-Add` (`Text`, `Snapshot`, etc.), `V1/A1/S1/T1` headers, Tool strip | Mixed | PARTIAL | `03_after_add_caption.png`, `04_quick_snapshot.png` |
| INP-01..05 | Inspector | Tabs | `Effect Controls` (Motion/Opacity/Volume/Crop), `Text`, `Subtitle`, `Recording` | Tabs & Inputs | PASS | `03_tab_text_with_clip.png`, `03_tab_subtitle_with_clip.png` |
| EXP-01..03 | Export | Modal | `Format (MP4)`, `Export`, `Cancel` | Controls | FAIL | `05_basic_export_result.png` (4-frame truncated MP4) |
| COL-01 | Color | Workspace | Viewer, HUD, `Clip` Info/Metadata (placeholder `cartesia_audio...`), Scopes | Workspace | PARTIAL | `07_color_ws_with_media.png` |
| AUD-01 | Audio | Workspace | Library, Transport, Channel Console, Analysis/Spectrum/Waveform/Loudness | Workspace | PARTIAL | `07_audio_ws_with_media.png` |
| PNL-EX1..2 | Excluded | Effects/Trans | `Transitions`, `Keyframes`, `Curve`, `Effects` tab | Panels | EXCLUDED | — |
