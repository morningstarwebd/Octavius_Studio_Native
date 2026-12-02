# Smooth preview and media handling: implementation plan

Baseline: commit `585c2b801`. Written from source code and measurements. The older docs in this folder were not used as evidence.

**Evidence labels**

- **[M] Measured:** reproduced by running code.
- **[C] Code:** read in the code that executes, and checked by the plan author.
- **[A] Audit:** reported by a static code audit with a file reference, not independently rechecked. Confirm it with a failing test before fixing.
- **[I] Inference:** likely, but needs a test or spike first.

**Paths:** `GP` = `rust/export/crates/decoder/src/gstreamer_provider.rs`, `S/` = `apps/desktop/src-tauri/src/`, `P/` = `rust/engine/crates/octavius-playback/src/`, `X/` = `rust/export/crates/`, `U/` = `apps/editor-ui/src/features/editor/`. Line numbers refer to the baseline commit.

---

## 1. Summary

1. **Codec support is not the main problem; our code around the decoder is.** With five small changes in a test copy, 20 of 21 test files played, including HEVC 10-bit HDR, AV1, VP9, ProRes 4444 and 8K30. The remaining file is truncated and cannot be decoded. [M]
2. **Three more faults would remain after those changes:** frames cannot be shown twice (§3, D6), paused stills cancel themselves (T1), and cuts within one file can starve (D3, D4).
3. **The frame format is the main architectural limit.** Every decoded frame becomes full-size RGBA8 in CPU memory before it is scaled. Scaling on the GPU first raised 8K from 10 to 88 fps and 4K 10-bit from 12 to 216 fps. **Zero-copy is not needed for this gain.** [M]
4. **Keep Tauri, React, GStreamer playback, FFmpeg export, the shared evaluator and wgpu.** Replace the boundaries between them: decode sessions, the frame format, presentation, media identity and audio streaming. A rewrite would not fix these faults by itself.
5. **Smooth playback of any file needs proxies.** Hardware always has a limit. The app must choose a cheaper version before playback falls behind.

### What we can promise

No editor can play every file at full quality on every PC. Our contract is:

| Situation | Required behaviour |
|---|---|
| Valid file within the PC's capacity | Smooth playback from the original, scaled to the monitor |
| Valid file beyond capacity (8K, long GOP, many layers) | Smooth playback from a proxy. While it builds: lower resolution, then fewer frames. Audio and controls keep working |
| Decodable by FFmpeg but not GStreamer | Build a proxy, then play that |
| Damaged file | Play what is decodable; mark the rest. No hang or crash |
| DRM, truncated or unsupported file | A clear reason and an offline slate. The rest of the timeline plays |
| File size | Never load a whole file into memory. Cost depends on bitrate and codec, not file size |

Export always uses the original. Proxies never change the edit.

---

## 2. Evidence

### 2.1 Method and limits

- **Machine:** Ryzen 5 7235HS (8 threads), RTX 3050 6 GB, 23 GB RAM, Linux, GStreamer 1.28.8, mainly NVDEC.
- **Probe:** a copy of `GP` in `/tmp/octprobe`. A warmer thread primes frames while a timed loop peeks without blocking, like the app. The constructor takes metadata directly, because the bundled FFmpeg files are Git LFS pointers and correctly fail the integrity check. The copy also has drop counters and switchable fixes. The product code was not changed.
- **The five changes:** correct tolerance (D1), bypass the faulty segment-epoch check (D2), accurate seek without `KEY_UNIT` (D7), `sync=false` (D8), and a combined 4-thread convert/scale (F1). The epoch change is an experiment, **not** the production fix.
- **Not covered:** the full app, Windows/D3D11, AMD/Intel GPUs, the compositor, WebView IPC, real camera files, image correctness (colour, rotation, alpha, deinterlacing) and long sessions. Playback runs were 3–6 seconds. **The results describe decoding, not end-to-end smoothness.**

### 2.2 Format matrix [M]

"Play" is the share of timed requests that returned a new frame, from 1 s at a 1280 px edge. Seek is the median of 12 pseudo-random seeks. Clips are synthetic, so real footage may be harder.

| File | Now | Five changes | Seek, five changes |
|---|---:|---:|---:|
| H.264 1080p 23.976 | 84% | **100%** | 134 ms |
| H.264 1080p120 | 0% | **91%** | 264 ms |
| H.264 4K30, long GOP | 11% | **100%** | **558 ms** |
| H.264 vertical 1080×1920 | 2% | **100%** | 151 ms |
| H.264 4:4:4, 1278×718 (requested as 1279×719) | 2% | **100%** | 99 ms |
| H.264 VFR (20→60 fps) | 1% | **71%** ¹ | 157 ms ² |
| HEVC 8-bit 1080p30 | 3% | **100%** | 86 ms |
| HEVC 10-bit 4:2:2 1080p30 | 8% | **100%** | 355 ms |
| HEVC 10-bit PQ 4K30 | 0% | **100%** | 365 ms |
| HEVC **8K30** | 0% | **100%** | **777 ms** |
| AV1 1080p30 | 2% | **100%** | 138 ms |
| VP9 1080p30 (WebM) | 2% | **100%** | 94 ms |
| ProRes 422 HQ | 1% | **100%** | 33 ms |
| ProRes 4444 with alpha | 1% | **100%** | 43 ms |
| DNxHR HQ | 1% | **100%** | 28 ms |
| MJPEG AVI | 1% | **100%** | 12 ms |
| MPEG-2 1080i25 TS | 100% | **100%** | 69 ms |
| Rotated 90° (metadata) | 94% | **100%** | 134 ms |
| Timestamps offset by 5 s | 94% | **100%** | ran out of time ³ |
| Randomly corrupted H.264 | 93% | **100%** | 134 ms |
| Truncated MP4 (probe fails) | 0% | 0% | no result ³ |

1. This is the expected maximum: the 20 fps part has fewer frames than the 40 fps test clock has ticks.
2. 10 of 12 passed. The check allows 1.1 average frame durations, which is too strict for the 20 fps part. Retest using real PTS before calling this a bug.
3. Seek runs had a 25 s limit, shorter than 12 failed seeks (48 s). `rc=124` means **no result in time**, not a proven deadlock. Current-decoder seek runs also hit this limit for most long-GOP formats. For the offset file, FFprobe reports 11.02 s for about 6 s of media. Later seeks probably pass the end and hit D5. [I]

**100% proves frame delivery, not correct pixels.** For example, "rotated" does not prove the picture is upright.

### 2.3 Cause tests [M]

H.264 1080p30, one clip. D1 was compared against the current build by changing only the tolerance.

| Change | Result |
|---|---|
| Current → fix D1 only | 1–2% → **93%** |
| Current → fix D2 only | 1–2% → 15–16% |
| Replay from 0: D1 fixed → D1 and D2 fixed | **0% → 100%** |
| D1, D2 and `sync=false` → also remove `KEY_UNIT` | 94% → **100%**; 367 ms delay → 0 |
| `sync=false` only | No improvement, but still required (D8) |

### 2.4 Cost of the current frame path [M]

Unpaced decode plus scaling to 1080p, including pipeline startup, with NVDEC:

