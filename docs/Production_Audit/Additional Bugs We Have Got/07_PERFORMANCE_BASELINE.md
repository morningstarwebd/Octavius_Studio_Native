# Performance Baseline — UAT-001 (raw values; see Evidence)

| Category | Metric | Measurement | Samples | Method | Limitation |
|---|---|---:|---:|---|---|
| Startup | Endpoint ready | 2.5 s | 1 | CDP poll | Endpoint ≠ usable UI |
| Startup | Usable UI (session restore) | <30 s | 3 launches | Screenshot | Includes restore buffering |
| Media | Import 41 MB screen rec: file copy | ~1 s (02:02:22→23) | 1 | Asset-store timestamps | Listing lag ≤180 s unmeasured precisely |
| Media | Import 454 MB ai.mp4: listed | ≤15 s | 1 | UIA poll + file timestamps (copy 02:06:32–34) | Upper bound only |
| Media | Audio extraction (placement) | vd6s/ai: never completed (crash ~10 s); clip663: assets present (extraction on placement) | 3 placements | WAV asset appearance + A1 waveform | Timing for successful path bounded by poll intervals |
| Source | Load (drag clip663) | <3 s to first frame | 3 | Screenshot | — |
| Timeline | Split | <1 s visual | 2 | Toolbar button | — |
| Timeline | Duplicate (menu) | <1 s ×3 | 3 | UIA invokes | Shortcut path no-op observed |
| Timeline | Zoom | <1 s visual | many | UIA buttons | — |
| Timeline | Seek | <1 s visual (ruler) | many | CDP clicks | — |
| Playback | Advance vs wall | ≈1.00× over 326 s playhead (testsrc region) | 1 long + PRG-05 30 s | Pause-screenshot timecodes | No frame-interval/drop telemetry exposed |
| Memory | Main WS / tree | 180 MB / ≈302 MB (+WebView2 122 MB) | 1 stress sample + export sample 159 MB main | Get-Process/CIM | GPU process memory not sampled |
| CPU | Export cumulative | 861 s CPU by export end | 1 | Process CPU | Not a % utilization |
| Save | Save As 22-min timeline | <6 s (484,636 B file) | 1 | File timestamps | — |
| Reopen | Open saved project | ~10 s to restored timeline | 1 | Screenshot | Buffering overlay present |
| Export | 40,077 frames (1335.9 s @320×240) | ~19 min wall; segment rates ~160 fps (testsrc) → ~20 fps (AV1 SW) | 1 | Dialog frame counters + timestamps | Single run; dims tiny (320×240) |
| Export | Output validation | PASS container; matte/adj black (defect) | 1 | ffprobe + frame extracts + pixel means | — |

Frame intervals p50/p95/p99, drop counts, seek-to-frame latency: **UNAVAILABLE** — no exposed telemetry; not inferred from screenshots.
