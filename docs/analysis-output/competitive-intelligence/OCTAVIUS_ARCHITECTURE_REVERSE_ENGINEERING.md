# OCTAVIUS STUDIO ARCHITECTURE REVERSE ENGINEERING

Reconstructed from implementation, 2026-12-22. Evidence: `drafts/01-09` with
`file:line` anchors; this document states the architecture, the drafts hold the detail.

## 1. System shape

Octavius Studio Native is a Windows desktop NLE assembled from five cooperating layers:

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ L1  Editor UI  (apps/editor-ui)   Next.js 16 / React 19, client-only         │
│     Tauri WebView │ engineStore (TS project mirror + optimistic preview)     │
└───────────────────────────────┬─────────────────────────────────────────────┘
                                │  invokeNative() / listenNativeEvent()  (no @tauri-apps/api)
┌───────────────────────────────▼─────────────────────────────────────────────┐
│ L2  Tauri shell  (apps/desktop/src-tauri)  Rust                         274 commands │
│     AppState { Store, PlaybackEngine, PreviewConfig, AudioSink, sessions }  │
│     Embedded Chromium host · AI gateway · resource governor · lifecycle     │
└──────┬──────────────────────────────────┬───────────────────────────────────┘
       │ path deps                        │ path deps
┌──────▼─────────────────────┐  ┌─────────▼──────────────────────────────────┐
│ L3  rust/engine            │  │ L4  rust/export  (reused, not forked)      │
│  octavius-core  (model,    │  │  evaluation → render-graph → GPU/CPU       │
│  commands, reducer,       │  │  renderer → encoder (FFmpeg) → muxer        │
│  history, keyframes,      │  │  decoder · audio · color · curves ·        │
│  masks, transitions)      │  │  mask-intel · preflight · forensic · protocol│
│  octavius-app (Store,     │  └───────────────────────────────────────────┘
│  dispatch, persistence)   │
│  octavius-format/vcs/     │  ┌───────────────────────────────────────────┐
│  playback/media/preview-  │  │ Media stacks: GStreamer (preview decode), │
│  cache/captions/clipping  │  │ FFmpeg subprocess (probe/thumb/export),    │
└───────────────────────────┘  │ craft-media (Audio Lab)                   │
                               └───────────────────────────────────────────┘
┌─────────────────────────────────────────────────────────────────────────────┐
│ L5  Supporting: connector (NLE interchange) · power-word-detection (Python)  │
└─────────────────────────────────────────────────────────────────────────────┘
```

Entry points: `apps/desktop/src-tauri/src/main.rs:4-6` → `app::run()`
(`app.rs:412`); UI routes `/`, `/edit`, `/export` (`apps/editor-ui/src/app`).

## 2. Ownership: who holds authoritative state

| State | Owner | Evidence |
|---|---|---|
| Project document, undo history, clipboards, revision, epoch fence, receipts | Rust `Store` inside one `AppState` | `state/core.rs:53-403`; `octavius-app/src/dispatch.rs:32-69` |
| Playhead during playback | `PlaybackEngine` (mirrors into Store via SET_PLAYHEAD after tick/seek) | `state/core.rs:55-60` |
| TS project mirror + optimistic preview | `engineStore` in the UI | `engine/engine-core/store.ts:260-657` |
| Undo in shell | Rust only (TS leg forced `skipHistory` under native authority) | `dispatch-facade.ts:259-268` |
| Undo in plain browser | TS engine store | `store.ts:604-653` |
| Versions/history | `octavius-vcs` snapshots (product shell disabled by kill-switch) | `state/core.rs:44`; draft 08 |
| Preview frames | Rust render worker → ring → IPC/native surface | draft 04 |
| Export deliverable | `ner-runtime` pipeline → FFmpeg → muxer → validation → promotion | draft 07 |
| Browser/media/AI secrets | Shell (AI credentials in OS keyring + zeroized memory) | draft 09 |

## 3. The edit path (the spine)

```
UI action → command factory (engine/commands) → dispatchEditorCommand
  → dispatch-facade.ts:232-382
      1 preview-mode guard / project-switch barrier
      2 deep-clone command (freeze)
      3 local engineStore.dispatch  (synchronous optimistic preview)
      4 native scope filter (UI-only commands stop here)
      5 in shell: octavius_dispatch_fenced (or octavius_dispatch)
  → commands/dispatch.rs:781-866
      revision fence, idempotent receipt, OperationClass semantics
  → Store::dispatch → reduce(&mut Project, cmd)  (octavius-core reducer)
      history entry (exact delta | param diff | snapshot; 120 entries / 64 MiB cap)
  → emit octavius://project-changed { revision, changed } (after lock release)
  → UI reconciles/hydrates from authoritative truth on decline or resync
