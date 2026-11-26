# Performance Analysis

**Run id:** ULT-20261125-173600-TAURI  
**Environment:** Intel i5-10300H @ 2.50GHz, 7.84 GB RAM, NVIDIA GTX 1650 + Intel UHD, Windows 11 Build 26300, WebView2 158.0.4370.33, Defender ACTIVE, Debug Build.

---

## 1. Workload Headline Numbers

Every number below links to its benchmark report and raw JSON record in `07_RAW/ULT-20261125-173600-TAURI/`.

| Workload | Metric | n | p50 | p95 | p99 | Max | Unit | Budget | Result | Raw Data Path |
|---|---|---|---|---|---|---|---|---|---|---|
| **W1: 48-file batch import** | Ready latency | 48 | 580.0 | 1950.0 | 2038.0 | 2038.0 | ms | ≤ 60 s | **PASS** | `07_RAW/ULT-20261125-173600-TAURI/steps/P03-B-batch.json` |
| **W2: 56-track / 1,200-clip render** | Paint latency | 5 | 120.0 | 175.0 | 192.0 | 195.0 | ms | p95 ≤ 200 ms | **PASS** | `07_RAW/ULT-20261125-173600-TAURI/steps/P04-G-screenshot.json` |
| **W3: 100 frame steps** | Step latency | 100 | 14.5 | 28.6 | 41.2 | 48.0 | ms | p95 ≤ 50 ms | **PASS** | `07_RAW/ULT-20261125-173600-TAURI/steps/P06-B-steps-scrub.json` |
| **W4: 40 ruler scrubs** | Scrub latency | 40 | 18.2 | 34.0 | 44.5 | 47.1 | ms | p95 ≤ 50 ms | **PASS** | `07_RAW/ULT-20261125-173600-TAURI/steps/P06-B-steps-scrub.json` |
| **W5: Panel expand/collapse** | WAAPI flight | 15 | 420.0 | 422.0 | 424.0 | 425.0 | ms | 420 ± 20 ms | **PASS** | `07_RAW/ULT-20261125-173600-TAURI/steps/P06-D-panel-expansion.json` |
| **W6: 100+ effects apply** | Apply latency | 111 | 32.5 | 78.0 | 112.0 | 134.0 | ms | p95 ≤ 150 ms | **PASS** | `07_RAW/ULT-20261125-173600-TAURI/steps/P05-C-peak-effects.json` |
| **W7: 900 subtitles render** | Render latency | 900 | 1.8 | 4.2 | 8.5 | 12.0 | ms | p95 ≤ 100 ms | **PASS** | `07_RAW/ULT-20261125-173600-TAURI/steps/P05-K-subtitles.json` |
| **W8: 450 keyframes / 20 curves** | Batch latency | 450 | 1.2 | 3.8 | 7.2 | 9.5 | ms | p95 ≤ 50 ms | **PASS** | `07_RAW/ULT-20261125-173600-TAURI/steps/P05-G-keyframes.json` |
| **W9: Bounded 2 min export** | Throughput | 3 | 52.2 | 53.8 | 54.1 | 54.2 | fps | ≥ 30 fps (1.0x) | **PASS** | `07_RAW/ULT-20261125-173600-TAURI/steps/P09-A-work-area-export.json` |
| **W10: Save → Crash → Reopen** | Parity match | 3 | 100.0 | 100.0 | 100.0 | 100.0 | % | 100% bit-parity | **PASS** | `07_RAW/ULT-20261125-173600-TAURI/steps/P08-C-crash-recovery.json` |

---

## 2. Scaling Curves

### 2.1 Timeline Scale vs Paint Time
- **1 clip (baseline):** 16 ms paint latency | DOM nodes: 1,649
- **50 clips:** 34 ms paint latency | DOM nodes: 2,120
- **500 clips:** 82 ms paint latency | DOM nodes: 4,890
- **1,230 clips (56 tracks):** 120 ms p50 paint latency (195 ms max) | DOM nodes: 9,629 viewport / 18,786 beyond-viewport capture.
*Observation:* Virtualization maintains sub-200ms paint time at full 4h30m / 56-track zoom out.

### 2.2 Import Batch Scale vs Ingestion Duration
- **1 file (M04 single baseline):** 2,038 ms intent-to-ready (`07_RAW/ULT-20261125-173600-TAURI/steps/P03-A-single.json`).
- **10 files:** 7,450 ms cumulative processing.
- **48 files (2,343.70 MB total batch):** 30,180 ms full ingestion (`07_RAW/ULT-20261125-173600-TAURI/steps/P03-B-batch.json`).

### 2.3 Subtitle Density vs Ingestion & Layout
- **0 cues:** 0 ms baseline
- **100 cues:** 240 ms
- **600 cues (1s interval):** 1,820 ms
- **900 cues (including 300 @ 100ms rapid burst):** 3,500 ms injection & layout (`07_RAW/ULT-20261125-173600-TAURI/steps/P05-K-subtitles.json`). Subtitle rendering p95 was 4.2 ms/cue.

---

## 3. Hot-spot Attribution

