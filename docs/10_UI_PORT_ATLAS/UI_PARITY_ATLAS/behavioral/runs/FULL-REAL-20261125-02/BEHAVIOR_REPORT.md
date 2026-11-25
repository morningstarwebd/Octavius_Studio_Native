# Behavioral session report — FULL-REAL-20261125-02

**Run:** `FULL-REAL-20261125-02` · **Date:** 2026-11-25 · **Driver:** `tools/run-session-full.mjs`
**Ground truth:** deployed React build (`apps/editor-ui/out`) served at `127.0.0.1:3000`,
driven with raw CDP on `127.0.0.1:9222`. Viewport 1600×900, DPR 1.

## 1. What was actually done (why each step exists)

A 30-minute real-media project was injected into the editor's own `acs_project_v1`
schema and the editor was then driven like an editing session. The project used
real encoded files served alongside the app: `loop_a_60s.mp4` (320×240/30 fps),
`loop_b_60s.mp4` (1280×720/24 fps), `tone_60s.wav`, and `still_banner.png`.
They are real encodes of repo media, not placeholder URLs. Each step writes a
JSON file in `steps/` (result + DOM/animation/store snapshot) and a PNG in
`shots/`. The CDP event stream is in `events.ndjson` / `console.ndjson`.

| # | Action (real event) | Why | Observed result |
|---|---|---|---|
| 01 | baseline snapshot + screenshot | Establish loaded project truth | 330 clips, 13 tracks, 4089 DOM nodes, 218.5 MB heap, 0 long tasks |
| 02 | timeline dataset | Measure scale/render | **330 `.clip` elements**, 13 `[data-track-id]` lanes, 65 buttons, timeline panel `(404, 568.8, 871.2, 331.2)` |
| 03 | click visible clip | Selection path | Selection became `clipV_001` (plus linked audio `clipA_001`) |
| 04 | double-click clip | Try to open Source monitor | Source still reads "No clip selected", **no `<video>` element mounted** |
| 05 | click `button[title="Play/Pause (Space)"]`, sample timecodes | Transport | Timecode stayed `00:00:10:00` before/during/after; no video element. Static export has no native WS on `9876` |
| 06 | 10 × ArrowRight | Frame stepping | Timecode did not advance in this build's static-export state |
| 07 | set three file inputs to real mp4/wav/png | Real import | All three failed: `[media-debug] File import failed … Native blob ingest is unavailable outside the desktop app.` |
| 08 | real CDP `clickCount:2` on `.studio-panel`, sample 5 phases + shots | Expansion | Floating panel `(80,100,1440,700)`; scrim `z9998` opacity 0→1 + `blur(6px)`; WAAPI 420 ms rect flight; close button `(1487,109,24,24)`; Escape collapses |
| 09 | Escape | Collapse path | Overlay removed |
| 10–15 | click Effect Controls / Text / Subtitle / Keyframes / Curve / Transitions tabs | Panel tour | All found; selected-tab state changed; no exceptions |
| 16 | click first visible checkbox | Effect toggle | 0 checkboxes in Effect Controls after this tab sequence (probe `probe-interactions.mjs` found 6 when the Effects browser was open) — inconclusive, recorded as such |
| 17 | click textarea + `Input.insertText` | Subtitle edit | Value changed `Chapter 1: real caption layer` → `Ch Behavioral probe subtitleapter…` (insert at caret) — real mutation |
| 18 | click Cross Dissolve card | Transition apply | Card found at `(4,701.2,378,30.5)` and clicked; no animation observed |
| 19 | real CDP right-click on clip | Context menu | Menu opened; 20+ items captured by leaf text (no `role=menu`/`menuitem` in DOM) |
| 20 | click Split at Playhead | Split | Selection changed to `clipT_001`; clip count stayed 330 (no persistence observed in this window) |
| 21 | 40 × ArrowRight + 10 play toggles | Stress | 680 ms for 40 seeks (17 ms/seek); 2 long tasks (998 ms, 1014 ms) were already recorded by this point — timestamps place them near file-import and expansion, not the seek phase |

## 2. Expansion — engineering detail (the behavior you asked to capture)

