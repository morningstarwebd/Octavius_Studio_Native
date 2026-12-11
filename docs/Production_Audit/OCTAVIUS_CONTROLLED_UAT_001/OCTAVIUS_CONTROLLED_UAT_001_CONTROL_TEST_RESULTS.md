# OCTAVIUS_CONTROLLED_UAT_001 — CONTROL TEST RESULTS

Verification stages: **S1** = Interaction response, **S2** = State change, **S3** = Functional result.

| Test ID | Control / Feature | Expected Result | Actual Result | S1 | S2 | S3 | Status | Evidence |
|---|---|---|---|---|---|---|---|---|
| CT-01 | `File → New → Project…` | Creates `OCTAVIUS_CONTROLLED_UAT_001` with `00:00:00:00` duration | Project created, but Program Monitor kept stale `00:22:07:15` & Project Settings kept `Untitled video` | Y | Y | N | **PARTIAL** | `01_baseline_created.png` |
| CT-02 | Media `Import` button | Opens native OS Open dialog to import Downloads media | Native OS dialog unreachable in non-interactive Window Station (`EnumWindows` = 0) | Y | N | N | **BLOCKED** | — |
| CT-03 | Double-click `clip663.mp4` | Adds `V1` + `A1` to timeline & buffers preview | Added `V1` + `A1`, buffered in **677 ms**, rendered frame | Y | Y | Y | **PASS** | `02_clip_added_buffered.png` |
| CT-04 | Program Monitor `Play/Pause` | Advances timecode & renders frames at ~1.0× | Advanced `00:00:00:00` → `00:00:02:16` (`2.533 s`, `Frame 76`) in `3109 ms` (`0.815×`) | Y | Y | Y | **PASS** | `02_playback_after_3s.png` |
| CT-05 | `Sequence → Render Previews In-to-Out` | Pre-bakes work area into `cache\preview-render\v1\index.json` | `index.json` remained `0` entries after `7374 ms` (no In/Out bracket on scrolled ruler) | Y | N | N | **INCONCLUSIVE** | `02_prebake_after7s.png` |
| CT-06 | Timeline Clip Right-Click | Opens clip context menu | Opened 21-item context menu (`Cut`..`Merge Clips...`) | Y | Y | Y | **PASS** | `03_ctx_timeline_clip.png` |
| CT-07 | Track Header Right-Click | Opens track context menu | Opened 4-item menu (`+ Add Track`..`Toggle Audio Output`) | Y | Y | Y | **PASS** | `03_ctx_track_header.png` |
| CT-08 | `Graphics & Titles → Add Caption at Playhead` | Adds `S1` caption & renders on Program Monitor | Created `S1` `Caption` clip & rendered `"Caption"` on video frame | Y | Y | Y | **PASS** | `03_after_add_caption.png` |
| CT-09 | Right-panel `Text` & `Subtitle` tabs | Displays typography & caption controls | Both populated with Font, Size, Presets, Format, Colors | Y | Y | Y | **PASS** | `03_tab_text_with_clip.png`, `03_tab_subtitle_with_clip.png` |
| CT-10 | `Clip → Speed/Duration…` & `Audio Gain…` | Opens Speed modal / disables Audio Gain on video | `Speed (0.1 - 4)` modal opened; `Audio Gain` showed `"Select an audio clip first"` | Y | Y | Y | **PASS** | `04_clip_speed_duration.png`, `04_clip_audio_gain.png` |
| CT-11 | `Window → Video Scopes` | Opens floating Video Scopes with live signal | Floating window opened, but Waveform/Parade/Vectorscope grids stayed blank | Y | Y | N | **PARTIAL** | `04_window_video_scopes.png` |
| CT-12 | `Help → About` | Opens About dialog | No dialog opened | Y | N | N | **FAIL** | `03_help_about.png` |
| CT-13 | `Export` (5s `Cat Silhouette` + `clip663.mp4`) | Exports valid `1920×1080` ~5s MP4 | Modal reported `"Exported ✓"` in `17,955 ms`, but `ffprobe` showed **4 frames (`0.133333 s`) at `320×240`** (`33,109` B) | Y | Y | N | **FAIL** | `05_basic_export_result.png` |
| CT-14 | `Color` Workspace | Displays current project clip metadata & scopes | Viewer showed `clip663.mp4` bars, but Clip Info showed hardcoded `cartesia_audio... 1080×1920 @ 24fps` | Y | Y | N | **PARTIAL** | `07_color_ws_with_media.png` |
