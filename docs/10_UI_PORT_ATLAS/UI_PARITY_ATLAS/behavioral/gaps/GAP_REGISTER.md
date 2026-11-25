# React → GPUI gap register (behavioral, run FULL-REAL-20261125-02)

This register replaces guesses with evidence from the real session and the four
parallel source studies. Evidence paths are relative to `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/`.

## 0. Measured visual difference (indicative only)

Manual landmark alignment of the expanded timeline:

| Metric | Value |
|---|---|
| React crop (expanded panel content) | `(140,225,1380,555)` from `runs/FULL-REAL-20261125-02/shots/10_expand_650ms.png` |
| GPUI crop | `(140,225,1399,619)` from `runs/FULL-REAL-20261125-02/gpui/G_expand_timeline_1600x900.png` |
| MAE | **29.865** |
| Indicative pixel parity | **88.29 %** |
| Mean RGB delta (GPUI − React) | **(-22.68, -20.35, -30.10)** |

`runs/FULL-REAL-20261125-02/compare/R21_expand_timeline_compare.json`.
**Do not read 88 % as parity.** The shapes align; the *content* does not:
the GPUI capture is an empty two-track timeline, the React capture has 13
tracks, 330 clips, waveforms, captions and a live playhead. Pixel metrics are
triage only (`UI_PARITY_ATLAS/01_METHODOLOGY.md:118-130`).

## 1. Gap table

Severity: **P0** blocks real editing, **P1** blocks visual/behavioral parity,
**P2** polish. State labels follow the repo's eight states.

| ID | Behavior (React ground truth) | GPUI current state | Severity / state | Evidence |
|---|---|---|---|---|
| G01 | Load a persisted 30-min project: 333 clips → 330 loaded, 13 tracks, real media URLs | No localStorage project load; program monitor shows "Click to upload", timeline has 2 empty tracks V1/A1 | **P0 / Not implemented** | `runs/.../BEHAVIOR_REPORT.md` §3; `source-studies/A_TIMELINE_AND_DATA_MODEL.md`; `G_base_1600x900.png` |
| G02 | Timeline timebase: ms-based, 30 min = 1,800,000 ms, zoom `zoom/10` px/ms | Hardcoded `TOTAL_MS = 10_000` / ~200 s ruler; cannot fit 30 min | **P0 / Missing** | `source-studies/A_TIMELINE_AND_DATA_MODEL.md`; `G_expand_timeline.png` ruler ends ~00:01:30 |
| G03 | 330 clip DOM elements with labels, thumbnails, waveforms, 13 lanes | No clip rendering from project data; waveforms/tracks absent | **P0 / Missing** | `steps/02_timeline_dataset.json`; GPUI expanded screenshot |
| G04 | Double-click expansion: real `clickCount:2` on inner `.studio-panel`, 420 ms WAAPI rect flight on fixed `z9999` copy, scrim `z9998` 480 ms + `blur(6px)`, 180 ms content opacity/transform, 400 ms staggered `LI`, close button, Escape | Instant static overlay titled "expanded (double-click to restore)"; no flight, no scrim blur, no phase state, no stagger, no close button | **P1 / Approximation** | `steps/08_expand_timeline.json`; `source-studies/B_PANEL_EXPANSION_AND_MOTION.md`; `G_expand_timeline.png` |
| G05 | Expanded rect `(80,100,1440,700)` with placeholder retained | Overlay starts near `(73,112)` and runs off the client rect; ruler/topline offset differs | **P1 / Approximation** | `steps/08_*.json`; compare JSON |
| G06 | Context menu on real right-click with 20+ items (Delete, Duplicate, Cut, Copy, Paste, Ripple Delete, Ungroup, …) | Context menu opens only from verify state; no real right-click handler | **P1 / Missing handler** | `steps/19_context_menu.json`; `source-studies/D_EDITING_FEATURES.md` |
| G07 | Subtitle/Text edit via textarea `placeholder="Enter text"` mutates project text | GPUI has editable text/subtitle models but mutation path not E2E with this fixture | **P1 / Implemented, not E2E** | `steps/17_subtitle_edit.json`; `source-studies/D_EDITING_FEATURES.md` |
| G08 | Transition card click (Cross Dissolve) | GPUI transition catalog exists; search state never written; application can be silent no-op | **P1 / Partial** | `steps/18_transition_apply.json`; `source-studies/D_EDITING_FEATURES.md` |
| G09 | Real file import (mp4/wav/png) | In static export: fails (`Native blob ingest is unavailable outside the desktop app`). GPUI has native import path (`backend/mod.rs`) but cannot be compared against this project state | **P0 / Environment-limited** | `console.ndjson` lines 24–26; `source-studies/C_MEDIA_IMPORT_AND_TRANSPORT.md` |
| G10 | Transport play/pause; rAF source monitor, native driver | Static export has no WS `9876`; timecode frozen. GPUI uses a 100 ms wall-clock ticker, not rAF/native clock | **P0 / Missing parity** | `steps/05_play_pause.json`; `source-studies/C_MEDIA_IMPORT_AND_TRANSPORT.md` |
| G11 | Keyframes/curves, scopes, recording, workspaces, export chrome driven from real panels | GPUI keeps models; several strip tools are `cx.notify()` no-ops; Export Now only closes popover | **P2 / Placeholder** | `source-studies/D_EDITING_FEATURES.md` |
| G12 | 17 distinct `EditorCommand` variants enumerated (docs claim 18) | Missing in GPUI dispatch; exact 18th item unresolved bookkeeping | **P1 / Missing** | `source-studies/D_EDITING_FEATURES.md` (does not invent an 18th) |

