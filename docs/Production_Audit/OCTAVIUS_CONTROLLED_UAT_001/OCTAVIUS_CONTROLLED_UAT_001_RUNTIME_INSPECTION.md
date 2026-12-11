# OCTAVIUS_CONTROLLED_UAT_001 — RUNTIME INSPECTION

## 1. Installed Executable & Repository Verification
- **Executable Path:** `C:\Program Files (x86)\OctaviusStudio\OctaviusStudio.exe`
- **File Size:** `102,018,048` bytes (`LastWriteTime: 12/11/2026 7:10:12 PM`)
- **VersionInfo:** `ProductName: Octavius Studio`, `ProductVersion: 0.1.0`, `FileVersion: 0.1.0`, `CompanyName: octavius`
- **Repository (`D:\Octavius_Studio_Native`):** `apps/editor-ui/package.json` (`next: ^16.0.7`, `react: ^19.0.0`), `apps/desktop/src-tauri/tauri.conf.json` (`productName: "Octavius Studio"`, `version: "0.1.0"`).

## 2. Process Tree & Memory (Observed at `12/12/2026 12:19:05 AM`)
- **Host Process:** `OctaviusStudio.exe` PID `42804` (`WS: 210.6 MB` initial; `206.9 MB`–`1,214.5 MB` WS / `729.6 MB`–`4,419.4 MB` Private Memory during stress).
- **WebView2 Child Tree (`msedgewebview2.exe`):** PIDs `7528` (`80.3 MB`), `37744` (`11.3 MB`), `35340` (`110.8 MB`), `36456` (`35.9 MB`), `23156` (`19.2 MB`), `31400` (`185.7 MB`), `38908` (`24.1 MB`).
- **Display & Viewport:** Primary screen `1536×864`; CDP CSS viewport `1540×844`.

## 3. Bundled Media & Engine Subsystems (`C:\Program Files (x86)\OctaviusStudio\`)
- **Present in Installed App:** `ffmpeg.exe` (`101,897,728` B), `ffprobe.exe` (`101,692,928` B), `avcodec-61.dll`, `avformat-61.dll`, `avfilter-10.dll`, `avutil-59.dll`, `gstreamer-1.0.dll`, `ges-1.0.dll`, `gstd3d11-1.0.dll`, `gstd3d12-1.0.dll`, `dav1d.dll`, `gstreamer-runtime\`.
- **Initialized & Exercised:** WebView2 UI, native decoder/preview pipeline (`clip663.mp4` rendered), native export pipeline (`7bbd67ac-9d3e-47db-ba39-8f1ca743667c.mp4` written to `%TEMP%\native-export\`).

## 4. AppData, Cache & Runtime Console Errors
- **AppData (`%LOCALAPPDATA%\OctaviusStudio\`):** `assets\`, `cache\`, `logs\` (empty), `projects\autosave.octproj` (`3003` B, `9/15/2026`), `settings\`, `updates\`.
- **Preview Cache (`cache\preview-render\v1\index.json`):** `277,522` bytes, `0` active entries observed before/after `Render Previews In-to-Out`.
- **WebView2 Console Errors Captured (CDP `Runtime.enable`):**
  - `18:55:46.064Z`: `Uncaught` exception
  - `18:55:46.067Z`: `[Snapshot] Invalid clip state detected` (triggered during timeline/snapshot operations)
