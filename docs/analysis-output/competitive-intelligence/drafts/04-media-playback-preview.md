# 04 — Media, Playback & Preview

Date 2026-12-22 · Repo `D:\Octavius_Studio_Native` (Windows) · Evidence: source only.
Every claim below cites a real file and line range that was opened in this session.
Anything not verified is explicitly labelled **UNKNOWN**, **NOT INSPECTED**, or **INFERRED**.

Scope (assigned):
- `rust/engine/crates/{octavius-media, octavius-playback, octavius-preview-cache, craft-media}/src`
- `apps/desktop/src-tauri/src`: `playback_clock.rs`, `frame_stream.rs`, `preview_loop/`, `preview_pipeline/`, `preview_render/`, `preview_surface/`, `preview_scheduler.rs`, `preview_diag.rs`, `preview_perf.rs`, `preview_edit_trace.rs`, `preview_identity.rs`, `historical_preview.rs`, `monitor_presentation/`, `source_monitor.rs`, `gstreamer_runtime.rs`, `media_fetch.rs`, `commands/{preview,preview_stream,playback,source_audio,source_monitor,source_stream,media}.rs`

Adjacent files opened only for wiring context (marked where cited): `state/transport.rs`, `state/core.rs`, `state/render.rs`, `app.rs`, `media_providers/*`, `rust/export/crates/decoder/{lib,gstreamer_provider}.rs`, `octavius-app/src/media_ops.rs`.

---

## 1. Scope & coverage ledger

Line counts measured with PowerShell `Measure-Object -Line` over the files in this session.

| Area | Files / lines in scope | Disposition |
|---|---|---|
| `apps/desktop/src-tauri/src/preview_loop/` | 6 files, 3 462 lines (`render.rs` 1 950, `delivery.rs` 551, `perf.rs` 424, `warmer_and_rebuilder.rs` 293, `governor.rs` 103, `types.rs` 154) | `render.rs` fully read (all 1 950 lines across 4 reads); `delivery.rs` fully read; `governor.rs` fully read; `perf.rs` read 1–120; `warmer_and_rebuilder.rs` read 1–200; `types.rs` fully read |
| `preview_pipeline/` | 10 files, 5 185 lines (`tests.rs` 2 444) | `ring.rs`, `render.rs`, `timing.rs`, `snapshot.rs`, `waker.rs`, `settings.rs`, `scheduler.rs`, `tap.rs` fully read; `tests.rs` structure + test-name inventory only |
| `preview_render/` | 10 files, 3 254 lines | `resolver.rs`, `isolate.rs`, `still.rs` fully read; `service.rs` (763) read ~1–120, 553–763; `worker.rs` 1–150; `reader.rs` 1–150; `status.rs` 1–120; `commands.rs` fully read; `mod.rs` fully read |
| `preview_surface/` | 3 files, 907 lines | `win32.rs` fully read; `commands.rs` fully read; `mod.rs` read 1–300 of 631 |
| `monitor_presentation/` | 6 files, 1 144 lines | `deadline.rs`, `identity.rs`, `state.rs` (1–220), `sidecar.rs` (1–180) read; `tests.rs` counted only |
| Single shell files (13) | 5 654 lines: `playback_clock.rs` 693, `frame_stream.rs` 923, `preview_diag.rs` 1 404, `preview_perf.rs` 579, `preview_scheduler.rs` 241, `preview_identity.rs` 174, `preview_edit_trace.rs` 232, `historical_preview.rs` 361, `source_monitor.rs` 487, `media_fetch.rs` 305, `preview_loop.rs` 42, `preview_pipeline.rs` 40, `gstreamer_runtime.rs` 225 | `playback_clock.rs`, `frame_stream.rs`, `preview_scheduler.rs`, `preview_identity.rs`, `preview_edit_trace.rs`, `gstreamer_runtime.rs` fully read; `preview_diag.rs` 1–260 + structure; `preview_perf.rs` 1–599; `historical_preview.rs` 1–150; `source_monitor.rs` 32–343; `media_fetch.rs` 1–150; `preview_loop.rs` fully read |
| In-scope command files (7) | 3 723 lines (`media.rs` 1 557, `preview.rs` 930, `source_monitor.rs` 382, `source_audio.rs` 254, `preview_stream.rs` 244, `playback.rs` 222, `source_stream.rs` 134) | `preview_stream.rs`, `playback.rs` fully read; `preview.rs` ~100–959; `media.rs` 100–299, 620–899, 1000–1419; `source_monitor.rs` 1–200; `source_audio.rs` 1–140; `source_stream.rs` 1–130 |
| `octavius-media/src` | 2 510 lines | `lib.rs`, `media_thumb.rs`, `media_hash.rs` fully; `media_probe.rs` 1–700; `source.rs` 1–349; `registry.rs` 1–220; `blob_registry.rs` 1–120 |
| `octavius-playback/src` | 23 631 lines (`audio_session.rs` 10 777) | `engine.rs` 1–400, `fast_path.rs` 1–220 + function inventory, `frame_cache.rs` 1–378, `audio_sink.rs` 1–150, `pcm_ring.rs` 1–120, `scene/rendering.rs` 1–220, `scene/projection.rs` 1–160, `scene/warming.rs` 1–120, `scene/context.rs` grep-level; `audio_session.rs` structural grep + 2 570–2 690 only |
| `octavius-preview-cache/src` | 5 232 lines | `lib.rs` fully; `store.rs` 1–160; `key.rs` 1–120; `codec.rs` 1–200; `reader.rs` fully; `encoder.rs` 1–224; `profile.rs` 1–299; `deps.rs` 1–120; `time.rs` 1–100; `fps.rs` 1–90; `queue.rs` 1–140 |
| `craft-media/src` | 33 408 lines | `lib.rs` fully; container implementations NOT INSPECTED (only dependency-graph role checked via `Cargo.toml`). Its demuxer/muxer correctness is out of the mission's playback focus and would need its own pass |

Scale: about **88 000 lines** of first-party Rust fall inside the assigned scope; roughly 10–12 000 were read line-by-line and the rest was structurally inspected (headers, function inventories, call-site wiring) or left NOT INSPECTED as marked.

Test-function counts (`#[test]`/`#[tokio::test]` occurrences, this session):

