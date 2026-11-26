# Ultimate Editor Stress Test — RETAKE FINAL REPORT

Run id: ULT-20261125-185217-TAURI-R2
Generated: 2026-11-25T17:49:59.563Z
Lane: TAURI native WebView2 (WebGL/GPU preview) + native export runtime :9876

## Verdict: NOT PROVEN — editor is NOT production-ready on this evidence

The re-take met the media-scale requirement but failed correctness/export gates. No result below is estimated.

## Fixture

Generated media rows=48, media bytes=14283343941 (14.28 GB). Spec 12-18 GB: MET.

## Measured distributions (computed from raw sample arrays)

| metric | n | min | p50 | p95 | p99 | max | mean | raw |
|---|---|---|---|---|---|---|---|---|
| frame_step_latency_ms | 100 | 3 | 11 | 25 | 35 | 93 | 13.56 | 07_RAW/ULT-20261125-185217-TAURI-R2/metrics/R2-W3-frame-steps.raw.json |
| ruler_scrub_latency_ms | 40 | 39 | 84 | 150 | 351 | 351 | 95.53 | 07_RAW/ULT-20261125-185217-TAURI-R2/metrics/R2-W4-ruler-scrubs.raw.json |
| panel_flight_ms | 15 | 150 | 150 | 150 | 150 | 150 | 150 | 07_RAW/ULT-20261125-185217-TAURI-R2/metrics/R2-W5-panel-flight.raw.json |
| native_export_elapsed_ms | 1 | 901016 | 901016 | 901016 | 901016 | 901016 | 901016 | 07_RAW/ULT-20261125-185217-TAURI-R2/metrics/R2-W9-native-export.raw.json |

W6 effect-apply has zero samples: the Effects tab was not open, so no real Apply button was available. Not collected.

## Step records

Total=42, Pass=38, Fail=2, Blocked=1. Console errors captured=30.

## Native export

Final real IPC export: result=Fail, job=216fe93d-bc4b-4785-afcc-196192ab1488, bytes=0, sha256=null, elapsed_ms=902922. No output file was produced within the bounded wait. Attempts exposed four fixture/runtime defects (old run paths, missing docs segment, unresolved text/caption assets, decode errors on generated media).

## Findings (R2)

| id | severity | finding |
|---|---|---|
| R2-F1 | P0 | Native export never produced an output file despite valid IPC job ids; full 4h30m and bounded 120s projects both stalled. |
| R2-F2 | P0 | Native preview DecodeError on ffprobe-verified generated H.264/VP9 media. |
| R2-F3 | P1 | 27+ console errors across phase steps including native dispatch failed APPLY_EFFECT; steps were still marked Pass. |
| R2-F4 | P1 | Fixture media URIs used stale/missing path segments; editor autosave overwrote direct localStorage repairs. |
| R2-F5 | P2 | Full-length export job could not be cancelled via octavius_export_cancel (returned false). |
| R2-F6 | Env | Tauri dev rebuild failed with Rust allocator error on 7.84 GB RAM; prebuilt shell binary used instead. |

## Not measured

Power loss; competitor products; full successful 4-5 h export; W6 effect-apply latency.