| File | Stay on GPU | **GPU scale → NV12 → CPU** | Download → CPU convert → scale → RGBA (current order) |
|---|---:|---:|---:|
| 4K60 H.264 | 176 fps | **184 fps** | 29 fps |
| 4K30 HEVC 10-bit | 220 fps | **216 fps** | 12 fps |
| 8K30 HEVC | 88 fps | **88 fps** | 10 fps |

The first two columns are equal within run-to-run noise. A 1080p frame is 3.1 MB as NV12 and 8.3 MB as RGBA. NV12 output here is 8-bit; HDR needs P010 and its own measurement.

### 2.5 Proxies [M]

| Source | Seek, original | Seek, proxy | Build speed |
|---|---:|---:|---:|
| 4K30 long GOP | 485 ms | **13 ms** | 4.1× real time |
| 8K30 HEVC | 765 ms | **13 ms** | 0.9× real time |

These are 720p H.264 proxies with a 15-frame GOP and no B-frames. Worst proxy seek was 107 ms. The build used CPU scaling and `libx264`; GPU scaling and encoding may be faster, but were not measured. Proxy size was not evaluated because the source is synthetic.

### 2.6 Cost of open decoders [M]

| Each extra pipeline | RAM | VRAM | Threads |
|---|---:|---:|---:|
| H.264 1080p30 | ~260 MB | ~130 MB | ~8 |
| HEVC 10-bit 4K30 | ~470 MB | ~330 MB | ~8 |

Twenty 1080p pipelines used 5.4 GB RAM and 172 threads. Ten 4K ones used 4.9 GB RAM, with total GPU use (including other programs) at 5.6 of 6 GB. The app has no global decoder limit and no idle close. [A] This is a plausible cause of crashes and out-of-memory failures in large projects. [I]

### 2.7 Cadence [M]

With all five changes, non-blocking requests returned nothing this often:

| Source in timeline | No frame |
|---|---:|
| 30 in 30 | 0% |
| 23.976 in 30 | **20%** |
| 30 in 60 | **50%** |

The correct answer was "show the current frame again", but it had been removed. On the generic path, one missing layer withholds the **whole composite** (`S/preview_loop/render.rs:994-1035`). [C] Other moving layers stutter too.

---

## 3. Issue register

### Decoder

| ID | Evidence | Problem | Location |
|---|---|---|---|
| D1 | [M] | Frame interval stored in µs but used as ms. Tolerance reaches two frames, so a future frame is served, then the current target triggers a mid-playback seek | GP:651, 211, 273 |
| D2 | [M] | Seek epoch is guessed from a changed `segment.start`. A seek to the same position does not change it, so all new frames are rejected | GP:620, 290 |
| D3 | [M] | With no window of its own, a consumer borrows another clip's; `take_for` then discards that clip's frames | GP:829, 222 |
| D4 | [M] | Two windows per provider; a window that has served a frame is never evicted. A third distant cut gets no frames | GP:43, 859-872 |
| D5 | [M] | The reader exits at EOS; a later seek neither restarts it nor clears `ended`. The tests show the freeze; the code explains it | GP:588, 327 |
| D6 | [M] | `take_for` consumes the displayed frame, so it cannot be repeated (§2.7) | GP:253-270 |
| D7 | [M] | `KEY_UNIT` and `ACCURATE` are combined, so frames before the target are delivered and processed | GP:329, 485 |
| D8 | [C] | `sync(true)` paces decode from GStreamer's clock, though the app clock should be in control | GP:388 |
| D9 | [M] | An unlinked audio `fakesink` makes the overall seek fail for files with no audio | GP:406 |
| D10 | [C] | Stills share live windows, although the trait requires them to be private | GP:1123, X/decoder/src/types.rs:788 |
| D11 | [C] | Building a window holds the pool lock that "non-blocking" peeks need. Its two state waits alone allow up to 6 s | GP:844-881 |
| D12 | [C] | Open windows keep their old size after quality changes. The memo has no eviction and its key omits size. Buffers are not recycled on the normal path | GP:927, 798, 201 |
| D13 | [A] | No global decoder budget and no lookahead across hard cuts. Failed opens, including timeouts, stay cached | S/media_providers/cache.rs:291, P/scene/warming.rs |

### Frame format

| ID | Evidence | Problem | Location |
|---|---|---|---|
| F1 | [M] | Full-size CPU RGBA conversion happens before scaling (§2.4) | GP:399-400 |
| F2 | [C] | `VideoFrame` is RGBA8 `Vec<u8>` with no format, stride, matrix, primaries, transfer or range. It cannot represent 10-bit or HDR | X/decoder/src/types.rs:10 |
| F3 | [C] | Preview uses GStreamer and export uses FFmpeg. Without a shared colour, timing and rotation contract, results can differ | S/media_providers/slots.rs:134, X/decoder/src/asset_store.rs:282 |
| F4 | [I] | Pipeline has no explicit rotation, deinterlace or tone-mapping step, so these may render incorrectly | GP:380-430 |

### Stills, transport and clock

| ID | Evidence | Problem | Location |
|---|---|---|---|
| **T1** | [C] | **IPC stills that reach the generation bump cancel themselves.** A job starts as N, bumps to N+1 and cancels active jobs that are not N+1, including itself. It then checks that same token and returns "superseded". Likely cause of missing paused or scrubbed frames; not yet run in the full app | S/state/render.rs:331, 370; S/state/core.rs:748; S/state/render_scheduler.rs:251-260; S/commands/preview.rs:582 |
| T2 | [C] | `set_rate` does not re-anchor. Changing 1×→2× after 60 s jumps ahead 60 s. Audio stays at 1× | P/engine.rs:197, 281 |
| T3 | [A] | The running clock ignores the loop range, and the UI has no speed or loop buttons | P/engine.rs:119 |
| T4 | [C] | Progress-bar drag sends one seek per pointer move, with no keyframe-then-refine step | U/scene/preview-transport.tsx:138 |
| T5 | [A] | Preroll starts after 500 ms even with no frame, and does not check audio or queue depth. Some actions can cancel it while JS still thinks Play is pending | S/playback_clock.rs:102, S/state/core.rs:617, 757 |
| T6 | [C] | The warmer waits on `preview_waker` using `preview_generation`, a different counter. If they differ, the wait returns at once; the resulting CPU use is [I] | S/preview_loop/warmer_and_rebuilder.rs:75 |
| T7 | [A] | Pausing during an underrun can leave still work parked. A quarantined still worker never recovers | S/state/still_acquisition.rs |

### Rendering and display

