# OCTAVIUS_FULL_UAT_001 — TIMELINE STRESS REPORT

**Script:** `stress_test.mjs` (CDP `Input.dispatchMouseEvent` real input pipeline)  
**Target:** Installed `OctaviusStudio.exe` running `OCTAVIUS_FULL_UAT_001` (`V1`, `V2`, `T1` tracks)

---

## 1. Progressive Workload Results

| Workload | Operations Executed | Total Batch Time (ms) | Zoom In/Out Round-Trip (ms) | `OctaviusStudio.exe` Working Set (MB) | Cumulative CPU (s) | DOM Node Count | Observed Stability | Evidence |
|---|---|---:|---:|---:|---:|---:|---|---|
| **Workload 1 — Basic** | 4 adds + 2 splits + seeks | 1243 | 85 | 123.0 | 28.61 | 1008 | Stable, responsive | `11_stress_w1.png` |
| **Workload 2 — Medium** | +10 adds + 5 splits + seeks | 2983 | 83 | 122.9 | 28.62 | 1039 | Stable, responsive | `11_stress_w2.png` |
| **Workload 3 — Large** | +15 adds + 7 splits + seeks | 4518 | 112 | 123.0 | 28.64 | 1085 | Stable, responsive | `11_stress_w3.png` |
| **Workload 4 — High-Density** | +18 adds + 9 splits + seeks | 5461 | 94 | 123.0 | 28.67 | 1135 | Stable, dense `T1` clips | `11_stress_w4.png` |
| **Workload 5 — Endurance** | 20 rapid seek + zoom ops | 2928 | — | 122.9 | 28.69 | 1071 | Zero crashes or freezes | `11_stress_w5_endurance.png` |

---

## 2. Observations & Measurement Limits

- **UI Responsiveness:** Timeline UI remained consistently responsive through all 5 workloads (`83–112 ms` for a Zoom In + Zoom Out round-trip; `~146 ms` average per seek+zoom op in Workload 5).
- **Memory & CPU:** The main `OctaviusStudio.exe` Rust host process held steady at `122.9–123.0 MB` Working Set (`+0.08 s` CPU across the entire stress run). (Note: WebView2 renderer child processes hold separate DOM/JS memory; DOM node count grew linearly from `1008` to `1135` without runaway leaks.)
- **Frame Delivery Instrumentation:** Playback frame delivery / dropped-frame rate under stress could **not** be measured because Program Monitor playback on the fresh project remained blocked (`DEF-001` / `"Buffering preview..."`).