```

Confirmed properties: one managed store; commands are typed `{type, payload}` JSON (118
variants); batches collapse one gesture into one undo entry; the fenced API adds receipts,
epoch/revision fences, approvals, and RAII batch poisoning (draft 03 §2.3).

## 4. Synchronous vs asynchronous architecture

- The shell is `parking_lot::Mutex`-based, not actor-based (`lib.rs:20`). Dispatch holds the
  store lock only for reduction, then does transport mirroring under separate locks;
  store and playback locks are never held together (`state/core.rs:54-60`).
- `octavius_project_save*` clones under lock then `spawn_blocking` for I/O
  (`commands/project.rs:174-186`). `octavius_project_load` is fully synchronous on the IPC
  thread (draft 03 D20).
- Preview: playback clock thread (8 ms monotonic anchor) → newest-wins scheduler → single
  render worker → 4-slot ring with generation/revision fences → delivery worker → native
  swapchain or ORPV v2 frames over IPC to a WebGPU canvas (draft 04).
- Audio: separate cpal output thread and long-lived `AudioSession` mixer; single audible
  owner policy between program and source sessions (`state/core.rs:70-84`).
- Export: in-process evaluation/render, FFmpeg subprocess encode, atomic promote (draft 07).

## 5. Project persistence and recovery

- Format: versioned envelope `{format:"octavius.project", schema_version, generator,
  project}` (`octavius-format/src/lib.rs:133-156`); accepts legacy envelopes and bare TS
  project JSON; newer schema is rejected by name; migration registry is currently empty
  (`lib.rs:38`).
- Atomic durable writes (`atomic.rs:37-102`). Save dialog paths are held in Rust behind
  single-use 5-minute capability tokens; the renderer never supplies a path
  (`state/project_io_caps.rs:15,84-124`).
- Recovery: crash-recovery sessions under `<base>/Recovery/<timestamp>-<pid>/` with OS file
  locks and snapshots (`octavius-format/src/recovery.rs:149-282`). No Rust autosave timer;
  the UI triggers recovery snapshots (draft 03 D4).
- localStorage autosave in the UI (`layout/editor-storage.ts`) is the only cross-launch
  persistence for unsaved work; native files and VCS versions are the durable stores.

## 6. Media and preview

Three media stacks coexist (draft 04): GStreamer for program-monitor video decode,
FFmpeg/ffprobe subprocesses for probing/thumbnails/WAV extraction/preview-cache bake,
and `craft-media` (clean-room container stack) used by the Audio Lab. Import is native-only
(SHA-256 content-addressed asset store, `octavius-app/src/asset_store.rs:126-160`).
A/V sync is video-anchored; a persistent preview cache is a content-addressed
all-intra (H.264/FFV1) 2-second-chunk bake with a 10 GiB LRU, disabled by default.

## 7. Rendering and export

- Evaluation (`ner-evaluation`) produces `EvaluatedFrame` (per-clip media time, transform,
  masks, effects, typography, transitions sorted by z-index) from a project snapshot.
- `RenderPipeline` builds a `RenderGraph` DAG (14 node kinds; working formats Rgba8Srgb or
  Rgba16FloatLinear) and executes on GPU (wgpu) or CPU (`TimelineRenderer`), choosing per
  frame based on feature support (draft 05 §2.5).
- Export (`ner-runtime`) reuses the same evaluation/render core, encodes via FFmpeg
  subprocess, muxes, validates with ffprobe/decode, and atomically promotes the output
  (draft 07). The in-house encoder trait is unimplemented; FFmpeg is the encoder.

## 8. Shell services around the editor

- **Embedded Chromium** (Chromium for Testing 157.0.8090.0 driven over CDP) is parented into
  the Tauri window as a native child window; used by the browser agent and research pipeline
  (draft 09). Not CEF, not WebView2.
- **AI gateway**: 6 presets + custom provider, HTTPS-only (loopback exempt), OS keyring
  credential vault with zeroized secrets, SSE streaming, redacted tracing (draft 09).
- **Resource governor/telemetry**, startup probe/watchdog, shutdown coordinator with FFmpeg
  child job objects (draft 09).

## 9. Version control

`octavius-vcs` is a native snapshot-based VCS (not git): whole-project canonical JSON
snapshots keyed by SHA-256, commit DAG with multi-parent merges, branches/milestones in
`refs.json`, semantic three-way merge through 17 subsystem adapters, fsync + atomic renames,
generation CAS on refs, OS-level exclusive lock, crash recovery that fails closed
(draft 08). The production shell path is disabled by `VCS_ENABLED = false`
(`state/core.rs:44`), while the frontend VCS client mirrors the kill switch
(`native-vcs-client.ts:29`).

## 10. Dual and duplicated implementations (architectural debt)

| Duplication | Instances | Consequence |
|---|---|---|
| Project reducer | TS `engine-core` vs Rust `octavius-core` (documented TS-exact port) | Two semantics must stay identical; facade reconciles only on decline |
| Grading engines | Global grading pass vs Lumetri effect, each with CPU+GPU ports | Same slider labels mean different units (draft 05 D6) |
| Speed models | `details.speed` · `timeRemap × playbackRate` · explicit speed/reverse | No single authority for display→source mapping (draft 02 #2) |
| Media stacks | GStreamer · FFmpeg subprocess · craft-media | Different decode paths per feature |
| Export pipelines | Streaming `pipeline.rs` (desktop) vs legacy WS `job.rs` (buffered) | Two behaviours and two job-state owners (draft 07) |
| Snap engine | Native `octavius_snap_*` vs TS pointer-path engine | Deliberate; native path off the pointer path (draft 03 D17) |
| Undo classification | `is_undoable` (reducer) vs `OperationClass` (registry) | Dispatch paths disagree on what enters history (draft 02 #4, 03 D12) |
| Context menus | 4 independent implementations | Inconsistent behaviour (draft 01 D-08) |
| Drag mechanisms | HTML5 DnD · pointer drag · react-draggable | 3 mechanisms (draft 01 D-61) |
| Preview decode | GStreamer provider vs FFmpeg one-shot for high-bit-depth (KI-28) | Case-dependent paths |

## 11. What the architecture does well

- A single dispatch boundary with a single native writer and transactional fencing
  (receipts, epoch/revision fences, batch rollback) is a strong editor core design.
- Exact rational time (`Tick` 254,016,000,000/s) with wire-ambiguity handling.
- Fail-closed persistence: atomic writes, capability-token paths, schema gating,
  publication gates, integrity-verified VCS objects.
- Content-addressed media and preview caches with generation fences.
- Explicit refusal of unsupported FP16 operations rather than silent downgrade.
- Extensive test declarations (~9,539) across all layers.

## 12. What the architecture cannot yet claim

- Single render semantics: CPU/GPU parity is unproven and several divergences are
  source-identified (merged clips, mask space, additive blend, PQ conventions).
- Professional colour delivery: the renderer output is SDR Rec.709 only despite a full
  HDR-capable colour library.
- Runtime-verified behaviour on this host: no build or runtime execution was performed
  in this investigation; runtime reachability claims are source-derived.
