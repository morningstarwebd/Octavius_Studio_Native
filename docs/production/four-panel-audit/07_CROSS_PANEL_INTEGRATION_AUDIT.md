# 07 — Cross-Panel Integration Audit

Method: static tracing of ownership boundaries plus a real runtime workflow driven
through the Tauri IPC of the running shell (WebView2 CDP, `window.__TAURI_INTERNALS__.invoke`).
No production source was modified. All numbers below were observed, not estimated.

## Ownership and data flow (verified from code)

```
Project Media (project-panel.tsx, upload-store.ts, native media client)
      │  media asset identity: mediaAssets[id] + UploadedFile row
      ▼
Source Monitor (source-control-panel.tsx, controller/model/actions)
      │  HTMLMediaElement time authority; In/Out as frame marks (view state,
      │  never serialized: rust/engine/crates/octavius-app/src/source_ops.rs:25-26)
      │  handoff: insertToTimeline -> placeMediaDrop + afterPlacement fail-closed
      ▼
Timeline (timeline.tsx, engine-core reducer/commands, history/)
      │  TS mirror + Rust authority (dispatch facade, command mailbox)
      ▼
Preview (player/native-*, Rust decoder windows, WebGPU canvas)
      │  Rust publishes `octavius://project-changed {revision, changed}` after
      │  content mutations only; revision mirror is monotonic
      ▼
Persistence (localStorage autosave + native project file + VCS recovery)
```

Key guarantees found in code:

- Source→Timeline insertion (`source-monitor-controller.ts:197-275`) re-reads the
  timeline after placement and aborts with a user error if a clip is not where the
  plan expected (`>0.5 ms` tolerance) or if the native store rejects the ripple/
  overwrite. It does not silently proceed.
- The revision mirror ignores non-advancing revisions and never fetches the whole
  project per event (`native-revision-mirror.ts:138-157`).
- A declined native command is reconciled by re-reading Rust truth
  (`native-authority-hydrate.ts:101-122`); declines publish no event, so this is the
  only way the mirror can converge.
- Project switching fences the command mailbox context epoch and audio parameter
  sync (`native-persistence-client.ts:109-112`).

## Runtime end-to-end workflow (executed 2026-12-08, software-decode session)

Shell: `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe`, CDP 9223,
GStreamer 1.0 SDK on PATH, `GST_PLUGIN_FEATURE_RANK` demoting hardware H.264 decoders
for the test session only. Static export served at `localhost:3000` (existing
leftover server on `::1:3000` reused; IPv4 3000 is held by an unrelated service).

| Step | Result |
|---|---|
| boot: `octavius_ping` | OK (`octavius-ok`, 7 ms) |
| Project Media: `octavius_import_media(clip.mp4)` | OK, 116 ms; probed 2000 ms, 320×240, 30 fps, managed storage, content hash `90f1e088…`; registered in `mediaAssets` |
| Authority: `octavius_project_hydrate` (one clip on V1) | OK, revision 5 |
| Timeline: `MOVE_CLIP` → 500 | OK; display 500–2500, trim 0–2000, track `clipIds` consistent |
| Timeline: `TRIM_CLIP` → 500–1500 | OK; display and trim 500–1500 |
| Timeline: `SPLIT_CLIP` at 1000 | OK; two clips 500–1000 / 1000–1500 with correct trims, both in V1 |
| Timeline: `UNDO` | OK; back to one clip 500–1500 |
| Timeline: `REDO` | OK; two clips restored |
| Timeline: `DELETE_CLIP` all → `UNDO` | OK; empty then fully restored |
| Undo/redo state | `can_undo=true, can_redo=false` consistent |
| Transport: seek 0 → play | playhead advanced ~real time (0 → 249 ms in 250 ms), playing=true |
| Transport: end of content | stopped at 1500 ms (content end), `pause-at-end` |
| Preview: `octavius_evaluate_scene_at_playhead` | OK; frame index 60, empty clip list at 2000 ms (past content end, correct) |
| Hydrate garbage `{}` | Rejected loudly (`missing field id`); live project untouched (same id, same 2 clips) |
| VCS version save / current state | **Rejected: "Octavius built-in VCS is disabled in this build."** |

### Runtime observations (not failures of the workflow)

1. **Decoder window capacity during multi-clip playback (P2, CONFIRMED).**
   After the split, two clips of the same source are live consumers. The shell log
   repeatedly reported `decoder-cursor-capacity-exhausted: 2 live source windows are
   open; request for N ms was DEFERRED` and once
   `gpu.media-warming-timeout (cold decoder produced no first frame in budget; layer
   left empty)` after a 515 ms bounded wait. Playback continued (bounded degradation),
   but a layer can be briefly empty and underruns accumulate (17 underruns, 22
   overruns, 51 dropped-stale frames over ~1.5 s of software-decoded playback).
   This is the documented bounded-capacity design, not a hang; it is a quality
   limitation under multi-clip, memory-pressured playback.
2. **Hardware-decode teardown crash reproduced (known limitation).** The first
   session crashed with `0xC0000005` in `igd12dxva64.dll` (Intel DXVA) exactly when
   the preview opened a hardware-decoded window for the imported clip (Windows
   Application Error event, PID 6508, 00:17:23Z). This reproduces the pre-existing
   D3D teardown/init crash family documented at HEAD; it is not attributed to any
   change in this audit.
3. **VCS runtime paths unavailable in dev builds (BLOCKED BY ENVIRONMENT).**
   `VCS_ENABLED=false` unless `cfg(all(test, feature = "vcs-test"))`
   (`apps/desktop/src-tauri/src/state/core.rs:43-46`). The UI tolerates the
   rejections, but version save / recovery snapshot / recovery scan cannot be
   runtime-verified in this build. Their Rust unit and integration suites cover
   them (document 10).
4. **Dual-store boundary observed (design risk).** After native-only IPC edits, the
   TS-side autosave still held the previous session's project (37 clips, 306 832
   bytes) rather than the native project I edited (2 clips). In normal use all edits
   originate in the TS facade, so both sides converge; direct native writes without
   the mirror are lost on next boot hydrate. This matches documented migration debt
   (`native-persistence-client.ts:17-30`), not a new defect.

## What was NOT executed (honesty ledger)

- Full UI-driven workflow (clicks/drags in the four panels through the DOM). The
  workflow above drove the same native command surface the UI calls, but did not
  exercise React event handlers, menus or drag-and-drop.
- Save-dialog file round trip (native dialog cannot be automated headlessly);
  covered by Rust persistence tests instead.
- Crash-recovery dialog flow (VCS disabled in this build).
- Effects/transitions/captions rendering runtime pass (partially covered by the
  4154-test TS suite and the 34-clip fixture evidence).

## Integration verdict

WORKING WITH LIMITATIONS. The four panels' shared command surface is coherent and
fail-closed on the paths verified; the runtime workflow passed every step that the
build permits. Remaining integration limits are the decoder-window capacity under
multi-clip playback, the hardware-decoder crash family, and VCS being disabled in
development builds.
