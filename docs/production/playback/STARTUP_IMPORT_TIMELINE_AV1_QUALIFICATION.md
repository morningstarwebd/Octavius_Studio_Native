# Startup, Import, Timeline and AV1 HDR — Runtime Qualification

**Date:** 2026-12-03
**Build:** debug `octavius-tauri-shell.exe`, rebuilt 06:33:03 (141,190,144 B) from the
uncommitted working tree on top of `f1b021398`.
**Host:** 8 GB RAM, Windows 11 (10.0.26300), WebView2 158.0.4370.45,
GStreamer SDK `1.0 msvc_x86_64`.
**Method:** the real shell process, driven over raw CDP
(`http://127.0.0.1:9222/json`) plus native `tracing`/`eprintln` stage timings.
No synthetic media, no mocked decoder, no Python, no Playwright.

Verification classification used throughout:

| Class | Meaning |
|---|---|
| **Implemented** | Code change present in the working tree. |
| **Compiled** | Builds successfully. |
| **Unit-tested** | Automated test executed and passing. |
| **Runtime-tested** | Exercised in the real shell process. |
| **Workload-qualified** | Measured against the real asset workload this host must serve. |
| **Not verified** | Claimed, recommended, or observed but not proven here. |

---

## 1. Startup

### Root cause

Every launch re-ran a software SHA-256 over both pinned ~101 MB FFmpeg binaries to
validate them. That is ~202 MB at debug-profile hash speed.

### Fix

`rust/export/crates/decoder/src/ffmpeg.rs`: a metadata-keyed validation cache
(pinned hashes + version + both absolute paths + sizes + mtimes). The cache can only
*skip* work; any mismatch falls back to full hashing. A tab-field misalignment in the
cache reader was corrected and the entry check extracted into `cache_entry_matches`.

### Results

| Run | Binary | `window-shown` | `find_ffmpeg` | `store_open` | `reconcile` | preview total |
|---|---|---:|---:|---:|---:|---:|
| PID 3448, cold (no cache) | pre-fix | **19,129 ms** | full hash | — | — | — |
| PID 33644 | post-fix (previous build) | 3,914 ms | 0 ms | 1,601 ms | 1,312 ms | 2,917 ms |
| PID 40964 | post-fix (previous build) | 9,937 ms | — | 1,983 ms | 1,597 ms | — |
| PID 36376 | **this rebuild** | **4,001 ms** | **5 ms** | **432 ms** | **130 ms** | **572 ms** |
| PID 30960 | **this rebuild** | **3,746 ms** | — | — | — | — |

Fallback paths still full-validate (integrity not weakened):

| Cache state | `window-shown` |
|---|---:|
| corrupted entry | 22,217 ms |
| missing | 21,591 ms |
| stale mtime | 30,296 ms |

`ffmpeg::validation_cache_tests::*` — **2 passed**.

**Class:** Implemented, Compiled, Unit-tested, Runtime-tested, Workload-qualified.
The ~15 s hash is gone; remaining startup time is WebView2/GStreamer/paint.

Artifacts: `%TEMP%\octavius-startup-36376.log`, `…-30960.log`,
`…\octavius-after-startup.err.log`.

---

## 2. Project Media import

### Root cause

The desktop dev profile compiled `sha2` at `opt-level = 0`. The content-addressed
ingest hashes the whole source with it. A standalone bench on the same 134 MB file
showed **10.58 s (12.7 MB/s) debug vs 0.795 s (168.4 MB/s) release**, identical
digest `8f55111bdd71cbbb`.

### Fix

`apps/desktop/src-tauri/Cargo.toml`:
`[profile.dev.package.sha2] opt-level = 3` and
`[profile.dev.package.octavius-media] opt-level = 3`.
Behaviour, digest and single-pass copy+hash structure are unchanged.

### Results (fresh, never-imported sources, real `octavius_import_media` IPC)

