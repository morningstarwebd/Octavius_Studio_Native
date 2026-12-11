# Persistence and Cross-Panel Regression — UAT-001

## Save / reopen (verified by file inspection, not timestamps alone)
- **Save As** via File▸Save As… → native dialog → `Projects\UAT001_Baseline.octavius` (484,636 B JSON).
- File content grep: clip663×14, vd6s×7, ai.mp4×2, Screen Recording×2, "UAT CAPTION"×1, Levels×2, Adjustment×3, Color Matte×2 — timeline assets/effects/caption persisted.
- **Project name FAIL**: JSON `"name": "Untitled Project"` despite New Project name "UAT001 Baseline" and Settings showing 320×240@25 applied. (DEF-UAT-03)
- **Reopen** via File▸Open Project…: timeline restored exactly (total 22:15:22, S1 caption segment, V2 (1) sliver with (2) deleted per redo state at save time) — B83.
- **Ctrl+S / autosave**: legacy `%LOCALAPPDATA%\OctaviusStudio\projects\autosave.octproj` mtime unchanged (Sep 15) — that file is not the live store (live projects under Roaming\studio.octavius.editor\projects\). Ctrl+S effect on live store not isolated this campaign.
- **Session restore across crashes**: both crash relaunches restored the pre-crash committed timeline (vd6s placement retained after crash #1; ai placement lost after crash #2 because drop hadn't committed before crash).

## Cross-panel regression observations
- Import → Source (drag) → Program: works (clip663 frame correct in both).
- Timeline edit → Program: split/delete/undo/redo/dup reflected in Program timecode and frame (gap correctly black after delete-redo).
- Effects → Program: Levels applied (params exposed); frame visual unchanged at defaults (identity). Position X keyframes move clip off-frame (1447px → black Program at that playhead) — interpolation verified via Curve + value readout.
- Caption → Program: caption renders large at playhead; custom text enters via Subtitle editor.
- Sequence FPS 30→25 → Timeline: clips/duration preserved; ruler timecode base changed; new preview profile chunks auto-committed during buffering.
- Export vs timeline: export content matches timeline order (clip663 → vd6s → adjustment → matte) except matte/adjustment render black (DEF-UAT-02) and vd6s segment has no audio (no A1 clip placed — drag-drop video-only + crash).
- Known inconsistency: UI click-seek vs selection (clip-body click seeks; selection via click inconsistent by zoom/track) contributed to several inconclusive ops (trim/move/transition).
