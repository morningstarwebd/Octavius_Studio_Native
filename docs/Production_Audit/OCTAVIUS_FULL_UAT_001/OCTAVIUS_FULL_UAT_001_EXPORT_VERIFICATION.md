# OCTAVIUS_FULL_UAT_001 — EXPORT VERIFICATION

**Target Output Directory:** `%TEMP%\native-export\`  
**Test Project:** `OCTAVIUS_FULL_UAT_001` (fresh project with `T1`, `V2`, `V1` clips)

---

## 1. Export Settings Inspected

- **Format selector:** `MP4` (`09_export_popover.png`)
- **Action buttons:** `Export` (`0.917, 0.19`), `Cancel` (`0.5, 0.614`)

---

## 2. Export Execution & Output Inspection

| Run | Configuration | Expected Output | Actual Behaviour | `%TEMP%\native-export\` Delta | Status | Evidence |
|---|---|---|---|---|---|---|
| **EXP-RUN-01** | `MP4` on fresh project `OCTAVIUS_FULL_UAT_001` | Progress 0%→100% and valid `.mp4` written | Hung at `0% Preparing export...` after 5s | 0 new files (count remained 4 prior files) | **FAIL** (`DEF-002`) | `09_export_clicked.png`, `09_export_after5s.png` |
| **EXP-RUN-02** | Click `Cancel` during hung export | Export cancels and modal closes | Modal closed cleanly; app remained responsive | 0 new files | **PASS** | `09_export_cancelled.png` |

---

## 3. Media Player / `ffprobe` Verification

- Because `EXP-RUN-01` produced **no output file** (due to `DEF-001` / `DEF-002`), `ffprobe` and media-player verification of exported video/audio streams could not be performed on `OCTAVIUS_FULL_UAT_001`.
- Pre-existing test media inputs were verified via `ffprobe` prior to testing (`qualA_720p30.mp4`: 1280×720@30fps H.264 + AAC 48kHz; `qualB_480p24.mp4`: 640×480@24fps; `qualC_720p60.mp4`: 1280×720@60fps; `qualD_tone.wav`: PCM s16le 48kHz; `speech.mp3`: MP3 24kHz).