| Source | Bytes | wall | copy+hash | hash MB/s | probe | commit | total_us |
|---|---:|---:|---:|---:|---:|---:|---:|
| Before — `exported-video.mp4` | 133,862,070 | **17,398.9 ms** | 17,050.1 ms | **7.85** | 283.4 ms | 31.7 ms | 17,375,246 |
| After — FIFA 144P | 106,105,451 | **2,138.8 ms** | 942.8 ms | **112.5** | 368.2 ms | 14.9 ms | 2,132,514 |
| After — Pizza 144P | 65,521,154 | **508.5 ms** | 395.9 ms | **165.5** | 92.7 ms | 13.4 ms | 504,399 |

- Hash throughput: **14.3×–21.1× faster**; end-to-end per byte: **~6.5× faster**.
- The remaining total is disk read/copy plus `ffprobe` (the FIFA file is a 2 h 54 min
  container, hence its larger probe time).
- The release-profile bench produced the identical digest (`8f55111bdd71cbbb`) on the
  same file, so the optimisation does not change the content address.

**Class:** Implemented, Compiled, Runtime-tested, Workload-qualified.

---

## 3. Timeline clip readiness

### Change (uncommitted, carried over)

`apps/editor-ui/src/store/upload-store.ts`: insertion returns after the synchronous
local reducer leg; the ordered native mirror (`ADD_TRACK` → `ADD_CLIP`) runs as a
separate promise (`clipNativeReady` preserves video-before-audio ordering), and the
reveal/seek follows `native-mirror-ready`. Readiness markers:
`clip-visible-and-editable`, `native-mirror-ready`, `insertion-returned`.

### Results (IPC boundary, real native reducer)

| Command | Samples |
|---|---|
| `ADD_CLIP` | 34.9, 19.6, 24.8, 43.5, 20.1 ms |
| `DELETE_CLIP` | 29.1, 20.5, 20.4 ms |
| `SET_PLAYHEAD` | 5.3, 3.5, 3.7 ms |

The clip is visible/editable in **20–45 ms**; the removed await costs the same
20–45 ms when the command mailbox is idle.

Caveat, reported honestly: the source comment cites a "15–20 s" native mirror. That
figure is **not reproducible** at the IPC boundary here (20–45 ms). If it was real,
it was mailbox contention with a media job, not the command itself — this
measurement did not isolate that case.

**Class:** Implemented, Compiled, Runtime-tested (current latency). Before/after
ratio for the removed await is **Not verified** beyond the 20–45 ms leg itself.

---

## 4. AV1 HDR playback

Asset C: `6cd86c351150ad2a.mp4`, 1920×1080 HDR, 60 fps, 429.4 MB, clip
`bec52d83d1274c94b61d4` on V1. Control asset A: 4K H.264 `d8f05b2076e5b29c.mp4`.

### What the logs show

- Decoder selection: `["decodebin", "dav1ddec", "avdec_aac"]` — **no hardware AV1
  decoder**, dav1d software decode.
- Conversion: Direct3D11 (`d3d11upload`/`d3d11convert`/`d3d11download`) when it can
  allocate; otherwise a software consumer.
- GPU build timeout is 3 s (`wait_for_state(..., State::Paused, 3 s)`); because each
  window rebuild retries, the log shows **three 3 s attempts (~10 s)** before the
  fallback warning.

### Run 1 — pressure path (verbose, 16 min uptime)

```
01:13:21.622 [NATIVE-PREVIEW][TICK] played=true outcome="held-underrun"
01:13:33.489 WARN ner_decoder: GPU preview conversion failed to build;
             falling back to software … error=timeout waiting for GStreamer Paused state
01:13:33.516 INFO resource_governor: reclaimed under pressure tier=Critical
             reclaimed_mib=0 tracked_before_mib=40 tracked_after_mib=40
```

