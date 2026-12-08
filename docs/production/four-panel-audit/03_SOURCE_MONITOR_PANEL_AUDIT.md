# 03 — Source Monitor Panel Audit

Read-only audit of the Source Monitor ("Source Control Panel" in the UI code; not Git or
software version control). No production source was modified. All references are
`apps/editor-ui/src/features/editor/panels/source-monitor-*` unless stated otherwise.

## Executive summary

The Source Monitor is a self-contained panel: a browser `<video>/<audio>` element is the
time authority, In/Out marks are React-local frame state, and insertion reuses the same
`placeMediaDrop` path as Timeline drops. It is single-owned (no competing state owner with
the Timeline) and non-destructive for normal Insert/Overwrite. Fifteen confirmed defects
remain, six at P2, clustered around **identity fabrication** (extracted derivatives reuse
the source asset id; fps/dimensions are invented), **post-placement races** (the insert gate
clears before the video edit finishes; native declines are not reported), **locked-track
divergence** (TS refuses, Rust applies), and **bypassed import contracts** (OS-dropped files
are blob-backed and unrenderable natively). No defect destroys original source media.

## Module map (verified)

| Role | File |
|---|---|
| Panel renderer (only mounted file) | `source-control-panel.tsx` (mounted `sidebar-panels.tsx:30-38`) |
| State/playback authority | `source-monitor-controller.ts` (`useSourceMonitor`) |
| Transport/mark actions | `source-monitor-actions.ts` |
| Insert/Overwrite planners | `source-monitor-edit.ts` |
| Pure math | `source-monitor-model.ts` |
| Drop payload parsing | `source-monitor-input.ts` |
| Sub-components | `source-monitor-scrubber.tsx`, `-transport.tsx`, `-controls.tsx`, `-guides.tsx`, `-waveform.tsx` |
| Waveform source | `source-monitor-audio.ts` |
| Timeline hand-off | `insertToTimeline` → `upload-store.ts` `placeMediaDrop` → `addFileToTimeline` / `addVideoWithAudioExtraction` |
| Native engine mirror | `rust/engine/crates/octavius-app/src/source_ops.rs` (`SourceState`, view state, never serialized) |

There is no Source→Timeline engine command; the panel edits through `RESOLVE_OVERWRITE` /
`SPLIT_CLIP` / `MOVE_CLIP` batches after placement. The Source Monitor does not use the
native GStreamer preview path (only the Program monitor and color workspace do).

## Key verified behavior

- **Non-destructive trimming**: Insert/Overwrite pass the full source duration plus the
  absolute In/Out range; the clip gets `trim {from: sourceInMs, to: sourceOutMs}`,
  `sourceDuration` = full duration and `insertionIn/Out` (`upload-store.ts:619,656-658`).
  Original media is untouched and hidden frames remain addressable by trim.
  Exception: Extract Audio/Video produce a new pre-trimmed file (see SM-1).
- **Source identity on the normal path**: `upload.id = sourceAssetId`, `nativePath`
  forwarded (`controller:224-226`), so Timeline clips keep source identity.
- **In/Out validation**: display clamp (`controller:87-92`); inverted marks cleared
  (`actions.ts:90-106`); `sourceRangeMs` rejects Out ≤ In and Out beyond duration + one
  frame (`edit.ts:75-99`).
- **No stale edit state across source switches**: In/Out, markers and guides are cleared
  on every load (`controller:336-337,352-353`).

## Confirmed defects

