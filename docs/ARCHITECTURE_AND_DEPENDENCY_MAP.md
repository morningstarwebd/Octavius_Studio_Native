# Architecture and dependency map

## State and command path

```mermaid
flowchart LR
  UI[React dialogs / Project panel / Timeline / Program] --> E[Engine project state and command store]
  E --> B[Native content command bridge / IPC]
  B --> N[Tauri native project store]
  N --> P[Project persistence]
  N --> V[Preview snapshot / renderer]
  V --> C[Preview cache projection / store / reader]
  E --> X[Export snapshot / adapter]
  X --> J[Tauri export job queue]
  J --> R[Scene and audio snapshot / render graph]
  R --> M[Encoder and muxer]
  UI --> A[Native media extract IPC]
  A --> N
```

The frontend project model is the editing projection. The native project store is authoritative for native playback/export and committed persistence. Mirroring and frozen export submission are the critical consistency boundaries.

| Concern | Owner and path | Defects / dependency |
|---|---|---|
| Name, canvas, timebase, marks | `engine/engine-core` commands/reducer; native mirror/store | 03, 04, FPS, 07 |
| Media drop and position | `timeline/timeline.tsx` → `timeline-media-drop.ts` → `src/store/upload-store.ts` | 01, 02, 09 |
| Audio extraction | `upload-store.ts` → `native-media-client.ts` → Tauri `commands/media.rs` → FFmpeg and asset store | 01 |
| Undo | `editor.tsx` / `hooks/use-shortcuts.ts` → `native-history-actions.ts` → native history or local fallback | 05 |
| Program pixels/status | Native preview stream → WebGPU presentation → `player/native-preview.ts` → `scene/native-preview-surface.tsx` | 08, 06 |
| Preview cache | Tauri `preview_render/commands.rs` → `service.rs` / `worker.rs` / `reader.rs` → `octavius-preview-cache/store.rs` | 06; edits and FPS profile |
| Export | `render/export/snapshot.ts` → `tauri-export-adapter.ts` → Tauri `commands/export.rs` → `rust/export` evaluation/render/mux | 02, FPS, 07 |

## Important boundaries

- **Drag payload → clip:** metadata must survive `prepareMediaDrop`; matte color demonstrably does not.
- **Dialog → project command:** name callback is a no-op in the UAT-relevant route.
- **Project timebase → export:** historical 25/30 mismatch requires submitted IPC argument evidence. Current export code was modified after the installed executable.
- **Marks → export:** saved marks are null, but their state at historical submission is unknown.
- **Cache key → lookup:** generation and ready index do not prove consumption; access times are first recorded in memory.
- **Preview frame → banner:** visual frame presence and status liveness are separate signals; timestamped correlation is required.
