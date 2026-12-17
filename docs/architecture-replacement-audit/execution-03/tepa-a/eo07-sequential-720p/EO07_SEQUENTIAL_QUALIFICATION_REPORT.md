# EO07 — Export Sequential Fetch Mode: Controlled Performance Qualification

Status: complete. No source, manifest, lockfile, configuration, or engineering-control files were changed during this qualification. No commits, staging, resets, cleanup, parallel Cargo builds, full workspace builds, or full test suites were performed.

## Exact commands

### Release build

Initial targeted build command (terminated by the harness at its 600 s foreground limit; no compiler error):

```sh
PATH="/c/Users/jishu/AppData/Local/Programs/gstreamer/1.0/msvc_x86_64/bin:$PATH" cargo build --release --manifest-path "D:/Octavius_Studio_Native/rust/export/Cargo.toml" -p ner-runtime --example export_profile
```

The same command was resumed as a managed background task and completed:

```txt
exit_code=0
resume_start_utc=2026-12-17T10:39:36Z
resume_end_utc=2026-12-17T10:45:34Z
resume_elapsed_ms=357634
Finished `release` profile [optimized] target(s) in 5m 57s
```

Built binary: `D:/octavius-tauri-target/release/examples/export_profile.exe`  
Binary SHA-256: `df95b1ab6e2656afcbcd83831441ee50f8c3d7f3a0b3dbe2b18555230020d705`

### Three controlled measurements

The built binary was invoked directly; no Cargo invocation occurred during measurement.

```sh
PATH="/c/Users/jishu/AppData/Local/Programs/gstreamer/1.0/msvc_x86_64/bin:$PATH" \
OCTAVIUS_EXPORT_PROFILE=1 \
OCTAVIUS_PROFILE_W=1280 \
OCTAVIUS_PROFILE_H=720 \
OCTAVIUS_PROFILE_FPS=30 \
OCTAVIUS_PROFILE_FRAMES=120 \
OCTAVIUS_PROFILE_RUNS=3 \
OCTAVIUS_PROFILE_SETTLE_MS=2000 \
OCTAVIUS_PROFILE_OUT="D:/Octavius_Studio_Native/docs/architecture-replacement-audit/execution-03/tepa-a/eo07-sequential-720p" \
"D:/octavius-tauri-target/release/examples/export_profile.exe"
```

Batch exit: `0`; elapsed `35,087 ms`.

## Output paths

Evidence root: `docs/architecture-replacement-audit/execution-03/tepa-a/eo07-sequential-720p/`

- `build-command.txt`, `build.log` — initial build attempt
- `build-resume-command.txt`, `build-resume.log` — completed build
- `run-command.txt`, `run.log` — three measured runs
- `system-before-runs.txt`, `system-after-runs.txt` — host state
- `verification.txt` — media and checksum verification
- `source.mp4`, `source.wav` — copied, unmodified verified sources
- `out-0.mp4`, `out-1.mp4`, `out-2.mp4` — qualification outputs

Verified source hashes reused in this qualification:

- `source.mp4` — `c046a39e3e8fbe698e09badcd52ebdc5fa5a1b5643e55ab9595ae82f764b7526`
- `source.wav` — `1c90dfea4fcf76746b321d763b3212fb275e146576dac1da6fc981fafab463e4`

## Measurements

Workload: `1280×720`, `30 fps`, `120 frames`, `4.000 s`, H.264/AAC/MP4, `SETTLE=2000 ms`, three runs.

| Run | Wall / `pipeline_total` | `raster.media_fetch_only` | `raster.media_upload` | `raster.media_alloc` | Sampled peak working set |
|---:|---:|---:|---:|---:|---:|
| 0 | 6,503.5 ms | 588.0 ms | 306.7 ms | 13.5 ms | 175.4 MB |
| 1 | 5,231.2 ms | 522.5 ms | 279.6 ms | 6.7 ms | 230.8 MB |
| 2 | 5,324.2 ms | 533.7 ms | 311.6 ms | 11.4 ms | 292.9 MB |
| Mean | 5,686.3 ms | 548.1 ms | 299.3 ms | 10.5 ms | 233.0 MB |
| p50 | 5,324.2 ms | 533.7 ms | 306.7 ms | 11.4 ms | 230.8 MB |

Harness wall summary: `min=5231.3 ms p50=5324.2 ms p95=6503.5 ms max=6503.5 ms (n=3)`.