| ID | Sev | Defect | Root cause / evidence | Minimal fix |
|---|---|---|---|---|
| SM-1 | P2 | Extracted audio/video clips are blob-backed and reuse the source asset id | `controller:212-230` keeps `id: sourceAssetId` and `nativePath: undefined` for the extracted file; `upload-store.ts:1123-1126` then skips registration; `media-extraction.ts:154` returns a blob URL never ingested natively | Allocate a new id, ingest the derivative natively, adopt the returned id/path |
| SM-2 | P2 | `extracting` gate clears before the video post-placement edit completes | `controller:210,264-267,271-273`; for video, `addVideoWithAudioExtraction` starts a fire-and-forget IIFE (`upload-store.ts:845,852`) whose `afterPlacement` runs later in `.finally` (`:1071-1076`, errors console-only). A second Insert can race the first Overwrite/ripple | Return the post-placement promise and keep the gate until it settles |
| SM-3 | P2 | Native decline of Overwrite/Ripple is never reported | Checks are `applied === false` (`controller:248-249,254-255,260-261`) but `dispatchEditorCommands` returns `null` on decline (`dispatch-facade.ts:352-359`; throw at `native-content-driver.ts:304-315`); `false` is practically unreachable | Treat `null` as failure in the shell (or make the facade return false) and toast |
| SM-4 | P2 | Ad-hoc Insert ripple moves locked-track clips; TS and Rust disagree | `source-monitor-edit.ts:34-71` filters only inserted ids, never `track.locked`; TS refuses `MOVE_CLIP`/`SPLIT_CLIP` on locked tracks (`engine-core/reducer.ts:1117-1118,727`) but Rust applies them (`octavius-core/src/reducer/clips.rs:342-348,591-636`) → silent mirror divergence | Track-scope the ripple planner to skip locked tracks and report; add the lock check to the Rust reducer for parity |
| SM-5 | P2 | Local-file drops bypass the native-only import contract | `controller:343-353` creates a blob URL with no native ingest; insertion then has `nativePath: undefined` (`:226`); `upload-store.ts:397-428,632-638` documents that bare blob sources are skipped by the native renderer (black monitor) | Stream dropped files through native import (or refuse explicitly) before Insert |
| SM-6 | P2 | Insert fabricates fps and dimensions, which can rewrite project settings | `controller:228-229` (`?? 1920×1080`, `?? DEFAULT_FPS`), OS drops always 30 (`:351`); `upload-store.ts:437-451` applies them via `setCanvas`/`setFps` for the first video clip, violating the no-fabrication rule (`:375-378,639-644`) | Pass only measured values |
| SM-7 | P3 | Video waveform decoded over [In,Out] but drawn on the full-source axis | `source-monitor-audio.ts:56-60` vs `source-control-panel.tsx:88-91` | Map fractions into the decoded window or decode the whole source |
| SM-8 | P3 | `<audio>` not bound to `muted` state | `source-control-panel.tsx:61-68` lacks `muted` (video has it `:32`); muted is React-only (`controller:70`) | Bind `muted` and re-sync on element change |
| SM-9 | P3 | Image sources enable an inert transport | `source-control-panel.tsx:52-57` renders no media element but `hasSource` is true (`controller:89`); transport buttons enabled (`transport.tsx:62`) while actions early-return | Treat `sourceType === null` as no transport |
| SM-10 | P3 | Fabricated 5-second duration and silent load failure | `controller:323-325` fallback 5 s enables transport/Insert (`:89`); no `onError` on the elements | Keep duration unknown until metadata; surface errors |
| SM-11 | P3 | `totalFrames` used both as count and as valid frame index | `model.ts:224-227`; `controller:123`; `actions.ts:119`; `scrubber.tsx:34` | Clamp positions to `totalFrames - 1` |
| SM-12 | P3 | Blob URLs for local drops never revoked | `controller:347`; no unmount cleanup | Revoke on source change and unmount |
| SM-13 | P3 | Guides/rulers anchored to the container, not the fitted picture | `source-control-panel.tsx:47-50`; `source-monitor-guides.tsx:126-127` vs `object-contain` centered video; documented limitation at `13_SOURCE_MONITOR_FILMCRAFT_ADOPTION.md:63` | Compute the fitted picture rect |
| SM-14 | P3 | Waveform re-extracted on every In/Out change | `controller:181` effect depends on `inSec/outSec`; `audio.ts:56-61` extracts/decodes each time | Debounce or decode once and slice |
| SM-15 | P3 | Canvas can keep the previous source's frame | `controller:164-170` draws only when ready; canvas never cleared on source change | Clear on `sourceSrc` change |

## Suspected (needs the running app)

SUS-1 (P3) click-to-play may be swallowed by pointer capture (`controller:291-299` vs
`source-control-panel.tsx:37`). SUS-2 (P2) Source and Timeline can play simultaneously
(double audio; only keyboard ownership is arbitrated, `surface-shortcut-guard.ts:47-58`).
SUS-3 (P3) stale timecode after same-duration source switch. SUS-4 (P3) previous picture
visible until decode (unkeyed `<video>`). SUS-5 (P2) Insert/Overwrite ignores the selected
track and targets "largest end" instead (`controller:264-267`; `upload-store.ts:555-586`).
SUS-6 (P3) right-hand timecode shows selection duration, not Out. SUS-7 (P3) In == Out
accepted in React, rejected natively. SUS-8 (P3) VFR/fractional fps drift. SUS-9 (P3)
ripple shift vs companion span mismatch. SUS-10 (P3) pending pointer-drag after fast click.
SUS-11 (P3) non-null assertion in the RAF loop. SUS-12 (P3) edit point from the mirrored TS
playhead, not the native clock.

## Test inventory (all green in the 4154-test suite)

`source-monitor-model` (pure math only), `source-monitor-edit-contract` (`addFileToTimeline`
placement), `panels-parity` (structural), `surface-shortcut-guard`, timeline drop range
preservation and overwrite planner tests. No test covers the controller hook, actions,
scrubber, transport, waveform, guides, audio loader, native-decline handling, extraction
identity, or the afterPlacement race; the project doc itself records "no E2E". One
contract test (`native-audio-split-contract`) asserts a behavior that the code does not
have (adopt failure leaves no clips placed).

## Design questions raised

1. Should Source and Program playback be mutually exclusive, or is simultaneous playback intended?
2. Should Insert/Overwrite target the selected track and honor per-track locks instead of the largest-end heuristic?
3. Should the Source Monitor use the native decoder for codec parity with the Program monitor?
4. Are Extract buttons meant to be persistent edits (needs native ingest) or preview-only?
5. Is `apps/native-gpui`'s Source Monitor a parity target? Conventions already differ.

## Acceptance assessment

Source Monitor: **WORKING WITH LIMITATIONS**. Non-destructive range hand-off, identity
preservation on the normal path and In/Out validation are implemented; derivative
identity, post-placement races, locked-track divergence and blob-backed drops are
production-relevant defects with no critical data loss confirmed.
