# Octavius Studio — Pipeline & Subsystem Audit (2026-10-27)

> **Verification addendum — 2026-11-09 (audio engine re-audit).** This document is a historical snapshot. The following audio claims in it are corrected or superseded as of this date (see the two marked cells above for detail):
> - **G-C / "NOT EXPORTED — audio fades" is stale** — fades are consumed by the Rust export mixer via `apply_fades`/`apply_fades_block` in `rust/export/crates/audio/src/rack/automation_helpers.rs`.
> - Line 212's "Audio drift threshold **50 ms**" remains accurate (`playback_clock.rs:368-383`, legacy sink only); the native `AudioSession` path has **no drift correction**; A/V drift has never been measured; W12.1 remains open.
> - § metering ("peak/RMS", `audio_chain.rs`) describes test/tooling helpers, not the live path — live meters tap the native session at 20 Hz or run browser FFTs on the UI thread.
> - All numbers cited anywhere in this document are point-in-time measurements with hardware unrecorded; none were re-measured on 2026-11-09.

Covers: the native-preview multiply-overflow panic (fixed), the EXPORT pipeline
(analysis only — **no export code was changed**), and the PLAYBACK / LIVE
RENDERING / PREVIEW machinery (analysis only). Every claim cites `file:line`.

---

## PART 1 — Panic fix (APPLIED — the only code change in this audit)

### Error

```
[octavius] native preview scrub failed; the monitor keeps its last frame
"preview render task failed: task 809 panicked with message
 \"attempt to multiply with overflow\""
```

Surfaced at `apps/editor-ui/src/features/editor/player/native-preview-scrub.ts:500`
via `octavius_render_frame` (`apps/desktop/src-tauri/src/commands/preview.rs:495-509`).

### Location method

The desktop shell installs a panic hook that records every panic payload **with
file:line** into a per-process temp log
(`apps/desktop/src-tauri/src/startup_probe.rs:87, 204-217`):

```
panic payload="attempt to multiply with overflow"
at=D:\Octavius_Studio_Native\rust\export\crates\renderer\src\vendor\lights.rs:267:11
```

### Root cause — the math

`boxes_for_gauss()` (Kovesi/Wells 3-pass box-blur Gaussian approximation,
`rust/export/crates/renderer/src/vendor/lights.rs:259`) computed in **i32**:

```
wideal = √(12σ²/n + 1)          wl = ⌊wideal⌋   (forced odd)
mideal = (12σ² − n·wl·wl − 4n·wl − 3n) / (−4wl − 4)
```

The glow / edge-glow effects pass `sigma = radius_px` **unclamped** into
`gaussian_f32 → boxes_for_gauss` (`renderer/src/effects/lights.rs:60-67, 137,
148`); radius is a keyframable effect parameter, so any magnitude can reach it.
When σ ≳ 23,000, `n·wl·wl` exceeds `i32::MAX` → overflow panic in debug builds
(the dev build). `effects/blur.rs` already had the guard — its donor wrapper
clamps sigma to the image size (`sigma.min(w.max(8)·2)`, NaN/inf → 0.0,
`rust/export/crates/effects/src/blur.rs:89-99`) — `vendor/lights.rs` did not.

### Fix (3 edits, `rust/export/crates/renderer/src/vendor/lights.rs`)