| ID | Evidence | Problem | Location |
|---|---|---|---|
| R1 | [C] | One layer's underrun withholds the whole composite | S/preview_loop/render.rs:994-1035 |
| R2 | [C] | A tick takes the **new** revision but may render the **old** snapshot, then caches and publishes the result under the new revision | S/preview_loop/render.rs:259, 662, 1140 |
| R3 | [C] | Prime renders discard underrun records, then cache the result as a valid N+1 frame. They also consume frames live playback needs | S/preview_loop/render.rs:1450-1545 |
| R4 | [C] | The fast path needs exactly one pixel clip in the **whole project**, so a simple two-clip cut never qualifies | P/fast_path.rs:262-291 |
| R5 | [C] | GPU readback polls and sleeps synchronously. Each frame is then copied into a new IPC message | X/gpu/src/executor/passes.rs:739, S/frame_stream.rs:209 |
| R6 | [C] | The sender has no ack-based in-flight limit. The stream lock is held during allocation, copy and send | S/frame_stream.rs:204-253 |
| R7 | [A] | No vsync- or PTS-scheduled display; the render timer can drift. Frame age starts at ring publication, not its due time | S/preview_loop/render.rs:392, S/preview_loop/delivery.rs:240 |
| R8 | [C] | Frames with a texture get stride 0, even if they also have CPU pixels. The tap then keeps about one byte per row; scope panics are [A] | S/preview_pipeline/ring.rs:371, S/preview_pipeline/tap.rs:78 |
| R9 | [A] | About 2K+2 GPU submits for K simple layers, a full-canvas CPU seed upload, and first-use shader compilation on the render thread. The governor ignores decode, IPC and display time | X/gpu/src/executor/*, S/preview_pipeline/timing.rs:146 |
| R10 | [A] | Oversized media keeps its original upload size although targets are clamped | X/gpu/src/executor/media.rs:488 |
| R11 | [A] | The opt-in native surface marks itself failed on a frame with no GPU texture, which includes every fast-path frame. It also disables overlays | S/preview_surface/mod.rs:283 |
| R12 | [C] | `detach()` takes no context ID, so one canvas can detach another's stream. Color split views mount two canvases [A] | S/frame_stream.rs:126 |

### Audio

| ID | Evidence | Problem | Location |
|---|---|---|---|
| **A1** | [M] | For the tested MP4, MOV and WebM files, `default_track()` picks the **video** track and creating a decoder fails. TS and AVI fail to probe. The range decoder has no FFmpeg fallback, and the error becomes silence. **The extracted WAV companion normally hides this.** I tested the same Symphonia calls, not app playback | X/audio/src/lib.rs:749, 1137 |
| A2 | [A] | Audio is fully decoded up front and retained as both dry and rendered stereo `f32`: 16 bytes/frame. One 2-hour 48 kHz clip is **5.5 GB**; ten separate ones are 55 GB | P/audio_session.rs:120, 1099 |
| A3 | [A] | No output resampler, latency compensation or automatic device reopen. More than two device channels may be mishandled. Three short callbacks within about a second can stop audio | P/audio_session.rs:2927, 3024-3051 |

### Import, project panel and Source monitor

| ID | Evidence | Problem | Location |
|---|---|---|---|
| **M1** | [C] | **Pressing the mouse on a project video fetches the whole file into WebView memory and decodes its audio**, before any drag. The size is not checked | U/utils/media-extraction.ts:34-60; drag/pointer-media-drag.ts:98-113 |
| M2 | [A] | Import rules depend on the button. One route links videos ≥2 GiB; several send base64 in 1 MiB chunks, then copy again. Smaller videos and all non-video files are hashed and copied | S/commands/media.rs:455, 511, 590 |
| M3 | [A] | Some imports hash and run ffprobe while holding the project lock the clock needs | S/browser/research_acquisition.rs:755-761; rust/engine/crates/octavius-app/src/media_ops.rs:397 |
| M4 | [A] | Saved metadata lacks codec, pixel format, bit depth, colour/HDR, rotation, SAR, field order, start time, exact rational fps, VFR, alpha and audio layout. Cover art can be picked as video | octavius-media/src/media_probe.rs, octavius-app/src/media_ops.rs:351 |
| M5 | [C] | Rust records duration in **ms**; JS then replaces that asset's duration in **seconds** | media_ops.rs:355; apps/editor-ui/src/store/upload-store.ts:1203 |
| M6 | [C] | Startup imports linked files again because they are outside the assets folder. Rust-side duplicates are [I] | `media-reconciliation.ts:182-190` |
| M7 | [A] | No source-proxy system. `ProxyH264` is a timeline render cache | octavius-preview-cache/src/codec.rs:51 |
| M8 | [C] | Every grid-view video under 2 GiB mounts a `<video>`. The panel is not virtualised [A] | U/panels/project-panel.tsx:531-534 |
| M9 | [A] | The Source monitor uses the WebView and the Program monitor uses GStreamer, so their codec support can differ | U/panels/source-control-panel.tsx:30 |
| M10 | [A] | Background media work does not consistently yield to playback. There is no relink flow, and failed opens are not retried | §D13 |

### Timeline, project state and app shell

| ID | Evidence | Problem | Location |
|---|---|---|---|
| U1 | [C] | The timeline playhead moves at most ~10 times a second and writes `style.left`. **It looks jerky even when video is smooth** | U/player/live-playhead.ts:38, U/timeline/playhead.tsx:104 |
| U2 | [C] | Autosave skips only `SET_PLAYHEAD`, so play/pause schedules a synchronous full-project `localStorage` save [A: dispatch path] | U/editor.tsx:247, U/layout/editor-storage.ts:36 |
| U3 | [C] | Undoable edits clone the project, and history also serialises it [A]. Both happen under the store lock [A] | octavius-app/src/dispatch.rs:150-156, octavius-core/src/history.rs:70 |
| U4 | [A] | Zoom changes add undo steps and bump the revision, so audio may rebuild on the next freshness check | octavius-core/src/reducer/helpers.rs:123 |
| U5 | [C] | Every frame ack emits a new UI snapshot. The preview component's per-frame re-render is [A] | U/player/webgpu-preview-state.ts:107 |
| **U6** | [C] | **Risk of lost work:** localStorage errors are swallowed, Rust recovery snapshots are disabled with VCS, and Ctrl+S uses that disabled client. At boot, the localStorage copy is sent to Rust. Menu Save is separate [A] | U/layout/editor-storage.ts:33-40; U/bridge/native-vcs-client.ts:29, 37, 466; U/navbar.tsx:114 |
| U7 | [C] | The shell is its own workspace with no `[profile.release]`, so engine/export release settings do not apply. CI neither builds the shell nor tests playback [A] | apps/desktop/src-tauri/Cargo.toml |
| U8 | [C] | GStreamer runs in the app process. A native crash could close the app [I]. None occurred in the matrix, which is too small to prove safety | S/app.rs:441-450 |
| U9 | [C] | The shell cannot be assumed to build or run on Linux: GStreamer discovery needs Windows files, `preview_surface` is not platform-gated, and developer paths are hard-coded | S/gstreamer_runtime.rs, S/lib.rs:49, .cargo/config.toml |

---

## 4. Architecture decisions

| Decision | Choice | Reason |
|---|---|---|
| UI shell | **Keep Tauri + React** | The measured faults are native. The UI should send intent and show state; it should not decode or keep time |
| Playback decoder | **Keep GStreamer** | It decoded every valid test format. Replacing it would not fix D1–D6 |
| Export decoder | **Keep FFmpeg for now** | It is a child process and already part of export. Share metadata and colour rules, then compare output. Unify later only if parity tests require it |
| Frame transport | **GPU scale, then NV12/P010 in CPU memory** | It gives most of the gain without D3D/Vulkan texture sharing |
| Zero-copy decode → wgpu | **Defer** | It did not beat GPU-scale-and-download decode throughput (§2.4). It needs hal interop, fences and one path per OS. Revisit if upload or copy time becomes the bottleneck |
| Display | **Harden WebView delivery first; test native display as a spike** | Both options are constrained. The old shared-buffer path was removed and the native surface breaks overlays |
| Source monitor | **Same native media engine as Program** | One set of supported formats and one decoder budget |
| Files | **Link originals by default; make copying an explicit option** | Import time no longer grows with file size |
| Project state | **Rust is authoritative** | It prevents JS/Rust divergence. JS can keep optimistic UI state tied to a Rust revision |
| Decoder isolation | **Isolate probing and proxy building first; decide on live decoding from soak data** | Protects the riskiest first contact with a file without adding IPC to every frame |

### Target design

```text
 React UI: media panel | source + program monitors | timeline
   | typed intent                        ^ state, anchors, thumbnails
   v                                     |
 Rust ProjectStore --immutable snapshot--+--> PlaybackController
                                              (one clock, one request ID)
                                               |               |
 MediaLibrary                                  v               v
  MediaInfo, fingerprint               Compositor (wgpu)   AudioEngine (streams)
  original/proxy choice                        |
   |                                           | FrameLookup (never blocks)
   |                                           v
   +------------------------------> DecodeManager (global budget, leases)
                                     |- DecodeSession: live clip A
                                     |- DecodeSession: next cut
                                     `- private still session
                                               |
 JobManager (yields to playback)               v
  proxy | thumbnails | peaks          Presenter: due time, max 2 in flight
```

### Frame contract

Replace "`None` means any kind of failure" with explicit results:

```rust
pub enum FrameLookup {
    Ready(Arc<MediaFrame>),      // newly due frame
    Reuse(Arc<MediaFrame>),      // current frame is still correct; NOT an underrun
    Pending,                     // decoder is late
    EndOfStream(Arc<MediaFrame>),// explicit end-of-clip policy
    Failed(MediaError),          // typed and shown to the user
}

pub struct MediaFrame {
    pub planes: FramePlanes,     // Nv12 | P010 | Rgba8 | Rgba16; a GPU variant can come later
    pub coded: Size, pub visible: Rect, pub sar: Rational, pub rotation: Rotation,
    pub color: ColorInfo,        // matrix, primaries, transfer, range
    pub alpha: AlphaMode,
    pub pts: MediaTime,          // integer time, normalised to the media start
    pub duration: Option<MediaTime>, // real duration, so VFR works
    pub identity: FrameIdentity, // asset fingerprint, variant, session, seek ID
}
```

Keep integer nanoseconds or rational time inside the engine. Convert to `f64` ms only for the UI. This prevents unit bugs like D1 and M5 and avoids 23.976/29.97 drift.

---

## 5. Implementation phases

**Each fix starts with a failing test.** Keep PRs small enough to revert separately. Durations are rough estimates for one engineer who knows Rust and media, not commitments.

### Phase 0: Safety, builds and a repeatable baseline (1–2 weeks)

**Why first:** crashes can lose work, and there is no automated way to tell whether playback improved.

1. **Protect work (U6, U2):** make Ctrl+S call the real project save. Take recovery snapshots without depending on VCS: write a temp file, `fsync`, then atomically replace, and keep the last N. Save only document changes, off the UI thread. Show save errors.
   - **Migration:** Rust's on-disk project becomes the boot source. On first launch, compare it with localStorage. If they differ, **keep both and ask the user**; never pick one silently or delete localStorage.
2. **Stop the most harmful loading now (M1):** remove click/drag prewarm and the whole-file WebView fallback in the native app. Use native extraction; show an error if it fails.
3. **Builds:** remove developer paths from `.cargo/config.toml`, document setup, and detect LFS pointers with a clear "run `git lfs pull`" error. **Keep the FFmpeg hash check.** Correct the comment claiming env overrides work.
4. **Plugins:** define the required decoder, parser, converter and hardware plugins, and check them at startup. Today's check covers the core chain, not codec support. Review GStreamer/FFmpeg plugin licences and patents before shipping them.
5. **Platforms:** Windows is the release target. Gate Windows-only code and add a no-op surface elsewhere, so Linux can build and run tests. Full Linux support is a separate decision.
6. **Tests:** turn the probe into a maintained test target that calls production code, not a copy. Generate test media in CI instead of committing large files, and use a small, licensed set of real camera files. Record frame hashes as well as delivery.
7. **Trace one frame ID end to end:** requested → decoded → composited → sent → drawn. Record late, repeated, dropped and underrun frames separately.
8. **Release profile (U7):** benchmark thin LTO and codegen-unit options in the shell workspace. **Do not copy `panic="abort"`**; worker guards rely on unwinding.

**Exit:** a forced kill loses at most one snapshot interval of work; clicking a 50 GB sparse test file causes no whole-file read; CI builds the Windows shell; and the baseline report is reproducible.

### Phase 1: Decoder correctness (2–3 weeks)

**This gives the largest visible improvement.** The measured changes show what is possible, but the proper design below still has to pass the same tests.

1. **D1: use typed time.**

   ```rust
   // Before: microseconds stored, later read as milliseconds
   let interval = ((source_ms - previous) * 1000.0).max(0.0) as u64;

   // After: the type carries the unit
   let interval: MediaTime = pts.saturating_sub(previous_pts);
   ```

   Choose frames by their real interval `[pts, next_pts)`, not a widened tolerance. Allow only a small rounding margin.

2. **D6: keep the current frame.** Peeks must not consume frames. The current frame stays until the next one is due:

   ```rust
   fn lookup(&mut self, t: MediaTime) -> FrameLookup {
       let mut advanced = false;
       while self.queue.front().is_some_and(|f| f.pts <= t + ROUNDING) {
           self.current = self.queue.pop_front();
           advanced = true;
       }
       match &self.current {
           Some(f) if f.pts <= t + ROUNDING && advanced => FrameLookup::Ready(f.clone()),
           // Reuse only if this frame really covers t.
           Some(f) if f.pts <= t + ROUNDING
               && (self.next_is_after(t) || f.covers(t)) => FrameLookup::Reuse(f.clone()),
           Some(f) if self.ended_for_current_seek && t >= f.pts =>
               FrameLookup::EndOfStream(f.clone()),
           _ => FrameLookup::Pending,
       }
   }
   ```

   This sketch assumes forward playback; going backwards needs a seek. The `covers` check matters because otherwise a decoder stall would look like a valid repeat. Example: for 24-in-30, the expected sequence is `new, new, new, new, reuse`.

3. **D2, D5, D8: one owner and state machine per session:** `Opening → Prerolling → Ready → Seeking → Ready`, with `Ended`, `Failed` and `Closed`.
   - Only the session's command thread changes the pipeline. Keep only the newest pending seek.
   - Each seek gets an ID. Match the resulting `SEGMENT` to its GStreamer event **seqnum**, read via appsink events or a pad probe; never infer it from `segment.start`. **Spike:** verify seqnum propagation for every supported demuxer. If one fails, use a flush barrier owned by the session.
   - EOS is a state, not the end of the reader thread. A seek clears it and resumes reading.
   - Set appsink to `sync=false` with a small bounded queue. When the queue is full, backpressure limits decoding; the app clock chooses frames. Pause idle sessions. Test rapid pause, seek and shutdown for deadlocks.
4. **D7: separate seek modes.** Use `FLUSH|KEY_UNIT|SNAP_NEAREST` for fast scrubbing and `FLUSH|ACCURATE` for play, step and scrub release. Never show a fast-seek frame as the exact final frame.
5. **D9: handle stream selection.** Avoid decoding audio in this pipeline (for example, `decodebin3` stream selection). A smaller option is to create the sink only when a pad needs it. Handle multiple video streams, cover art and late pads explicitly.
6. **D3, D4, D10, D11: exact ownership.** A session belongs to one consumer lease and is never borrowed. Peeks read a published session handle and bounded queue, without taking the pool lock or waiting for pipeline work. Stills use a separate lease and session. Replace the two-window rule with an interim global limit, idle eviction and typed `NoCapacity`; Phase 3 adds cost-based budgeting. **Ship these together:** exact ownership alone would reach today's two-window limit sooner.
7. **D12: include the output configuration in the session identity.** On a size change, open a replacement, switch when ready, then close the old one. Remove the memo, or bound it and key it by exact frame and variant. Reuse buffers.
8. **D13: make failures recoverable.** Treat timeouts as temporary and retry with backoff. Retry permanent errors when the file fingerprint changes or the user asks. Never hold a shared lock while opening a file.

**Required tests**

- Seek to the same position 100 times, then play.
- Go 0 → end → 0 for 100 cycles, and loop a 1-second range.
- Play ten cuts from one file: adjacent, distant and overlapping.
- Cover files with no audio, multiple streams, cover art, B-frames, open GOP, VFR and non-zero start time.
- Play 23.976/24/25/29.97/30/50/59.94/60/120 fps sources in 24, 30 and 60 fps timelines. Compare the **exact frame sequence**, not just hit rate.
- Run stills during playback and 10,000 random seek/close/resize operations, with time limits. Check threads, RAM and VRAM return to baseline.

**Exit:** all pass on Windows; 24-in-30 and 30-in-60 report **0 false underruns**; no reads cross consumers; a window build never blocks a peek.

### Phase 2: Stills, transport and render-loop correctness (2–3 weeks)

1. **T1: allocate the generation before submitting the job.** Cancel older jobs, then submit with the new ID. The worker must not bump it:

   ```rust
   let req = state.begin_still_request(target)?; // checks transport, allocates ID, cancels older
   state.render_scheduler.submit(req.priority, req.generation, req.revision, work);
   // The worker checks its own token; it never creates a new generation.
   ```

   Keep transport validation and preroll invalidation atomic. Test through `octavius_render_frame`; existing direct tests bypass this fault. Prove that one still finishes and that only the newest of 100 rapid requests is shown.
2. **Separate identities:** use distinct document revision, seek ID, still request ID and presentation context. Today's shared generation lets unrelated work invalidate playback.
3. **R2: use the revision of the snapshot actually rendered:**

   ```rust
   let snapshot = current_snapshot();
   let render_revision = snapshot.revision; // use for the cache and frame labels
   ```

   A stale snapshot may be shown temporarily if labelled truthfully, but must never be cached as current.
4. **R3: disable speculative frame rendering.** Keep decoder lookahead. Bring it back only if measurements show a benefit, with non-consuming reads and no caching of incomplete frames.
5. **R1: hold each layer separately.** `Reuse` is a normal frame. On `Pending`, keep that layer's last **valid** frame from the same clip and seek ID, and count a degraded layer. Never carry frames across a cut or seek; show a defined placeholder or hold the composite until the new clip is ready. Keep the strict no-substitution rule for export and cached results.
6. **R4: check fast-path eligibility at the playhead**, not across the project. Precompute eligible time ranges per snapshot. Render both paths and compare pixels, including at cut and transition boundaries.
7. **Clock:** re-anchor before rate changes (T2). Make looping part of the running clock and send a new seek ID on each wrap (T3). Add UI speed controls only once audio supports them (Phase 5).
8. **Preroll (T5):** wait for required visible layers, a small frame queue and audio. After a short, visible "buffering" state, use the quality ladder (Phase 3). If nothing can be decoded, report it; do not silently start a frozen clock. Offline media uses a placeholder and does not block playback. Give each Play request an ID and exactly one result, so JS cannot get stuck.
9. **Scrubbing (T4):** keep one native seek in flight and replace the pending one with the newest. Show fast previews during the drag and one exact frame on release.
10. **Workers:** fix the warmer counter (T6) by using the waker's own generation. Let still workers recover from underrun and quarantine (T7). Supervise workers with limited restarts, then show an error. Keep hashing, probing, file opening and project serialisation outside shared locks (M3).
11. **R8, R10, R12:** take stride from the pixels actually present, and bounds-check scopes. Reject or safely resize oversized uploads. Make `detach(context_id)` affect only its own attachment.

**Exit:** paused seeks always end on the newest exact frame; edits never cache old pixels under a new revision; no stale frame crosses a cut; 1,000 rapid scrub steps end on the right frame; and 1 hour of play/pause/seek/edit has no stuck worker.

### Phase 3: GPU scaling, colour and decoder budget (4–5 weeks)

1. **Windows spike first (3–5 days):** test the exact chain below on NVIDIA, AMD and Intel with H.264, HEVC 8/10-bit and AV1. **The Linux CUDA results do not prove D3D11 performance.** Check element support, pixel correctness, stride and alignment, adapter choice and driver resets.

   ```text
   Windows:  hardware decode → d3d11convert (scale/format) → d3d11download → NV12/P010 → appsink
   Linux/NV: NVDEC → cudaconvertscale → cudadownload → NV12/P010 → appsink
   CPU:      software decode → threaded scale to NV12/P010 → appsink
   ```

   Add VA-API only if Linux becomes a release target. Negotiate only supported formats. Preserve alpha with RGBA/RGBA64 or a proven alpha-plane format. Never send ProRes 4444 alpha through NV12.
2. **Frame format (F2):** add `MediaFrame` behind an adapter while RGBA still works. Use shaders for NV12/P010, then remove RGBA from normal opaque video once parity passes. Preserve strides; avoid repacking unless the GPU upload needs it.
3. **Colour (F3, F4):** use one definition for 601/709/2020, full/limited range, sRGB, PQ and HLG. Define how missing tags are guessed and let users override it. Apply rotation, SAR and crop **exactly once**. Choose a deinterlacing policy. Add documented SDR tone mapping for HDR preview. Compare preview, export and reference images.
4. **Decode selection:** probe each codec/profile/bit-depth/chroma combination **on this PC**, and cache the result by GPU, driver and plugin version. Try hardware → software → proxy, with a limited number of attempts and a recorded reason. Example: an H.264 decoder may support 4:2:0 but not 4:2:2, so "supports H.264" is not enough.
5. **DecodeManager (D13):** grant leases by estimated RAM, VRAM, decode load and threads, then adjust using measurements. Priority: visible layers → next cut → paused still → Source monitor when inactive → background work. Evict idle sessions, never visible ones. Example on this PC: §2.6 measured ~470 MB RAM and ~330 MB VRAM per extra 4K 10-bit session, so use a proxy before ten are open, not after allocation fails. Use those numbers only as starting estimates. Reserve memory for the compositor, WebView and OS.
6. **Lookahead across cuts:** open and preroll the next clip 1–2 s early if the budget allows. Adjust the lead from measured opening time. Example: while clip A plays, prepare clip B at its trim-in point; at the cut, switch leases without opening a file. If the budget cannot hold both, choose B's proxy or a lower-cost variant before the cut.
7. **Quality ladder, with hysteresis:**

   ```text
   original at monitor size → 1080p → 720p → ready proxy
   → reduce video frame rate (audio and controls continue)
   ```

   If a suitable proxy is ready, it can be chosen first. Use **decode headroom, queue depth, deadline misses, RAM and VRAM**, not just compositor cost. Switch at a cut or through a prerolled replacement. Step down quickly and up slowly; never flicker between levels. Tell the user which version is playing. Paused frames may refine from the original.

**Exit:** correct images across the format and colour set; `MediaFrame` carries everything needed; smooth 4K60 8-bit and 4K30 10-bit on the Windows reference PC (§6); budgets hold with 50 sources; and overload lowers quality instead of freezing.

### Phase 4: Presentation and GPU pipeline (3–4 weeks)

1. **Presentation clock (R7):** calculate each due time from the playback anchor. Never use `now + frame_duration`, which accumulates delay:

   ```rust
   let due = anchor + rate.duration_of(frame_index - anchor_frame);
   ```

   Re-anchor on play, seek, rate, loop and audio corrections. In the WebView, keep a small queue and choose a frame in `requestAnimationFrame`, including an estimated clock offset and display delay. Measure actual draw callbacks; do not claim they prove physical screen presentation.
2. **Backpressure (R6):** allow at most two frames **from send until JS receipt/upload**. If full, replace the waiting frame with the newest and reuse its buffer. Acks release credits by context and sequence. A timeout, detach or reload must recover lost credits safely: retire the old context, so late acks cannot release new credits. Do not hold the stream lock while copying or sending. **Show the latency and memory benefit before keeping it.**
3. **Reduce copies (R5):** use reusable buffers and 2–3 asynchronous readback slots. Skip readback when nothing needs CPU pixels. Measure the Tauri/WebView queue and copies, because `channel.send` success does not mean JS received the frame.
4. **GPU work (R9):** replace the CPU seed upload with a GPU clear. Record compatible passes in one command encoder where dependencies allow. Budget the texture pool from the working set, not a fixed 64 MiB. Compile required shaders off the render thread before Play. Keep device-loss recovery. Add scissor, dirty-region or cached-layer work only if profiling supports it.
5. **UI:** publish acks outside React and update components only when the visible status changes (U5). Keep one persistent preview host across workspace switches. Compare views need explicit, independent contexts.
6. **Native-display spike (time-boxed, maximum 2 weeks):** compare the improved WebView path with (a) a native surface and (b) a supported shared-memory or GPU option. Test overlays, menus, input, IME, accessibility, mixed DPI, resizing, multiple monitors, HDR, occlusion, sleep, device loss and capture.
   - **Choose native display only if** the WebView path misses the §6 targets on reference hardware, the native one meets them, and every interaction passes.
   - Keep WebView fallback. Fix texture-less frames, stills and expose/resize redraws (R11) before any opt-in trial. Do not turn on the current flag as a shortcut.

**Exit:** frame pacing and latency meet §6; in-flight memory stays bounded during an artificial 2-second UI stall; playback recovers without replaying old frames; and workspace switching does not lose the stream.

### Phase 5: Streaming audio and A/V sync (3–4 weeks)

**A1 can ship as a small fix in Phase 1:** select the default **audio** track, or the first decodable one, and use the FFmpeg fallback for range requests. Never choose a track just because it is first:

```rust
let track = reader.tracks().iter()
    .filter(|t| is_audio_track(t))            // track type or a registered audio codec
    .find(|t| can_make_audio_decoder(t));     // then honour the user's stream choice
```

If no track is decodable, return a typed error, not silence. Test embedded audio with the extracted companion disabled.

1. **Streaming (A2):** decode 1–2 s blocks ahead, cache a bounded number, and keep a short lock-free output ring. Memory depends on active clips and lookahead, not duration. Example: 10 s of stereo `f32` at 48 kHz is **3.84 MB**, compared with 5.5 GB for today's 2-hour clip. Effects need extra lookahead and state. Include plugin latency and effect tails. Make graph changes sample-accurate and crossfade them to avoid clicks.
2. **Device handling (A3):** resample to the device rate, map channels, reopen after device loss or sleep, and avoid locks and allocation in the callback. An underrun outputs short silence and recovers; it does not stop audio permanently.
3. **Clock:** use the audible device position, including output latency where available. Use a monotonic clock when audio is absent or failed, with a continuous handover. Correct small drift gradually; re-seek on large discontinuities. Define reverse and silent gaps explicitly.
4. **Speed and loop:** choose a time-stretching library after checking quality, latency and licence. Support a defined range such as 0.5–2× with pitch preserved; clearly mute or change the policy outside it. Make audio and video loop on the same transport event. Then add speed, loop and J/K/L controls.

**Exit:** a 2-hour project meets its memory budget; no long drift or audible gap at edits; device removal and sleep recover; speed and loop stay in sync; and every supported container's embedded audio works.

### Phase 6: Media library, proxies and Source monitor (4–6 weeks)

1. **One import service (M2, M3):** use native paths from every desktop entry point and support multiple files and OS drops. **Link by default and copy only by choice.** For browser and downloaded media, stream to disk, then use the same service. Remove base64 desktop imports. Work in stages, with cancellation and progress:

   ```text
   validate → quick fingerprint → isolated probe → short DB commit → background jobs
   ```

   Use a fast fingerprint (file identity, size, mtime and sampled blocks) to notice changes. **It is not proof of identical content.** Calculate a full hash only for managed copies, deduplication or verification, as a cancellable background job. Never probe, hash or copy under the project lock. Use an idempotent import ID so a UI timeout cannot create a duplicate.
2. **Complete, versioned `MediaInfo` (M4, M5):** store every stream, rational rates and time base, start time and duration, VFR evidence, codec details, colour/HDR, rotation, SAR, field order, alpha and audio layout. Exclude cover art from normal video selection. Rust owns the record. Put units in field names and API types (`duration_us`).
   - **Migration:** re-probe available files; never guess seconds vs milliseconds from the size of the number. Keep old values for offline files and mark them unverified. Back up projects, make the migration repeatable and test downgrade behaviour.
   - Reconcile by asset ID and allowed links, and stop re-importing linked files at boot (M6). Report duplicates; merge them only with strong identity evidence.
3. **Change and offline handling (M10):** check fingerprints when files open, the project opens and the app regains focus. Use file watching only as a hint, because network drives can miss events. If content changes, invalidate derived media. Show specific states and actions: offline, unsupported, damaged, permission denied, proxy needed, retry and relink. Check duration, streams and content evidence before relinking.
4. **Proxy service (M7):** reuse the existing queue's useful rules, such as priority, cancellation, deduplication and yielding, but create a separate source job. Do **not** feed files to the timeline render-cache encoder.
   - **Triggers:** no working live decoder, decode headroom below about 1.5×, slow measured seeks, high resolution with poor random access, predicted layer overload, or user choice. Calibrate the threshold; resolution alone is not enough. Example: the 4K long-GOP test plays at 100% but takes 485 ms to seek, so it benefits from a proxy for scrubbing.
   - **Default for opaque SDR:** 720p H.264, GOP ≤15, no B-frames, with an optional 1080p version. Keep display aspect and orientation, and test that timestamps are preserved (including VFR and the normalised start time). Keep or separately index the audio streams.
   - **Alpha and HDR:** use an alpha-capable intermediate for alpha and a 10-bit variant for HDR or grading. If no correct proxy profile exists, keep using the original with the resolution ladder and say so. **Never silently drop alpha or convert HDR to SDR.**
   - Use GPU encoding only after capability and quality checks, with a software fallback. Allow one job by default. Pause or throttle it during playback, and watch disk, power and temperature. Check disk space; set a quota and eviction policy. Write to a temp file, validate it, then atomically commit it.
   - Key proxies by source fingerprint, stream, profile and encoder version. Map time explicitly between original and proxy. Switch between them only through a prerolled session. Paused frames can refine from the original; **export always uses the original**.
   - Reuse a valid proxy after restart. Test cancellation, power loss, a full disk and a source changing during encoding.
5. **Thumbnails and waveforms (M8, M10):** use cached, fixed-size images from a bounded native queue. Stream audio into versioned peak files that work for linked assets. Add cancellation, deduplication and the FFmpeg fallback. Authorise registered asset IDs, not arbitrary paths. Yield to playback. Virtualise the media panel and remove card `<video>` elements.
6. **Source monitor (M9):** give it its own controller and presentation context, but share the `DecodeManager`, media selection and audio code. Pause or lower its priority when Program plays. Support In/Out, scrub, step, audio-only files and overlays before removing the WebView player.

**Exit:** a 50 GB video appears after probing without a full read or copy; Source and Program agree on supported formats; proxy switching is frame-accurate; background work meets the interference limit in §6; and relink, replacement and failure paths work.

### Phase 7: Timeline, project state and isolation (3–5 weeks)

1. **Playhead (U1):** move it from the anchored clock in one `requestAnimationFrame` loop with `transform: translate3d(...)`. Keep store updates at about 10 Hz for labels. Account for scrolling, zoom and drag. Stop the loop when idle.

   ```ts
   const x = headLeft(clock.now(), pxPerMsRef.current) + overlayOffsetRef.current;
   el.style.transform = `translate3d(${x}px, 0, 0)`; // and stop changing `left`
   ```

2. **Timeline scale:** keep clip culling, add lane virtualisation and reduce per-clip subscriptions. Test 1,000 and 10,000 clips during playback. Add filmstrips only from the bounded thumbnail cache, if needed as a product feature.
3. **Project state (U3, U4):** Rust commits each command and returns a revision plus a small change. JS reconciles optimistic changes and fetches a full snapshot after a gap **or thrown IPC error**. Never replay a command blindly; give it an ID so retry is idempotent. Use structural sharing or inverse changes for undo; move serialisation out of the lock. Keep zoom, scroll, selection and layout out of document undo and revision. Publish immutable timing data for the clock. Test edit, undo, batch, failure and reconnect sequences.
4. **Background activity:** share or stop polling, scopes and `requestAnimationFrame` loops that nobody is viewing. Make expensive diagnostics optional. Remove web-era code only after checking desktop call paths.
5. **Isolation (U8):** run unknown-file probing and the first decode check in a short-lived helper, with time and memory limits. Export and proxy encoding already fit separate FFmpeg processes; supervise and clean them up. A helper passing does **not** prove in-app decoding is crash-safe.
   - Run fuzz, damaged-file and 24-hour tests on Windows. **If a native decoder crash is reproducible, or field data exceeds the agreed limit, move live decoding out of process.** Use bounded shared memory, a versioned protocol, heartbeats and session restart. Meanwhile, quarantine a bad codec/driver pair and use software or a proxy.
   - Ship any live helper only if it meets §6 and restarts without losing edits. Add symbolised crash reports with user consent and no media or paths by default.

**Exit:** a smooth playhead at 10,000 clips; editing during playback meets the lock and frame targets; state matches after injected IPC failures; and killing a helper does not close the app or lose edits.

### Phase 8: Production rollout (2–3 weeks, plus soak time)

1. Use a feature flag for each new path, with one release-level kill switch. **Do not mix old and new ownership within one session.** Compare old and new paths offline, not by opening twice as many decoders in user sessions. Remove old paths after two stable releases.
2. Roll out internally → opt-in beta → 10% → 50% → 100%. Stop or roll back if crash, stuck-playback, underrun or data-loss thresholds are exceeded. Desktop builds need a safe local or signed configuration mechanism for flags. Telemetry must be opt-in and exclude filenames and content. Without it, use beta diagnostic bundles; do not claim field percentages we cannot measure.
3. Publish the supported formats, hardware, plugins and known limits from test results. Update old docs or label them outdated.

---

## 6. Acceptance targets

These are **proposed** targets. Confirm them on Windows reference PCs before making them release gates. Record the exact hardware, driver, power mode, monitor and refresh rate.

- **Entry:** 4 cores, 8 GB RAM, integrated GPU.
- **Reference:** RTX 3050 or equivalent, 16 GB RAM.
- **High:** 8 or more cores, 32 GB RAM, modern discrete GPU.

| Area | Target |
|---|---|
| Entry PC | 1080p30, one layer, original; heavier media uses a ready proxy |
| Reference PC | 4K60 8-bit or 4K30 10-bit, one layer, original at a 1080p preview; four 1080p30 layers with one transform each |
| 8K, long GOP or extra layers | Smooth from suitable ready proxies; a visible, responsive fallback while they build |
| Frame sequence | At supported loads, ≥99.5% of **expected unique source frames** shown after warm-up. Repeated cadence frames are correct; timeline-skipped source frames are not counted |
| Frame pacing | p99 draw error ≤ one display refresh, and no unexplained freeze >100 ms in 10 minutes. Report refresh rate and cadence |
| Start | p95 from Play to first frame ≤250 ms warm or ≤750 ms cold on local SSD. Otherwise, show buffering |
| Scrub | p95 preview ≤100 ms with a ready proxy; p95 exact frame after release ≤250 ms proxy or ≤800 ms original |
| Cuts | No missed frame deadline at a prepared cut within budget; otherwise, switch quality before it |
| A/V sync | Absolute offset ≤40 ms p99 after warm-up, and bounded drift over 2 hours. Verify with a physical flash-and-beep capture |
| Memory | Configured limits hold; after closing, native resources return to the warm baseline with no upward trend over 50 open/close cycles. Allow for allocator and driver caches |
| UI | p95 input-to-feedback ≤100 ms during playback. No media I/O, probe or project serialisation on the UI thread or under the clock lock |
| Background work | Adds ≤0.5 percentage points of missed frames at supported loads |
| Reliability | 24-hour automated soak: no crash, deadlock, stuck worker or lost edit. Damaged files fail within a set time |

**Seeing a frame drawn in JS does not prove when it reached the screen.** Use a camera or capture hardware to validate display pacing and A/V sync.

---

## 7. Test matrix

Choose representative combinations instead of testing every possible one. Cover all pairs of major settings, plus high-risk combinations.

| Area | Cover |
|---|---|
| Video codecs | H.264, HEVC, AV1, VP8/9, MPEG-2/4, ProRes 422/4444, DNxHD/HR, MJPEG. Check codecs such as CineForm separately. Mark camera RAW unsupported unless a licensed decoder is added |
| Containers | MP4, MOV, MKV, WebM, AVI, TS/MTS and MXF |
| Pixels | 8/10/12-bit where supported; 4:2:0, 4:2:2 and 4:4:4; alpha |
| Colour | 601/709/2020, full/limited range, PQ, HLG, missing or wrong tags |
| Geometry | 480p–8K, vertical, odd sizes, SAR, crop and all rotations; images over the GPU limit |
| Timing | 23.976–120 fps, VFR, B-frames, open/closed/long GOP, non-zero start, edit lists, timestamp gaps and interlacing |
| Audio | None, multiple tracks, mono/stereo/5.1, AAC, MP3, PCM, FLAC, Opus, AC-3 and common sample rates |
| Files | Tiny, 50 GB, sparse, growing, read-only, Unicode/long path, network or slow disk, missing, replaced, truncated, corrupt and wrong extension |
| Timeline | Cuts, gaps, transitions, effects, captions, 1–8 layers, duplicate/overlapping sources, 10,000 clips |
| Operations | Play, pause, step, scrub, speed, loop, edit/undo, resize, workspace/project switch, import and background jobs |
| System | NVIDIA/AMD/Intel, software only, hybrid GPUs, low RAM/VRAM/disk, driver reset, sleep, audio device and display/DPI changes |

**CI layers**

1. **Every PR:** unit and property tests for time, frame selection and state; a small software-decoding set; contract tests; and Windows/Linux checks.
2. **Nightly:** the larger format set, randomised operations, sanitizer or race tests where supported, and memory checks.
3. **Windows GPU lab, before release:** hardware and real-media performance, pixel comparisons, physical sync checks and 24-hour soak. Use dedicated machines; compare repeated runs and confidence ranges. **Do not block PRs on noisy shared-runner fps.**

Keep the seed, trace ID, logs, media ID and app/driver/plugin versions for every failure.

---

## 8. Order, PRs and estimates

| Order | Work | Estimate | Depends on |
|---:|---|---:|---|
| 0 | Work safety, builds, test harness | 1–2 wk | — |
| 1 | Decoder correctness | 2–3 wk | Test harness |
| 2 | Stills, transport, render correctness | 2–3 wk | Frame results from 1; T1 and R2 can start earlier |
| 3 | GPU scaling, colour, budgets | 4–5 wk | 1, 2 |
| 4 | Presentation | 3–4 wk | 2; frame format from 3 |
| 5 | Streaming audio | 3–4 wk | Clock work from 2; A1 ships in Phase 1 |
| 6 | Media library, proxies, Source monitor | 4–6 wk | Session work from 1, budget from 3, audio from 5 for Source |
| 7 | Timeline, state, isolation | 3–5 wk | Can be split; U1 can ship early |
| 8 | Rollout | 2–3 wk + soak | Required features and gates |

**Total: roughly 24–35 engineer-weeks.** Proxies are required for the final promise, so importing and `MediaInfo` can start alongside Phase 3. With parallel engineers, agree the frame and media contracts first. Re-estimate after the Windows spikes and Phase 1.

**First usable milestone: Phases 0–2, about 5–8 weeks.** It should fix the known decoder, still and repeated-frame freezes. It will **not** make 8K, every HDR file, many layers or 2-hour audio production-ready; those need Phases 3–6.

### Suggested first PRs

1. Fix Ctrl+S and recovery saves, with a safe localStorage migration.
2. Stop whole-file WebView reads on click, placement and Source waveform.
3. Make the build portable, and add the production-code test harness.
4. Fix time units (D1), with the 1080p30 test.
5. Add seek IDs, EOS recovery, seek modes and `sync=false` (D2, D5, D7, D8).
6. Support files with no audio track (D9).
7. Add `FrameLookup` and current-frame reuse (D6); update **all** callers and test doubles.
8. Add exact ownership, private stills and bounded sessions **together** (D3, D4, D10, D11).
9. Fix still generation ownership through the real command path (T1).
10. Fix snapshot revision, unsafe priming and per-layer reuse (R1–R3).
11. Select the correct embedded audio track (A1).
12. Run the Windows GPU-scale spike before finalising `MediaFrame` GPU details.

For each PR: show the failing test first, record before/after results, describe rollback, and test any save-format migration.

---

## 9. Risks and open questions

| Risk or question | Plan |
|---|---|
| Linux results may not match Windows | Windows spike and release gates; no production claim before then |
| Seek seqnums may not survive every demuxer | Per-container test; session-owned flush barrier as fallback |
| Hardware decoder or driver bugs | Per-combination checks, temporary quarantine, software/proxy fallback |
| Colour may change when RGBA conversion moves to the GPU | Reference images, versioned caches and staged rollout |
| Proxies use disk and can drift in time | Quota, atomic files, source fingerprint, PTS tests and frame comparison |
| Cancellation may still block native calls | Never wait on live threads; use supervised workers and process isolation where needed |
| More decoder lookahead uses more RAM/VRAM | Global admission, measured costs, eviction and fallback before opening |
| Audio rewrite may cause clicks or wrong latency | Sample-accurate tests, staged rollout and audio capture |
| Changing project ownership may lose edits | Keep both versions on conflict; backups, idempotent commands, fault tests |
| Native display may break overlays | Time-boxed spike and full interaction gate; keep WebView fallback |
| Plugin licences and patents | Legal review before packaging; do not assume installed means redistributable |
| Is Linux a supported product? | **Decision needed.** Default: Windows release, Linux for development tests |
| Which entry-level PC must be supported? | **Decision needed.** §6 hardware is a proposal |
| Are camera RAW formats required? | **Decision needed.** They may need vendor SDKs and are not in this estimate |

## 10. What we are deliberately not doing

- **Rewriting the app or removing Tauri:** this would delay fixes to proven native faults.
- **Rewriting everything on FFmpeg:** the ownership, cadence and pacing work would still be needed.
- **Enabling the current native preview flag:** it fails on frames with no GPU texture and blocks overlays.
- **Starting with zero-copy:** decode throughput did not improve over GPU scale plus download.
- **Only increasing buffers or the two-window limit:** this would add memory and delay while keeping the bugs.
- **Converting every import:** this wastes time and disk. Create proxies only when useful.
- **Hiding failures with black frames or silence:** show and record the actual state.
- **Weakening FFmpeg integrity checks.**

## 11. Reproducing the measurements

The temporary work is in `/tmp/octprobe` (decoder) and `/tmp/octaudio` (track selection). **`/tmp` may be cleared at restart.** `/tmp/octprobe/matrix.log` contains the format results. Moving this harness into the repo and making it use production code is part of Phase 0. The copied decoder, injected metadata, filename-based defaults and bypassed epoch check must **not** ship.
