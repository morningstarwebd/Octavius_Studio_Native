# OCTAVIUS_FULL_UAT_001 — DEFECT REGISTER

---

## DEF-001 — Dragging clip onto V1 in fresh project fails to sync native timeline (Playback blocked)
- **Feature & Panel:** Program Monitor / Timeline
- **Exact Control Name:** Timeline `V1` drop target & Program Monitor `Play`
- **Initial State:** Fresh project `OCTAVIUS_FULL_UAT_001` created via `File → New → Project…`
- **Preconditions:** Empty timeline after New Project confirmation.
- **Reproduction Steps:**
  1. Drag `clip663.mp4` from Media panel (`0.08, 0.83`) onto Timeline (`0.45, 0.85`).
  2. Click ruler (`0.49, 0.79`) to seek to `00:00:02:08`.
  3. Click Program Monitor `Play` (`0.2916, 0.5855`), wait 2s, click `Pause`.
- **Expected Behaviour:** Native timeline is created with `clip663.mp4`, Program Monitor renders the frame at `00:00:02:08`, and playback advances the playhead.
- **Actual Behaviour:** Program Monitor displays `"The native project has no timeline yet, so playback cannot start."` and playhead stays frozen at `00:00:02:08`. (Note: double-clicking `clip663.mp4` later cleared the message to `"Buffering preview..."`, though playback still remained frozen at `00:00:01:15`.)
- **Severity:** **P1 — High**
- **Reproducibility:** 100% (observed across multiple operations in fresh project)
- **Evidence:** `06_timeline_drag_clip663.png`, `06_program_seek.png`, `06_program_after_play.png`, `10_after_play.png`
- **Affects Project / Export:** Yes — blocks preview playback and export (see DEF-002).

---

