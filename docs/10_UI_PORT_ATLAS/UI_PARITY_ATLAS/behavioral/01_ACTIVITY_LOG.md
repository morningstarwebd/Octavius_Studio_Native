# Activity log

Timestamps are local wall-clock; ISO timestamps in JSON artifacts are authoritative.

## 2026-11-25 — program start

- Loaded mandatory repo engineering rules (`octavius-studio-engineering` skill).
- Mapped the React editor (`apps/editor-ui`, Next.js static export at `apps/editor-ui/out`)
  and the GPUI port (`apps/native-gpui`, gpui 0.2.2).
- Confirmed live services: python static server PID 8268 on `127.0.0.1:3000`
  serving `apps/editor-ui/out`; headless Chromium PID 25952 with raw CDP on
  `127.0.0.1:9222`, viewport 1600x900.
- Confirmed working tree contains extensive uncommitted user work on both ports;
  scope is new files only.
- Recorded the out-of-scope audio-engine `docs/AGENTS.md` decision in `DECISIONS.md`.
- Launched four parallel source-study threads: timeline/data model, panel expansion
  and motion, media import and transport, remaining editing features.
- Created this evidence tree and charter.
- Next: build the CDP session driver and execute run `R30M-20261125-01`.

## 2026-11-25 — harness shakeout

- Built `tools/{cdp-client,fixture-30min,actions,run-session}.mjs`. First run died
  because `pending` stored `{resolve,reject}` but `onmessage` called it as a
  function; fixed in `cdp-client.mjs` and recorded.
- `R30M-20261125-01`: 19 steps, synthetic fixture, 16.6 s. Harness worked but
  the project did not load the injected fixture (270 clips, 404 on placeholder video).
- User clarified: use real videos, real layers, real editing. Generated real
  media into `apps/editor-ui/out/__behavioral/media/` and built
  `fixture-30min-real.mjs` (13 tracks, 333 clips, real durations and URLs).
- `R30M-REAL-20261125-01`: file inputs failed with native-blob-ingest error;
  stale tabs were overwriting the fixture. Added stale-tab cleanup.
- Probes `probe-{fixture,timing,dom,interactions,expand}.mjs` established: loader
  accepts 330/333 clips (drops adjustment/colormatte), playhead resets to 10000,
  clip elements use `.clip` (no `data-clip-id`), and expansion needs a real
  `clickCount:2` on the inner `.studio-panel`.

## 2026-11-25 — authoritative sessions and comparison

- `R30M-REAL-20261125-02`: 19 steps, real media loaded (330 clips, 13 tracks).
- `FULL-REAL-20261125-01`: first full driver; expansion still used synthetic events.
- `FULL-REAL-20261125-02`: **authoritative**. 21 steps in 28.3 s, 764 CDP events,
  25 console events, 0 page exceptions. Real CDP dblclick captured the 420 ms
  flight, scrim, close button and expanded rect `(80,100,1440,700)`. Real
  right-click captured the 20+ item context menu. Subtitle edit, transition
  card, split, panel tour and 40-seek stress all logged. See
  `runs/FULL-REAL-20261125-02/BEHAVIOR_REPORT.md`.
- All four source-study threads finished into `source-studies/{A,B,C,D}_*.md`.
- Captured fresh GPUI `base` and `expand-timeline` states from the current exe
  (mtime newer than `shell.rs`) into `runs/FULL-REAL-20261125-02/gpui/`.
- Ran manual-landmark comparison: MAE 29.865, indicative parity 88.29 %, mean
  RGB delta (-22.68,-20.35,-30.10). Recorded in `gaps/GAP_REGISTER.md` with the
  explicit caveat that content differs radically despite aligned shapes.
- No commits. All new files live in `behavioral/` plus the served media copies.
