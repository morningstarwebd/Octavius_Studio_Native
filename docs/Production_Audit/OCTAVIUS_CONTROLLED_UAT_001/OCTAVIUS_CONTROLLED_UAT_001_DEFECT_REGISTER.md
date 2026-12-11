# OCTAVIUS_CONTROLLED_UAT_001 — DEFECT REGISTER

## Confirmed Defects

- **DEF-001 (P1 — High, Program Monitor / Timeline):** Dragging a clip onto `V1` in a fresh project populates the UI timeline without creating the native timeline (`"The native project has no timeline yet, so playback cannot start."`). Reproduced 2×.
- **DEF-002 (P1 — High, Export):** Basic export reported `"Exported ✓"` in `17,955 ms`, but `ffprobe.exe` verified a truncated **4-frame (`0.133333 s`) MP4 at `320×240`** (`33,109` B) (`7bbd67ac-9d3e-47db-ba39-8f1ca743667c.mp4`).
- **DEF-003 (P1 — High, Project Settings):** `New Project` name (`OCTAVIUS_CONTROLLED_UAT_001`) does not populate `Project Settings → General → Project name` (`Untitled video`), and editing it + `OK` does not persist; `Scratch Disks` tab does not switch. Reproduced 2×.
- **DEF-009 (P1 — High, Memory / Performance):** Adding `1080p60 HDR` (`vd6s.net`) in `W2_Moderate` and splitting in `W3_Heavy` spiked `OctaviusStudio.exe` Private Memory from `729.6 MB` (`W1`) → `2,722.3 MB` (`W2`) → **`4,419.4 MB`** (`W3`/`W4`).
- **DEF-004 (P2 — Medium, Media Panel):** Clicking `+` on `f12-h264-probe.mp4` triggered `"Removed from media bin"` instead of adding to timeline.
- **DEF-005 (P2 — Medium, Source Monitor):** `Insert (,)` / `Overwrite (.)` remained disabled while `Extract video only` spun indefinitely on `f12-h264-probe.mp4`.
- **DEF-006 (P2 — Medium, Undo/Redo):** Top-bar `Undo` failed to restore a deleted clip; `Ctrl+Z` undid Media Search input instead.
- **DEF-007 (P2 — Medium, Sequence / Project):** Stale duration (`00:11:37:00` / `00:22:07:15`) remained in Program Monitor after `New Project` (reproduced 2×); `Sequence → Sequence Settings...` did not open a dialog.
- **DEF-008 (P3 — Low, Program Monitor):** `"Starting the browser..."` status text overlapped Program Monitor overlays.
- **DEF-010 (P3 — Low, Help / Color / Scopes):** `Help → About` was a no-op; `Window → Video Scopes` rendered blank grids; `Color` workspace Clip Info displayed hardcoded placeholder (`cartesia_audio... 1080×1920 @ 24fps`).

## Inconclusive / Conflicting / Environmental
- **INCONCLUSIVE:** `Sequence → Render Previews In-to-Out` (`index.json` remained `0` entries; In/Out bracket not visible on scrolled ruler).
- **ENVIRONMENTAL FAILURE (BLOCKED):** Native OS `Open` / `Save As` file dialogs (`Import`, `Open Project...`, `Save As...`) unreachable in non-interactive Window Station (`EnumWindows` = 0).
- **CONFLICTING EVIDENCE:** Prior `PRG-05` produced a full-length MP4 (`0bc54fc6...mp4`, `136 MB`), whereas `OCTAVIUS_CONTROLLED_UAT_001` `EXP-01` produced a 4-frame `320×240` MP4 (`33,109` B) — matching the prior `1-frame anomaly` noted in the handoff brief.