| Area | Tests |
|---|---|
| `preview_pipeline/` | 74 (77 test fns by grep, `tests.rs` alone is 2 444 lines) |
| `monitor_presentation/` | 28 |
| `preview_render/` | 22 |
| `preview_surface/` | 6 |
| `preview_loop/` | 2 |
| Shell `src/tests/` (preview-adjacent subset present) | 315 total in the dir, incl. `worker_clock_tests.rs` 51 666 B, `transport_tests.rs` 40 048 B, `preview_pipeline_tests.rs` 38 788 B, `still_acquisition_tests.rs` 31 775 B |
| `octavius-media` | 39 |
| `octavius-playback` | 296 |
| `octavius-preview-cache` | 75 |
| `craft-media` | 395 |

No test run was performed (rules: source only, no long builds). Test counts are static evidence, not pass/fail evidence.

---

## 2. Architecture & data flow

### 2.1 Three parallel media stacks

The media domain is deliberately split, and the split matters when interpreting any "decoder" claim:

1. **GStreamer preview decoder** (`ner_decoder::gstreamer_provider`, `rust/export/crates/decoder/src/gstreamer_provider.rs:1-15`). It is the *only* video decoder for the program monitor: `apps/desktop/src-tauri/src/app.rs:485-509` configures and initialises GStreamer fail-closed and logs "GStreamer initialized as the exclusive preview video decoder"; `gstreamer_runtime.rs:1-2` states "No FFmpeg fallback exists anywhere in this module." The pipeline is `filesrc ! decodebin ! queue ! capsfilter ! [d3d11upload ! d3d11convert ! d3d11download when available] ! videoscale ! videoconvert ! appsink` (`gstreamer_provider.rs:127-133`, `1126-1175`), with hardware detection by element presence (`d3d11*` = hardware, `avdec_*` = software, `1068-1070`, `1227-1251`).
2. **FFmpeg/ffprobe subprocesses** for everything *around* preview: import probing (`octavius-media/src/media_probe.rs:69-167`), thumbnails (`media_thumb.rs:19-100`), audio extraction to WAV (`commands/media.rs:1160-1192`), preview-cache segment encode/decode (`octavius-preview-cache/src/codec.rs:108-193`, `encoder.rs:29-67`, `reader.rs:177-201`). FFmpeg binaries are bundled and pinned: `apps/desktop/src-tauri/ffmpeg-9.0.2-essentials_build` exists, and `app.rs:569-579` caches their validated identity ("two 101 MB binaries … measured 17.5 s" without the cache).
3. **Clean-room container/bitstream stack** (`craft-media`), which is *not* on the preview path. Its consumers are `craft-audio` and, through it, `octavius-audio-lab-core` (`rust/engine/crates/craft-audio/Cargo.toml:11-51`, `octavius-audio-lab-core/Cargo.toml:17`). `craft-media` implements its own ISO-BMFF, Matroska, Ogg, AVI, Bink, MXF, MPEG-TS and VMD demuxers/muxers (`craft-media/src/lib.rs:1-25`). I did not inspect those implementations.

Consequence: "which formats can the editor open" has **two different answers** depending on the consumer. The UI dialog and asset classification use the canonical registry re-exported from `ner_decoder::formats` (`octavius-media/src/lib.rs:31-43`, `commands/media.rs:213-225`), while actual preview decoding is whatever the installed GStreamer plugin set can decode. The registry is described as "a routing hint rather than a permission gate" (`octavius-media/src/lib.rs:39-41`).

### 2.2 Import pipeline and probing

- `octavius_probe_media` (`commands/media.rs:134-202`) runs on `spawn_blocking`, computes SHA-256 while streaming the file (`octavius-media/src/media_hash.rs:20-32`), then `probe_file`.
- `probe_file_with_cancel` (`media_probe.rs:76-167`) spawns `ffprobe -v error -print_format json -show_format -show_streams`, drains stdout/stderr on helper threads, enforces a **10 s** wall-clock budget (`FFPROBE_TIMEOUT`, `media_probe.rs:27`) with kill+reap, and honours a cooperative cancel.
- Metadata extraction (`media_probe.rs:287-406`) is thoughtful: container duration first, then video stream duration, then audio; first video stream with real dimensions wins over cover art; rotation is read from the direct field, tags, or side-data display matrix and transposes reported dimensions; fps prefers `avg_frame_rate`, rejects "timescale leaks" like `90000/1` via `sane_rate`, and flags VFR when avg and r differ by >1 %.
- `probe_to_record_with_metadata` (`media_probe.rs:447-486`) builds the `AssetRecord` and prints a `[media-debug]` stream inventory line.
- Import (`commands/media.rs:633-690`): files ≥ **2 GiB** are *linked*, not copied (`is_large_video`, `is_linked_video_size`, `media.rs:558-578`; test pins 2 GiB at `media.rs:1399-1435`), smaller files go through content-addressed project storage (`project_ingest_source_timed`). A global heavy-media slot serialises import/blob-finish (45 s wait, `media.rs:18`), while audio extraction has its own lane (`media.rs:1018-1036`).
- Blob migration: chunked base64 upload with a **2 GiB** cap (`media.rs:739-862`), staged in the OS temp dir, then the same import tail.
- Audio extraction (`media.rs:1000-1286`): dedup by (canonical source path, size, mtime, in/out window, format), `ffmpeg -vn -c:a pcm_s16le -ar 48000 -ac 2`, 30 s timeout (`AUDIO_EXTRACT_TIMEOUT`, `media.rs:26`), staging file published in place, provenance fingerprint stored in `asset.probe.extracted_from`.
- Thumbnails: `extract_thumbnail` (`media_thumb.rs:19-100`) is a bounded 10 s single-frame PNG extraction. **It has no caller anywhere in the repo** (repo-wide grep for `extract_thumbnail`/`media_thumb::` finds only its definition); the `SlotOp::Thumbnail` instrumentation variant is likewise only referenced by its own test (`media_slot_metrics.rs:45,65,348`). Status: implemented in the crate, **not wired** in the shell.
- Waveforms: shell-side `WaveformCache` and peak cache live in `commands/audio.rs` (outside the assigned scope) with a RAM-tiered byte budget and tests (`apps/desktop/src-tauri/src/tests/audio_waveform_tests.rs:1-83`); DSP is `ner_audio::analysis::waveform`. The media crate itself only exposes meter/peak helpers for the mixer path (`octavius-playback/src/audio_chain.rs:30-103`).
- Proxies: `ProxyBinding`, `attach_proxy`, `effective_playback_path` exist in `octavius-media/src/registry.rs:65-71,188-213`, but repo-wide grep shows they are used only by that crate's own unit test. The shell's "proxy" is actually the **preview bake cache** (all-intra H.264 segments, §2.6), not a timeline proxy. Status: proxy *registry* implemented, **unwired**.
- Relink/offline: `AssetRegistry::detect_offline` + `relink_from_directory` (filename match, optional SHA-256 verify, typed `RelinkError`) at `registry.rs:136-186`. Repo-wide grep finds no consumer outside the crate + its test; the shell instead reports missing media through typed `AssetResolutionError`s (`media_providers/resolution.rs:29-112`) and per-source failure backoff (`media_providers/cache.rs:38-59`). Status: relink implemented in crate, **no user-facing relink path found in Rust** (the UI may implement it in TS — UNKNOWN, out of scope).
- Missing media behaviour: cross-project paths are refused by name+id, not silently served (`resolution.rs:1-112`); vendor-raw formats (BRAW/R3D/ARRIRAW/CinemaDNG) are refused *before* spawning a decoder with "requires an external SDK" (`resolution.rs:94-111`, `media_providers/vendor_formats.rs`); failed opens back off 1 s→30 s, permanent failures stay suppressed (`cache.rs:49-59`); the renderer reports skipped sources in every frame (`preview_pipeline/render.rs:522-553`).