Private bytes at death: **1,202 MB**; system available **~480–600 MB**.
Windows Error Reporting: `APPCRASH octavius-tauri-shell.exe`, faulting module
`KERNELBASE.dll` 10.0.26100.9974, **exception code `0xe0000008`**, PID `0x8E18` =
36376. The code is not a documented NTSTATUS in the local Windows SDK headers and is
not a Rust panic (no panic line was written); it occurred while the resource governor
reported Critical pressure and no reclaimable memory, which is consistent with an OS
heap/commit failure.

### Run 2 — clean path (fresh process, quiet logs)

`octavius_playback_play` at 30,000 ms, 8 one-second samples:

- playhead advanced **26,465 ms** of media;
- ring published **687** frames → **25.96 preview fps** (media-time normalised);
- **1 dropped** frame, no underrun, **no crash**;
- process commit **~600 MB**, system available ~600 MB.

### Control — 4K H.264 (asset A) in the same session

- published **1,310** frames over **60,023 ms** of media → **21.82 preview fps**;
- **0 dropped**, no crash; playback reached the timeline end (662,883 ms) and stopped.

### UI responsiveness during playback

Trivial `octavius_playback_get_transport` round trips while AV1 previews:

`5, 1,081, 965, 720, 531, 511 ms` — the first returns immediately, then the native
command path takes **0.5–1.1 s** per call. Playback itself stays real-time
(playhead 30,374 → 35,597 over ~6 s wall). This is a separate responsiveness defect,
not fixed here.

### Verdict

**AV1 HDR preview is workload-qualified on a fresh process at ~26 fps, but it is not
robust under host memory pressure.** The failure chain is:

1. no hardware AV1 decode → dav1d software at 1080p60;
2. GPU convert cannot preroll within 3 s under pressure → 3 retries (~10 s of stall);
3. software fallback runs while available RAM is <~600 MB;
4. the process dies in the Windows heap (`0xe0000008`).

The decoder logic did not crash on its own in the clean run; the differentiator is
host memory. Recommended next steps (none applied — they would change behaviour the
brief excluded): free RAM / add RAM, install an AV1-capable D3D11 decoder, or give
HDR preview a lower-resolution proxy. Do **not** read this as a reason to rewrite the
decoder or lift the 1920 preview cap.

**Class:** Runtime-tested (both paths), Workload-qualified (clean path), crash
**qualified with OS-level evidence**; the suggested remedies are **Not verified**.

---

## Side effects of this qualification run

- Two real media files were copied into project `da32195f8c574b4a895b4` as part of
  the import measurement: `assets\7f8d32bb9ca78240.mp4` (106.1 MB) and
  `assets\72e79f13d4085c0a.mp4` (65.5 MB).
- Those files are **not** in the persisted media library, because the bench invokes
  `octavius_import_media` directly and therefore bypasses the UI flow's save step.
  The earlier baseline import (`assets\8f55111bdd71cbbb.mp4`, 133.9 MB) shows the same
  pattern. The files are orphans on disk; they can be deleted if unwanted.
- The timeline still has exactly its two original clips; no bench clip remains.
- The shell (PID 30960) is left running against `http://localhost:3000`.

## Reproduce

```powershell
# build
$env:CARGO_TARGET_DIR="$env:LOCALAPPDATA\Temp\octavius-tauri-target-next"
$env:LIBCLANG_PATH="C:\Users\jishu\AppData\Roaming\Python\Python312\site-packages\clang\native"
$env:CARGO_BUILD_JOBS="1"
cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml --bin octavius-tauri-shell

# launch (GStreamer in PATH, CDP on 9222)
powershell -File %TEMP%\launch-octavius.ps1 -Tag after

# measurements
node %TEMP%\import-bench.mjs
node %TEMP%\playback-ab.mjs A   # 4K H.264 control
node %TEMP%\playback-ab.mjs C   # AV1 HDR
node %TEMP%\latency.mjs         # transport round trips during playback
```
