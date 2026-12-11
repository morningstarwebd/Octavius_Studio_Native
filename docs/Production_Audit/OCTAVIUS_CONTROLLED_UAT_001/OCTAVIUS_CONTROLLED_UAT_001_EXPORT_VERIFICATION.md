# OCTAVIUS_CONTROLLED_UAT_001 — EXPORT VERIFICATION

**Output Directory:** `%TEMP%\native-export\`  
**FFprobe Binary:** `C:\Program Files (x86)\OctaviusStudio\ffprobe.exe`

| Run | Sequence | Elapsed (ms) | UI Status | Output File | Size (B) | FFprobe Video | FFprobe Audio | FFprobe Duration | Verdict |
|---|---|---:|---|---|---:|---|---|---|---|
| **EXP-01 (Basic)** | `Cat Silhouette` (5s) + prior `clip663.mp4` state | 17,955 | `Exported ✓` (`05_basic_export_result.png`) | `7bbd67ac-9d3e-47db-ba39-8f1ca743667c.mp4` | 33,109 | `h264`, `320×240`, `30/1 fps`, **`4` frames** | `aac`, `48000 Hz`, `2 ch`, `8` frames | **`0.133333 s`** | **FAIL (DEF-002)** |
| **EXP-02 (22-min prior)** | `clip663.mp4` + `T1` | Cancelled at 5s | `0% Loading fonts... Decoding audio` | `audio-stream-08f1e9af...f32le` (`0` B) | 0 | — | — | — | **PASS (Cancel)** |

- **Medium & Largest-Stable Exports:** Not completed because **EXP-01** already demonstrated a critical P1 truncation defect (`4` frames / `0.133333 s` at `320×240` despite `"Exported ✓"`), and **DEF-009** pushed private memory to `4.4 GB` under `W3`/`W4`.
- **FFprobe Evidence:** [basic_export_ffprobe.json](file:///D:/Octavius_Studio_Native/docs/Production_Audit/OCTAVIUS_CONTROLLED_UAT_001/EVIDENCE/ffprobe/basic_export_ffprobe.json)