### 2.3 Live decode → frame → ring → surface → UI

The one live delivery path (`frame_stream.rs:1-42`):

```text
playback clock (8 ms)                     playback_clock.rs:353-720
  └─ FrameScheduler.publish(desired)      preview_pipeline/scheduler.rs:22-37
       └─ render worker (own thread)      preview_loop/render.rs:71-1950
            ├─ snapshot serve           preview_pipeline/snapshot.rs:169-302
            ├─ fast path (simple clip)  octavius-playback/src/fast_path.rs:489-575
            │    or generic scene     preview_pipeline/render.rs:112-252
            ├─ frame cache probe/insert preview_loop/render.rs:631-838,1401-1508
            └─ PreviewRing.publish      preview_pipeline/ring.rs:361-558
                 └─ delivery worker      preview_loop/delivery.rs:172-538
                      ├─ deadline decision  monitor_presentation/deadline.rs:25-98
                      ├─ LastFrameTap copy  preview_pipeline/tap.rs:67-150
                      ├─ native surface?    preview_surface/mod.rs:47-53
                      └─ ORPV send          frame_stream.rs:490-579
                           └─ Tauri IPC channel → JS fetch → WebGPU texture upload
                                └─ acks: octavius_preview_{fetched,ack}
```

Key properties, all source-backed:
- The render worker samples the scheduler **once per iteration** and renders the newest desired frame, led forward by the measured latency lead. It does not run at the clock's 8 ms cadence; it runs at its own frame-budget cadence (`render.rs:549-551,1950`).
- For the live and bake workers the ring is the only hand-off to presentation: 4 slots by default, newest-wins, and it rejects frames from a stale generation or a stale same-generation revision (`ring.rs:12-15,444-510`). The paused-still path may bypass the ring and send directly on the stream when one is attached (`state/render.rs:483-531`).
- Delivery is single-consumer. It takes the newest ring frame, applies the deadline decision, copies the frame for the analysis tap, and either presents natively or sends ORPV (`delivery.rs:172-538`).
- ORPV v2 is a 72-byte little-endian header (magic, version, w/h, flags, context kind, context id, generation, revision, monotonic sequence, timestamp, frame index) followed by RGBA8 (`preview_identity.rs:9-25,116-139`).
- In-flight accounting bounds the Tauri channel's retention: 64 MiB soft, 256 MiB hard, 64 MiB cumulative forgiveness for fetched-but-never-acked frames, with separate fetched/upload ack-age rings (`frame_stream.rs:28-42,72-89,299-375`).
- GPU-only frames (texture, no CPU pixels) can be presented natively but cannot be shipped over ORPV; the live worker therefore forces readback while the stream is attached (`render.rs:110-116,190-193`; `frame_stream.rs:581-590`).

### 2.4 Playback clock, transport, preroll and A/V sync

- `PlaybackEngine` (`octavius-playback/src/engine.rs:88-367`) is a transport state machine with a monotonic anchor: `current_playhead = anchor_playhead + (now − anchor_instant) × rate` (`engine.rs:324-366`). It owns one loop predicate used by the sampler, the legacy tick and the desktop clock (`engine.rs:121-149`). Rate clamps to [0.1, 4] (`engine.rs:36-41`). Seek pauses (`engine.rs:237-246`), play re-anchors (`engine.rs:189-205`), pause freezes the *wrapped* position (`engine.rs:210-226`).
- The clock thread (`playback_clock.rs:353-720`) samples at 8 ms, writes the Store only on transitions and at 10 Hz (`371,599-616`), emits `playback-anchor` on transitions (`630-652`) and `playback-tick` every 4th tick (~30 Hz, `700-718`), and handles pause-at-end with a dedicated `playback-ended` event (`666-690`).
- **Preroll**: an accepted Play with preview enabled and a stale/incomplete snapshot arms a request; the clock renders the start frame first, waits up to 500 ms for a matching ring frame, then promotes (or force-starts). Audio starts only at promotion so A/V anchor together (`state/transport.rs:118-238`; `playback_clock.rs:169-229`).
- **A/V reconciliation** (`playback_clock.rs:85-167`): with a trusted audio clock sample at 1× (or matched rate), drift ≤250 ms trims the video anchor toward audio (bounded ±0.5 ms per correction inside `trim_audio_drift`, `engine.rs:349-356`) and publishes audio as master for that tick; beyond that, or across a loop wrap, audio is re-seeked to video; with no sample and an active-but-not-playing session, audio is recovered (max 4×/s). Audio never advances the playhead: the video anchor is what the clock samples, and a trusted audio sample can only trim it (bounded) or trigger an audio re-seek.
- Audio playback itself is `AudioSession` (`audio_session.rs:1-64`): dry PCM decoded once, per-clip racks, an SPSC ring drained by the device callback (no DSP, no allocation, no locks in the callback), 48 kHz, 128-frame blocks (`audio_session.rs:81-85`). The device callback never blocks.

### 2.5 Presentation identity and gating

