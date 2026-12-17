# EO10 — Audio Visual-Node Skip: Controlled Before/After Performance Qualification

Status: measurement complete. No source, manifest, lockfile, config, EO07, or EO18 files were changed. No commits, staging, resets, reverts, cleanup, broad workspace builds, or full test suites were performed. Output correctness is byte-identical to the pre-change baseline.

## 1. Binaries

| Role | Path | SHA-256 | Size | mtime (local) |
|---|---|---|---:|---|
| Baseline (pre-EO10) | `D:/octavius-tauri-target/release/examples/export_profile.exe` (preserved copy at `D:/octavius-tauri-target/eo10-qualification/export_profile-pre-eo10.exe`) | `df95b1ab6e2656afcbcd83831441ee50f8c3d7f3a0b3dbe2b18555230020d705` | 26,226,176 | 2026-12-17 16:15:32 |
| New (EO10) | `D:/octavius-tauri-target/release/examples/export_profile.exe` (preserved copy at `D:/octavius-tauri-target/eo10-qualification/export_profile-eo10.exe`) | `6f83d6a6f15c9e452ad8153cd5eb60c0da4b2ea53b01d3ce892a4d5a60555c46` | 26,226,176 | 2026-12-17 17:26:11 |

Baseline provenance: the same hash (`df95b1ab…`) is recorded as the EO07-built binary in `EO07_SEQUENTIAL_QUALIFICATION_REPORT.md` §"Release build". `builder.rs` (the only library file that differs between the two builds) was last written 16:34:36, i.e. **after** the 16:15:32 baseline link. No newer release render-graph rlib or example was produced by the aborted 16:47–16:50 partial build. The baseline therefore reproduces the EO07-qualified, pre-EO10 binary and was validated by re-running it (§5).

Build (EO10): `cargo build --release --manifest-path rust/export/Cargo.toml -p ner-runtime --example export_profile`, `exit_code=0`, elapsed 314,722 ms (5 m 14 s); recompiled `ner-render-graph`, `ner-gpu`, `ner-runtime`, `ner-renderer`.

## 2. Workload and environment

- 1280×720, 30 fps, 120 frames, 4.000 s, H.264/AAC/MP4, `SETTLE=2000 ms`, 3 runs per binary.
- Sources copied unmodified from the EO07 qualification (identical hashes): `source.mp4` `c046a39e3e8fbe698e09badcd52ebdc5fa5a1b5643e55ab9595ae82f764b7526`, `source.wav` `1c90dfea4fcf76746b321d763b3212fb275e146576dac1da6fc981fafab463e4`.
- Pinned FFmpeg/FFprobe 9.0.2 (gyan.dev), hashes `3256173f…` / `f0d36ecb…` (unchanged).
- CPU i5-10300H, 8 logical cores, 7.84 GB RAM, GTX 1650, Windows 11. Same machine for both batches.
- git HEAD `6e531fa13`; no cargo/rustc running during either measurement batch.

Host snapshot before each batch:

| Field | Baseline batch | EO10 batch |
|---|---:|---:|
| timestamp (UTC) | 2026-12-17T11:48:37Z | 2026-12-17T11:56:27Z |
| free_ram_gb | **0.86** | **1.47** |
| commit_free_gb | 7.36 | 7.54 |
| process_count | 282 | 279 |

**Confound:** the EO10 batch started with ~0.61 GB more free RAM than the baseline batch. Host pressure was not identical.

## 3. Per-run measurements (ms unless stated)

Baseline (pre-EO10):

| Run | wall / pipeline_total | render_eval | other_nodes | composite | media_fetch_only | media_upload | media_alloc | readback | peak WS |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 6722.9 | 4042.9 | 1644.0 | 701.5 | 456.9 | 339.3 | 14.1 | 761.7 | 216.4 MB |
| 1 | 4972.6 | 3424.6 | 1260.5 | 602.6 | 470.3 | 328.0 | 6.5 | 611.6 | 273.5 MB |
| 2 | 4595.1 | 3193.1 | 1229.2 | 575.4 | 447.6 | 311.5 | 17.6 | 513.3 | 341.1 MB |
| **mean** | **5430.2** | **3553.5** | **1377.9** | **626.5** | **458.3** | **326.3** | **12.7** | **628.9** | **277.0 MB** |

EO10:

