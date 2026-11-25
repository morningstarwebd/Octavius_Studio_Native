# Caption engine — system linkage (analysis only, no implementation)

This folder links `docs/20_SUBSYSTEM_SPECS/CAPTION_ENGINE_OFFLINE_PORT/` into the **whole editor system** mapped in
`../02_REACT_FRONTEND_MAP/` and `../03_GPUI_FRONTEND_MAP/`. It is the bridge between two parallel
analysis streams: the editor-conversion analysis and the caption-engine offline-port analysis.

**Nothing here implements anything.** It answers one question: *where does the caption engine sit in
the entire system, and what connects it to the React UI, the Rust backend, and the GPUI target?*

## Why this matters

`CAPTION_ENGINE_OFFLINE_PORT` is a complete conversion contract (38 files: 12 locked decisions,
68 source files, 120 logic items, 156 tests, 27 target modules). But read alone it looks like a
standalone crate. It is not — it is one node in the editor's data flow:

```
React UI (Generate Captions / auto-caption / AI transcribe)
   → caption backend (today: Python FastAPI on :8000; target: in-process octavius-captions)
   → typed caption segments (per-word timing + is_power)
   → editor places caption clips on timeline (clip_type:"caption", details timings)
   → existing export system owns SRT/VTT/burn-in (caption crate emits NO files)
```

The two crucial boundaries, confirmed in source:
- **Today**: React spawns Python via `/api/caption-backend` → `uvicorn backend.main:app --port 8000`
  (`app/api/caption-backend/route.ts:19,134-149`) and polls `/api/jobs/{id}/segments`
  (`utils/caption-backend.ts:3,27`, `constants/api.ts:22`).
- **Target**: `octavius-captions` in-process crate; its `M-26` editor adapter maps `PipelineResult.segments`
  into caption clips. There is **no Tauri caption command** today (grep of
  `apps/desktop/src-tauri/src/commands` found zero), and GPUI's "Generate Captions" is a stub
  (`timeline_view.rs:288` → `SetSelection { clipIds: Vec::new() }`).

## Files in this folder

| File | What it gives |
|---|---|
| `caption-system-map.json` | Schema-conformant map of every caption node: current Python path, target Rust crate, GPUI stubs, decisions, quirks |
| `system-linkage.json` | The traversable graph: input → engine → output → timeline → export, with side-owner nodes and evidence |
| `REFERENCE.md` | Human-readable walkthrough of the entire chain and the honest gap between streams |

## Relation to the existing maps

| Existing map | Link |
|---|---|
| `../02_REACT_FRONTEND_MAP/interaction-map.json` | `react.timeline.captions` — the UI trigger |
| `../02_REACT_FRONTEND_MAP/backend-bridge-map.json` | `br.asset-url` / export — no caption IPC today |
| `../02_REACT_FRONTEND_MAP/state-ownership.json` | caption clips are engine `Clip` state, not caption-engine state |
| `../03_GPUI_FRONTEND_MAP/stub-inventory.json` | `stub.timeline.captions`, `stub.recording`, `stub.workspaces` |
| `../04_SUPERIMPOSITION/gap-register.json` | caption generation is a documented stub in both editor paths today |
| `../05_VERIFICATION_SYSTEM/` | the dual-bag detectors can be extended with caption events when implementation starts |

## Authority (unchanged)

Built export wins appearance · TS source wins behaviour · green tests win correctness ·
`CAPTION_ENGINE_OFFLINE_PORT` is documentation **only** and its decisions are contracts, not
implemented state. Eight-state vocabulary applies (`Implemented … Deferred · Not implemented`).