## DEF-002 — Export hangs indefinitely at `0% Preparing export...` on fresh project
- **Feature & Panel:** Export Popover / Export Modal
- **Exact Control Name:** `Export` (`0.9721, 0.0284`) → `Export` (`0.917, 0.19`)
- **Initial State:** Fresh project `OCTAVIUS_FULL_UAT_001` with `T1`, `V2`, `V1` clips on UI timeline.
- **Reproduction Steps:**
  1. Click `Export` in top-right bar.
  2. Keep `MP4` format and click `Export`.
  3. Wait 5 seconds and inspect `%TEMP%\native-export\`.
- **Expected Behaviour:** Export progresses from 0% to 100% and writes a valid `.mp4` file to `%TEMP%\native-export\`.
- **Actual Behaviour:** Progress modal remains stuck at `0% Preparing export...` with 0 new files created in `%TEMP%\native-export\`. Clicking `Cancel` cleanly dismisses the dialog.
- **Severity:** **P1 — High**
- **Reproducibility:** 100%
- **Evidence:** `09_export_popover.png`, `09_export_clicked.png`, `09_export_after5s.png`, `09_export_cancelled.png`
- **Affects Project / Export:** Yes — blocks MP4 output generation.

---

## DEF-003 — New Project name & Project Settings `Project name` edits do not persist
- **Feature & Panel:** File → New → Project… / Project Settings → General
- **Exact Control Name:** `Name` input / `Project name` input (`0.45, 0.485`) / `OK` button (`0.598, 0.61`)
- **Reproduction Steps:**
  1. Create a new project named `OCTAVIUS_FULL_UAT_001`.
  2. Open `File → Project Settings`. Observe `Project name` still says `Untitled video`.
  3. Change `Project name` to `OCTAVIUS_FULL_UAT_001`, click `OK`, and reopen `File → Project Settings`.
- **Expected Behaviour:** `Project name` displays `OCTAVIUS_FULL_UAT_001`.
- **Actual Behaviour:** `Project name` reverts to `Untitled video`. Additionally, clicking the `Scratch Disks` tab (`0.46, 0.42`) did not switch away from `General`.
- **Severity:** **P1 — High**
- **Reproducibility:** 100%
- **Evidence:** `03_new_project_named.png`, `03_project_settings.png`, `03_proj_settings_scratch.png`, `03_proj_settings_verify.png`

---

## DEF-004 — Media row `+` button removes asset from media bin instead of adding to timeline
- **Feature & Panel:** Media Panel
- **Exact Control Name:** Asset row `+` button (`0.2344, 0.7779`)
- **Reproduction Steps:**
  1. In Media panel List view, click the `+` icon on `f12-h264-probe.mp4` (`0.2344, 0.7779`).
- **Expected Behaviour:** `f12-h264-probe.mp4` is added to the timeline.
- **Actual Behaviour:** Toast displays `"Removed from media bin"` and `f12-h264-probe.mp4` disappears from `VIDEOS (3)` → `VIDEOS (2)`.
- **Severity:** **P2 — Medium**
- **Reproducibility:** Observed once (on `f12-h264-probe.mp4`)
- **Evidence:** `06_timeline_two_videos.png`

---

## DEF-005 — Source Monitor `Insert (,)` / `Overwrite (.)` remain disabled while `Extract video only` spins
- **Feature & Panel:** Source Monitor
- **Exact Control Name:** `Insert ,` (`0.0683, 0.5819`), `Overwrite .` (`0.1123, 0.5819`), `Extract video only` (`0.1705, 0.5819`)
- **Reproduction Steps:**
  1. Drag `f12-h264-probe.mp4` into Source Monitor.
  2. Set In (`00:00:00:03`) and Out (`00:00:00:07`), click `Go to In`.
  3. Click `Insert ,` (`0.0683, 0.5819`).
- **Expected Behaviour:** Marked range is inserted into the timeline.
- **Actual Behaviour:** `Insert` and `Overwrite` remain disabled, `Extract video only` displays a continuous spinner, and no clip is added to the timeline.
- **Severity:** **P2 — Medium**
- **Reproducibility:** 100% on `f12-h264-probe.mp4`
- **Evidence:** `05_source_insert.png`, `05_source_insert_after2s.png`

---

## DEF-006 — Top-bar `Undo` button & `Ctrl+Z` fail to undo timeline clip deletion
- **Feature & Panel:** Top Bar / Edit History / Timeline
- **Exact Control Name:** `Undo` arrow (`0.1228, 0.0284`) / `Ctrl+Z`
- **Reproduction Steps:**
  1. Duplicate `clip663.mp4 (1)` to `V2`.
  2. Delete `clip663.mp4 (1) (copy)` from `V2`.
  3. Click top-bar `Undo` (`0.1228, 0.0284`), then press `Ctrl+Z`.
- **Expected Behaviour:** `clip663.mp4 (1) (copy)` is restored on `V2`.
- **Actual Behaviour:** Clicking top-bar `Undo` had no effect; pressing `Ctrl+Z` undid the previously cleared Media panel Search input (`f12` reappeared) instead of the timeline deletion.
- **Severity:** **P2 — Medium**
- **Reproducibility:** 100%
- **Evidence:** `08_timeline_delete.png`, `08_timeline_undo.png`, `08_timeline_ctrl_z.png`

---

## DEF-007 — Stale timeline duration after New Project & unresponsive `Sequence Settings...`
- **Feature & Panel:** Program Monitor / `Sequence` Menu
- **Exact Control Name:** Program Monitor duration readout & `Sequence → Sequence Settings...`
- **Actual Behaviour:** After `File → New → Project…` cleared the timeline, Program Monitor still displayed `00:00:00:00 / 00:11:37:00` (`03_new_project_created.png`). Clicking `Sequence → Sequence Settings...` did not open any dialog (`03_sequence_settings.png`).
- **Severity:** **P2 — Medium**
- **Evidence:** `03_new_project_created.png`, `03_sequence_settings.png`

---

## DEF-008 — `"Starting the browser..."` status text overlaps Program Monitor overlays
- **Feature & Panel:** Program Monitor
- **Actual Behaviour:** `"Starting the browser..."` text persists near the bottom-left of the Program Monitor and overlaps `"Buffering preview..."` and `"The native project has no timeline yet, so playback cannot start."`
- **Severity:** **P3 — Low**
- **Evidence:** `06_program_seek.png`, `10_before_play.png`