Three independent identities must agree before a frame is considered "current":
1. **Wire identity** in the ORPV header (context/generation/revision/sequence/frame index/time) (`preview_identity.rs`).
2. **Composition identity** in the sidecar: structure (clip, provider key, trims, mapping id) plus per-dependency source positions (`identity.rs:1-68`). Layer 1 is exact structure equality; layer 2 compares genuine source frame indexes exactly, or bounded source-media tolerance when no frame id exists (VFR), and fails closed on any missing dependency (`identity.rs:111-159`).
3. **Monitor state**: `NeverReceived | FirstFramePending | Displaying | Obsolete | Failed`, where retained pixels are explicitly *not* current validity (`state.rs:1-25`). A domain change or structure change marks the retained image obsolete without clearing it (`state.rs:57-84,138-173`).

The sidecar holds at most 12 entries for 3 s, registered atomically with the wire sequence and acknowledged by the frontend only after a successful GPU upload (`sidecar.rs:10-12,138-174`; ack path `commands/preview_stream.rs:147-213`). The deadline decision uses real measured inputs (age from the frame's own monotonic receipt stamp, exact rational frame deadline, bounded 4-frame grace, audio-master flag, drift, newer-frame availability, coverage) and never subtracts a project timestamp from a wall clock (`deadline.rs:1-3,25-98`; `ring.rs:74-110`).

### 2.6 Preview cache (bake) pipeline

This is the persistent preview cache: "fully composited timeline previews" baked as frame-accurate segments and played back through the same ring (`octavius-preview-cache/src/lib.rs:1-33`).

- Content key (`key.rs:41-54`): schema version + sequence id + chunk frame range + SHA-256 of the canonical chunk projection + profile hash. Project revision is deliberately *not* in the key, so an undo restores an old key and reuses the old artifact (`key.rs:1-10`). Schema is v3 (`key.rs:38`).
- Profile (`profile.rs:59-98,183-220`): delivered size, `FpsKey`, tier, max edge, pixel/color format, codec id/version, encoder argv hash, renderer build id, bake raster scale (always 1.0), rendering profile. `max_edge` is excluded from the hash on purpose (`profile.rs:122-127`, test `272-299`).
- Codec (`codec.rs:42-62`): default all-intra H.264 CRF 18 in MP4 (`-g 1 -bf 0`, yuv420p, even dimensions), or lossless FFV1 in MKV for tests. `-fps_mode passthrough` both ways so ordinal == timeline frame (`codec.rs:23-28,167-193`).
- Store (`store.rs:1-32,59-81`): index file is authoritative, LRU with **10 GiB** max, **2 GiB** reserved, **8** pins; atomic-ish temp→sync→rename index swap with bounded retries, reconciled at startup; quarantined artifacts are never served.
- Reader (`reader.rs:1-21,128-175`): rawvideo pipe, sequential-only. Reaching ordinal *k* costs *k* decode-and-discard steps (bounded, on the reader worker). Backward seeks restart the pipe.
- Bake worker (`preview_render/worker.rs:1-35,64-150`): queue → isolated chunk snapshot → render → encode → probe/validate → commit-only-if-current. Cancel flag is the job's, not the preview generation's (`isolate.rs:123-160`). Bounded slices keep playback priority while still making progress.
- Reader worker (`preview_render/reader.rs:1-40,59-66`): decodes sequentially ahead of the playhead into a bounded 192 MiB queue, re-checks generation/revision stamps at publish time, publishes into the *same* `PreviewRing`, and stamps frames with current identity. The live worker skips a frame the reader already published (`preview_loop/render.rs:392-417`).
- Service state: cache is **disabled by default** (`enabled: AtomicBool::new(false)`, tier Full, `service.rs:278-279`); enabled only by the user through the five commands (`preview_render/commands.rs:22-134`).
- Isolation boundary (`isolate.rs:1-18`): bake clones the snapshot's `Arc`s once per chunk, pins raster scale at 1.0, never touches live cursors/generation/governor.
- Asset fingerprint (`isolate.rs:71-104`, `deps.rs:60-94`): import SHA-256 *plus* current (size, mtime) so an in-place overwrite is detected. **Limitation**: `fingerprint_asset` only returns a fingerprint for `runtime://sha256:` sources; plain paths/URLs are not fingerprinted (explicit test `isolate.rs:208-212`). A project whose clips reference non-content-addressed files therefore has a weaker external-change detector for the bake key. This is a documented design limit, not a hidden bug.

### 2.7 Still / scrub path (channel B)

`octavius_render_frame` (`commands/preview.rs:545-618`) submits to a priority `RenderScheduler` and awaits with a **45 s IPC deadline** (`RENDER_IPC_BUDGET`). Priorities come from the gesture (`state/render_scheduler.rs:32` names `background|thumbnail|warm|prebake`). The render body reuses a dedicated paused context, may be served from a cached segment (`preview_render/still.rs:33-120`, exact-size gate, pin for whole decode), and returns either an ORPV frame through the frame stream (when attached) or base64 PNG in the command response (`preview.rs:281-298`; `state/render.rs:451-531`). The pause path can reuse the live tap when Pause lands on its frame (`preview_pipeline/tap.rs:157-176`).

### 2.8 Source monitor

One independent session for reviewing a single asset: own clock, generation, pump thread and its own `FrameStream` (`source_monitor.rs:1-17`, `state/core.rs:315-318`). Provider is the same GStreamer/image `FrameProvider` path (`source_monitor.rs:5-8`). The pump is a simple `dt`-accumulating clock loop (`source_monitor.rs:224-249`) that calls **blocking** `provider.get_frame` (`source_monitor.rs:125-137`), unlike the program monitor's non-blocking peek. Audio audition reuses `AudioSession` through a synthetic one-clip snapshot; exactly one of Program/Source audio is audible (`commands/source_audio.rs:1-12,25-122`; exclusivity at `state/transport.rs:230-234`). Seek/step are request/response with supersession (`source_monitor.rs:139-171`).

### 2.9 Historical VCS preview

A private preview context over a historical project snapshot: own media cache, own `PreviewRenderContext`, own epochs, same GPU compositor/ORPV stream; it freezes the live clock for the duration and restores the anchor on exit (`historical_preview.rs:1-6,60-121,123-150`). It never hydrates or validates the live store.

### 2.10 GPU vs CPU, quality and resolution scaling

- Backend policy (`octavius-playback/src/scene/context.rs:20-105`): `Disabled | Auto | Shared`, chosen by `OCTAVIUS_PREVIEW_BACKEND` (`cpu/off/0`, `gpu/auto/1`, `shared/warm`). The live worker uses `Auto` with a shared warm device (`render.rs:97-116`, `context.rs:249-276`); one-shot/still contexts use the shared device if warm or stay CPU.
- GPU device-loss recovery exists with cooldown and attempt counters (`context.rs:157-171`), and hardware-decoder crash safety is a launch-time marker policy (`app.rs:511-549`).
- Every frame reports `path=cpu|gpu` from the renderer that actually produced it (`preview_pipeline/render.rs:176-195`), not from an adapter probe.
- Quality: `Half` while playing, `Full` when parked (`preview_pipeline/settings.rs:31-42`). Live raster scale = display need × governor, clamped to `[0.25, 1.0]` (`preview_loop/render.rs:467-504`, floor `types.rs:105`). The decode edge is capped at **1920** (`render.rs:506-548`). The governor ladder is `[1.0, 0.75, 0.55, 0.4]`, stepping down after 3 over-budget renders and up after 45 under-budget ones (`preview_loop/governor.rs:4-9`).
- Readback: the ORPV/WebView path needs CPU pixels, so GPU frames are read back; the native surface path disables readback (`render.rs:110-116,190-193`; `context.rs:207-208,309-317`).

### 2.11 Native preview surface (opt-in)

A Win32 child HWND + wgpu swapchain presented directly from the renderer's GPU texture (`preview_surface/mod.rs:1-8`). Activation authority is the Rust env var `OCTAVIUS_NATIVE_PREVIEW_SURFACE` (`mod.rs:23-32`); there is no second client-side switch. Visibility is fail-closed: the child is created hidden 1×1 and only shown after a first successful native present (`mod.rs:65-105`, `win32.rs:56-147`). Any genuine present failure marks a sticky `failed`, hides the child, and the ORPV path resumes on the next frame (`delivery.rs:160-170,382-435`). The swapchain/HWND teardown order is presenter-before-HWND (`mod.rs:107-113`, `win32.rs:211-221`), and shutdown detaches the surface before marking GPU shutdown (`app.rs:668-672`).

### 2.12 Threads and memory budgets

Dedicated threads found in the assigned scope (spawn sites):
- playback clock (`playback_clock.rs:335`)
- render worker (`preview_loop/render.rs:33`)
- delivery worker (`preview_loop/delivery.rs:136`)
- decode warmer (`preview_loop/warmer_and_rebuilder.rs:25`)
- snapshot rebuilder (`warmer_and_rebuilder.rs:101`)
- preview bake worker + preview reader worker (`preview_render/service.rs:290,297`)
- preview status flusher (`preview_render/status.rs:94`)
- source-monitor pump (`source_monitor.rs:225`)
Plus, adjacent: `octavius-gpu-warm` (`state/core.rs:670-680`), the audio render worker/device thread (`audio_session.rs`), and the still executor.

Memory bounds (defaults, source-cited): frame cache 60 frames **and** 128 MiB (`frame_cache.rs:259-277`); preview ring 4 slots (max 8) (`ring.rs:12-15`); ORPV in-flight 64 MiB soft / 256 MiB hard, 64 MiB cumulative forgiveness (`frame_stream.rs:72-89`); delivery gate 4 MiB and 64 MiB absolute frame budget (`delivery.rs:10-12`); reader ahead queue 192 MiB (`preview_render/reader.rs:60`); preview artifact store 10 GiB / 2 GiB reserved (`store.rs:71-81`); GStreamer window queue 8 frames and 64 MiB for 16-bit (`gstreamer_provider.rs:43-65`); audio ring preallocated SPSC (`pcm_ring.rs:1-25`).

---

## 3. Capability evidence table

Status legend: **Wired** = reachable from shipped code; **Partial** = implemented but with limits/stubs; **Unwired** = code exists with no production caller found; **Absent** = not found.

| Capability | Evidence | Status |
|---|---|---|
| Canonical format registry / classification | `octavius-media/src/lib.rs:31-43`; `registry.rs:17-35`; `commands/media.rs:204-225` | Wired |
| Container demux/mux (clean-room) | `craft-media/src/lib.rs:1-25`; consumers `craft-audio/Cargo.toml:11-51`, `octavius-audio-lab-core/Cargo.toml:17` | Wired in Audio Lab stack only; not the preview decoder |
| Metadata probe (duration/size/fps/rotation/VFR/audio) | `media_probe.rs:287-406`; `commands/media.rs:157-202` | Wired (ffprobe, 10 s budget) |
| Metadata probe text fallback | Doc claims fallback (`media_probe.rs:1-4`); code only parses JSON and errors on malformed output (`media_probe.rs:164-165`) | **Absent** (doc drift) |
| Thumbnail extraction | `media_thumb.rs:19-100` | **Unwired** in shell (no caller) |
| Waveform peaks | `audio_chain.rs:76-103`; shell cache `commands/audio.rs:760-865`; tests `tests/audio_waveform_tests.rs` | Wired (shell cache; DSP in ner_audio) |
| Proxy media (registry) | `registry.rs:65-71,188-213` | **Unwired** (only unit test) |
| Proxy-like preview bake | `octavius-preview-cache` (§2.6) | Wired, opt-in (disabled by default) |
| Relink offline asset | `registry.rs:136-186` | **Unwired** in Rust shell |
| Detect offline asset | `registry.rs:136-145` | **Unwired** (shell uses provider failure paths instead) |
| Missing/unreadable media refusal | `media_providers/resolution.rs:29-112`; `cache.rs:38-59,335-358` | Wired |
| Vendor-raw refusal with SDK reason | `resolution.rs:94-111`; `vendor_formats.rs` | Wired |
| Content hash (streaming SHA-256) | `media_hash.rs:20-32` | Wired |
| Import into project storage (dedupe) | `commands/media.rs:621-690`; blob path `735-899` | Wired |
| Large-file linked import (≥2 GiB) | `commands/media.rs:558-578,658-675`; test `1399-1435` | Wired |
| Audio extraction to WAV (dedup, provenance) | `commands/media.rs:1000-1286` | Wired |
| GStreamer preview decode | `app.rs:485-509`; `gstreamer_runtime.rs:1-2`; `ner_decoder/gstreamer_provider.rs` | Wired (exclusive) |
| FFmpeg preview fallback | `gstreamer_runtime.rs:1-2` (explicitly none) | **Absent** by design |
| Hardware decode | `gstreamer_provider.rs:1068-1070,1227-1251`; crash-marker policy `app.rs:511-549` | Wired (policy-dependent) |
| Monotonic playback anchor | `engine.rs:13-33,336-366`; `playback_clock.rs:307-331` | Wired |
| Play preroll (rendered frame before start) | `playback_clock.rs:169-229,283-305`; `state/transport.rs:118-202`; `PREROLL_MAX_WAIT` 500 ms `state/core.rs:34` | Wired |
| A/V drift trim/reseek/recover | `playback_clock.rs:85-167,439-534`; `engine.rs:349-356` | Wired |
| Loop wrap (transport) | `engine.rs:121-166`; loop retention `fast_path.rs:377-487` | Wired |
| 8 ms clock / 10 Hz store / ~30 Hz tick event | `playback_clock.rs:353-371,700-718` | Wired |
| Frame scheduler (newest-wins atomic) | `preview_pipeline/scheduler.rs:7-53` | Wired |
| Bounded preview ring with generation/revision fences | `preview_pipeline/ring.rs:230-558` | Wired |
| Ring coalescing/drop accounting | `ring.rs:343-359,576-597,661-677` | Wired |
| Delivery deadline decision | `monitor_presentation/deadline.rs:25-98`; `preview_loop/delivery.rs:90-120,302-347` | Wired |
| Two-layer composition identity + sidecar | `monitor_presentation/identity.rs:1-159`; `sidecar.rs:1-180`; ack `commands/preview_stream.rs:147-213` | Wired |
| ORPV v2 wire header | `preview_identity.rs:1-139` | Wired |
| In-flight retention bounds | `frame_stream.rs:28-42,72-89,384-437` | Wired |
| WebGPU canvas delivery (channel) | `frame_stream.rs:1-42`; `commands/preview_stream.rs:1-13,29-92` | Wired (default path) |
| Native swapchain surface | `preview_surface/mod.rs:1-8`; `delivery.rs:382-435` | Wired, opt-in by env var |
| PNG still delivery over IPC response | `commands/preview.rs:281-298,365-367`; `state/render.rs:451-531` | Wired (fallback/scrub) |
| Latency lead (A/V sync) | `preview_loop/types.rs:108-112`; `preview_pipeline/settings.rs:211-277`; `preview_loop/render.rs:552-603` | Wired |
| Quality governor | `preview_loop/governor.rs:1-112`; `preview_loop/render.rs:1690-1791` | Wired |
| Speculative prime (Stage C) | Plan + tests `preview_scheduler.rs:1-265`; **disabled** `preview_loop/render.rs:8-11` | **Partial** (implemented, disabled) |
| Paused-variant pipeline warm | Described at `preview_loop/render.rs:234-251`; body only records the revision | **Stub** (see §5) |
| Persistent preview cache (bake/serve) | §2.6 files | Wired, opt-in |
| Cached still fast path | `preview_render/still.rs:1-120` | Wired |
| Source monitor (session/stream/audio) | `source_monitor.rs`; `commands/source_*` | Wired |
| Historical VCS preview | `historical_preview.rs:60-150` | Wired |
| Analysis tap (scopes/AI/eyedropper) | `preview_pipeline/tap.rs:1-178`; `commands/preview.rs:620-655` | Wired |
| Performance report + export | `preview_perf.rs:1-599`; `commands/preview.rs:719-775` | Wired |
| Diagnostic registry (7 boundaries) | `preview_diag.rs:1-40,114-202`; command `preview.rs:844-846` | Wired |
| Edit→frame trace | `preview_edit_trace.rs:1-163` | Wired (env-disableable) |
| Stock-media download (hardened) | `media_fetch.rs:12-140` | Wired (outside playback) |

---

## 4. Performance instrumentation findings

The preview subsystem is unusual in that its instrumentation is a first-class, documented design, not log spray. Three layers exist:

**(a) Per-frame stage timing and the perf ring.**
`PreviewTiming` (`preview_pipeline/timing.rs:3-72`) carries snapshot, project→state, eval, decode (media fetch), effects, composite, grading, transition, readback, alloc/upload/fetch, scale, queue, frame-total, backend, internal and output geometry, and clip coverage. `resolution_sensitive_us` (`timing.rs:155-162`) is explicitly the sum of effects+composite+grading+transition+readback+scale and explicitly excludes decode, snapshot, eval, queue and graph overhead, with the reasoning stated: decode cost is bound by *source* resolution, so shrinking the preview cannot fix it (`timing.rs:137-150`). The report (`preview_perf.rs:135-231`) feeds the shared `ner_protocol::perf` schema (opt-in ring via `OCTAVIUS_PREVIEW_PERF=1` or the reset command; one relaxed atomic read when off). The module's own contract states that the report exposes per-stage percentiles, deadline-miss rate, the dominant stage and resource counters (`preview_perf.rs:5-15`); the `PerfReport` assembly itself lives in `ner_protocol::perf` (outside the assigned scope, not inspected). Windows-only system telemetry (RAM/commit/VRAM/process table) is kept deliberately separate from app counters (`preview_perf.rs:23-30,319-332`).

**(b) Correlation and the seven-boundary diagnostic registry.**
`preview_diag.rs:1-40` names the seven first-failure boundaries (clock→scheduler, scheduler→worker wake, worker wait, worker consume, render/decode, publish rejection, delivery/presentation) and records worker state/liveness, wait totals, scheduler publishes, render outcomes, ring outcomes, sink outcomes, and a bounded 256-entry event ring (`preview_diag.rs:50,146-202`). It is observational by contract (`preview_diag.rs:23-33`) and panics are recorded then re-raised, never swallowed (`preview_diag.rs:1188-1216`). `preview_edit_trace.rs:1-163` adds a revision/generation-keyed edit→invalidate→rebuild→publish→first-frame chain, disabled with `OCTAVIUS_EDIT_TRACE=0`.

**(c) Delivery/retention telemetry.**
`frame_stream.rs` tracks sent-but-unacked bytes with ack-age p50/p95 via separate fetched/upload rings (`frame_stream.rs:299-375`), and `ner_protocol::perf::note_ipc(copy_us, send_us)` splits copy from channel-send (`frame_stream.rs:554-564`). The delivery worker records per-frame latency stamps through the pipeline into the `frame_latency` accumulator (`preview_loop/perf.rs:1-120`) and the presentation decision is recorded by key.

**What the bottleneck structure actually is, from the code:**
1. **Source decode** is a wall the preview cannot scale away. GStreamer's appsink is bounded and non-dropping with a dedicated reader that parks on backpressure (`gstreamer_provider.rs:10-11,43-44`). The live worker runs non-blocking (`render.rs:101-105`), counts underruns, *holds the last frame*, and collapses the latency lead after any underrun so it never re-requests a target the decoder cannot reach (`render.rs:552-593,1182-1219,1291-1333`).
2. **Per-pixel work** (effects, composite, grading, transition, readback, scale) is the only cost the governor may react to. When it exceeds 80 % of budget for 3 renders, the raster scale steps down; below 50 % for 45 renders it steps up (`governor.rs:57-78`). So a heavy scene degrades spatially, not in frame rate.
3. **Fixed per-frame overhead** (graph construction, dispatch, source-rate decode, snapshot/eval) is measured separately and deliberately excluded from governor decisions (`timing.rs:137-154`).
4. **Delivery/IPC copies** are bounded, not eliminated: tap copy, ORPV header+pixels copy, Tauri channel send, JS fetch, GPU upload. Byte gates (4 MiB delivery / 64 MiB soft / 256 MiB hard) turn a slow consumer into coalesced drops rather than unbounded retention (`frame_stream.rs:72-89`; `delivery.rs:10-12,348-363`).
5. **Presentation** is a deadline decision, not a queue: late frames are dropped only if a newer one exists, otherwise held (never a black gap) (`deadline.rs:72-98`).

**What is not measured (explicitly, by the project itself):** `tests/ab_4k_preview.rs:243-246` lists WebView2 paint, frontend GPU upload, end-to-end first-present, CPU/GPU utilisation, allocation count and out-of-sink copy volume as UNMEASURED. I found no committed end-to-end frame-time dataset in the repo (verify artifacts are not source evidence). So the instrumentation is strong at *attribution within Rust*, weak at *proving the final displayed latency*.

---

## 5. Defects, stubs, dead code, risks

Severity: H = user-visible correctness/perf, M = capability gap, L = hygiene.

**Stubs / disabled features**
1. **M** — Speculative prime is compiled out: `SPECULATIVE_PRIME_ENABLED: bool = false` (`preview_loop/render.rs:8-11`), while `preview_scheduler.rs` implements and tests the full priority policy. The whole Stage C block (`render.rs:1792-1937`) is dead in production.
2. **M** — Paused-variant warm is a stub: the comment describes dry-running representative frames through the long-lived context (`render.rs:234-241`), but the body only assigns `last_warmed_revision = revision` (`render.rs:242-251`). Caveat: base GPU warm does exist on its own thread (`commands/playback.rs:57-116`, `state/core.rs:670-680`), so this is specifically the paused *variant* warm, not all warming.
3. **M** — Thumbnail extraction is unwired (see §2.2). `SlotOp::Thumbnail` is referenced only by its own test.
4. **M** — Proxy registry and asset relink/offline detection have no production caller in Rust (see §2.2).
5. **L** — `MIN_RASTER_SCALE` is dead but retained with a `#[allow(dead_code)]` and an honest note (`preview_loop/types.rs:95-99`).

**Doc/code drift**
6. **L** — `media_probe.rs:1-4` claims a text-scrape fallback that does not exist (`media_probe.rs:164-165`).
7. **L** — `commands/preview.rs:815-823` describes the render loop as emitting `octavius://preview-frame` with PNG; the active architecture is the ORPV channel and `preview_identity.rs:100-103` states there is no such event. `preview_loop.rs:17-35` has the same stale description (and is heavily mojibake-corrupted).
8. **L** — `tests/ab_4k_preview.rs:1-3` describes the decoder as "streaming ffmpeg" while the preview decoder is GStreamer.
9. **L** — Pervasive **mojibake in source comments** (UTF-8 box-drawing/arrows decoded as CP1252 then re-encoded), e.g. `preview_loop.rs:17-35`, `playback_clock.rs:12,536`, `preview_loop/render.rs:13`, `commands/media.rs:130`. It does not affect behaviour but makes comments unreadable and is a sign of an encoding round-trip somewhere in the toolchain.

**Duplicated paths / competing interpretations**
10. **M** — Four frame producers feed the same presentation surface: live render worker, cached-segment reader, paused/scrub stills, and historical VCS preview (plus the independent source monitor stream). The architecture documents one ring and one consumer, and each producer is identity-stamped, but this is a large surface for supersession bugs; the code has many era/fence guards precisely because of it (`ring.rs:184-199,456-510`; `delivery.rs:241-286`).
11. **L** — Two FPS models coexist: exact-rational `FrameRate` in the live shell path (`preview_pipeline/timing.rs:369-386`) and bit-exact `f64` in the bake cache (`octavius-preview-cache/src/fps.rs:1-59`), with f64 also used by the decoder/fast path. Each is justified locally; whether they agree at NTSC rates for cache-hit purposes is **UNKNOWN** (see §7).
12. **L** — Legacy audio sink is feature-gated (`legacy-audio-sink`) and inert in production (`audio_sink.rs:28-34,47-88`; `state/transport.rs:209-211`), while `AudioSession` is authoritative. The transport still calls the legacy sink (`transport.rs:235-238`), which is harmless but a second audio path to reason about.
13. **L** — Legacy test-only helpers kept alongside authoritative ones: `compute_time_for_frame` (`types.rs:114-120`), `png_identity_hash` (`types.rs:132-141`), `select_fps_for_frame` (`types.rs:144-153`), `preview_frame_is_fresh`/`current_preview_key` (`commands/preview.rs:832-835,930-...`).

**Correctness / robustness risks**
14. **M** — Bake-key external change detection only fingerprints `runtime://sha256:` sources (`preview_render/isolate.rs:71-104`; test `208-221`). A clip referencing a plain path or asset URL can have its file replaced without changing the bake key. Documented as a design consequence, but it is a real cache-correctness edge.
15. **M** — Segment seek is sequential: reaching ordinal *k* decodes *k* frames (`reader.rs:1-21`). Bounded and off the playback hot path, but a backward seek restarts the pipe; the reader repositions only beyond 900 frames forward / 300 backward (`preview_render/reader.rs:63-66`).
16. **L** — Source monitor uses dt accumulation (`source_monitor.rs:45-57`) and blocking `get_frame` (`125-137`) on its pump, unlike the program monitor's anchor clock and non-blocking peek. Long source playback can drift relative to the program's anchor model, and a slow source decode stalls the pump.
17. **L** — `PreviewSurface` / Win32 code is Windows-only, and `preview_render/commands.rs:8-14` imports `std::os::windows::ffi::OsStrExt` and the `windows` crate without `cfg(windows)`, while `windows` is a `cfg(windows)` dependency (`Cargo.toml:138-144`). The product targets Windows (`x86_64-pc-windows-msvc` per lead notes), so this is a portability gap rather than a current build break; macOS/Linux preview would not compile these modules.
18. **L** — The still PNG path and the live ORPV path deliver the same frame in two different shapes (`preview.rs:281-298` vs `preview_identity.rs`); consumers must not confuse PNG bytes with RGBA (the ring enforces `EncodedPng` vs `Rgba`, `ring.rs:22-32,372-427`).
19. **L** — `source_position_tolerance_us` uses `f64` fps rather than the exact rational rate (`monitor_presentation/identity.rs:100-109`); tolerance is bounded 1–200 ms so the practical risk is low, but it is a second rate interpretation in the identity path.

**Stability strengths (evidence, not just claims)**
- Panic guards record then re-raise (`preview_diag.rs:1188-1216`); the bake worker `catch_unwind`s a chunk panic and converts it to a failed chunk (`preview_render/worker.rs:111-128`).
- Allocation failures are handled with `try_reserve` at every multi-MB copy: frame stream (`frame_stream.rs:526-545`), tap (`tap.rs:89-118`), cache insert (`render.rs:1436-1505`), cache read (`preview.rs:777-813`), segment decode (`reader.rs:95-108`).
- Lost-wakeup hazards are defended with generation-snapshot-before-check and regression tests (`waker.rs:7-19,36-56`; `playback_clock.rs:263-305`; `tests/worker_clock_tests.rs:1096-1140`).
- Lock discipline is documented and tested (one lock per statement, publish gate, no double-lock) (`playback_clock.rs:16-32`; `delivery.rs:241-247`).
- Ring slots always release on every outcome so a dropped frame cannot wedge presentation (`delivery.rs:430,468-470`).

---

## 6. Test evidence

Static inventory only (no run). Highlights:

- **Shell pipeline** (`preview_pipeline/tests.rs:2444` lines, 77 test fns) covers: ring newest-wins/backpressure/pixel validation, stale generation and same-generation stale revision rejection, GPU texture frames not reinterpreted as RGBA/PNG, tap compaction and safe recycling, snapshot single-flight and `publish_monotonic` (F-03), stale-while-revalidate serving, font timeout fallback, deadline/lead math, preroll readiness identity, waker concurrency, exact-rate frame-key matrix incl. long timelines and mixed source/sequence rates, and a streaming playback test that advances frames while the clock runs (`1486+`).
- **Worker/clock** (`tests/worker_clock_tests.rs`, 50+ tests) covers preroll arming/retarget/abandon/force-start, lost-wakeup boundary, drift policy, cancellation token independence, publish-time stale generation/revision rejection, and native non-presented fallthrough to ORPV (`1294+`).
- **Presentation** (`monitor_presentation/tests.rs`, 28 tests) and integration (`tests/monitor_presentation_integration_tests.rs`) cover identity matching, sidecar acks, deadline decisions and state transitions.
- **Preview cache** (`octavius-preview-cache`, 75 tests) covers store commit/restart/reconcile/eviction/pins/path containment/quarantine (`store.rs:909-1084`), profile hashing incl. the max-edge flip-flop regression (`profile.rs:271-299`), codec dimension constraints, encoder/reader round-trip.
- **Playback engine** (`octavius-playback`, 296 tests across the crate) includes transport, loop, drift trim, fast-path eligibility/holds/scaling, frame-cache byte budget, PCM ring, audio session.
- **Media** (`octavius-media`, 39) covers probe extraction edge cases (NTSC, VFR, timescale leak, rotation carriers, missing duration), source resolution, registry relink/proxy/gc, blob registry.
- **Opt-in/ignored**: `tests/ab_4k_preview.rs:46-48` (`#[ignore]`, needs `OCTAVIUS_AB_MEDIA`); several GPU cache tests in `preview_pipeline/tests.rs:2162+` gate on a GPU fixture; tests that spawn ffmpeg return early if the binary is missing (`encoder.rs:186-196`, `reader.rs:216-241`).

Gaps in test evidence: no test proves the delivered end-to-end latency to the WebView canvas (unmeasurable headless by design, `ab_4k_preview.rs:243-246`); the native surface has only 6 tests and its real swapchain presentation is not exercised in them; the unwired thumbnail/proxy/relink code is tested only at unit level.

---

## 7. Open questions

1. **NTSC cache identity**: do the exact-rational `FrameRate` (live) and bit-exact `f64 FpsKey` (bake) always agree for 24000/1001 vs the rounded 23.976 double? Both are "exact" in their own representation, but they are different numbers if the project stores a rounded f64. A mismatch would be a safe miss (rebake), never wrong pixels, but it would silently kill cache hits. Needs a targeted test.
2. **Real-world bottleneck**: the attribution model is strong, but no committed measurement answers which stage dominates on typical projects. The ab_4k harness exists precisely for this and has not been run in this session.
3. **Native surface adoption**: it is env-var opt-in and fail-closed to the WebView path. Is it used in production? Unknown from source alone.
4. **Hardware decode by default?** The decoder policy demotes hardware after a crash marker; whether the default ranking uses DXVA in normal launches depends on `ner_decoder::decoder_policy` (outside assigned scope) and the user's plugins.
5. **Source monitor clock**: is the dt-based pump accurate enough for long sessions compared with the program anchor model? There is no drift test analogous to the program clock's.
6. **Relink and thumbnails in the UI**: they may be implemented in TypeScript (`apps/editor-ui`), which is outside this assignment. From the Rust side there is no caller.
7. **craft-media**: which exact containers and hostile-input guarantees are exercised in the shipped Audio Lab path is not established here (33 408 lines NOT INSPECTED).
8. **`audio_session.rs`** (10 777 lines) was structurally inspected only; its DSP, live/fallback parity and device handling deserve a dedicated evidence pass.
