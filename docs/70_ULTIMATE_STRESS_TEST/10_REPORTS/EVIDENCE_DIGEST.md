# Evidence digest — preserved after local payload cleanup

**Date:** 2026-11-26  
**Reason:** the raw media/exports/logs occupied ~14.4 GB on a disk with 3.1 GB free. Those files are generated and reproducible. This file preserves the small, high-value evidence that cannot be reconstructed from source.

## What was kept in the repository (untouched)

- All source code, tests and tools.
- `07_RAW/<run>/steps/*.json` — real event captures, job IDs, frame hashes, progress samples, manifests.
- `cpu_effect_kinds.txt`, `gpu_shader_kinds.txt`, `no_gpu_shader_kinds.txt` — catalogue snapshots.
- All reports under `10_REPORTS/`.
- `07_RAW/**/.gitkeep` placeholders.

## What was deleted locally (regenerable)

| Path | Approx. size | Regeneration |
|---|---|---|
| `07_RAW/ULT-20261125-185217-TAURI-R2/media/` | 13.6 GB | `tools/generate_media.ps1`, `generate_media_v2.ps1`, `generate_media_v3.ps1` |
| `07_RAW/ULT-20261125-185217-TAURI-R2/logs/` | 486 MB | rerun the R2 drivers |
| `07_RAW/ULT-20261125-185217-TAURI-R2/{captures,snapshots,traces}/` | 13 MB | rerun drivers |
| `07_RAW/ULT-20261126-UI-INTEGRATED/logs/` | 160 MB | rerun exports |
| `07_RAW/ULT-20261126-UI-INTEGRATED/exports/` | 95 MB | `tools/export_event_driven.mjs` |
| `07_RAW/ULT-20261126-UI-INTEGRATED/{media,captures,frames}/` | 8 MB | `tools/generate_media_v3.ps1`, `verify_frames.mjs`, `verify_full_catalog.mjs` |

## Final full-catalog export — exact identifiers

```
job:            1e9e4a5b-dc8b-4989-a331-c623368361fb
file:           full_catalog_export.mp4
bytes:          39,583,228
frames:         3,839
terminal:       ok=true, cancelled=false, error=null
elapsed:        976,411 ms
measured fps:   3.94
SHA-256:        A462B5CAAF3B4876EDEA9252D914D092C662D7A11B42B72DE0A7DB5F05817981
```

## Exact log lines that established the root cause

Source before deletion: `07_RAW/ULT-20261126-UI-INTEGRATED/logs/tauri_shell_qc4.log`.

```
2026-11-26T14:42:17.995689Z  INFO ner_runtime::pipeline: Starting export: 3839 frames at 30fps (1280x720)
2026-11-26T14:42:27.696407Z  INFO ner_renderer::pipeline: [PIPELINE] Backend forced to CPU by preflight — GPU skipped
2026-11-26T14:44:07.012126Z  INFO ner_renderer::pipeline: [PIPELINE_TIMING] frame=150 backend=CPU render_ms=4701
2026-11-26T14:44:56.444594Z  INFO ner_renderer::pipeline: [PIPELINE_TIMING] frame=180 backend=CPU render_ms=2450
2026-11-26T14:48:10.024646Z  INFO ner_renderer::pipeline: [PIPELINE_TIMING] frame=315 backend=CPU render_ms=37312
2026-11-26T14:50:53.157769Z  INFO ner_renderer::pipeline: [PIPELINE_TIMING] frame=495 backend=CPU render_ms=2610
2026-11-26T14:51:58.039012Z  INFO ner_renderer::pipeline: [PIPELINE_TIMING] frame=525 backend=CPU render_ms=3644
```

Sampled backend mix for that job: **256 CPU / 2 GPU** (258 sampled `PIPELINE_TIMING` lines, window 14:42–14:59).

Earlier export of the same feature matrix before the unsharp-mask fix, same log:

```
2026-11-26T14:26:39.985937Z  INFO ner_renderer::pipeline: [PIPELINE_TIMING] frame=315 backend=CPU render_ms=37301
```

A separate text-only export (`anim_test.mp4`, 437 frames, window 15:02–15:04) sampled **32 GPU / 0 CPU** — proof that the GPU backend works when the project has no unsupported effects.

## Frame verification summary (from `steps/FULL-CATALOG-FRAME-VERIFY.json`)

| Family | Count | Distinct hashes |
|---|---|---|
| Effects | 128 | 128 |
| Masks | 3 | 3 |
| Text presets | 17 | 17 |
| Subtitle templates | 455 | 455 |
| Audio slots | 4 | n/a (silent source; stream present) |