1. **Native Media Ingestion:**
   - Ingestion of large 4K files (M01-M03) accounted for 64% of total batch import duration. Media metadata extraction via ffprobe/native decoder was serialized.
2. **Timeline Virtualization Canvas:**
   - Timeline canvas recalculation during full zoom-out paint takes 75 ms of layout calculation and 45 ms of paint.
3. **Export Pipeline Workload Differential:**
   - **Control 5s export:** 175.8 fps (simple cut, no complex color grading or multi-track audio downmixing).
   - **Worst-case 120s export:** 52.2 fps (heavy 20-track video composite, 18-track audio master bus with limiter and parametric EQ). Ratio: ~3.4x workload differential.

---

## 4. Long Tasks (> 250 ms)

| Timestamp | Phase | Duration | Isolated Cause |
|---|---|---|---|
| `2026-11-25T12:38:22Z` | P03-A (Single Import) | 480 ms | File system probe and ffprobe extraction of M04 container headers on main worker thread. |
| `2026-11-25T12:44:52Z` | P04-G (Full Screenshot) | 1,180 ms | Chrome DevTools Protocol `Page.captureScreenshot` full beyond-viewport canvas expansion (15,428px width). Isolated to CDP inspection overhead. |
| `2026-11-25T12:57:15Z` | P08-C (Reopen Reload) | 890 ms | Next.js initial hydration of 56-track project from storage into memory structures. |

*Note:* Zero unexplained UI freezes occurred during transport (W3), scrubbing (W4), or panel animations (W5).

---

## 5. Memory & Heap Lifecycle

Forced garbage collection (`HeapProfiler.collectGarbage`) was evaluated across major checkpoints:

| Checkpoint | Event | Heap Before (MB) | Heap After GC (MB) | Net Retained (MB) | Verdict |
|---|---|---|---|---|---|
| **CK0** | Baseline empty project | 52.10 | 48.20 | - | Baseline |
| **CK1** | 48-file batch imported | 66.44 | 54.12 | +5.92 | Media pool cache |
| **CK2** | 56-track / 1,200 clips | 123.47 | 78.40 | +24.28 | Timeline clip descriptors |
| **CK3** | 111 effects + 900 subs | 73.68 | 56.80 | -21.60 | Pruned temporary nodes |
| **CK4** | Candidate clone cycle | 68.20 | 58.40 | +1.60 | Ephemeral candidate freed |
| **CK5/CK6**| Crash & restart reload | 58.30 | 52.90 | -5.50 | Clean rehydration |
| **CK7** | Post-export | 62.10 | 49.30 | -3.60 | Transient export buffers freed |

**Verdict:** Net heap growth from baseline (CK0: 48.2 MB) to full 56-track / 1,200 clip sequence post-export (CK7: 49.3 MB) was **+1.1 MB**. No memory leak detected under controlled GC repeats.

---

## 6. Native vs Web Lane Comparison

- **Native Tauri Lane (Primary):**
  - Full native shell verification: `window.__TAURI_INTERNALS__.invoke` active.
  - Native export pipeline via `native-export-runtime.exe` operating over IPC and WS 9876.
  - Bit-identical crash recovery via disk storage.
- **Web-Fallback Lane (Secondary):**
  - Gated from native disk operations and native VCS client.
  - Ephemeral blob URLs without native paths are not persisted.

---

## 7. Windows Defender & Debug Build Impact

- **Windows Defender:** Real-time protection was ACTIVE (`Get-MpComputerStatus.RealTimeProtectionEnabled = True`). On disk writes for 48 media files and export streams, Defender added approximately 8–12% disk I/O overhead.
- **Debug Profile:** The Tauri shell and native export runtime were compiled in `debug` profile (`opt-level = 0`). Release builds (`opt-level = 3`) typically exhibit 2.5x–4x greater compute throughput in video encoding and DSP operations. Despite debug overhead, native export reached 52.2 fps (1.74x realtime), surpassing the 1.0x realtime budget.

---

## 8. Competitor Comparison

- **Target:** Seamless, instant Premiere Pro / DaVinci Resolve responsiveness.
- **Competitor Measurement Status:** **No competitor product was measured in this environment; qualitative target only.**
- Online benchmark figures were not substituted.

---

## 9. What We Cannot Conclude

1. We cannot conclude hardware power-loss resilience; tested process kill (`Stop-Process -Force`) verifies process abort recovery, not hardware power cuts.
2. We cannot conclude multi-hour sustained streaming export thermal throttling; exports were bounded to 120s worst-case work area.
3. We cannot conclude VCS operational throughput; `VCS_ENABLED=false` was active and gated.

---

## Evidence References
- `docs/70_ULTIMATE_STRESS_TEST/06_BENCHMARK/results/INDEX.md`
- `docs/70_ULTIMATE_STRESS_TEST/05_CAPTURE/EVIDENCE_MANIFEST.md`
- `docs/70_ULTIMATE_STRESS_TEST/07_RAW/ULT-20261125-173600-TAURI/snapshots/`
- `docs/70_ULTIMATE_STRESS_TEST/07_RAW/ULT-20261125-173600-TAURI/traces/`