Additional observed stages: `raster.media_fetch` 1,018.8 / 878.1 / 939.4 ms; `render_eval` 3,667.5 / 3,449.3 / 3,566.4 ms; `ffprobe_validate` 666.5 / 696.2 / 621.3 ms; `pipeline_init` 1,220.6 / 433.3 / 435.9 ms; `build_provider_map` 153.0 / 0.3 / 0.3 ms.

`counter backend.gpu_frames=120` and `counter frame.readback_bytes=442,368,000` in all three runs.

## Historical reference values

These are historical reference values from `EO03_TEPA_A_BASELINE_REPORT.md` and `part-c-720p/run.log`, not measurements reproduced in this qualification batch:

| Metric | Historical Part C reference |
|---|---:|
| `pipeline_total` | 5,685.5 ms |
| `raster.media_fetch_only` | 1,041.2 ms |
| `raster.media_upload` | 211.7 ms |
| `raster.media_alloc` | 13.6 ms |
| Sampled peak working set | 248.4 MB |
| Runs | 1 |
| Settle | 2,000 ms |
| Reported free RAM | 1.28 GB |

The workload, source hashes, pinned FFmpeg hash (`3256173f3f8bffd7df12227c68adf68025edb1832273a9530688a7bb1ed8edec`), commit (`6e531fa13`), CPU/GPU/OS, dimensions, fps, frame count, codec and settle setting were matched. Host free memory was not identical: `1.68 GB` immediately before this qualification batch versus `1.28 GB` reported for the historical Part C run. Therefore the comparison is workload-matched, not a claim of perfectly identical host pressure.

## Correctness

Pinned FFmpeg 9.0.2 was used for all comparisons.

`part-c-720p/out-0.mp4` and every qualification output are byte-identical:

- File SHA-256: `658addaba89cc57777225e6980911764dfc3c8877dc589102b53fce4fa72b44f`
- Decoded RGBA frame SHA-256: `1a5ae5911f1c021545bba46b16b1b873fb13b2ba959873f41f6e60f1a1e10623`
- Decoded audio PCM S16LE SHA-256: `4f08e71d887fe68425666d1832d6fd962c682456b5b53f385461ecd89ca565da`
- Video decode error lines: `0`
- Audio decode error lines: `0`
- Probed video: `h264`, `1280×720`, `30/1`, `4.000000 s`, `120` frames
- Probed audio: `aac`, `48000 Hz`, stereo, `4.000000 s`, `188` packets
- Container duration: `4.000000 s`; size: `5,515,886 bytes`

Pipeline summaries reported `frame_count: 120` for all three runs and `duration_ms` 6,195 / 5,018 / 5,045. Those are pipeline summary values; container/probe duration is 4.000 s for all outputs. The unchanged benign warning about no audio track in `source.mp4` remains present; the separate `source.wav` clip produced valid output audio.

## Comparison and verdict

| Metric | Historical | New mean | Delta | Interpretation |
|---|---:|---:|---:|---|
| `media_fetch_only` | 1,041.2 ms | 548.1 ms | -493.1 ms / -47.4% | Clear, measurable improvement |
| `media_upload` | 211.7 ms | 299.3 ms | +87.6 ms / +41.4% | Higher in this host batch; not modified by the change |
| `media_alloc` | 13.6 ms | 10.5 ms | -3.1 ms / -22.5% | Small and variable; not modified by the change |
| `pipeline_total` | 5,685.5 ms | 5,686.3 ms | +0.8 ms / +0.0% | No mean end-to-end improvement |

Verdict: the optimization produced a clear measurable improvement in its targeted stage, `raster.media_fetch_only` — every new run was faster than the historical reference, including the cold run 0 (-43.5%) and the mean (-47.4%). It did not produce a measurable end-to-end `pipeline_total` improvement across the three-run mean; run 0's cold initialization and provider-map cost offset the warm runs' gains, and upload/other-node costs varied. Output correctness is fully preserved.

## Repository-state checks

- HEAD remained `6e531fa136deb312d73296f83cf5c32b2a02ba07`.
- No changes to manifests, lockfiles, `.cargo/config.toml`, source, tests, or engineering-control documents occurred during qualification.
- No staged changes.
- EO18 hashes remained unchanged:
  - `0fb8ed71a4aeaf3c73afac44035cb5d3f8eedc8dafd27420da29e4c1e70014a1`
  - `c615adbee5f61d2f471848885d9f283c5601f5402b11f982adb13f092f74567c`
  - `4a8de4786810089abe9968ba25c3052ba9d5d8c2aebbc0749987b26843b3510c`
