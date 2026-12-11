# OCTAVIUS_CONTROLLED_UAT_001 — TIMELINE STRESS REPORT

**Script:** `controlled_stress_test.mjs` (`task-371.log`)  
**Media Used:** `clip663.mp4` (`320×240@30fps`), `vd6s.net...1080p60 HDR.mp4` (`1920×1080@60fps`), `Cat Silhouette in Golden Magnifier.png` (`1254×1254@25fps`).

| Workload | Batch Ops | Batch Time (ms) | Zoom Round-Trip (ms) | Seek Latency (ms) | Host WS (MB) | Host Private Mem (MB) | Tree WS (MB) | Host CPU (s) | DOM Nodes | Timeline Duration |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| **W1_Light** | +Cat + 3 splits | 1,234 | 562 | 110 | 206.9 | 729.6 | 825.3 | 139.62 | 1,338 | `00:11:08:00` |
| **W2_Moderate** | +vd6s 1080p60 + 10 splits | 3,817 | 173 | 88 | 1,214.5 | 2,722.3 | 1,564.7 | 144.30 | 1,337 | `00:22:10:26` |
| **W3_Heavy** | +Cat + 15 splits | 4,551 | 632 | 105 | 130.6 | 4,419.4 | 258.6 | 147.62 | 1,341 | `00:22:15:26` |
| **W4_VeryHeavy** | +20 splits | 4,265 | 132 | 48 | 312.1 | 4,419.4 | 562.9 | 147.62 | 1,341 | `00:22:15:26` |
| **W5_Endurance** | Interrupted by server restart | NOT MEASURED | — | — | — | — | — | — | — | — |

**Key Bottleneck (DEF-009):** Adding `1080p60 HDR` media (`vd6s.net`) in `W2_Moderate` and splitting in `W3_Heavy` drove `OctaviusStudio.exe` Private Memory from `729.6 MB` to **`4,419.4 MB`** (`+3,689.8 MB`), causing Windows to trim working set (`1,214.5 MB` → `130.6 MB`). UI responsiveness (`seekMs: 48–110 ms`, `zoomMs: 132–632 ms`) remained intact with zero crashes through `W4`.
