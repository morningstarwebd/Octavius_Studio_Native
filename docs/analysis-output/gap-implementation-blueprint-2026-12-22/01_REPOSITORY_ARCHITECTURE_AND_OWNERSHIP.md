# 01 · REPOSITORY ARCHITECTURE AND OWNERSHIP

Reconstructed from source, 2026-12-22 · HEAD `0402ce46d` · read-only audit

## 1. Subsystem responsibilities (source-traced)

| Component | Responsibility (verified) | Key entry points |
|---|---|---|
| `octavius-core` | Pure project document, 118 wire commands, reducer, history, keyframes, masks, text, time | `model.rs`, `commands.rs`, `reducer/reduce.rs`, `history.rs`, `time.rs` |
| `octavius-app` | Store, dispatch/fenced dispatch, persistence ops, media ops, interchange, asset store, timeline ops, view models | `dispatch.rs`, `dispatch_fenced.rs`, `persistence_ops.rs`, `asset_store.rs` |
| `octavius-format` | Envelope/bare decode, schema gate, load repair, atomic write, crash recovery | `lib.rs:133-156`, `atomic.rs`, `recovery.rs` |
| `octavius-media` | Media identity, probe, registry, proxy bindings, relink, GC discovery | `registry.rs:67,188-209` |
| `octavius-playback` | Playback engine/transport, frame cache, audio session, scene evaluation | `audio_session.rs`, `frame_cache.rs`, `scene/` |
| `octavius-preview-cache` | Content-addressed all-intra preview bake with profile-aware keys | `profile.rs:5-6`, `codec.rs:51` |
| `octavius-captions` | Local whisper transcription, word provenance, templates, power detection | `word.rs:8-52` |
| `octavius-clipping` | Highlight extraction worker pipeline | `commands/clipping*.rs` |
| `octavius-audio-lab-core` | Voice cleanup (RNNoise) process surface | `process.rs:155-170` |
| `soundcraft-dsp` | Audio effect plugins and DSP stages | `plugins.rs:20-52` |
| `craft-audio` / `craft-media` / `craft-xml` | Media/audio container stacks, XML interchange | `wav.rs` (ambisonic parse) |
| `octavius-vcs` | Snapshot DAG VCS, merge adapters, refs, recovery | draft 08 |
| `ner-color` | Colour science: transfer functions, spaces, LUTs, transforms | `lib.rs`, `spaces.rs`, `transform.rs` |
| `render-graph` | Internal per-frame render DAG (14 node kinds) | `types.rs:139-312`, `builder.rs:32-434` |
| `ner-evaluation` | Scene evaluation into `EvaluatedFrame` | `evaluation/src/lib.rs:75-254` |
| `ner-renderer` | CPU composition and render orchestration | `timeline/core.rs:297`, `pipeline.rs:1143-1659` |
| `ner-gpu` | wgpu executor, shaders, FP16 executor, readback ring | `executor/core.rs:203-362` |
| `ner-runtime` | Export pipeline, job/session, validation | `pipeline.rs`, `job.rs`, `validate.rs` |
| `ner-encoder` / `ner-muxer` | Encoder abstraction (FFmpeg in practice) / muxing | draft 07 |
| `ner-preflight` | Export capability/format validation | `validator.rs` |
| Tauri shell | AppState, IPC commands, preview delivery, embedded Chromium host, AI gateway | `app.rs:13-410`, `state/core.rs` |
| Frontend editor | React editor, panels, timeline UX, optimistic mirror | `dispatch-facade.ts`, `engine-core/store.ts` |
| Agent X | AI tools over the same dispatch boundary | `ai/tools/*`, `gateway-client` |

## 2. State ownership (single owner per concern)

| Concern | Authoritative owner | Mirror / consumer |
|---|---|---|
| Project document | Rust `Store` (`AppState.store`) | TS `engineStore` (optimistic) |
| Undo history | `Store.history` (Rust) | TS stack capped/disabled under native authority |
| Clipboard | `Store` clip/effect clipboards | TS buffer mirror |
| Playhead during playback | `PlaybackEngine` | mirrored into Store via `SET_PLAYHEAD` |
| Media metadata | `octavius-media` registry + `Project.media_assets` | UI upload store |
| Physical media | Asset store `<base>/project-<id>/assets` (content-addressed) | blob references |
| Timeline evaluation | `ner-evaluation` (from snapshot) | preview and export consumers |
| Rendering | `ner-renderer`/`ner-gpu` | preview delivery, export |
| Preview frames | Render worker → ring → delivery worker | WebGPU canvas or native surface |
| Audio playback | `AudioSession` + cpal sink | UI meters |
| Export output | `ner-runtime` pipeline → FFmpeg → muxer → validation | export UI status |
| Persistence | `octavius-format` + `octavius-app::persistence_ops` | localStorage autosave (UI) |
| User interaction | editor-ui React state | dispatch commands |
| Agent editing | same `EditorCommand` envelope through the facade | receipts |

## 3. Dependency map

```mermaid
graph TD
  UI[apps/editor-ui React] -->|invokeNative 215 commands| SHELL[apps/desktop/src-tauri Tauri shell]
  SHELL --> APP[octavius-app Store/dispatch]
  APP --> CORE[octavius-core model/reducer/history]
  APP --> FMT[octavius-format]
  APP --> MEDIA[octavius-media]
  APP --> VCS[octavius-vcs]
  SHELL --> PB[octavius-playback]
  SHELL --> EXPORT[ner-runtime export]
  PB --> EVAL[ner-evaluation]
  PB --> REN[ner-renderer]
  PB --> PC[octavius-preview-cache]
  EXPORT --> EVAL
  EXPORT --> REN
  REN --> GPU[ner-gpu wgpu]
  REN --> COLOR[ner-color]
  EXPORT --> ENC[ner-encoder FFmpeg]
  ENC --> MUX[ner-muxer]
  SHELL --> AUDIO[ner-audio / soundcraft-dsp]
  SHELL --> CAP[octavius-captions]
  SHELL --> AI[AI gateway]
  SHELL --> CHROMIUM[Embedded Chromium host]
  CORE -. path dep .-> SNAP[ner-snapshot]
  CORE -. path dep .-> CURVES[ner-curves]
```