| Run | wall / pipeline_total | render_eval | other_nodes | composite | media_fetch_only | media_upload | media_alloc | readback | peak WS |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 4583.9 | 2587.0 | 288.3 | 848.5 | 398.4 | 396.6 | 18.5 | 493.3 | 151.2 MB |
| 1 | 3738.3 | 2345.4 | 238.6 | 750.7 | 427.3 | 403.4 | 10.1 | 431.9 | 200.2 MB |
| 2 | 3948.8 | 2493.3 | 213.1 | 799.7 | 494.2 | 399.9 | 6.2 | 463.4 | 250.8 MB |
| **mean** | **4090.3** | **2475.2** | **246.7** | **799.6** | **440.0** | **400.0** | **11.6** | **462.9** | **200.7 MB** |

Harness wall summary: baseline `min=4595.1 p50=4972.6 max=6722.9`; EO10 `min=3738.3 p50=3948.9 max=4583.9`.

## 4. Stage-by-stage comparison (mean)

| Metric | Baseline | EO10 | Δ | Δ% |
|---|---:|---:|---:|---:|
| pipeline_total | 5430.2 | 4090.3 | −1339.9 | −24.7% |
| render_eval | 3553.5 | 2475.2 | −1078.3 | −30.3% |
| **raster.other_nodes** | **1377.9** | **246.7** | **−1131.2** | **−82.1%** |
| raster.composite | 626.5 | 799.6 | +173.1 | +27.6% |
| raster.media_fetch_only | 458.3 | 440.0 | −18.3 | −4.0% |
| raster.media_upload | 326.3 | 400.0 | +73.7 | +22.6% |
| raster.media_alloc | 12.7 | 11.6 | −1.1 | −8.9% |
| raster.readback | 628.9 | 462.9 | −166.0 | −26.4% |

The single large, consistent effect is `raster.other_nodes` (residual GPU node-execution bucket), reduced ~5–6× in every run (1644/1261/1229 → 288/239/213). `render_eval` (the enclosing span) falls by a similar magnitude. `composite` and `media_upload` moved the other way; both are unaffected by the change and are interpreted as host/variance artifacts.

## 5. Correctness

All six outputs (three baseline, three EO10) are byte-identical, and match the EO07 reference exactly:

- File SHA-256: `658addaba89cc57777225e6980911764dfc3c8877dc589102b53fce4fa72b44f` (all six)
- Decoded video RGBA SHA-256: `1a5ae5911f1c021545bba46b16b1b873fb13b2ba959873f41f6e60f1a1e10623`
- Decoded audio PCM S16LE SHA-256: `4f08e71d887fe68425666d1832d6fd962c682456b5b53f385461ecd89ca565da`
- Video: h264, 1280×720, 30/1, 4.000000 s, 120 frames. Audio: aac, 48000 Hz, stereo, 4.000000 s, 188 packets.
- Decode error lines: 0 video, 0 audio. Container duration 4.000000 s, size 5,515,886 bytes.

`verification-baseline.txt` and `verification-eo10.txt` hold the full evidence. The only output text difference is the (benign, pre-existing) `source.mp4 has no audio track` warning, present in every run of both binaries.

## 6. Memory

Sampled peak working set (harness-only approximation): baseline mean 277.0 MB (216.4/273.5/341.1), EO10 mean 200.7 MB (151.2/200.2/250.8), Δ −76.3 MB (−27.5%). Within each batch the figure rises monotonically across runs (allocator retention); the between-batch difference is therefore partly retention/ordering, not purely the change.

## 7. Limitations and verdict

Limitations:

1. Host free RAM was not identical between batches (baseline 0.86 GB vs EO10 1.47 GB). This can inflate the apparent baseline cost and therefore the apparent improvement.
2. `raster.other_nodes` is a residual bucket (everything in GPU execution not attributed to media/effects/composite/grading/transition/readback). The measured delta is large and consistent and is mechanically consistent with removing one SolidColor node plus one composite layer per frame, but the exact per-node attribution to the audio node alone is **not** established by this run set.
3. `composite` (+173 ms) and `media_upload` (+74 ms) rose in the EO10 batch despite being unaffected by the change, showing the noise floor is non-trivial (tens of ms per stage).
4. Sampled peak working set is an OS-query approximation, not a precise allocator measure.

Verdict: the EO10 change preserves output **exactly** (byte-identical MP4, video and audio) while showing a large, consistent reduction concentrated in `raster.other_nodes` (mean −1131.2 ms, −82.1%) and an end-to-end mean `pipeline_total` reduction of −1339.9 ms (−24.7%); median wall time fell −1023.7 ms (−20.6%). Because of the host-RAM confound and the residual-bucket nature of `other_nodes`, this is reported as a **qualified** result: the direction and magnitude of the stage-level improvement are clear and repeatable across all three pairs, but the exact end-to-end figure should be re-confirmed with interleaved A/B runs under matched host pressure before being published as a final number.
