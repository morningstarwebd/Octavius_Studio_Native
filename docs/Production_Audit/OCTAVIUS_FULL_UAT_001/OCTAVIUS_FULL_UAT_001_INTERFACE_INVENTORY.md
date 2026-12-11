# OCTAVIUS_FULL_UAT_001 — INTERFACE INVENTORY

Complete hierarchical inventory of discovered controls in Octavius Studio (`1540×844` CDP viewport).  
**Status Legend:** `PASS` | `FAIL` | `PARTIAL` | `BLOCKED` | `EXCLUDED` | `PENDING` (discovered, not exercised)

| Control ID | Panel | Section | Control Name | Control Type | Intended Purpose | Initial State | Test Status | Evidence | Defect ID |
|---|---|---|---|---|---|---|---|---|---|
| NAV-01 | Top Bar | Workspaces | Edit | Button | Switch to Edit workspace | Selected | PASS | `02_ws_Edit_back.png` | — |
| NAV-02 | Top Bar | Workspaces | Agenting | Button | Switch to Agenting workspace | Enabled | PASS | `02_ws_Agenting.png` | — |
| NAV-03 | Top Bar | Workspaces | Color | Button | Switch to Color workspace | Enabled | PASS | `02_ws_Color.png` | — |
| NAV-04 | Top Bar | Workspaces | Audio | Button | Switch to Audio workspace | Enabled | PASS | `02_ws_Audio.png` | — |
| NAV-05 | Top Bar | Right Actions | Agent X | Button | Toggle Agent X panel | Enabled | PASS | `02_ws_Agenting.png` | — |
| NAV-06 | Top Bar | Right Actions | Export | Button | Open Export settings popover | Enabled | PASS | `09_export_popover.png` | — |
| NAV-07 | Top Bar | History | Undo / Redo | Buttons | Undo / Redo last action | Undo Enabled, Redo Disabled | FAIL | `08_timeline_undo.png` | DEF-006 |
| MNU-01 | Menu Bar | File | File | Menu | Project & file operations | Enabled | PASS | `01_menu_file2.png` | — |
| MNU-01a | Menu Bar | File → New | Project… (Ctrl+Alt+N) | Menu Item | Create new project | Enabled | PARTIAL | `03_new_project_dialog.png` | DEF-003 |
| MNU-01b | Menu Bar | File → New | Sequence… / Add Track… | Submenu Items | Create sequence / add track | Enabled | PENDING | `03_file_new_submenu.png` | — |
| MNU-01c | Menu Bar | File | Open Project… / Save As… | Menu Items | Native open / save dialogs | Enabled | BLOCKED | `03_save_as_check.png` | — |
| MNU-01d | Menu Bar | File | Project Settings | Menu Item | Open Project Settings modal | Enabled | PASS | `03_project_settings.png` | — |
| MNU-02 | Menu Bar | Edit | Edit | Menu | Edit & Preferences menu | Enabled | PASS | `01_menu_Edit.png` | — |
| MNU-02a | Menu Bar | Edit | Preferences… (Ctrl+,) | Menu Item | Open Preferences modal | Enabled | PASS | `03_preferences.png` | — |
| MNU-03 | Menu Bar | Clip | Clip | Menu | Clip operations & Label submenu | Enabled | PASS | `01_menu_Clip.png` | — |
| MNU-04 | Menu Bar | Sequence | Sequence | Menu | Sequence & Preview Render menu | Enabled | PASS | `01_menu_Sequence.png` | — |
| MNU-04a | Menu Bar | Sequence | Sequence Settings… | Menu Item | Open Sequence Settings | Enabled | FAIL | `03_sequence_settings.png` | DEF-007 |
| MNU-05 | Menu Bar | Markers | Markers | Menu | Marker navigation & creation | Enabled | PASS | `01_menu_Markers.png` | — |
| MNU-06 | Menu Bar | Graphics & Titles | Graphics & Titles | Menu | New Layer & Add Caption | Enabled | PASS | `01_menu_Graphics_Titles.png` | — |
| MNU-07 | Menu Bar | View | View | Menu | Zoom, Rulers, Guides, Full Screen | Enabled | PASS | `01_menu_View.png` | — |
| MNU-08 | Menu Bar | Window | Window | Menu | Workspace & Panel visibility | Enabled | PASS | `01_menu_Window.png` | — |
| MNU-09 | Menu Bar | Help | Help | Menu | Shortcuts, Guide, Requirements, About | Enabled | PASS | `01_menu_Help.png` | — |
| SET-01 | Project Settings | General | Project name | Text Input | Configure project name | `Untitled video` | FAIL | `03_proj_settings_verify.png` | DEF-003 |
| SET-02 | Project Settings | General | Width / Height / FPS | Numeric Inputs | Sequence dimensions & FPS | `1920`, `1080`, `30` | PASS | `03_project_settings.png` | — |
| SET-03 | Project Settings | Tabs | Scratch Disks | Tab | Configure scratch disks | Enabled | FAIL | `03_proj_settings_scratch.png` | — |
| SET-04 | Project Settings | Tabs | Ingest Settings | Tab | View ingest behavior | Enabled | PASS | `03_proj_settings_ingest.png` | — |
| SET-05 | Preferences | Modal | Playback resolution | Segmented Buttons | `performance`/`balanced`/`quality`/`full` | Enabled | PASS | `03_preferences.png` | — |
| SET-06 | Preferences | Modal | Quiet perf mode / Guides | Buttons | Toggle guides / perf mode | Enabled | PASS | `03_preferences.png` | — |
| SET-07 | Preferences | Modal | Auto keyframe | Button | Toggle auto keyframing | Enabled | EXCLUDED | `03_preferences.png` | — |
| MED-01 | Media Panel | Tabs | Media / Effects | Tabs | Switch Media bin / Effects | Media Selected | PARTIAL | `00_initial_paused.png` | — |
| MED-02 | Media Panel | Toolbar | Search | Text Input | Filter media assets | Empty | PASS | `04_media_search.png` | — |
| MED-03 | Media Panel | Toolbar | Import | Button | Open native media picker | Enabled | BLOCKED | `04_media_imported.png` | — |
| MED-04 | Media Panel | Toolbar | Record | Button | Screen recording | Enabled | PENDING | `00_initial_paused.png` | — |
| MED-05 | Media Panel | Toolbar | Project panel menu (≡) | Menu Button | Find, Sort, Metadata toggles | Enabled | PASS | `04_media_panel_menu.png` | — |
| MED-06 | Media Panel | Menu | Sort: Duration | Menu Item | Sort media by duration | Unchecked | PASS | `04_media_sorted_duration.png` | — |
| MED-07 | Media Panel | Toolbar | List view / Grid view | Toggle Buttons | Switch bin layout | List Selected | PASS | `04_media_grid_view.png` | — |
| MED-08 | Media Panel | Asset Row | Row `+` button | Button | Add asset to timeline | Enabled | FAIL | `06_timeline_two_videos.png` | DEF-004 |
| MED-09 | Media Panel | Context Menu | Add / Relink / Move / Remove | Context Menu | Asset context actions | Enabled | PASS | `04_media_context_menu.png` | — |
| MED-10 | Media Panel | Footer | + Create New | Button | Create new item | Enabled | PENDING | `00_initial_paused.png` | — |
| SRC-01 | Source Monitor | Viewport | Drop / Load Target | Drop Zone | Load media asset | Empty | PASS | `05_source_loaded.png` | — |
| SRC-02 | Source Monitor | Display | Fit / 1/2 / Settings | Buttons | Zoom & playback res | Disabled → Enabled | PENDING | `05_source_loaded.png` | — |
| SRC-03 | Source Monitor | Transport | Add Marker (M) | Button | Add source marker | Disabled → Enabled | PASS | `05_source_clear_marker.png` | — |
| SRC-04 | Source Monitor | Transport | Set In ([) / Set Out (]) | Buttons | Mark In/Out range | Disabled → Enabled | PASS | `05_source_in_out.png` | — |
| SRC-05 | Source Monitor | Transport | Go to In / Go to Out | Buttons | Jump to In/Out | Disabled → Enabled | PASS | `05_source_goto_in.png` | — |
| SRC-06 | Source Monitor | Transport | Prev / Next Frame | Buttons | Frame step | Disabled → Enabled | PASS | `05_source_in_out.png` | — |
| SRC-07 | Source Monitor | Transport | Play/Pause (Space) | Button | Play source clip | Disabled → Enabled | PARTIAL | `05_source_play_pause.png` | — |
| SRC-08 | Source Monitor | Transport | Clear In/Out (×) | Button | Clear In/Out points | Disabled → Enabled | PASS | `05_source_clear_marker.png` | — |
| SRC-09 | Source Monitor | Edit Actions | Insert (,) / Overwrite (.) | Buttons | Edit source range to timeline | Disabled | FAIL | `05_source_insert.png` | DEF-005 |
| PRG-01 | Program Monitor | Transport | Play/Pause | Button | Play/Pause sequence | Enabled | FAIL | `06_program_after_play.png` | DEF-001 |
| PRG-02 | Program Monitor | Transport | Prev / Next Frame | Buttons | Step sequence frames | Enabled | PASS | `06_program_next_frame.png` | — |
| PRG-03 | Program Monitor | View | View v (Fit/Fill/1:1, Quality) | Popover | Display & playback quality | Enabled | PASS | `06_program_view_menu.png` | — |
| PRG-04 | Program Monitor | Display | Guides / Mute / Volume | Controls | Guides & monitor audio | Enabled | PENDING | `00_initial_paused.png` | — |
| TIM-01 | Timeline | Toolbar | Clear / Delete / Split / Duplicate | Buttons | Clip editing actions | Enabled when clip selected | PASS | `08_timeline_split.png` | — |
| TIM-02 | Timeline | Toolbar | Prev/Next Frame, Play, Mark In/Out | Buttons | Timeline transport & work area | Enabled | PASS | `00_initial_paused.png` | — |
| TIM-03 | Timeline | Toolbar | Zoom Out / Slider / Zoom In / Fit | Controls | Timeline zoom | Enabled | PASS | `08_timeline_zoom_in.png` | — |
| TIM-04 | Timeline | Quick-Add Bar | Text / Video / Captions / Image / Audio / etc. | Buttons | Quick-add tracks & clips | Enabled | PASS | `08_quick_add_text.png` | — |
| TIM-05 | Timeline | Track Header | Hide track / Lock track | Toggles | Track visibility & lock | Enabled | PARTIAL | `08_track_hide_lock.png` | — |
| TIM-06 | Timeline | Tool Strip | Selection (V), Track Select (A), Ripple (B), Razor (C), Pen (P), Rect (R), Hand (H), Text (T) | Tool Buttons | Timeline editing modes | Selection active | PENDING | `00_initial_paused.png` | — |
| TIM-07 | Timeline | Canvas | Ruler Seek & Clip Drag Move | Canvas | Scrub playhead & move clips | Enabled | PASS | `08_timeline_move_clip.png` | — |
| INP-01 | Inspector | Right Panel | Effect Controls / Text / Subtitle / Recording | Tabs | Switch inspector tabs | Effect Controls active | PASS | `02_tab_Recording.png` | — |
| INP-02 | Inspector | Effect Controls | Motion (Pos X/Y, Scale, Rot, Anchor X/Y) | Numeric/Sliders | Transform clip | Enabled when selected | PARTIAL | `07_effect_controls_modified.png` | DEF-001 |
| INP-03 | Inspector | Effect Controls | Opacity & Blend Mode | Numeric/Select | Opacity & compositing | Enabled when selected | PARTIAL | `07_effect_controls_modified.png` | DEF-001 |
| INP-04 | Inspector | Effect Controls | Audio Volume | Numeric/Slider | Clip volume (%) | Enabled when selected | PARTIAL | `07_effect_controls_modified.png` | DEF-001 |
| INP-05 | Inspector | Effect Controls | Crop (expandable) | Section | Crop clip edges | Collapsed | PASS | `07_effect_controls_modified.png` | — |
| PNL-EX1 | Center-Right | Tabs | Transitions / Keyframes / Curve | Tabs | Transitions & keyframe curves | Enabled | EXCLUDED | `00_initial_paused.png` | — |
| PNL-EX2 | Media Panel | Tabs | Effects | Tab | Video/Audio effects library | Enabled | EXCLUDED | `00_initial_paused.png` | — |
| EXP-01 | Export | Popover | Format (MP4) / Export / Cancel | Controls | Export sequence to file | Enabled | PARTIAL | `09_export_cancelled.png` | DEF-002 |
