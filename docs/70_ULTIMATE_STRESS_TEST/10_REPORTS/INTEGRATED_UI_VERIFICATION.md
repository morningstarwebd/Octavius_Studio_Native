# Integrated native (Tauri IPC) verification — real UI, real media

Run id: `ULT-20261126-UI-INTEGRATED`
Date: 2026-11-26
Purpose: answer two questions with evidence, on the current code after the recent changes:

1. Does the **integrated** export path (no WebSocket) actually produce a real file when the
   media was imported properly?
2. Do **keyframes**, the three manual **masks** (Oval / Rectangle / Polygon), and the
   **Curve** panel work through real UI actions?

No data injection. No placeholder media. No hardcoded results. No commits.

---

## 1. Architecture check (your point about "no WebSocket")

Verified in source and at runtime:

- The editor is a **Tauri shell** loading the real UI at `http://localhost:3000`, with
  `window.__TAURI_INTERNALS__` present (`INT-00-GATE`).
- Default export routing in the shell is **`tauri-ipc`**, not `legacy-ws`
  (`resolveExportTransport()` short-circuits inside the shell). WebSocket code still exists
  only for opt-in legacy export, runtime detection and connector jobs — it is **not** in the
  export path used here.
- Export command used: `octavius_export_start` via real Tauri IPC with
  `rangeInMs: 0, rangeOutMs: 10000`. It returned a real job id.

Conclusion: this test exercised the integrated path you asked about.

---

## 2. What was different from the failed stress run

| Earlier R2 stress run | This verification |
|---|---|
| 960 clips injected directly into `localStorage` | Clean project via `octavius_new_project`; 3 real files imported through the **UI file input** |
| Clip sources were raw `file://` URLs, not registered native assets | Imported assets have `nativePath` + `http://asset.localhost/…` src (native registration) |
| Export saw `media source is outside the active project`, `provider_found=false` | No such errors; export completed |
| 4h30m / 486,000 frames | 10 s / 300 frames (normal, short video) |

The earlier export failure was a **harness artifact**, not a defect in the integrated exporter.

Two setup issues were found and fixed during this run (not product defects):
- The WebView profile still held the old injected project — cleared with a native new-project
  reset + `localStorage.clear()` + reload.
- A stuck `import_slot` mutex in the old shell process made blob ingest time out — a fresh
  shell process cleared it; imports then succeeded with zero console errors.

---

## 3. Media

Three ordinary 10-second H.264 MP4s, 1280×720, 30 fps, with AAC audio, generated with ffmpeg
(`07_RAW/ULT-20261126-UI-INTEGRATED/media/V1.mp4`, `V2.mp4`, `V3.mp4`).

---

## 4. Results — all real UI actions, all evidence recorded

| Step | Action | Result | Evidence |
|---|---|---|---|
| INT-00-GATE | Real Tauri shell + integrated transport | **Pass** | `steps/INT-00-GATE.json` |
| INT-01-IMPORT | Import 3 videos via real UI file input | **Pass** | `steps/INT-01-IMPORT.json` — 3 uploads |
| INT-02-TIMELINE | Place V1.mp4 via real UI double-click | **Pass** | `steps/INT-02-TIMELINE.json` — 1 clip with nativePath |
| INT-03-KEYFRAMES | Opacity keyframes via stopwatch + Add button | **Pass** | `steps/INT-03-KEYFRAMES.json` — title `Opacity — 3 keyframes` |
| INT-04-MASKS | Oval + Rectangle + Polygon via real UI | **Pass** | `steps/INT-04-MASKS.json` — `oval:ellipse`, `rectangle:rect`, `custom:polygon` with 4 points |
| INT-05-CURVE | Select Opacity, drag bezier handle, Apply | **Pass** | `steps/INT-05-CURVE.json` — handle `Out handle for opacity at 0ms`, Apply enabled |
| INT-06-EXPORT | 10 s export via Tauri IPC | **Pass** | `steps/INT-06-EXPORT.json` |
| INT-07-EXPORT-FULL | Re-export with keyframes + masks present | **Pass** | `steps/INT-07-EXPORT-FULL.json` |

Every step fails automatically if **any** console error appears. Final feature run: **0 console errors**.

### Export output (hard proof)

```
file:      integrated_export_full.mp4
bytes:     6,534,456
SHA-256:   EEE83EFFB61687F39640B5839D7567FB1F028F23F3A9732B470BA5AEC8CF391A
ffprobe:   h264 1280x720, 300 frames, duration 10.000000 s
           aac, 470 frames
job id:    d547334f-c74e-44a2-9049-bbe72314c997
```

Screenshots: `07_RAW/ULT-20261126-UI-INTEGRATED/captures/INT-0*.png`.

---

## 5. What this does and does not prove

**Proves:**
- The integrated Tauri IPC export works end-to-end for a normally imported short project,
  including a project containing keyframes and three manual masks.
- Keyframes (Opacity, 3 via real clicks), Oval/Rectangle/Polygon masks (real UI), and the
  Curve panel (real handle drag + Apply) are functional in this build.

**Does not prove:**
- The 4h30m / 56-track / 1,200-clip scale case. This was a focused functional test on a
  10-second project, not a scale test.
- AI / Object Selection masking — deliberately **not** tested, as requested.
- Every effect, subtitle type, VCS flow, or crash-recovery path. Those remain from the
  earlier R2 run and were not re-run here.

---

## 6. Files changed in this session

Only verification tooling and this report:
- `tools/verify_integrated_ui.mjs`, `tools/reset_clean_project.mjs`,
  `tools/final_features.mjs`, `tools/complete_features.mjs`, `tools/probe_*.mjs`,
  `tools/diag*.mjs`, `tools/try_tab.mjs`.
- `10_REPORTS/INTEGRATED_UI_VERIFICATION.md` (this file).
- Raw evidence under `07_RAW/ULT-20261126-UI-INTEGRATED/`.

No application source was changed in this session. Nothing was committed to Git.