## 2. What the data tells us about the *approach*

The difference is not one missing widget at a time. Three systemic causes:

1. **No authoritative project hydration in GPUI.** React's store owns the
   project; GPUI's shell owns hardcoded demo geometry. Until GPUI can load the
   same `acs_project_v1`/DTO state, every panel comparison is comparing
   different projects. This is G01 and it gates G02/G03/G07/G10.
2. **The event/phase model was ported as a state flag, not a sequence.** React
   expansion is a 5-phase state machine with a portal, placeholder, WAAPI
   flight, scrim timer, stagger and grace guard; GPUI draws one static overlay.
   The rect formula alone was ported correctly, which is why the pixel metric
   looks deceptively good.
3. **Static export cannot supply backend behavior.** Real import and playback
   need the desktop app / native WS. Any future React↔GPUI transport comparison
   must drive the desktop build, not `apps/editor-ui/out`.

## 3. Remediation order (proposed, not yet implemented)

1. **G01/G02/G03** — typed project hydration into GPUI and a timebase that
   represents 1,800,000 ms, with 13 tracks and clip rendering. No UI polish
   before this: without it, screenshots are not comparable.
2. **G10/G09** — transport and import parity, driven through the native
   connector, with dual-bag logs (schema already in
   `docs/10_UI_PORT_ATLAS/DEEP_ANALYSIS/05_VERIFICATION_SYSTEM/behavioral-log.schema.json`).
3. **G04/G05** — expansion phase machine: portal/floating copy, placeholder,
   scrim, rect flight, stagger, close, Escape/scrim/dblclick restore.
4. **G06** — real right-click handler and menu item identity.
5. **G07/G08/G12** — command gaps and E2E verification of text/subtitle/
   transition mutations.
6. **G11** — remaining placeholders.

## 4. Honest state summary

| State | Items |
|---|---|
| Implemented | CDP harness, fixture, logging, capture, comparator; four source studies |
| Unit-tested | None of the new work (documentation/harness only) |
| Contract-tested | None |
| Integration-tested | React session itself (19–21 steps executed with verbatim CDP output) |
| E2E-tested | No — React↔GPUI paired E2E is blocked by G01/G09 |
| Independently audited | No — source studies are first-pass source inspection |
| Deferred | Root cause of playhead reset; 998/1014 ms long tasks; 18th command bookkeeping |
| Not implemented | GPUI project hydration, 30-min timebase, expansion phases, right-click menu, native-import comparison |
