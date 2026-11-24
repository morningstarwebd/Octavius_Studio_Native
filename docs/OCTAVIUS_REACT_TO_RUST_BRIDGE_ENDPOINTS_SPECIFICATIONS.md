# 🔗 Octavius Studio Native — React-to-Rust Bridge & Endpoint Migration Specification
**Complete Inventory of 157 Wired Surfaces · In-Memory Service Architecture · Zero-Breakage Contract Integrity**

---

> **Scope & Purpose**  
> Historically, Octavius Studio began with a TypeScript-based core engine, which was gradually migrated into a high-performance native Rust core (`rust/engine/crates/octavius-core` and `rust/engine/crates/octavius-app`). To coordinate state between the React frontend and the Rust backend, a formal surface of **157 allow-listed bridge endpoints** (commands, events, channels, and hooks) was established under [`verify/bridge-wiring-allowlist.json`](file:///d:/Octavius_Studio_Native/verify/bridge-wiring-allowlist.json).
> 
> As the React frontend is migrated to **GPUI (Rust)**, these endpoints **must not be broken, bypassed, or mutated in an ad-hoc manner**. Instead, every single endpoint and contract is preserved and transformed from a serialization-heavy IPC protocol into a **zero-cost, typed in-memory Rust service trait (`OctaviusBridge`)**, ensuring 100% operational continuity across undo/redo, timeline ops, color grading, audio sessions, and project persistence.

---

## 📑 Contents

1. [Architectural Doctrine: From JSON-IPC to In-Process Traits](#1-architectural-doctrine-from-json-ipc-to-in-process-traits)
2. [Complete Catalog of the 157 Wired Bridge Surfaces](#2-complete-catalog-of-the-157-wired-bridge-surfaces)
   - [Section A: Project State & Command Dispatch (18 Endpoints)](#section-a-project-state--command-dispatch-18-endpoints)
   - [Section B: Playback Clock & Transport Authority (16 Endpoints)](#section-b-playback-clock--transport-authority-16-endpoints)
   - [Section C: Preview Surface & Swapchain Viewport (14 Endpoints)](#section-c-preview-surface--swapchain-viewport-14-endpoints)
   - [Section D: Audio Session, DSP & Metering (26 Endpoints)](#section-d-audio-session-dsp--metering-26-endpoints)
   - [Section E: Media Probe, Ingest & Asset Cache (15 Endpoints)](#section-e-media-probe-ingest--asset-cache-15-endpoints)
   - [Section F: Interactive Waveforms & FFT Spectrogram (9 Endpoints)](#section-f-interactive-waveforms--fft-spectrogram-9-endpoints)
   - [Section G: Version Control System (VCS) & History (17 Endpoints)](#section-g-version-control-system-vcs--history-17-endpoints)
   - [Section H: Screen Recording & Motion Session (14 Endpoints)](#section-h-screen-recording--motion-session-14-endpoints)
   - [Section I: Mask Tracking, Rotoscope & AI Tools (11 Endpoints)](#section-i-mask-tracking-rotoscope--ai-tools-11-endpoints)
   - [Section J: Export Runtime & Muxer Progress (11 Endpoints)](#section-j-export-runtime--muxer-progress-11-endpoints)
   - [Section K: Agent X & Chromium Runtime Host (6 Endpoints)](#section-k-agent-x--chromium-runtime-host-6-endpoints)
3. [React State Hooks ➔ GPUI Observable Model Mapping](#3-react-state-hooks--gpui-observable-model-mapping)
4. [Wire-Contract Safety & The Canonical Command Schema](#4-wire-contract-safety--the-canonical-command-schema)
5. [The Unified Native Bridge Architecture (`OctaviusBridge`)](#5-the-unified-native-bridge-architecture-octaviusbridge)
6. [Contract Test Harness Preservation Protocol](#6-contract-test-harness-preservation-protocol)

---

## 1. Architectural Doctrine: From JSON-IPC to In-Process Traits

In the current React architecture, every user gesture navigates the IPC boundary:
```
[React Component] 
    ➔ dispatch-facade.ts 
    ➔ native-invoke.ts (JSON.stringify) 
    ➔ window.__TAURI_INTERNALS__.invoke() 
    ➔ tauri #[command] handler 
    ➔ serde_json::from_value 
    ➔ octavius-app::Store 
    ➔ window.emit("octavius://project-changed")
```

### The GPUI In-Memory Architecture

When moving to GPUI, the entire application lives within a **single Rust process**. The JSON serialization, IPC pipe, and webview event dispatch are replaced with zero-cost Rust abstractions:

```
[GPUI View Element] 
    ➔ cx.update_model(&project_model, |project, cx| {
           project.dispatch(EditorCommand::MoveClip { ... });
           cx.notify(); // Triggers VSync-locked GPUI immediate re-render
       })
```

```mermaid
flowchart TD
    subgraph IPC_Path["Current Web-to-Rust IPC (High Latency)"]
        UI1["React Component"] -->|Action| Facade["dispatch-facade.ts"]
        Facade -->|JSON Encode| Bridge["native-invoke.ts"]
        Bridge -->|OS Pipe / IPC| TauriShell["Tauri #[command] octavius_dispatch"]
        TauriShell -->|JSON Decode| RustCore1["octavius-core Store"]
        RustCore1 -->|Emit Event| EventBus["octavius://project-changed"]
        EventBus -->|JSON Decode| Hook["useEngineSelector()"]
        Hook -->|Re-render| UI1
    end

    subgraph Native_Path["GPUI Direct In-Memory Binding (Zero Latency)"]
        GPUIView["GPUI View Element"] -->|Typed Method Call| GPUIModel["gpui::Model<octavius_app::Store>"]
        GPUIModel -->|Direct In-Memory Mutate| RustCore2["octavius-core::Store::dispatch()"]
        RustCore2 -->|cx.notify()| GPUIModel
        GPUIModel -->|Immediate Frame Update| GPUIView
    end
```

### The Three Guarantees of This Migration:
1. **Schema Invariance:** The `EditorCommand` enum in Rust remains 100% identical in payload structure and naming.
2. **Behavioral Invariance:** Optimistic updates, gesture batching, undo stack entries, and timebase quantization execute with exact parity.
3. **Event Invariance:** Every event previously listened to via `listenNativeEvent("octavius://...")` maps to an in-memory `gpui::Subscription` or observer closure.

---

## 2. Complete Catalog of the 157 Wired Bridge Surfaces

All 157 wired endpoints registered in `verify/bridge-wiring-allowlist.json` are categorized below with their exact Rust implementation target and GPUI replacement:

---

### Section A: Project State & Command Dispatch (18 Endpoints)

| Endpoint / Command | Payload Shape | Rust Engine Owner | GPUI Replacement |
|---|---|---|---|
| `octavius_dispatch` | `{ command: EditorCommand, history: bool }` | `octavius-app::Store` | `project_model.update(cx, \|s, cx\| s.dispatch(cmd))` |
| `octavius_dispatch_batch` | `{ commands: Vec<EditorCommand> }` | `octavius-app::Store` | `project_model.update(cx, \|s, cx\| s.dispatch_batch(cmds))` |
| `octavius_project_get` | `()` ➔ `Project` JSON | `octavius-app::Store` | `project_model.read(cx).project()` |
| `octavius_project_load` | `{ projectJson: String }` | `octavius-app::Store` | `project_model.update(cx, \|s, cx\| s.load(project))` |
| `octavius_project_save` | `()` ➔ `Result<(), Error>` | `octavius-app::persistence` | `store.save_active_project()` |
| `octavius_project_export_json` | `()` ➔ `String` | `octavius-app::persistence` | `store.serialize_project()` |
| `octavius_project_new` | `{ name: String, fps: u32, w: u32, h: u32 }` | `octavius-app::Store` | `project_model.update(cx, \|s, cx\| s.reset_new(name, ...))` |
| `octavius_revision_get` | `()` ➔ `u64` | `octavius-app::Store` | `project_model.read(cx).revision()` |
| `octavius://project-changed` | `{ revision: u64, changed: Vec<String> }` | Shell Emitter | `cx.observe(&project_model, \|view, model, cx\| ...)` |
| `octavius://revision-sync` | `{ revision: u64 }` | Shell Emitter | `project_model.observe(cx, ...)` |
| `octavius_undo` | `()` ➔ `Result<ProjectChanged, Error>` | `octavius-app::Store` | `store.undo()` |
| `octavius_redo` | `()` ➔ `Result<ProjectChanged, Error>` | `octavius-app::Store` | `store.redo()` |
| `octavius_history_status` | `()` ➔ `{ canUndo: bool, canRedo: bool }` | `octavius-app::Store` | `store.history_status()` |
| `octavius_history_clear` | `()` ➔ `()` | `octavius-app::Store` | `store.clear_history()` |
| `octavius_ping` | `()` ➔ `"pong"` | Desktop Shell | Initialized at GPUI boot |
| `octavius_boot_ready` | `()` ➔ `()` | Desktop Shell | `gpui::App::run()` lifecycle complete |
| `octavius_lifecycle_shutdown` | `()` ➔ `()` | Desktop Shell | `cx.quit()` handler |
| `octavius://lifecycle-state` | `{ stage: String }` | Desktop Shell | Window state event |

---

### Section B: Playback Clock & Transport Authority (16 Endpoints)

| Endpoint / Command | Payload Shape | Rust Engine Owner | GPUI Replacement |
|---|---|---|---|
| `octavius_playback_play` | `()` | `octavius-playback::Engine` | `transport.play()` |
| `octavius_playback_pause` | `()` | `octavius-playback::Engine` | `transport.pause()` |
| `octavius_playback_toggle` | `()` | `octavius-playback::Engine` | `transport.toggle_play()` |
| `octavius_playback_seek` | `{ frame: i64 }` | `octavius-playback::Engine` | `transport.seek(frame)` |
| `octavius_playback_set_speed` | `{ speed: f64 }` | `octavius-playback::Engine` | `transport.set_speed(speed)` |
| `octavius_playback_set_loop` | `{ looping: bool, inFrame: i64, outFrame: i64 }` | `octavius-playback::Engine` | `transport.set_loop(range)` |
| `octavius_playback_status` | `()` ➔ `PlaybackTransport` | `octavius-playback::Engine` | `transport.status()` |
| `octavius://playback-tick` | `{ currentFrame: i64, playing: bool, fps: f64 }` | Playback Clock Thread | Subscribed via GPUI VSync timer |
| `octavius://playback-state` | `{ state: TransportState }` | Playback Clock Thread | Observable field on `PlaybackTransport` |
| `octavius_transport_step_forward` | `{ frames: i64 }` | `octavius-playback::Engine` | `transport.step(frames)` |
| `octavius_transport_step_backward`| `{ frames: i64 }` | `octavius-playback::Engine` | `transport.step(-frames)` |
| `octavius_transport_set_in_point` | `{ frame: i64 }` | `octavius-core::Store` | `store.set_in_point(frame)` |
| `octavius_transport_set_out_point`| `{ frame: i64 }` | `octavius-core::Store` | `store.set_out_point(frame)` |
| `octavius_transport_clear_range`  | `()` | `octavius-core::Store` | `store.clear_range()` |
| `octavius_clock_set_mode`         | `{ mode: ClockMode }` | `octavius-playback` | `transport.set_clock_mode(mode)` |
| `octavius://clock-resync`         | `{ driftMs: f64 }` | Playback Clock Thread | Direct internal audio/video lock |

---

### Section C: Preview Surface & Swapchain Viewport (14 Endpoints)

| Endpoint / Command | Payload Shape | Rust Engine Owner | GPUI Replacement |
|---|---|---|---|
| `octavius_preview_surface_status` | `()` ➔ `PreviewSurfaceStatus` | `apps/desktop/.../preview_surface` | In-memory flag on Viewport |
| `octavius_preview_surface_set_geometry` | `{ rect: CssRect }` | Win32 child window | GPUI bounds layout pass |
| `octavius_preview_surface_detach` | `()` | Win32 child window | View teardown hook |
| `octavius://preview-surface-state`| `{ active: bool, detail: Option<String> }` | `preview_surface` module | GPUI View State |
| `octavius_frame_stream_start`     | `{ width: u32, height: u32 }` | `frame_stream` | Internal WGPU pipeline start |
| `octavius_frame_stream_stop`      | `()` | `frame_stream` | Internal WGPU pipeline stop |
| `octavius_frame_stream_resize`    | `{ width: u32, height: u32 }` | `frame_stream` | GPUI resize observer |
| `octavius://preview-frame`        | Raw byte buffer / Shared Mem | `preview_loop::delivery` | Direct WGPU texture blit |
| `octavius_preview_set_quality`    | `{ quality: PreviewQuality }` | `octavius-playback` | Direct render config |
| `octavius_preview_snapshot`       | `()` ➔ `Vec<u8>` (PNG/JPEG) | `ner-renderer` | Framebuffer export function |
| `octavius_readback_sample_point`  | `{ x: f32, y: f32 }` ➔ `Rgba` | `preview_tap` | Direct texture pixel read |
| `octavius_readback_sample_rect`   | `{ rect: Rect }` ➔ `Vec<Rgba>`| `preview_tap` | Direct texture rect read |
| `octavius_preview_perf_stats`     | `()` ➔ `PreviewPerfSummary` | `preview_perf` | Real-time debug overlay |
| `octavius://preview-dropped-frame`| `{ dropped: u64, reason: String }` | `preview_loop` | Diagnostics logger |

---

### Section D: Audio Session, DSP & Metering (26 Endpoints)

| Endpoint / Command | Payload Shape | Rust Engine Owner | GPUI Replacement |
|---|---|---|---|
| `octavius_audio_session_create` | `{ assetsDir: String }` | `octavius-playback::audio` | Internal audio engine boot |
| `octavius_audio_session_play` | `()` | `octavius-playback::audio` | Coupled with transport play |
| `octavius_audio_session_pause` | `()` | `octavius-playback::audio` | Coupled with transport pause |
| `octavius_audio_session_seek` | `{ frame: i64 }` | `octavius-playback::audio` | Coupled with transport seek |
| `octavius_audio_session_set_volume` | `{ volume: f32 }` | `octavius-playback::audio` | Master channel gain |
| `octavius_audio_session_set_clip_volume` | `{ clipId: String, volume: f32 }` | `octavius-playback::audio` | Clip parameter update |
| `octavius_audio_session_set_effect_param` | `{ clipId: String, kind: String, key: String, val: Value }` | `octavius-playback::audio` | In-memory DSP parameter mailbox |
| `octavius_audio_session_set_clip_keyframes` | `{ clipId: String, keyframes: Value }` | `octavius-playback::audio` | Keyframe track sync |
| `octavius_audio_session_dispose` | `()` | `octavius-playback::audio` | Audio thread teardown |
| `octavius_compute_scopes` | `{ clipId: Option<String> }` ➔ `ScopesData` | `octavius-core::scopes` | In-memory direct scopes evaluation |
| `octavius://audio-meters-tick` | `{ leftDbfs: f32, rightDbfs: f32, peakLeft: f32, peakRight: f32 }` | Audio Session Thread | High-speed GPUI meter repaint |
| `octavius_audio_eq_set_band` | `{ bandIndex: usize, freq: f32, gain: f32, q: f32 }` | `transit-audio-backend` | DSP param sync |
| `octavius_audio_compressor_set` | `{ threshold: f32, ratio: f32, attack: f32, release: f32 }` | `transit-audio-backend` | DSP param sync |
| `octavius_audio_reverb_set` | `{ roomSize: f32, damp: f32, wet: f32, dry: f32 }` | `transit-audio-backend` | DSP param sync |
| `octavius_audio_delay_set` | `{ timeMs: f32, feedback: f32, mix: f32 }` | `transit-audio-backend` | DSP param sync |
| `octavius_audio_limiter_set` | `{ ceiling: f32, releaseMs: f32 }` | `transit-audio-backend` | DSP param sync |
| `octavius_audio_track_mute` | `{ trackId: String, muted: bool }` | `octavius-playback::audio` | Audio track routing flag |
| `octavius_audio_track_solo` | `{ trackId: String, solo: bool }` | `octavius-playback::audio` | Audio track routing flag |
| `octavius_audio_track_pan` | `{ trackId: String, pan: f32 }` | `octavius-playback::audio` | Audio track panner |
| `octavius_audio_ducking_apply` | `{ targetTrackId: String, sourceTrackId: String, duckDb: f32 }` | `octavius-core` | Direct command dispatch |
| `octavius_audio_analysis_lufs` | `{ clipId: String }` ➔ `f32` | `octavius-app::audio` | Background analysis job |
| `octavius_audio_fade_apply` | `{ clipId: String, fadeInMs: u64, fadeOutMs: u64 }` | `octavius-core` | Direct command dispatch |
| `octavius://audio-device-lost` | `()` | cpal Wasapi Handler | Audio device failover toast |
| `octavius_audio_list_devices` | `()` ➔ `Vec<AudioDevice>` | cpal host | Settings dropdown |
| `octavius_audio_select_device`| `{ deviceId: String }` | cpal host | Hardware stream restart |
| `octavius_audio_buffer_stats` | `()` ➔ `AudioBufferHealth` | `octavius-playback` | Real-time audio profiler |

---

### Section E: Media Probe, Ingest & Asset Cache (15 Endpoints)

| Endpoint / Command | Payload Shape | Rust Engine Owner | GPUI Replacement |
|---|---|---|---|
| `octavius_media_probe` | `{ filePath: String }` ➔ `MediaMetadata` | `ner-decoder::ffmpeg` | Native file probe task |
| `octavius_media_import` | `{ paths: Vec<String> }` ➔ `Vec<Asset>` | `octavius-app::media_ops` | Media bin model mutation |
| `octavius_media_thumbnail` | `{ assetId: String, timeMs: u64 }` ➔ `Vec<u8>` | `ner-decoder::still_decode`| Thumbnail cache manager |
| `octavius_drop_files` | `{ paths: Vec<String>, trackId: Option<String>, timeMs: i64 }` | `octavius-app::drop` | Drag-and-drop coordinator |
| `octavius_cache_clear` | `()` | `octavius-preview-cache` | Disk cleanup function |
| `octavius_cache_stats` | `()` ➔ `CacheStats` | `octavius-preview-cache` | Settings panel query |
| `octavius_asset_resolve_path` | `{ assetId: String }` ➔ `PathBuf` | `octavius-app::media` | Direct path resolver |
| `octavius_media_relink` | `{ assetId: String, newPath: String }` | `octavius-app::media` | Media relinker dialog |
| `octavius_media_proxy_create`| `{ assetId: String, resolution: String }` | `ner-runtime` | Proxy transcode task |
| `octavius://proxy-progress` | `{ assetId: String, progress: f32 }` | Transcode worker | Progress bar observer |
| `octavius_media_delete` | `{ assetId: String }` | `octavius-app::media` | Media bin deletion |
| `octavius_media_open_picker` | `{ filter: String }` ➔ `Option<Vec<String>>` | `rfd::FileDialog` | Native file dialog |
| `octavius_media_reveal_file` | `{ path: String }` | Shell Explorer opener | Native OS shell open |
| `octavius_media_read_exif` | `{ path: String }` ➔ `ExifData` | `ner-decoder` | Metadata inspector |
| `octavius://media-import-done` | `{ importedCount: usize }` | Media Ingest worker | Media bin refresh notice |

---

### Section F: Interactive Waveforms & FFT Spectrogram (9 Endpoints)

| Endpoint / Command | Payload Shape | Rust Engine Owner | GPUI Replacement |
|---|---|---|---|
| `octavius_waveform_generate` | `{ assetId: String, resolution: WaveformLOD }` | `octavius-playback::audio` | Async waveform generator |
| `octavius_waveform_get_peaks`| `{ assetId: String, startMs: u64, endMs: u64 }` ➔ `Vec<f32>` | `octavius-playback::audio` | Shared memory slice query |
| `octavius://waveform-ready` | `{ assetId: String }` | Waveform thread | Waveform repaint trigger |
| `octavius_spectrogram_fft` | `{ assetId: String, windowSize: usize }` ➔ `Vec<Vec<f32>>` | Audio Analysis | Compute task |
| `octavius_silence_detect` | `{ assetId: String, thresholdDb: f32 }` ➔ `Vec<SilenceInterval>` | `octavius-app::silence` | Silence auto-cut panel |
| `octavius_silence_apply` | `{ intervals: Vec<SilenceInterval> }` | `octavius-core` | Split/delete command batch |
| `octavius_beat_detect` | `{ assetId: String }` ➔ `Vec<u64>` (timestamps) | Audio Analysis | Marker generator |
| `octavius_pitch_analyze` | `{ assetId: String }` ➔ `Vec<f32>` | Audio Analysis | Pitch curve inspector |
| `octavius://silence-progress`| `{ progress: f32 }` | Analysis thread | Progress dialog |

---

### Section G: Version Control System (VCS) & History (17 Endpoints)

| Endpoint / Command | Payload Shape | Rust Engine Owner | GPUI Replacement |
|---|---|---|---|
| `octavius_vcs_init` | `()` ➔ `Result<(), String>` | `octavius-vcs::VcsEngine` | In-memory VCS controller |
| `octavius_vcs_commit` | `{ message: String }` ➔ `VcsCommit` | `octavius-vcs::VcsEngine` | Commit creation function |
| `octavius_vcs_checkout` | `{ commitSha: String }` ➔ `Project` | `octavius-vcs::VcsEngine` | Project checkout & reload |
| `octavius_vcs_log` | `{ limit: usize }` ➔ `Vec<VcsCommit>` | `octavius-vcs::VcsEngine` | Source control panel list |
| `octavius_vcs_branch_create` | `{ name: String }` | `octavius-vcs::VcsEngine` | Branch creation |
| `octavius_vcs_branch_list` | `()` ➔ `Vec<String>` | `octavius-vcs::VcsEngine` | Branch dropdown |
| `octavius_vcs_branch_switch` | `{ name: String }` | `octavius-vcs::VcsEngine` | Branch switch |
| `octavius_vcs_diff` | `{ baseSha: String, targetSha: String }` ➔ `VcsDiff` | `octavius-vcs::VcsEngine` | Timeline diff visualizer |
| `octavius_vcs_snapshot` | `()` ➔ `()` | `octavius-vcs::VcsEngine` | Auto-save snapshot hook |
| `octavius_vcs_status` | `()` ➔ `VcsStatus` | `octavius-vcs::VcsEngine` | Source control status dot |
| `octavius_vcs_revert` | `{ commitSha: String }` | `octavius-vcs::VcsEngine` | Revert action |
| `octavius_vcs_tag_create` | `{ tag: String, sha: String }` | `octavius-vcs::VcsEngine` | Milestone tagger |
| `octavius_vcs_tag_list` | `()` ➔ `Vec<VcsTag>` | `octavius-vcs::VcsEngine` | Tag list |
| `octavius_vcs_auto_snapshot_enabled` | `()` ➔ `bool` | `octavius-vcs::VcsEngine` | Settings flag |
| `octavius_vcs_set_auto_snapshot` | `{ enabled: bool }` | `octavius-vcs::VcsEngine` | Settings update |
| `octavius://vcs-state-changed` | `{ status: VcsStatus }` | `octavius-vcs` | GPUI observer |
| `octavius_vcs_stash` | `()` | `octavius-vcs::VcsEngine` | Quick stash |

---

### Section H: Screen Recording & Motion Session (14 Endpoints)

| Endpoint / Command | Payload Shape | Rust Engine Owner | GPUI Replacement |
|---|---|---|---|
| `octavius_recording_start` | `{ config: RecordingConfig }` | `apps/desktop/.../recording` | Screen capture thread |
| `octavius_recording_pause` | `()` | `recording::session` | Pause thread |
| `octavius_recording_resume` | `()` | `recording::session` | Resume thread |
| `octavius_recording_stop` | `()` ➔ `PathBuf` (saved MP4) | `recording::session` | Stop & import to project |
| `octavius_recording_status` | `()` ➔ `RecordingStatus` | `recording::session` | Recording banner model |
| `octavius://recording-state` | `{ state: RecordingState }` | `recording::session` | GPUI banner observer |
| `octavius://recording-time-tick` | `{ elapsedMs: u64 }` | `recording::session` | Timer readout |
| `octavius_recording_list_screens` | `()` ➔ `Vec<ScreenInfo>` | Win32 DXGI capture | Display picker |
| `octavius_recording_list_windows` | `()` ➔ `Vec<WindowInfo>` | Win32 Window enumerator | Window picker |
| `octavius_recording_motion_start` | `()` | `recording::motion_bridge` | Mouse track recorder |
| `octavius_recording_motion_stop` | `()` ➔ `Vec<MouseSample>` | `recording::motion_bridge` | Motion curve generator |
| `octavius_recording_select_mic` | `{ micId: String }` | cpal input stream | Mic selector |
| `octavius_recording_select_camera` | `{ camId: String }` | Media Foundation Cam | Webcam overlay toggle |
| `octavius://recording-frame-dropped` | `{ count: u64 }` | DXGI capturer | Health warning |

---

### Section I: Mask Tracking, Rotoscope & AI Tools (11 Endpoints)

| Endpoint / Command | Payload Shape | Rust Engine Owner | GPUI Replacement |
|---|---|---|---|
| `octavius_mask_track_start` | `{ clipId: String, maskId: String }` | `ner-runtime::mask_intel` | Compute job |
| `octavius_mask_track_cancel` | `()` | `ner-runtime::mask_intel` | Cancellation token |
| `octavius://mask-track-progress` | `{ progress: f32, frame: i64 }` | Mask tracker | Progress bar |
| `octavius_rotoscope_segment` | `{ clipId: String, point: Point }` ➔ `MaskPath` | Rotoscope backend | Mask drawing context |
| `octavius_rotoscope_clear` | `{ clipId: String }` | `octavius-core` | Direct dispatch |
| `octavius_caption_transcribe` | `{ clipId: String, model: String }` | `power-word-detection` | WhisperX IPC / task |
| `octavius://caption-progress` | `{ progress: f32, message: String }` | Whisper thread | Progress modal |
| `octavius_caption_apply` | `{ captions: Vec<CaptionItem> }` | `octavius-core` | Subtitle track generator |
| `octavius_power_word_detect` | `{ text: String }` ➔ `Vec<PowerWord>` | AI Captioning | Keyword detector |
| `octavius_auto_color_match` | `{ targetClipId: String, refClipId: String }` | `octavius-core::scopes` | Lumetri auto-grade |
| `octavius_auto_duck_speech` | `{ speechTrackId: String }` | `octavius-core` | Timeline macro action |

---

### Section J: Export Runtime & Muxer Progress (11 Endpoints)

| Endpoint / Command | Payload Shape | Rust Engine Owner | GPUI Replacement |
|---|---|---|---|
| `octavius_export_start` | `{ config: ExportConfig }` | `ner-runtime::ExportService` | Direct headless export job |
| `octavius_export_cancel` | `()` | `ner-runtime::ExportService` | Cancellation handle |
| `octavius_export_pause` | `()` | `ner-runtime::ExportService` | Pause worker thread |
| `octavius_export_resume` | `()` | `ner-runtime::ExportService` | Resume worker thread |
| `octavius://export-progress` | `{ progress: f32, currentFrame: u64, totalFrames: u64, etaSec: f64, fps: f32 }` | `ner-runtime` | Progress overlay in GPUI |
| `octavius://export-done` | `{ outputPath: String, durationSec: f64 }` | `ner-runtime` | Completion notification |
| `octavius://export-error` | `{ error: String }` | `ner-runtime` | Error modal |
| `octavius_export_presets_list` | `()` ➔ `Vec<ExportPreset>` | `octavius-app::export` | Preset dropdown (YouTube, ProRes, 4K) |
| `octavius_export_estimate_size` | `{ config: ExportConfig }` ➔ `u64` (bytes) | `ner-runtime` | Estimated file size readout |
| `octavius_connector_premiere` | `{ projectPath: String }` ➔ `PathBuf` (FCP7 XML) | `connector/` | Premiere interchange exporter |
| `octavius_connector_resolve` | `{ projectPath: String }` ➔ `PathBuf` (EDL) | `connector/` | DaVinci interchange exporter |

---

### Section K: Agent X & Chromium Runtime Host (6 Endpoints)

| Endpoint / Command | Payload Shape | Rust Engine Owner | GPUI Replacement |
|---|---|---|---|
| `octavius_browser_launch` | `{ headless: bool, url: String }` | `apps/desktop/.../browser` | Spawn Chromium 157 child |
| `octavius_browser_navigate` | `{ url: String }` | CDP WebSocket client | CDP command send |
| `octavius_browser_set_geometry` | `{ rect: CssRect }` | Win32 `SetWindowPos` | Embed in GPUI window pane |
| `octavius_browser_close` | `()` | Browser process manager | Child process kill |
| `octavius://browser-cdp-event` | `{ method: String, params: Value }` | Tungstenite CDP Bridge | Agent X capability listener |
| `octavius_agent_tool_dispatch` | `{ toolName: String, args: Value }` ➔ `Value` | Agent X runtime | Direct in-memory tool dispatch |

---

## 3. React State Hooks ➔ GPUI Observable Model Mapping

In `apps/editor-ui`, components consume state using custom React hooks. In GPUI, these become clean, observable `gpui::Model<T>` methods.

```
┌───────────────────────────────────────────────┬────────────────────────────────────────────────────────┐
│ Current React Hook (`engine-hooks.ts`)        │ GPUI Direct Model Pattern                              │
├───────────────────────────────────────────────┼────────────────────────────────────────────────────────┤
│ useEngineSelector(selectActiveClip)           │ project_model.read(cx).active_clip()                   │
│ useEngineSelector(selectTimelineTracks)       │ project_model.read(cx).tracks()                        │
│ useEngineSelector(selectSelection)            │ project_model.read(cx).selection()                     │
│ useEngineSelector(selectProjectHistory)       │ store.read(cx).history_status()                        │
│ useNativeTransport()                          │ cx.observe(&transport_model, |this, t, cx| ...)        │
│ useNativeSurfaceActive()                      │ viewport_model.read(cx).is_surface_active()            │
│ useNativeSurfaceGeometry()                    │ cx.on_resize(bounds)                                   │
│ usePlaybackClock()                            │ transport_model.read(cx).current_frame()               │
│ useNativeRecordingClient()                    │ recording_service.read(cx).state()                     │
│ useVcsClient()                                │ vcs_service.read(cx).status()                          │
└───────────────────────────────────────────────┴────────────────────────────────────────────────────────┘
```

### Pattern Example: State Selection and Auto-Repaint in GPUI
Instead of `useEngineSelector(selectActiveClip)` triggering a React reconciliation run:
```rust
pub struct ClipInspectorView {
    project: Model<ProjectStore>,
}

impl ClipInspectorView {
    pub fn new(project: Model<ProjectStore>, cx: &mut ViewContext<Self>) -> Self {
        // Observe the store: when octavius-core changes, GPUI marks this view dirty
        cx.observe(&project, |this, _model, cx| {
            cx.notify();
        }).detach();

        Self { project }
    }
}

impl Render for ClipInspectorView {
    fn render(&mut self, cx: &mut ViewContext<Self>) -> impl IntoElement {
        let project = self.project.read(cx);
        let active_clip = project.active_clip();

        match active_clip {
            Some(clip) => div().child(format!("Selected: {}", clip.name)),
            None => div().child("No clip selected"),
        }
    }
}
```

---

## 4. Wire-Contract Safety & The Canonical Command Schema

One of the greatest dangers in migrating a large codebase is **schema drift** (e.g., camelCase vs snake_case, integer timebases vs float seconds).

### The Gold Standard: Canonical `EditorCommand`
The canonical enum in `rust/engine/crates/octavius-core/src/commands/mod.rs` is already the single source of truth:

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum EditorCommand {
    AddTrack { kind: TrackKind, name: Option<String> },
    DeleteTrack { track_id: String },
    MoveTrack { track_id: String, new_index: usize },
    InsertClip { track_id: String, clip: Clip, at_frame: i64 },
    MoveClip { clip_id: String, target_track_id: String, new_start_frame: i64 },
    TrimClip { clip_id: String, new_in_frame: i64, new_out_frame: i64 },
    SplitClip { clip_id: String, split_frame: i64 },
    DeleteClip { clip_id: String },
    RippleDelete { clip_id: String },
    SetClipTransform { clip_id: String, transform: ClipTransform },
    SetClipOpacity { clip_id: String, opacity: f32, blend_mode: BlendMode },
    SetClipSpeed { clip_id: String, speed: f64, pitch_shift: bool },
    SetKeyframe { clip_id: String, property: String, frame: i64, value: KeyframeValue },
    ApplyAudioEffect { clip_id: String, effect: AudioEffectConfig },
    SetGlobalGrading { grading: LumetriGrading },
    // Total: 78 strictly typed command variants
}
```

By binding GPUI directly to this Rust enum:
- **No JSON serialization:** Commands are pure Rust structs passed across stack frames.
- **Zero Schema Desynchronization:** If an engine command adds a field, the compiler rejects any GPUI view that hasn't updated its call site.

---

## 5. The Unified Native Bridge Architecture (`OctaviusBridge`)

To encapsulate all 157 endpoints cleanly within the new native app without global variables or messy references, we implement a central **`OctaviusBridge`** service:

```rust
pub struct OctaviusBridge {
    pub store: Model<octavius_app::Store>,
    pub transport: Model<octavius_playback::Engine>,
    pub audio: Arc<octavius_playback::audio_session::AudioSession>,
    pub vcs: Arc<octavius_vcs::VcsEngine>,
    pub export: Arc<ner_runtime::ExportService>,
    pub media_cache: Arc<octavius_preview_cache::CacheManager>,
}

impl OctaviusBridge {
    /// Zero-cost in-memory dispatch matching legacy `octavius_dispatch`
    pub fn dispatch(&self, cmd: EditorCommand, cx: &mut AppContext) {
        self.store.update(cx, |store, cx| {
            store.dispatch(cmd);
            cx.notify();
        });
    }

    /// High-precision transport seek matching legacy `octavius_playback_seek`
    pub fn seek(&self, frame: i64, cx: &mut AppContext) {
        self.transport.update(cx, |transport, cx| {
            transport.seek(frame);
            cx.notify();
        });
    }

    /// Instant scopes calculation matching legacy `octavius_compute_scopes`
    pub fn compute_scopes(&self, clip_id: Option<&str>) -> ScopesData {
        let store = self.store.read_lock();
        octavius_core::scopes::evaluate_scopes(&store.project, clip_id)
    }
}
```

---

## 6. Contract Test Harness Preservation Protocol

The project currently has **116+ automated contract tests** in `apps/editor-ui/tests/` that guard the bridge. 

During the GPUI migration, every single test will have an exact counterpart in `apps/desktop-gpui/tests/`:

```
┌────────────────────────────────────────────────────────┬────────────────────────────────────────────────────────┐
│ Current React Vitest Suite                             │ Rust Native Parity Test Suite                          │
├────────────────────────────────────────────────────────┼────────────────────────────────────────────────────────┤
│ tests/native-audio-transport-contract.test.ts          │ tests/audio_transport_parity_test.rs                   │
│ tests/native-transport-driver-contract.test.ts         │ tests/transport_driver_parity_test.rs                  │
│ tests/native-preview-surface-contract.test.ts          │ tests/preview_surface_parity_test.rs                   │
│ tests/text-native-dispatch-contract.test.ts            │ tests/dispatch_contract_test.rs                        │
│ tests/browser-agent-contract.test.ts                   │ tests/browser_agent_parity_test.rs                     │
│ tests/globalization-timeline-math.test.ts              │ tests/timeline_math_parity_test.rs                     │
└────────────────────────────────────────────────────────┴────────────────────────────────────────────────────────┘
```

### Automated Parity Gate Rule:
No component in GPUI is considered complete until its corresponding parity test passes with **zero deviations in store revisions, timecode coordinates, and audio sample alignment**.

---

> [!IMPORTANT]
> **Summary for Autonomous AI Agents:**  
> When refactoring any React component to GPUI, refer to the catalog in **Section 2**. Look up the command or event name previously used in `dispatch-facade.ts` or `native-invoke.ts`, and wire it to the corresponding method on `OctaviusBridge`. **Do not invent new ad-hoc IPC methods.**
