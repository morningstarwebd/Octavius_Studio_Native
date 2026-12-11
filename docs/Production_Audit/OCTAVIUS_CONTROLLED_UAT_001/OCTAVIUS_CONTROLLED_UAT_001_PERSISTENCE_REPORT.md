# OCTAVIUS_CONTROLLED_UAT_001 — PERSISTENCE REPORT

1. **Session Auto-Restore on Relaunch:** After `OctaviusStudio.exe` was terminated by a server restart and relaunched (`task-375`), `07_relaunch_restored.png` confirmed that the app **automatically restored** the active session (`V1`: `clip663.mp4`, `A1`: `clip663.mp4`, `Cat Silhouette` selected, and `Exported` modal state).
2. **Project Name Persistence (DEF-003):** `File → New → Project…` name (`OCTAVIUS_CONTROLLED_UAT_001`) did not populate `Project Settings → General → Project name` (`Untitled video`), and editing it + clicking `OK` did not persist.
3. **`Ctrl+S` / `autosave.octproj`:** Pressing `Ctrl+S` on an unsaved fresh project did not update `%LOCALAPPDATA%\OctaviusStudio\projects\autosave.octproj` (timestamp remained `9/15/2026 12:04:22 AM`, `3,003` bytes).
4. **`File → Open Project…` / `File → Save As…`:** `BLOCKED` in this non-interactive Window Station (`EnumWindows` = 0, native OS file dialogs unreachable).
