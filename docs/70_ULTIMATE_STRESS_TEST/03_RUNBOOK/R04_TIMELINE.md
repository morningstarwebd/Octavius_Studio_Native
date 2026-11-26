# R04 — Timeline construction (50–60 tracks, 4h30m)

**Phase:** P4. **Spec:** `../02_FIXTURE/TIMELINE_SPEC.md`.

## Selectors and strings

- Timeline content: `[data-timeline-content]` (`timeline/timeline.tsx:659`).
- Tracks: `[data-track-id]`, `data-track-top`, `data-track-group` (`timeline-tracks-layer.tsx:213-215`).
- Clips: `.clip` (no `data-clip-id`); trim handles have
  `title="Drag to trim · Hold Shift to extend beyond source selection"`.
- Add Track modal: `Add Track`, `Add Video Tracks`, `Amount`, `Placement`, `At End`,
  `After <name>` (`add-tracks-modal.tsx:14-20,83-128`); types video/audio/submix/text/subtitle;
  audio types `Stereo|5.1|Adaptive|Mono`.
- Header toolbar: `Clear timeline`, `Delete selected clip (Del)`, `Split at Playhead (S)`,
  `Duplicate selected clip`, `Generate Captions`, `Previous Frame (Left Arrow)`,
  `Play (Space)`, `Next Frame (Right Arrow)`, `Mark In (I)`, `Mark Out (O)`,
  `Zoom Out`, `Zoom In`, `Fit`, `input[aria-label="Timeline zoom"]` (`header.tsx:652-946`).
- Tools: `Selection (V)`, `Cut (C)`, `Ripple Edit (B)`, `Track Select (A)`, `Slip (Y)`,
  `Pen (P)`, `Rectangle (R)`, `Hand (H)`, `Text (T)` (`timeline-toolbar.tsx:52-62,211`).
- Snap: `button[title="Snap Enabled"]` / `Snap Disabled` (`timeline-header-toolbar.tsx:37-41`).
- Clip context menu rows (28): `Cut`, `Copy`, `Paste`, `Paste Attributes...`,
  `Remove Attributes...`, `Clear`, `Ripple Delete`, `Render Previews In-to-Out`,
  `Auto Cut Silence`, `Rotoscope Subject...`, `Enable`, `Link`, `Group`, `Ungroup`,
  `Select Track Clips`, `Add Track...`, `Synchronize`, `Merge Clips...`, `Unmerge`,
  `Nest...`, `Make Subsequence`, `Label`, `Speed/Duration...`, `Scale to Frame Size`,
  `Fit to Frame`, `Fill Frame`, `Adjustment Layer`, `Rename...` (`clip-context-menu.tsx:176-239`).
  Collect by leaf button text — there is no `role=menu`.
- Markers: `m` / `M`, dialog `role="dialog"` with `Edit Marker`, `Position: {ms}ms`,
  `Enter marker label...`, `Add notes...`, 10 colour buttons with `title`, `Delete/Cancel/Save`
  (`panels/timeline-markers.tsx:294-413`); menu rows `Add Marker (M)`, `Clear Selected Marker
  (Alt+M)`, `Clear All Markers`, `Go To Next Marker (Shift+M)`, `Go To Previous Marker
  (Ctrl+Shift+M)` (`menu-bar.tsx:540-569`).
- Ripple preview: `role="dialog" aria-label="Ripple Delete Preview"`, stats
  `will be removed`, `tracks affected`, `clips affected`.
- Zoom math: `zoom` = px per 100 ms, bounds 0.01–100, default 0.1 (`engine/time-scale.ts:144-190`).

## Actions (each gets a step record)

1. Inject base fixture at CK1 — log payload hash and which clips came from injection.
2. Add 56 tracks through the modal in batches; verify `[data-track-id]` count.
3. Place ~1,200 clips from M01–M48; a representative subset via real drag/drop, rest via injection, labelled.
4. Every 7.5 min add a marker; fill label, notes, colour; navigate next/previous; clear one.
5. Exercise all 9 tools; split at playhead 20×; cut/ripple delete with preview; duplicate; group/ungroup; merge; nest attempt; label colours; speed/duration; scale/fit.
6. Set in/out at 03:58:00 / 04:00:00; clear and re-set.
7. Toggle snap; zoom to 0.01, 100, Fit; capture full-timeline screenshot with CDP `captureBeyondViewport: true` and a clip covering the whole `[data-timeline-content]` rect.
8. Hash project at CK2.

## Measurements

Time per action (intent→DOM stable), `[data-track-id]` count, `.clip` count, DOM nodes,
heap, layout/recalc counts, long tasks, paint time for full zoom-out, console errors.

## Do not

Do not claim "seamless" from a screenshot. Report measured ms and frame/long-task counts.
Do not let injection masquerade as a UI placement.
