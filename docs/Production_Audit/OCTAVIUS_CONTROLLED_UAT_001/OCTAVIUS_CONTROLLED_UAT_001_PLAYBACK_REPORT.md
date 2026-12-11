# OCTAVIUS_CONTROLLED_UAT_001 — PLAYBACK REPORT

1. **Source Monitor (`clip663.mp4` / `f12-h264-probe.mp4`):**
   - Dragging `f12-h264-probe.mp4` into Source Monitor loaded `00:00:01:00`, `Frame 0 / 10`.
   - Frame stepping (`Next Frame`), `Set In` (`00:00:00:03`), `Set Out` (`00:00:00:07`), `Go to In`, `Clear In/Out`, and `Add Marker` updated Source timecode accurately.
   - `Insert (,)` / `Overwrite (.)` remained disabled while `Extract video only` spun indefinitely (**DEF-005**).
2. **Program Monitor Synchronization & Playback:**
   - **Drag-to-timeline defect (DEF-001):** Dragging `clip663.mp4` onto `V1` in a fresh project left `"The native project has no timeline yet, so playback cannot start."`
   - **Double-click add (`clip663.mp4`):** Synced native timeline; `"Buffering preview..."` cleared in **`677 ms`** (`02_clip_added_buffered.png`).
   - **3.0s Playback Measurement:** Starting at `00:00:00:00`, playing for `3,109 ms` wall-clock advanced to `00:00:02:16` (`2.533 s`, burned-in `Frame 76`, **`0.815×` realtime**; `576 ms` startup/lag deficit). Burned-in frame counter matched Program Monitor timecode exactly (`02_playback_after_3s.png`).
   - **Per-frame delivery telemetry:** `NOT MEASURED` (no exposed dropped-frame counter in UI/CDP).
3. **Pre-bake (`Sequence → Render Previews In-to-Out`):**
   - `cache\preview-render\v1\index.json` remained at `0` entries (`0` bytes parsed) before and `7,374 ms` after invocation (`02_prebake_after7s.png`) — `INCONCLUSIVE` (no In/Out bracket was visible on the scrolled ruler).