## 4. Critical end-to-end paths (B2)

1. **Import → reference → preview/export decode.** `octavius_import_media`
   (`commands/media.rs`) → `import_media_file_with_provenance` (`media_ops.rs`) → asset store
   streaming hash/stage/publish (`asset_store.rs:188-232`) → `Project.media_assets`/`uploads`
   → preview: GStreamer provider; export: FFmpeg decoder. *Break:* proxy registry is not
   consulted; three media stacks.
2. **UI edit → Rust state → receipt → mirror.** `dispatch-facade.ts:232-382` →
   `native-content-driver.ts:475-575` → `octavius_dispatch_fenced`
   (`commands/dispatch.rs:781-866`) → `Store::dispatch` (`dispatch.rs:115-244`) → `reduce`
   (`reduce.rs:25-31`) → receipt/fence → `project-changed` event → hydrate/reconcile.
   *Break:* ordinary vs fenced classification divergence; clipboard no-op (draft 03 D1).
3. **Mutation → history → undo/redo.** `capture_clip_edit`/exact inverse
   (`history.rs:936-1156`) → push (`:1162`) → undo (`:693-754`) transactionally.
   *Break:* snapshot fallback for most commands; no-op entries.
4. **Save → reopen → hydrate.** `project.rs:126-207` → `persistence_ops.rs:61-83` →
   `octavius-format` encode (`lib.rs:133-156`) → atomic write → load (`project.rs:215-285`) →
   hydrate (`:304-339`). *Break:* hydrate skips publication gate and saved revision.
5. **Timeline → snapshot → evaluation → CPU/GPU → preview.** snapshot → `evaluate`
   (`evaluation/src/lib.rs:75-254`) → `RenderPipeline` (`renderer/src/pipeline.rs:1143-1659`)
   → `RenderGraphExecutor` (`gpu/executor/core.rs:203-362`) or `TimelineRenderer`
   (`timeline/core.rs:297`) → `RenderedFrame` → delivery ring → UI.
   *Break:* merged-clip and mask-space divergence.
6. **Timeline → export snapshot → render → encode → mux → validate.** `ner-runtime`
   `pipeline.rs` → encoder (FFmpeg) → muxer → ffprobe/decode validation → atomic promotion.
   *Break:* extension mapping; buffered legacy WS path.
7. **Audio timeline → mixer → device.** `AudioSession` (`audio_session.rs`) → cpal sink.
   *Break:* device path feature-gated; underrun handling unverified.
8. **Audio timeline → export graph → encoder/muxer.** `render_audio`/`render_audio_streaming`
   (`ner-audio/src/lib.rs:1314-2133`) → muxer. *Break:* different resamplers per path.
9. **Transcript → provenance → caption edit → timeline.** whisper (`octavius-captions`) →
   `WordTiming` provenance (`word.rs:8-52`) → subtitle panel → caption clip commands.
   *Break:* no text-based timeline editing compiler; alignment reserved; LLM refiner stub.
10. **Agent → command → receipt → verification.** Agent X tool (`ai/tools/*`) →
    `dispatchEditorCommand` → fenced batch (`beginNativeTaskBatch`) → receipts →
    `drainPendingNativeDispatches`. *Break:* agent tools historically hardcoded verified:true
    (documented in facade comments); parity with UI edits unproven.

## 5. Duplicate ownership and competing implementations

| Concern | Competing owners | Evidence |
|---|---|---|
| Reducer semantics | `octavius-core` (Rust) vs `engine-core` (TS) | `dispatch-facade.ts:32-41` |
| Undo entry policy | `is_undoable` (reducer) vs `OperationClass` (registry) | draft 02 #4, 03 D12 |
| Display→source time | `details.speed`, `timeRemap×playbackRate`, explicit speed, evaluation `resolve_source_time` | draft 02 #2 |
| Grading | Global grading pass vs Lumetri | draft 05 §2.9 |
| Media decode | GStreamer vs FFmpeg subprocess vs craft-media | draft 04 |
| Export execution | streaming `pipeline.rs` vs legacy WS `job.rs` | draft 07 |
| Snap math | native `SnapEngine` vs TS snap engine | draft 03 D17 |
| Keyframe sampling | `octavius-core` sampler (test-only) vs `evaluation/keyframe_eval.rs` | draft 02 #22 |
| Transition clamp math | `reducer/transitions.rs` vs `ripple_delete/transitions.rs` | draft 02 #14 |

## 6. Concurrency notes

- `parking_lot::Mutex` throughout the shell; documented lock orders: publish_gate →
  preview_snapshot → frame_cache, and store ⊥ playback (never together) (`state/core.rs:54-60`,
  `:612-656`).
- Two lock-held-across-work paths: recovery snapshot holds recovery locks while taking store
  and doing file I/O (`commands/vcs.rs:619-660`); recovery scan holds session lock across a
  filesystem scan (`:542-545`).
- Out-of-order `project-changed` emission is possible because events are emitted after lock
  release (`models.rs:217-229`).

## 7. Architecture constraints honoured

Windows target, Tauri 2, Next/React/TS/Tailwind UI, Rust native processing, offline-first, no
mandatory paid AI, no Python in the editor pipeline, no Playwright, no desktop-control
automation. The embedded Chromium host is the automation surface.
