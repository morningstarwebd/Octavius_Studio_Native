# Export and Media Validation — UAT-001

## Export run (UI, this campaign)
- Initiated via Export button → popover (MP4 only + Export; no resolution/fps/range controls exposed).
- In/Out points set (Shift+I at ~0 s, Shift+O at ~60 s) were **ignored**: dialog rendered Frame 16220/40077 → 39390/40077 (full 22:15:22 timeline at 30 fps = 40,077 frames).
- Phases observed: "Loading fonts… / Decoding audio" (0%) → "Rendering frames…" → done; output `%TEMP%\native-export\0d41a7dd-4655-48ff-aea0-ecdc797c0e82.mp4`, 180,477,220 B.

## Output inspection (ffprobe + extracted frames)
| Property | Value |
|---|---|
| Duration | 1335.9 s (22:15.9) |
| Video | h264, 320×240, 30/1 fps (project settings dims; sequence FPS was 25 — export used 30) |
| Audio | AAC, 48 kHz, 2 ch (full duration; clip663 audio present, vd6s segment silent because no A1 clip was placed) |
| Frame @30 s (clip663) | Renders (avg RGB 121,124,125) |
| Frame @840 s (vd6s) | Renders (avg 170,172,179) — pale ocean/sky content present |
| Frame @1327 s (Adjustment Layer segment) | **Pure black (0,0,0)** — DEF-UAT-02 |
| Frame @1332 s (Color Matte #3B82F6 segment) | **Pure black (0,0,0)** — DEF-UAT-02 |

## Prior-session comparison
PRG-05 re-verification export (670.6 s, 1280×720, caption burned in/out correctly) remains valid evidence that the export pipeline can produce correct output for ordinary video+caption timelines. This campaign's export additionally proves full-timeline rendering of the current project but exposes matte/adjustment black segments and in/out ignoring.

## External player
ffplay verification was performed in the PRG-05 session on its export; this campaign verified output via ffprobe + frame extraction + pixel statistics instead (no separate-player run this session — noted limitation).