The double-click handler is **not** on the outer `[data-panel-id="timeline"]`
resizable shell. It is on the inner `div.studio-panel` (source:
`apps/editor-ui/src/features/editor/layout/resizable-panel-wrapper.tsx:103`).
A synthetic `dblclick` on the shell does nothing; a real CDP mouse sequence with
`clickCount: 2` on the wrapper triggers it. This alone is a data point for the
GPUI port: the event target and the event sequence matter.

Observed animation objects (`document.getAnimations()` in `steps/08_*.json`):

| Property set | Duration | Easing | Target | Fill |
|---|---|---|---|---|
| `width, height, left, top` | 420 ms | `cubic-bezier(0.16, 1, 0.3, 1)` | fixed panel `z-index:9999` | `forwards` |
| `opacity` (scrim) | 480 ms (CSS transition) | `cubic-bezier(0.16,1,0.3,1)` | fixed scrim `z-index:9998`, `backdrop-filter: blur(6px)` | — |
| `opacity`, `transform` on `.panel-expand-group` | 180 ms | `cubic-bezier(0.16,1,0.3,1)` | expanded content group | `backwards` |
| `opacity`, `transform` on `LI` children | 400 ms | `ease` | staggered list children | — |

Final expanded rect `(80, 100, 1440, 700)` matches the documented formula
(`min(800…)`/timeline 1440 wide, 56 px side margin at 1600 viewport → 80 px,
top clamped to 60+40). Close button is `24×24` at `(1487,109)`. Original panel
stays in place as a placeholder; the flying copy is a separate fixed node.
`Escape` removes it. Screenshots: `06_expand_60ms.png` … `10_expand_650ms.png`.

**Sampling caveat:** CDP round-trips on a 330-clip page are slow (the sample
labelled `120ms` was collected at ~1.8 s wall time), so frame-by-frame timing
is derived from the animation objects' `getTiming()` values, not from the
wall-clock spacing of the samples. The rects and final state are directly
observed. Do not treat the sample labels as measured frame times.

## 3. Scale / stress findings

- 333 clips injected → **330 loaded**. `editor-storage.ts:80-82` deletes
  `adjustment` and `colormatte` clips on load; those two layers are therefore
  empty in the screenshot, which is a real React behavior, not a fixture bug.
- `ui.playheadTime` injected as 900000 ms came back as 10000 ms after load:
  the app's loader/transport resets it. Recorded; not root-caused here.
- DOM nodes: 4089 at baseline, ~2600–3000 after panel/tab interactions,
  final 3002. CDP `Nodes` metric delta 4482 (includes hidden/detached nodes).
- Heap is noisy because of GC: 218.5 MB baseline snapshot, 148.6 MB final
  snapshot, `JSHeapUsedSize` delta +125 MB over the whole session. Do not
  claim a leak from these numbers.
- 40 ArrowRight CDP key events took 680 ms (17 ms each) with 330 clips.
  Two long tasks of 998 ms and 1014 ms were observed; their `startTime` values
  (12427.5 ms / 15582.8 ms after navigation) place them near the real file-import
  and expansion phases, not the seek phase. Root cause not established. Treat as
  an observation requiring isolation, not a verdict.

## 4. Evidence index

- `fixture.json`, `summary.json`, `SESSION.log`, `fixture.json`
- `steps/01_*.json` … `steps/21_*.json`
- `shots/01_baseline.png` … `shots/14_final.png`
- `events.ndjson` (764 CDP events), `console.ndjson` (25 console events, 0 exceptions)
- `gpui/G_base_1600x900.png`, `gpui/G_expand_timeline_1600x900.png`
- `compare/R21_expand_timeline_*.png` + `_compare.json`

## 5. Honest state labels

Implemented: harness, fixture, CDP event/animation/DOM logging, screenshots.
Measured: load, DOM, heap, expansion geometry/timing, context menu, stress.
Independently audited: **no** — the four source studies are read-only source
inspection by parallel agents, not an independent audit of this run.
Deferred: root-cause of playhead reset, long tasks, effect-toggle probe.
Not implemented in static export: real native blob import and transport.