1. `gaussian_f32` clamps sigma to the image size exactly like the donor wrapper
   in `blur.rs` ("beyond a few image sizes every radius gives the same (flat)
   result" — pixel-identical output for all sane values); NaN/inf → no blur.
2. `boxes_for_gauss` math moved i32 → **i64** with a sanity cap (1M px), so no
   input magnitude can panic it (also guards saturated casts of +inf).
3. Regression-lock test `gaussian_f32_huge_and_nonfinite_sigma_never_overflows`.

**Verified:** `cargo test -p ner-renderer --lib vendor::lights` — 12/12 passed
(11 pre-existing + 1 new).

Note: the file lives in the shared renderer crate (used by preview AND export);
the change is purely the crash fix — no export behavior was altered.

---

## PART 2 — EXPORT PIPELINE AUDIT (analysis only — no changes made)

### 2.1 End-to-end flow

```mermaid
flowchart LR
    A[Navbar export buttons<br/>navbar.tsx:227,254,421,431] --> B[use-download-state startExport<br/>:144-179]
    B --> C[createExportSnapshot<br/>render/export/snapshot.ts:46]
    C --> D{validateSnapshot gate<br/>snapshot-validator.ts:310}
    D -->|FAIL| X[abort export]
    D -->|pass| E{resolveExportTransport<br/>tauri-export-adapter.ts:46}
    E -->|default tauri-ipc| F["IPC octavius_export_start<br/>tauri-export-adapter.ts:99"]
    E -->|legacy| G["WS ws://127.0.0.1:9876<br/>native-export-adapter.ts:600"]
    F --> H["export.rs worker:<br/>project_to_state + project_to_audio_snapshot<br/>export.rs:372-373"]
    G --> I["snapshot JSON → ProjectState<br/>export/crates/snapshot/src/project_state.rs:174"]
    H --> J["ner-runtime run_export_job<br/>runtime/src/pipeline.rs:101"]
    I --> J
    J --> K[Preflight capability check<br/>pipeline.rs:147-177] --> L[AudioMixer render<br/>:224-241] --> M["Frame loop 0..total_frames<br/>t = frame/fps·1000<br/>pipeline.rs:438-454<br/>evaluate → GPU/CPU render → encode → mux (ffmpeg)"]
```

Key mechanics:

- `createExportSnapshot()` (`render/export/snapshot.ts:46`, SNAPSHOT_VERSION 2):
  marks → `startFrame/endFrame/totalFrames` (:55-68); hidden-track filter
  (:74-86); per-clip canonicalized crop/masks (`snapshot-canonicalize.ts:237/88`);
  appliedEffects (:118-123); merged-clip children recursively (:128-166);
  transitions with family/shader/resolvedControls (:171-179); fonts expanded
  per-face (:238-431); `globalGrading` (:452).
- **Two transports, one render engine — but the render source of truth differs**:
  Tauri rebuilds state from the shell project (`export.rs:372` →
  `rust/engine/crates/octavius-playback/src/scene/projection.rs:298`); the WS
  path renders the frontend-built JSON snapshot. Audio snapshot injects default
  `volume/fadeInMs/fadeOutMs` keys (`audio_export.rs:55-70`).
- Codec/container: Tauri honors user selection (~60 pairings via muxer profiles,
  `rust/export/crates/muxer/src/profiles.rs:392`); legacy WS hardcodes
  `h264/mp4/high` (`native-export-adapter.ts:767-770`).

### 2.2 Feature coverage — "is everything exportable?"

| Feature | Preview mechanism | Serialized to export? | Native consumes? | Verdict |
|---|---|---|---|---|
| Lumetri color grading (per clip) | WebGL + CSS approximation | ✅ per-clip `lumetri-color`/`asc-cdl` | ✅ full native kernel (temp/tint/exposure/contrast/curves/wheels/HSL/vignette) `renderer/src/lumetri.rs`; flatten `effect_eval/params.rs:119-380`; bridges `:121,208` | **EXPORTED FULLY** |
| Curves / HSL / wheels UI | React panel + WebGL | ✅ nested params | ✅ `params.rs:314-377` | **EXPORTED FULLY** |
| Keyframes (transforms + effect params) | engine tracks | ✅ canonical tracks `effect.{id}.{param}` (`snapshot-canonicalize.ts:88-213`) | ✅ preset-aware sampler, per-segment interpolation, bezier/spring presets, nested Lumetri animation (`keyframe_eval.rs`; `easing_catalog.rs:206,318-319`; `bridges.rs:156-209`) | **EXPORTED FULLY** |
| Motion / transforms (x,y,scale,rotate,opacity,anchor) | player/styles.ts | ✅ percent→factor canonicalization (`:32-49,123-156`) | ✅ | **EXPORTED FULLY** |
| Text layers / captions | React text + animation gallery | ✅ words, per-word overrides, fonts per-face | ✅ native typography + word animation (`validate.rs:281-304`; `word_animation.rs`; `typography_eval/`) | **EXPORTED FULLY** |
| Transitions (104 kinds) | WebGL compositor | ✅ kind, family, shader, resolvedControls, placement, easing, params | ✅ GPU/CPU kernels + placement enum; unsupported kinds degrade with loud warning (`pipeline.rs:179-194`) | **EXPORTED — except `reverse` silently dropped** |
| Speed (playbackRate, timeRemap, reverse) | player time remap | ✅ keyframable | ✅ static + keyframed source-time LUT; `details.reverse` supported (`clip_eval.rs:312-447`, reverse `:379-401`) | **EXPORTED FULLY** |
| Crop | preview crop | ✅ canonical fractions (`snapshot-canonicalize.ts:237-284`) | ✅ CPU composite + GPU `fs_crop` (composite.rs:76-162; gpu `executor/transform.rs:539-654`) | **EXPORTED FULLY** |
| Blur / sharpen / brightness / contrast / adjust | CSS filter | ✅ browser percent → canonical factor (`from_browser.rs:21-36,202-219`) | ✅ | **EXPORTED FULLY** |
| Audio volume / mute / mixer rack | audio sink graph | ✅ `details.volume`, track muted, effects | ✅ track mute honored, rack with automation (`export/crates/audio/src/lib.rs:58-66,156-216`) | **EXPORTED FULLY** |
| Global grading (Color workspace flag) | workspace tint | ✅ in snapshot (`snapshot.ts:452`) | ❌ preflight marks unsupported on BOTH backends → **hard abort** (`analyzer.rs:202-216` → `pipeline.rs:172-174`) | **NOT EXPORTED — blocks export when enabled** |
| Audio fades (fadeInMs/fadeOutMs) | native preview applies (`engine/audio-preview.ts:26-34` → `audio_sink.rs:251`) | ✅ keys written (`audio_export.rs:61-69`) | ✅ **Consumer EXISTS — `apply_fades` in `rust/export/crates/audio/src/rack/automation_helpers.rs`** (whole-buffer + `apply_fades_block` for the 128-frame live path) | **EXPORTED** (corrected 2026-11-09) |
| Overlays / stickers | video clips on overlay tracks | serialized but **rejected** | skipped (`clip_eval.rs:105-114`) | **NOT EXPORTED — export BLOCKED** (frontend gate `use-download-state.ts:162-167`, `snapshot-validator.ts:66`) |
| Motion graphics | React preset components | serialized but rejected | skipped | **NOT EXPORTED — export BLOCKED** |
| Adjustment layers | applied to underlying clips | ✅ | rendered with warn (`core.rs:490`) | **EXPORTED (warn)** |
| Shape clips | canvas | ✅ | warn-only | **PARTIAL** |
| Merged (nested) clips | children composited in preview | ⚠️ WS: children serialized (`snapshot.ts:128-166`); Tauri: **children dropped** (`projection.rs:361-362`) | only `ClipType::Merged` arm renders children (`core.rs:505-522`); neither transport produces it | **BROKEN — exports only the first child's media** |
| Timeline markers | engine state + ruler pins | ❌ not in ExportSnapshot | ❌ | **NOT EXPORTED (correct — annotations)** |
| Waveforms | `@remotion/media-utils` SVG | ❌ | n/a | preview display only (correct) |

### 2.3 Confirmed export gaps

| # | Gap | Evidence |
|---|---|---|
| **G-A** | **markIn/markOut mis-render (WS path)** — `totalFrames = endFrame − startFrame` is honored as *length*, but the frame loop renders `t = frame_idx/fps·1000` starting at **0**; `start_frame` is used only for asset-range validation, never to offset evaluation time. With markIn=5s the export has the right *length* but contains the FIRST (end−start) ms of the timeline | `snapshot.ts:64-68` vs `pipeline.rs:438,454`; `validate.rs:274-276` |
| **G-B** | **Tauri path ignores marks entirely** — total computed from `state.duration_ms`; marks never part of the request | `export.rs:384-386` |
| **G-C** | **Audio fades silently dropped** — `fadeInMs/fadeOutMs` defined (`protocol/snapshot.rs:44-45`), written (`audio_export.rs:55-70`), applied in preview (`audio_sink.rs:251`), but **zero consumers** in `rust/export/crates/audio` or anywhere in the Rust workspace | grep across `rust/export` | [**CORRECTED 2026-11-09**: the finding is stale — fades are consumed by the export mixer (`apply_fades`, `rust/export/crates/audio/src/rack/automation_helpers.rs`). This cell was not re-run; the original grep predated `automation_helpers`. Live preview uses the frame-indexed `apply_fades_block`.] |
| **G-D** | **Transition `reverse` dropped** — editor-first-class property (`engine-core/commands.ts:75-77`, `reducer.ts:962`, `transition-tools.ts:82,123`), sent by WS adapter (`native-export-adapter.ts:541`), but native `Transition` struct has no field (`project_state.rs:96-113,279-297`); zero references in `rust/export`. Reversed transitions export unreversed | — |
| **G-E** | **Merged clips render wrong content** — editor keeps parent `type:"video"` + `isMerged` + children (`reducer.ts:680-695`); renderer only renders children for `ClipType::Merged` (`core.rs:505-522`), which neither transport produces: WS sends `"video"` → `render_media_clip` renders the parent's own `details.src` over the whole merged span; Tauri projection explicitly empties children. Net: a merged clip exports as **only its first child's media** | `projection.rs:361-362`, `clips.rs:10-22` |
| **G-F** | **Global grading hard-aborts export** from the Color workspace — `analyzer.rs:202-216` pushes LumetriColor as unsupported on both backends when `global_grading.enabled`, aborting the job. Export works from the edit workspace (auto-off, `editor.tsx:248-254`) but fails from the color workspace | — |
| **G-H** | **Legacy WS export is format-locked** — hardcodes h264/mp4/high; the muxer supports ~60 pairings and the Tauri path honors user choice | `native-export-adapter.ts:767-771`, `export.rs:397-401` |
| **G-I** | **Overlays/stickers/motion-graphics are export-BLOCKING rather than exported** — frontend abort + native skip + validation block. Sticker gallery in `menu-item/elements.tsx:191-208` is placeholder UI (empty tiles) | — |

---

## PART 3 — PLAYBACK / LIVE RENDERING / PREVIEW AUDIT

### 3.0 The one architectural rule everything hangs on

> **Rust is the sole writer of truth in shell mode** (`bridge/dispatch-facade.ts:33-41`).
> The TS store dispatches first as a *non-undoable optimistic preview*; the
> Program Monitor paints **only** frames the native pipeline delivered
> (`scene/native-preview-surface.tsx:3-21`: "There is no Remotion player
> underneath… Rust owns playback, rendering and the playhead"). The web build
> retains the frozen Remotion player; both share evaluation *semantics*, not
> runtime.

### 3.1 Top-level system map

```mermaid
flowchart TB
    subgraph FE["Frontend (apps/editor-ui)"]
        UI[Timeline + Inspector UI] --> CMD[engine/commands.ts] --> FAC[bridge/dispatch-facade.ts] --> ROUTER[bridge/native-content-driver.ts] --> IPC1["invoke octavius_dispatch / batch_*"]
        TR[scene/preview-transport.tsx] --> NTD[player/native-transport-driver.ts] --> IPC2["octavius_playback_*"]
        NTD --> AUD[player/native-audio-driver.ts] --> IPC3["octavius_audio_*"]
        SURF[scene/native-preview-surface.tsx] --> EV["listen octavius://* events"] --> IPC4["octavius_preview_config / octavius_preview_readback"]
        DRAG[drag-engine + selection-manager + snap-engine] --> FAC
        LPH[live-playhead ~10Hz store] -.ticks.-> TR
    end
    subgraph SHELL["Tauri shell (apps/desktop/src-tauri)"]
        RED[octavius-core reducer] --> ST[state/core.rs Store]
        ST -->|octavius://project-changed| EV
        CLK[playback_clock 8ms tick thread] -->|~30Hz tick / anchor / ended| EV
        CLK --> LOOP[preview_loop render worker]
        LOOP --> PIPE[preview_pipeline scheduler + ring] --> ENG[octavius-playback engine]
        ENG --> EVAL[ner-evaluation] --> REND[ner-renderer CPU / ner-gpu GPU]
        ENG --> DEC[ner-decoder ffmpeg providers]
        PIPE --> SINK[preview_sink shared buffer + PNG] -->|octavius://preview-frame| SURF
        PIPE --> CACHE[preview cache Channel B stills]
        SINK --> TAP[preview tap → scopes / AI vision / eyedropper]
    end
    subgraph EXPORT["Export stack (rust/export/crates)"]
        XRUN[ner-runtime WS :9876] --> XPIPE[run_export_job frame loop]
        XPIPE --> EVAL
        XPIPE --> REND
        XPIPE --> XMIX[ner-audio AudioMixer]
        XPIPE --> DEC
    end
    TAURI[octavius_export_start] --> XPIPE
    AI[ai/ streaming + vision] -.readback.-> TAP
    BROWSER[browser/ CDP research] -.media ingest.-> DEC
```

### 3.2 Transport & clock (the heartbeat)

```mermaid
flowchart TB
    BTN[scene/preview-transport.tsx buttons/seekbar] -->|"driveNativeTransport (toggle/play/seek/stepFrames)"| NTD[player/native-transport-driver.ts]
    KEYS[hooks/use-timeline-events.ts space/keys] --> BTN
    STEP[step-frame ±1] --> BTN
    NTD -->|"octavius_playback_play/pause/seek/set_rate/step"| SHELL[Shell transport state]
    NTD -->|"driveNativeAudio parallel leg"| AUD[player/native-audio-driver.ts]
    AUD --> AT[bridge/native-audio-transport.ts] -->|"octavius_audio_play/seek/…"| SINK[Shell audio sink]
    SHELL --> TICK["octavius://playback-tick (~30Hz)"]
    TICK --> LPH[player/live-playhead.ts ~10Hz store writes]
    TICK --> ANCH[player/native-playhead-anchor.ts transition-only anchors]
    SEEK[bridge/native-seek-session] -->|"beginNativeSeek/finishNativeSeek"| NTD
```

- **Dedicated 8 ms real-time tick thread** (`apps/desktop/src-tauri/src/playback_clock.rs`);
  tick emitted to the webview every 4th tick ≈ **30 Hz**. Transition windows
  additionally emit `octavius://playback-anchor`; end emits `playback-ended`.
- **Preroll**: poll every 8 ms, `PREROLL_MAX_WAIT = 500 ms`; `frame_window = 1000/fps`.
  Audio drift threshold **50 ms**; `SHARED_POST_TIMEOUT = 100 ms`.
- **Both legs driven on every intent** (video transport + audio sink) —
  `preview-transport.tsx:106-110` (seek), `:155-168` (step). Historical
  half-wired bugs recorded in comments: the button once drove only the sink,
  the header once drove only the clock (`:268-277`).
- **Seek drag pauses then resumes**: `beginNativeSeek()` captures the pre-drag
  playing state; `finishNativeSeek()` returns `{resume}`; every native seek
  pauses by design (`:125-153`).
- **Duration resolution**: `naturalEndMs || duration || 10000` (`:90-91`),
  matching projection default `DEFAULT_DURATION_MS = 10000`.
- **Frame-step math**: `frame = round(playheadMs/1000·fps); next = max(0, frame±1);
  ms = next/fps·1000` (`:157-159`).
- **Monitor target size**: `w = canvas × zoom × dpr` (dpr capped at 2,
  `native-preview-surface.tsx:366`), aspect-preservingly capped to
  `MAX_DEVICE_EDGE = 3840` (mirrors Rust `PreviewConfig::MAX_DIMENSION`,
  `:317-320`), floored up to `MIN_DEVICE_EDGE = 16`, applied after a
  **150 ms trailing resize debounce** (`:322, 365-392`). Aspect is preserved
  *before* sending because "Rust clamps each axis independently at the
  boundary, which would distort the aspect" (`:303-306`).

### 3.3 Native preview loop — the smoothness governor

```mermaid
sequenceDiagram
    participant C as playback_clock (8ms tick thread)
    participant W as preview_loop::render (worker)
    participant G as governor
    participant P as preview_pipeline (scheduler/ring/tap)
    participant E as octavius-playback engine
    participant D as ner-decoder providers
    participant R as GPU/CPU renderer
    participant S as preview_sink
    participant FE as Webview surface
    C->>T: tick every 8ms; emit tick every 4th (~30Hz)
    C->>W: desired frame_index + preroll poll (8ms, max 500ms)
    W->>G: render_ema / sink_ema
    G->>W: lead frames (max 4) + quality scale
    W->>P: request render
    P->>E: evaluate_scene_at (EvaluatedFrame)
    E->>D: frame_cache hit? else decode
    D-->>W: RGBA
    W->>R: render at quality scale
    R-->>P: RGBA into PreviewRing (capacity 4, max 8)
    P->>S: publish (tap -> scopes/vision)
    S->>FE: octavius://preview-frame + shared-buffer post (PNG fallback >=66ms)
    C->>T: playback-anchor (transitions only) / playback-ended
```

**Adaptive math (governor, `preview_loop/{render,governor}.rs`):**

- Render-time EMA: `render_ema = prev·0.875 + frame·0.125`; sink EMA
  `(prev·7 + sink)/8` (painted-only samples).
- **Look-ahead lead** = `render_ema + sink_ema + PRESENT_SLACK_US (16 000 µs)`,
  floored to whole frames, **capped `MAX_LEAD_FRAMES = 4`**, collapsed to 0 on
  underrun.
- **Quality ladder `[1.0, 0.75, 0.55, 0.4]`**: down after 3 consecutive
  over-budget frames (frame > 80% of budget), up after 45 consecutive
  under-budget frames (< 50%); `MIN_RASTER_SCALE = 0.4`,
  `DRAG_MIN_RASTER_SCALE = 0.25`, hard floor 0.1; probe every 30 frames
  (`PROBE_INTERVAL_FRAMES`). Degrade raster resolution before dropping frames.
- `FAST_PATH_MAX_MISSES = 30`; `WARM_TRANSITION_WINDOW_FRAMES = 4`;
  `MAX_PRIMED_FRAMES = 1`.

**Delivery (dual channel, `preview_loop/delivery.rs`, `preview_render/`):**

- Channel A: reader worker feeds cached decode segments into `PreviewRing`
  (200 ms beat) + live worker renders ahead frames.
- Channel B: `octavius_render_frame` still path via `resolve_cached`; both
  channels share `preview_render/resolver::resolve`.
- **Presentation identity rule**: frames stamped with the CURRENT
  generation/revision at publish time — identity is never baked into the pixel
  work, so an in-flight frame can still be published after a soft edit.
- Bake keys = `expected_segment_key(sequence_id, ChunkProjection, profile,
  RENDERER_BUILD_ID)`; commit-only-if-current rechecks `dependency_hash`.
- **Hard vs soft edits** (`commands/dispatch.rs`, `state/render.rs`):
  render-relevant dispatches are *soft* (nothing in-flight aborted);
  `undo/redo/batch_end/batch_cancel/dispatch_content` are **HARD**
  (`invalidate_render_caches` / `supersede_preview_for_edit`). Drag ticks share
  one unset cancel flag (soft-supersede); a stale-set flag is replaced fresh at
  still start.
- **Sink** (`preview_sink.rs`): `PNG_MIN_EMIT_INTERVAL = 66 ms`,
  `STICKY_AFTER_FAILURES = 3`, ring capacity 4 (max 8), `FLUSH_INTERVAL = 125 ms`,
  `TERMINAL_GAP = 33 ms`. Saturating time math (never panics, `:221`).

**Scheduler/snapshot constants (`preview_pipeline/*`):** `CHUNK_SECONDS = 2.0`,
`SNAPSHOT_BUDGET = 8 s`, retry interval 8 s, font reuse floor 500 ms,
`MAX_PREVIEW_EDGE = 3840`, adaptive budgets 1920/1280/640, dispatch debounce
120 ms / drag throttle 33 ms / retry 250 ms with 5 s cooldown.

**Worker panic observability** (`preview_diag.rs:1031-1057`): worker bodies run
under `catch_unwind`, record panic evidence, then re-panic; the startup probe
log (Part 1) carries the exact panic location. No `[profile]` in the workspace →
`panic = "unwind"`.

### 3.4 Decoder / media providers (`rust/export/crates/decoder/src`)

```mermaid
flowchart LR
    SLOT[cursor-slot colouring<br/>greedy by (display_from, clip_id)] --> RES[resolution.rs]
    RES --> CACHE[cache.rs adaptive: 120@512MB / 60@256MB / 60@128MB]
    RES --> VP[VideoProvider]
    VP --> LAD["decode ladder: rung1 -ss direct / rung2 -0.5s / rung3 -2.0s<br/>(tail zone: rung1 only + hold-last 6-step back)"]
    VP --> RAW["spawn: -f rawvideo -pix_fmt rgba, NO -hwaccel (pixel-exactness oracle)"]
    AP[audio_provider: symphonia fast path, ffmpeg f32le fallback]
    IP[image_provider]
    AS[asset_store]
```

- **Tail zone** = `target ≥ duration − 3×frame_dur` OR `target > last_decodable`
  (`types.rs:364-368`); `clamp_target = min(target, last_pts_ms or
  duration−frame_dur)`.
- **Shared coverage** (`streaming/windows.rs:592-603`): `diff ∈ [−1.5×frame_dur,
  +90×frame_dur]` AND `target ≥ first_pts_ms − 0.5×frame_dur`.
- Constants: `PREFETCH_CAP=8`, `FORWARD_DISCARD_MAX_FRAMES=90`,
  `STREAM_READ_TIMEOUT=5s`, `NO_ARRIVAL_CUTOFF=600ms`,
  `ARRIVAL_CHECK_SLICE=250ms`, `DEAD_ZONE_READ_TIMEOUT=800ms`,
  `MAX_LIVE_STREAMS=2`, `OP_RECORD_CAP=1024`.
- Ladder: seek position at real tail = `last_pts − 0.05ms`, else
  `max_ms − 0.5×frame_dur`; output-seek fallback only outside the tail zone.
  Failures return `Err` — never gray frames. Cancel = `Weak<AtomicBool>` per
  generation; canonical `PREVIEW_CANCEL_MESSAGE`. Memoize cache key =
  `round(time×fps/1000)`, evicts min-key, 32 entries.
- `formats.rs`: extension is a routing hint, not a permission gate; `.braw`
  deliberately absent; VIDEO/AUDIO/IMAGE tables include camera RAW.
- `ffmpeg.rs`: pinned SHA256 builds, probe timeout 10 s, decode timeout 15 s,
  `kill_child_tree` via `taskkill /PID /T /F`, bounded runs with drain threads +
  cancel closure.
- `FrameProvider` trait: `try_get_frame` / `try_get_frame_for` / `prime_for[_consumer]`
  / `stall_summary` / `stream_diagnostics` / `note_live_tick` / `note_frame_index`
  / `set_cancel_flag`.

### 3.5 Evaluation engine — where the math lives

```mermaid
flowchart TB
    subgraph CE["clip_eval (per clip)"]
        T[transform.rs get_keyframe_value] --> S[sample_track]
        CO[compositing.rs opacity+blend+dissolve-seed]
        GEO[geometry.rs shape/crop/clip_duration_ms]
        M[masks.rs parse_mask_bag]
        TYPO[typography.rs -> build_layout + IR + word_resolve + dynamic]
    end
    KE[keyframe_eval sample_track] --> EC[easing_catalog evaluate_preset (39 ids)]
    EC --> BZ[cubic bezier Newton-Raphson 8 iters]
    SP[speed curves: compute_source_time_at_frame] --> KE
    TE[transition_eval] --> EC2["POLYNOMIAL set (NOT CSS bezier)"]
    EE[effect_eval evaluator/bridges/params] --> CP[EffectParams::from_browser canonical]
    RS[raster_scale.rs apply_raster_scale] --> FR[EvaluatedFrame]
    GR[grading.rs 49-float uniform vec] --> FR
    AN[animation_eval gallery in/loop/out] --> FR
```

**Keyframe sampling** (`keyframe_eval.rs`, `easing_catalog.rs`):
- `sample_track` is the only sampler (hard rule §1.15); structured, preset-aware
  via `segment_progress_snapshot`; clamps outside the range; degenerate segment
  (two KFs at same time) → later value; legacy tuple `"preset"` → linear.
- Speed: `compute_source_time_at_frame` = **trapezoid integration** for linear
  segments, **16 steps/segment** for eased; hold = constant; outside the range
  output×v/100.
- `easing_catalog`: `cubic_bezier` = Newton–Raphson, 8 iterations, x-residual
  < 1e-6, derivative < 1e-12; **39 preset ids** (36 catalog +
  circIn/circInOut/elasticInOut direction-only); back overshoot 1.70158 / 1.2;
  elastic amp 1 / freq 2.5 / damp 2; **spring freq = clamp(stiffness/70, 0.5, 8),
  damp = clamp(damping/6, 0.2, 6)**;
  `elastic_out = decay^(−d·t·1.2)·(a·2^(−10t)·sin((t−s)·2π/p)+1) + (1−decay)·t`
  with `p = 0.3×(2/f)`, `s = p/4`; bounce `n1 = 7.5625, d1 = 2.75`.
- Transition easing = **polynomial set**: ease-in `t²`, ease-out `1−(1−t)²`,
  ease-in-out `3t²−2t³`, cubic `4t³` / `1−(−2t+2)³/2`, spring
  `1−cos(2.5πt)·e^(−4t)` — explicitly NOT CSS bezier.
  `SOFTNESS_BAND_SCALE = 0.15`.

**Transform sampling** (`clip_eval/transform.rs:9-167`): samples
`x, y, scaleX, scaleY, rotate, anchorX, anchorY` at `clip_time_ms`; missing
track → base default. A historical near-copy sampler divided by
`(b.time−a.time).max(1e-9)` producing garbage on degenerate segments — deleted
so a transform and an effect property cannot resolve the same keyframe
differently (module doc `:44-64`).

**Compositing** (`clip_eval/compositing.rs`):
- z-index = `track_order × 1000`; adjustments get `+500` (always paint after
  same-track clips) (`:8-21`).
- 26-arm blend match incl. Premiere extensions; `linear-dodge-add` aliased to
  `LinearDodge`; unknown → Normal + loud warning (`:49-87`).
- Dissolve dither seed: FNV-1a of clip id
  (`h = 14695981039346656037; h ^= b; h = h.wrapping_mul(1099511628211)`;
  `seed = (h % 1_000_000)/1_000_000`) — per-clip stable, frame-stable, shared
  CPU/GPU via `blend_mode_param` (`:93-111`). HSL modes get neutral param 0.5.

**Geometry / shapes** (`clip_eval/geometry.rs`): `clip_duration_ms` = display
span if > 1e-9 else trim span (`:11-17`). Shape radius:
`radius_px = min(width||600, height||120) × (borderRadius/100)`, stored
normalized `((2×radius_px)/min(canvas_w, canvas_h)).clamp(0,1)` so the renderer
re-derives pixel radius on the actual rect (`:35-58`). Fill default `#808080`.

**Masks** (`types/mask.rs:144-188`, `clip_eval/masks.rs:13-75`):
- Feather contract: the slider value IS the visible transition width →
  `σ = feather_norm × elem_w × 0.5` (mask.rs:168).
- Coverage = exact ideal step convolved with Gaussian:
  `coverage = 0.5·(1 − erf(d/(σ·√2)))` (signed distance d, negative inside).
- `erf` = Abramowitz & Stegun 7.1.26, max abs error ≈ 1.5e-7 (`:290-299`).
- SDFs: ellipse = linearized implicit `g = nx²+ny²−1` over `‖∇g‖`;
  rounded rect = `outside + inside − cr`; polygon = ray-cast inside ×
  nearest-segment distance; expansion shifts by `d − expansion_norm·elem_w`
  (positive dilates / negative erodes).
- Visibility: normal `vis = 1 − (1−s)·opacity`; inverted `vis = 1 − s·opacity`;
  multi-mask = **union (max)** (`:256-265`). Rotation about mask center.

**Typography** (`clip_eval/typography.rs:5-254`): strict single-source pipeline —
canonical IR built once → `build_layout` (ab_glyph measurer or
`HeuristicTextMeasurer` fallback) → style; **group-box vs per-word-box mutual
exclusion enforced at the MODEL level** (`:96-110`); glyph shadows (layers) take
precedence over legacy `textShadow` (`:112-134`); font weight/style inferred from
the font's PostScript name (`:136-164`); gallery animation folded into the
renderer-independent `dynamic` channel after static layout (`:231-242`).

**Raster scale** (`raster_scale.rs:1-107`): the single auditable place for
project-space → raster-space mapping. Scales: `transform.x/y`, layout
`width/height`, ALL typography draw geometry, merged-entry x/y. Does NOT scale:
media source dims, effect kernel radii, masks/crops, transition params, colors/
opacities/angles/timings. `media_raster_factor(clip) = transform.width /
media.width` (first finite positive ratio). **Export never calls this** (renders
at scale 1.0) — preview quality decisions cannot leak into exports.

**Effect evaluation** (`effect_eval/*`): `EffectParams::from_browser` canonical;
precomputed clocks keep kernels pure pixel functions — `wave-warp` phase =
`t/1000 × speed × TAU + deg→rad`; `strobe` gate `seconds % period < duration`;
`posterize-time` `q = floor(t·rate + 1e-6)/rate`; `light-leaks` `t = seconds × speed`;
`noise` re-seed `(seconds×30) as u64`; `lightning` strike `floor(seconds×speed/10)`.
Unknown kind = `Unsupported` — "wrong pixels are worse than a reported gap".
Lumetri flatten (`params.rs:109-385`): nested values win over legacy flat keys;
`saturation/100`; wheels → `wheelShadowR/G/B`; vignette defaults **enabled**;
HSL feather is a real control clamped 0..100; RGB curves → `__lc_rgb_<ch>_<i>_<x|y>`
keys normalized 0..1, capped at 8 points; hue/sat curves kept in RAW 0..255
space ("the preview interpolation math is defined in that space"). Hex color
bridges for 26 kinds (`bridges.rs:23-92`); keyframed effect params via
`effect.{effectId}.{paramName}` (`:124-140`).

**Grading** (`grading.rs`): mirrors the browser uniform mapping
(`gpu-video-wrapper.tsx`); RGB curve scalar
`curve_scalar = (−Σ(y−x)/n) × 0.8` (test pins −12.8 for [(0,0),(128,160)]);
`to_uniform_vec` = **49 floats in fixed order**, test-pinned
(`grading.rs:283-323, 343-357`), consumed by BOTH the WGSL `GradingParams`
struct and the CPU unpacker (`renderer/src/grading.rs`).

**Gallery animation** (`animation_eval/*`): the evaluator is the ONLY stage
allowed to interpret animation semantics ("renderers never learn what
'SlideRight' means"). Custom easings: `ease_out = 1−(1−t)²`; `spring =
2^(−10t)·sin((t·10−0.75)·2π/3)+1`; `impact` bounce = `sin(t·2.5π)·amp·(1−t)`
with `amp = intensity²×0.18` on base `1−(1−t)³`; `flow` = `3u²t·0.1 + 3ut²·0.7
+ t³` with end-bounce (t > 0.7, amp = intensity×0.08); `variable_motion`
`power = 1 − variability×0.75`. Phase: `in` while `rel ≤ dur×0.5`, `out` while
`rel ≥ dur×0.5`, `loop` otherwise. Timing: loop cycle = `effectiveDuration ||
1200ms`; in/out default 280 ms **floored at 120 ms**; out progress =
`1 − remaining/out_dur`. Per-word stagger `delay = word_index × 40ms`. Styles:
slide = `lerp(±60, 0, flow(vt))`; pop = `opacity min(1, vt×5)`, `scale
lerp(0.8, 1, spring)`; zoom/rotation/flipEntry use spring; loops: spin/flip
`t×360°`, pulse `1 + 0.05·sin(2πt)`, wave `3·sin(2πt)` px, heartbeat two-lobe,
shake `sin(4πt)×3×(1−t)` px; `typewriter` returns STATIC (clip-path reveal not
expressible in canonical WordLayout).

**Transition kind registries** (`types/transitions.rs`):
`SUPPORTED_TRANSITION_KINDS` = GPU-renderable (44, `:48-94`);
`VERIFIED_TRANSITION_KINDS` = export gate (parity-verified MSE evidence, ~140,
`:119-275`); `CPU_ONLY_TRANSITION_KINDS` must be a subset of
`CPU_IMPLEMENTED_TRANSITION_KINDS` and disjoint from the GPU list — CI-gated
(`:260-264`). `resolve_transition_kind` returns None for unrenderable kinds
(loud failure required). Donor aliases (`morph_cut` → `cross-dissolve`; each
`_legacy` id adopted as its OWN kind because donor legacy arms render
differently, asserted > 1e-4 differences) (`:54-87`).

### 3.6 Renderer (CPU + GPU)

```mermaid
flowchart TB
    CANCEL{cancelled?} -->|yes| NONE["Ok(None) — superseded"]
    CANCEL -->|no| GPUQ{gpu device warm?}
    GPUQ -->|yes| BUILD[RenderGraphBuilder.build] -->|Err| CPUFB[CPU TimelineRenderer fallback]
    BUILD --> EXEC[ner-gpu execute → rgba readback]
    EXEC -->|Ok| RF["RenderedFrame + node timings → perf ring"]
    EXEC -->|Err| CPUFB
    GPUQ -->|no| CPUFB
    CPUFB --> CPUT[TimelineRenderer.render_frame_timed]
    CPUT --> GEO[composite_clip: rotated AABB inverse-map]
    GEO --> EFF[effects kernels: sigma = param × 0.5]
    EFF --> GRD[grading::apply_global_grading]
```

**`render_frame_cancellable`** (`renderer/src/pipeline.rs:689-704`): seats the
cancel flag, checks **before and after** render; either observation → `Ok(None)`
— "an older render can never overwrite a newer frame". Superseded requests skip
the GPU submission outright ("queued wgpu work cannot be recalled",
`:781-786`). `backend()` = what was initialized; `last_backend` = what actually
rendered (per-frame executor fallback reports Cpu). GPU graph build failure =
**ERROR, not a cross-dissolve and not a panic** (`:800-830`): "the caller holds
its last complete frame and reports the problem."

**SharedGpuDevice** (`pipeline.rs:41-253`): one warm device per process,
single-flight init (`try_claim_warm` under one critical section), waiters park
on a Condvar in 100 ms slices bounded by `WARM_WAIT_BUDGET = 30 s` (10× the
slowest observed cold init ~3 s). Poisoned slot reads as *filled* (conservative).

**CPU composite math** (`timeline/composite.rs`, `timeline/transform.rs`):
- Opacity = `compositing.opacity × transition_opacity`, ≤ 0 → skip.
- `raster_s = media_raster_factor(clip)`; effective scales `eff_s = |scale| × raster_s`
  (min 0.0001); pivot at `(t.x + anchor×src_box×raster_s)`.
- Output box = **rotated AABB** of the scaled content box about the pivot (4
  corners mapped, `composite.rs:81-107`); inverse map
  `rx = c·relx + s·rely; ry = −s·relx + c·rely` (matches GPU fs_transform,
  `:143-148`).
- Bilinear sampling: GPU texel convention (`sx − 0.5`), RGB interpolated in
  **linear** light, alpha as raw bytes; texel-center fast path returns raw
  bytes (identity for all 256 inputs) — the dominant full-frame-video case;
  zero-pad edge sampling avoids the "glued/deformed box" artifact
  (`transform.rs:171-249`).
- `composite_block_transform` (text twin) mirrors GPU TRANSFORM_FRAGMENT
  pixel-for-pixel; AABB from corner transform — the old symmetric
  `dst − expansion/2` formula "was only exact for rotation about a centered
  pivot; for pure scale it mis-placed the box by (1−scale)·anchor·size"
  (`transform.rs:43-49`). sRGB→linear via LUT, blended in linear, re-encoded
  (≤1 LSB) — mirrors GPU COMPOSITE_FRAGMENT on `Rgba8UnormSrgb`.

**Effects math** (`timeline/effects.rs`, `effects/blur.rs`):
- Gaussian sigma = `value × 0.5` everywhere (`:206`); camera blur
  `sigma = percent × 0.3` (`:380`); mask feather same `×0.5` convention.
- Variable blur: sigma SCALES with level `k`, `sigma = max_px × 0.5` (`:267-331`).
- **Bokeh**: halve the working image until radius ≤ 12 px (floor 8×8) — without
  it a 60 px radius = 625 taps/pixel and "measured **11.1 SECONDS** per frame
  (336× over the 33 ms budget)" (`:27-38`); highlight boost runs on the REDUCED
  image; bilinear fetch inlined (closure form cost 87 ms for one 180×320 frame).
- Vendor `boxes_for_gauss` = W3C box-blur Gaussian approximation with the
  `sigma ≤ 0.3` identity guard (`vendor/lights.rs:257-278`) — now overflow-safe
  (Part 1). Dissolve blur `sigma = blur×0.5` animated via smoothstep envelope
  (`vendor/transitions/dissolve.rs:114-117`).

**Color** (`color.rs`): W3C non-separable blends with `Lum = 0.3R + 0.59G + 0.11B`
(`:57-59`); `hue_rotate` (0.213/0.715/0.072 rotation matrices) and
`adjust_saturation` (0.2126/0.7152/0.0722) match the WGSL helpers.

**CPU grading/lumetri** (`grading.rs`, `lumetri.rs`): CPU unpacker of the
49-float vec; Lumetri hue-selective weight = circular hue distance with
**σ = 25**, `w = exp(−d²/2σ²)` (`lumetri.rs:200-211`).

**GPU crate** (`rust/export/crates/gpu/src`):

```mermaid
flowchart LR
    GD[GpuDevice: HighPerformance adapter, default limits, device_lost flag] --> EXE[RenderGraphExecutor]
    EXE --> SC[ShaderCache: WGSL modules by name]
    EXE --> RR[ReadbackRing capacity 4, exact-size slots]
    EXE --> LG["last_good_media LRU: budget 256MB, max 8 entries"]
    EXE --> NODES["Nodes: Media/Copy/SolidColor/Shape/Transform/Crop/<br/>EffectStack/Transition/Composite/Adjustment/MaskNode/GlobalGrading/Output/Text"]
```

- `GpuDevice` (`device.rs:40-102`): all backends, HighPerformance, `Ok(None)`
  when no adapter (caller falls to CPU); `device_lost` flag (**recovery NOT
  implemented**, `:29`); `can_support_texture` checks `max_texture_dimension_2d`.
- Resource budget (`resource_budget.rs:19-32`): 256 MB for last-good-media
  textures, deliberately separate from the CPU preview budget ("one shared
  number would let a CPU-side budget silently starve the GPU side"); 1920×1080
  RGBA ≈ 8.3 MB/texture.
- `ReadbackRing` (`readback_ring.rs:1-147`): capacity 4, exact-size slot match
  only, slot reused only after map+copy+unmap; padded row pitch =
  `ceil(w×4/256)×256` per `COPY_BYTES_PER_ROW_ALIGNMENT`; bounded (excess slots
  dropped); `clear()` on device loss.
- Executor (`executor/core.rs:5-150`): ~30 lazily-built pipelines; **text is
  rasterized on CPU and uploaded as a texture** — "the executor never computes
  layout itself" (`:84-91`); text supersample from `NER_RASTER_SCALE` env;
  cancellation = tokio CancellationToken; per-node timings; fetch failures
  recorded at every hold-last-good/blank site "so the record and the log can
  never disagree" (`:106-127`).
- WGSL shaders under `gpu/src/shaders/`: composite (21 KB), transitions (34 KB),
  wipes (19 KB), dissolve, iris, motion, grading (12.6 KB), effects (34.7 KB).

### 3.7 Audio pipeline

```mermaid
flowchart LR
    MIXER[ner-audio AudioMixer render_audio 48kHz stereo] --> CPAL[cpal stream on dedicated thread<br/>!Send -> mpsc commands]
    CPAL --> SEEK["seek = playhead_ms/1000 × rate × channels (clamped)"]
    CPAL --> VOL["volume clamp 0..4; fade_gain = (pos/fadeIn).clamp × ((dur−pos)/fadeOut).clamp"]
    CPAL --> FILL["fill_f32 stereo→device: mono=L, >2ch=0"]
```

- **Live sink** (`octavius-playback/audio_sink.rs`): 48 kHz / 2 ch render-once
  PCM; cpal Stream is `!Send` → dedicated thread + mpsc; playhead recovered as
  `position/channels/rate × 1000`; linear fade ramp gain; all 10 cpal
  `SampleFormat` arms via macro (U8 regression pinned); end-of-buffer →
  `playing=false, ended=true`.
- **Mixer order** (`export/crates/audio/src/lib.rs`): resample to target rate
  first → trim offset in source-time domain (`trim.from/1000 × sr × channels`) →
  effective rate = `(timeRemap/100) × playbackRate`, floored 0.0625 (mirrors
  `video.tsx:742` / `audio.tsx:31`), with rack automation for keyframed
  rate/timeRemap. Muted tracks skipped; media resolved via `nativePath` first
  ("joining an asset URL against the assets dir produced garbage that mixed as
  silence", `:70-85`).
- **Rack DSP modules** (`audio/src/rack/`): dynamics (17.6 KB), modulation +
  filters (23 KB), restoration (17.8 KB), time_effects (17.9 KB), automation
  helpers. **Rack DSP is parked for the live sink** ("E2; this module never
  touches effect math" — `native-audio-transport.ts:13-16`).
- **Metering** (`audio_chain.rs`): peak/RMS (`rms = √(Σx²/n)`); waveform peaks =
  max-abs per bucket; `WAVEFORM_BYTES_MAX = 32 MB`; rate clamp [0.1, 4].

### 3.8 IPC / bridge

```mermaid
sequenceDiagram
    participant UI as UI (commands.ts)
    participant F as dispatch-facade
    participant R as native-content-driver
    participant T as Tauri internals (__TAURI_INTERNALS__)
    participant RS as Rust store + reducer
    UI->>F: frozen {type, payload} command
    F->>F: local TS dispatch FIRST (non-undoable optimistic preview)
    F->>R: router.dispatch(command)
    R->>T: invoke("octavius_dispatch", {command})
    T->>RS: apply via octavius-core reducer
    RS-->>R: true applied / false declined / null no-shell
    RS->>F: octavius://project-changed {revision, changed[]}
    alt decline of render-affecting command
        F->>F: reconcileNativeDecline (re-hydrate)
    end
```

- **Zero-dependency Tauri 2 adapter** (`native-event-bridge.ts:1-47`): wire
  protocol implemented directly over `window.__TAURI_INTERNALS__` (no
  `@tauri-apps/api` dep). Every capability checked individually (partial/stale
  injection degrades to "no native shell", `:62-72`). Envelope `{event, payload,
  id}`; target always `{kind:"Any"}`; **push-only — NO POLLING** (`:45-47`).
  StrictMode double-mount safe (`:186-204`).
- **Dispatch facade** (`dispatch-facade.ts:1-150`): the ONE dispatch boundary.
  Local dispatch runs first so "a broken shell can never break the web editor"
  (`:25-30`). Under native authority the local leg is a NON-UNDOABLE OPTIMISTIC
  PREVIEW — Rust history owns undo (`:33-41`).
  `HARMLESS_DECLINE_TYPES = {SET_PLAYHEAD, SET_SELECTION, SET_ZOOM, SET_SCROLL,
  SET_PANEL, SET_MARKERS, UNDO, REDO}` (`:78-87`); any other decline triggers
  re-hydrate because "a decline publishes no project-changed" (`:69-77,114-127`).
- **Content driver** (`native-content-driver.ts:1-51`): routes the frozen
  command to `octavius_dispatch`; batching (`batchCommands/Begin/End/Cancel`),
  clipboard pairing ("the buffers cannot diverge"), native paste authority
  (Rust mints ids), per-key keyframe mirrors with camelCase args (`:65-120`).
- **Revision mirror** (`native-revision-mirror.ts:1-31`): event carries revision
  + over-approximated changed slices, never the project; `["project"]` =
  wholesale replacement token.
- **Diagnostics** (`preview-diag.ts:1-31`): one `[PV]` line format for the whole
  paused-preview chain; correlation via matching `req=<n>` on the
  `native_preview` log target; perf-mode suppresses console lines into a bounded
  ring because "the dev build forwards every console line to the dev server on
  the WebView2 UI thread that must acknowledge the shared-buffer post" (`:74-80`).
- **WS 9876 belongs to the export runtime** (`rust/export/crates/runtime`:
  `DEFAULT_PORT` config.rs:2; frontend `render/shared/protocol.ts:167`;
  "no hello handshake, no service discovery" `tauri-export-adapter.ts:8`).
  Live preview is pure Tauri IPC + events.

**Shell event/command surface:** events `octavius://playback-tick / -anchor /
-ended / preview-frame / preview-render-status / project-changed`; commands
`octavius_playback_*`, `octavius_preview_config`, `octavius_render_frame`,
`octavius_preview_readback`, `octavius_preview_diag`, `octavius_preview_render_*`,
`octavius_audio_*`, `octavius_dispatch`, `octavius_batch_*`,
`octavius_evaluate_scene[_at_playhead]`, `octavius_preview_perf_*`,
`octavius_export_start`. Tauri 2 renames snake_case args to camelCase on the JS
side (`native-content-driver.ts:41-47`).

### 3.9 Edit / interaction pipeline (drag → pixels)

```mermaid
flowchart LR
    DRAG[timeline drag] --> DE[engine/subsystems/drag-engine.ts endDrag]
    DE -->|"deltaMs = deltaX / pixelsPerMs<br/>newFrom = max(0, original.from + deltaMs)<br/>dispatch moveClip"| FAC[dispatch-facade]
    TRIM[trim handles] --> FAC
    FAC --> SOFT["soft edit: content edits do NOT abort in-flight stills"]
    FAC --> HARD["HARD: undo/redo/batch_end/cancel/content → invalidate_render_caches"]
    SM[timeline/selection-manager] --> DE
    SNAP[subsystems/snap-engine.ts] --> DE
```

- `endDrag` must dispatch through `dispatchEditorCommand` — "a direct
  `engineStore.dispatch` would move the TypeScript mirror only"
  (`drag-engine.ts:47-49`). The drag path is why `DRAG_MIN_RASTER_SCALE = 0.25`
  exists in the governor.
- **Texture state machine** (web path, `engine/texture-state-machine.ts:1-119`):
  two slots (outgoing/incoming), states idle→loaded→seeking→ready; seek
  threshold = half a frame `(1000/fps)/2/1000` s; drift below threshold → no
  seek issued; `usable = ready OR (loaded && first render)`; `canRender` requires
  both slots usable. Purpose: "prevent black frames and stale textures".
- **PresentationClip cache** (`engine/presentation-clip.ts`): immutable per-clip
  render snapshots with per-clip revision counters; key =
  `${clipId}__${sourceRevision}__${overlapRevision}__${adjKey}` (`:161`).
  Transition adjustment math (`:100-129`): outgoing = extend `display.to` to
  `overlap.end`; incoming = pull `display.from` back to `overlap.start`,
  `trim.from = max(0, clip.trim.from − deltaMs)` — mirrors the Rust
  `adjusted_incoming` freeze guard (the max(0) clamp is the known rewind case).
- **Playhead scrub**: `player/native-preview-scrub.ts` owns request
  correlation (`req=`), supersession matching (`SUPERSEDED_RENDER_MESSAGE`), and
  error handling — the surface where the Part 1 panic was reported.
- **Readback analysis funnel** (`preview-readback/preview-readback.ts:1-77`):
  the ONE interpretation of a native readback frame for scopes / AI vision /
  eyedropper; memoised by sequence ("a scopes tick at 30 Hz reuses the decoded
  bytes until the monitor actually advances"); stride honoured ("never assume
  stride == width×4"); base64 → tight copy with its own backing store ("a
  subarray view keeps the whole transfer buffer alive").

### 3.10 Other subsystems (mapped briefly)

| Subsystem | Role | Coupling to the core |
|---|---|---|
| **AI** (`src-tauri/ai/`) | provider credentials, streaming, security redaction, trace; decoupled from render | AI vision consumes the monitor only through the preview readback tap |
| **Browser automation** (`src-tauri/browser/`, ~640 KB) | CDP client, embedded chromium (28 KB), cursor/input (43 KB + native_input), research pipeline (acquisition/scoring/session ~250 KB), download/upload policy (23 KB) | media ingest surfaces only (`media_fetch.rs`, `media_search.rs`) |
| **Scopes / eyedropper / rotoscope / genie** | analysis of the DELIVERED frame | preview tap via the readback funnel; scopes tick 30 Hz but bytes reused per sequence |
| **Persistence / store** | octavius-core model/reducer, per-revision counters, native clipboard pairing | dispatch chain (§3.8) |
| **Fonts** | font-store + ab_glyph measurer; 500 ms reuse floor in the snapshot budget | evaluation (typography) + renderer (text texture upload) |
| **Background upload runner** | frontend asset upload (`components/store-initializer`) | asset store / media providers via `runtime://` resolution |

### 3.11 Fragilities / tech debt observed (report only)

1. **GPU device-loss recovery not implemented** (`gpu/src/device.rs:29`) —
   device_lost renders fall to CPU per-frame, but the warm device is never
   rebuilt.
2. **Rack DSP parked for live playback** (documented E2) — live audio ≠ export
   audio when rack effects are used.
3. **Preview quality vs still quality divergence** — still path uses a
   reason-derived ladder (`Half` for drag), live uses the governor ladder;
   both converge on Full for the released value.
4. **The dev-build console forwarding cost** — every console line hits the
   WebView2 UI thread that must acknowledge shared-buffer posts; perf-mode
   suppression exists but is opt-in.
5. **Presentation identity relies on generation/revision stamping at publish
   time** — correct but subtle; any future change to publish ordering must
   preserve the stamp-at-publish rule.
6. **Bokeh's 11.1 s/frame history** shows how easily a kernel can blow the
   frame budget; the downsample guard is load-bearing.

---

## Sources

- Part 1 panic evidence: `%TEMP%\octavius-startup-<pid>.log` via the startup
  probe panic hook.
- Export audit: `render/export/*`, `render/tauri-export-adapter.ts`,
  `render/native-export-adapter.ts`, `apps/desktop/src-tauri/src/commands/export.rs`,
  `rust/export/crates/{runtime,snapshot,audio,muxer,preflight,...}`.
- Playback audit: `preview_loop/*`, `preview_pipeline/*`, `preview_sink.rs`,
  `playback_clock.rs`, `preview_diag.rs`, `rust/export/crates/{decoder,
  evaluation,renderer,gpu,audio}`, `rust/engine/crates/octavius-playback`,
  frontend `player/*`, `bridge/*`, `scene/*`, `engine/*`.
- Related prior docs: `docs/40_ARCHITECTURE_SURVEYS/system_INFO/native-engine/native-export-technology-gap-audit.md`,
  `docs/40_ARCHITECTURE_SURVEYS/system_INFO/general/PREVIEW_PLAYBACK_ARCHITECTURE_AUDIT.md`.
