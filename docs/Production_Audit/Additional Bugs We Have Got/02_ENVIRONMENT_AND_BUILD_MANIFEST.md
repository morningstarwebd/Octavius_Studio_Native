# Environment and Build Manifest — OCTAVIUS-IND-UAT-001

| Item | Value |
|---|---|
| Executable | `C:\Program Files (x86)\OctaviusStudio\OctaviusStudio.exe` |
| Size / timestamps | 102,018,048 B; created/modified 2026-12-11 19:10:12 |
| FileVersion / ProductVersion | 0.1.0 / 0.1.0 (ProductName "Octavius Studio", Company "octavius") |
| Signature | NotSigned (Authenticode Status: NotSigned) |
| OS | Microsoft Windows 11 Home Single Language, 10.0.26300 (Build 26300), 64-bit |
| CPU | Intel Core i5-10300H @ 2.50 GHz, 4 cores / 8 logical |
| RAM | 8 GB physical (single stick reported) |
| GPU | NVIDIA GeForce GTX 1650 (driver 32.0.16.1091); Intel UHD Graphics (30.0.100.9805) |
| Disk | Micron_2210 512 GB NVMe; C: free 28,846,211,072 B at manifest time |
| Display | 1920×1080 physical; app window maximizes ~1925×1055 phys client, WebView viewport 1540×844 CSS (DPI 1.25) |
| Process tree | OctaviusStudio.exe → msedgewebview2.exe child (observed WS ~122 MB during stress sample) |
| Startup | Process start → CDP page responsive 2.5 s (endpoint poll); usable UI with embedded frontend <30 s incl. session restore |
| Interaction method | Windows UI Automation InvokePattern for buttons/menus/dialogs; CDP Input mouse/key events for canvas/timeline gestures (no JavaScript evaluation, no IPC state creation); screenshots via CDP Page.captureScreenshot (observation only) |
| Test workspace | `%USERPROFILE%\Documents\Octavius_Independent_UAT_001\` (Media/Projects/Exports/Evidence/Measurements/Logs/Reports) |
| FFmpeg | `C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin\` (ffprobe/ffmpeg/ffplay) for external media inspection |

## Media manifest (provenance recorded; SHA-256 verified where noted)
| File | Source path | Size | Codec / res / fps / dur | Origin |
|---|---|---|---|---|
| vd6s…1080p60 HDR.mp4 | Downloads | 429,404,151 | AV1 1920×1080 59.94, AAC 44.1k, 662.9 s | Downloaded (filename-identifiable); SHA256 6CD86C35…F647F |
| ai.mp4 | Downloads\Documents | 453,894,334 | H264 1920×1080 30, AAC 48k, 762.0 s | User-owned download; SHA256 031B4787…5C1D1 |
| cartesia_audio_…18_51_20+05_30.mp4 | Downloads | 8,078,318 | H264 720×1280 29.97, AAC 48k, 9.1 s | User-owned; SHA256 B98578CF…FD1EC |
| Screen Recording 2026-12-07 182345.mp4 | Videos\Screen Recordings | 41,626,573 | H264 1918×870 30, AAC 48k, 47.0 s | User screen recording; SHA256 C54EB363…A178 |
| cartesia WAVs (several) | Downloads | ~1–2.3 MB each | PCM WAV (speech) | User-owned TTS audio |
| clip663.mp4 (library) | Project asset store copy | 29.4 MB displayed | 320×240 30 fps testsrc, 663 s | Generated test pattern (project store) |
| Cat Silhouette…png (library) | Project asset store | 544 KB displayed | 1254×1254 image | Library asset |

No synthetic media was passed off as original footage; generated testsrc
(clip663) is labelled as such wherever used.
