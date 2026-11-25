# Autonomous decisions

Format: date | question | decision | reasoning. Recorded as decisions are taken;
no work pauses on a question that can be resolved from repo evidence.

- 2026-11-25 | Does `docs/AGENTS.md` (audio-engine mission) govern this task? |
  No. Scope is the user's explicit React→GPUI behavioral parity request. |
  It is a different subsystem and a different goal; `UI_PARITY_ATLAS/DECISIONS_R13.md`
  already establishes that an explicit in-conversation request is authoritative over
  pasted plans. Recorded and proceeded; no audio-engine changes, no commits from that plan.
- 2026-11-25 | Browser driver? | Raw CDP via new scripts under `behavioral/tools/`. |
  User said use whatever is needed; repo forbids Playwright and says raw CDP only
  (`apps/desktop/src-tauri/Cargo.toml:122-124`). Raw CDP also gives precise event,
  animation and timing capture required by the log. Ports 3000 and 9222 are already live.
- 2026-11-25 | Evidence location? | New `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/` tree. |
  User chose it; keeps new evidence separate from older atlas artifacts and avoids
  touching modified/untracked user files.
- 2026-11-25 | How to drive a real session? | Inject a 30-minute project into
  `acs_project_v1`, reload, then dispatch real DOM pointer/mouse/key events. |
  Static export has no native backend; the store is the authoritative client state.
  This exercises the real React render/interaction path, not a mock.
- 2026-11-25 | Parallel work? | Four source-study subagents write separate files;
  the lead session exclusively drives the CDP browser. |
  Multiple agents driving one browser would corrupt the event log; source study is
  independent of browser I/O, so parallelizing it is safe.
- 2026-11-25 | Real media instead of placeholder URLs? | Encoded real media from
  repo files into `apps/editor-ui/out/__behavioral/media/`, served by the same
  static server. | The user explicitly asked for real videos, audio, stills and
  layers. `loop_a_60s.mp4`/`loop_b_60s.mp4` are real H.264 encodes of two repo
  videos; `tone_60s.wav` is a real WAV encode; `still_banner.png` is a real image.
- 2026-11-25 | Stale tabs overwrote the injected fixture? | Close all CDP targets
  whose URL starts with the site before a run, wait 500 ms, then open a fresh tab. |
  Probes showed old editor tabs autosave their in-memory 270-clip project every
  800 ms, replacing the 333-clip injection. Closing them made 330 clips load
  (loader intentionally drops adjustment/colormatte clips).
- 2026-11-25 | Real dblclick vs synthetic event? | Use CDP Input mouse sequence
  with `clickCount:2` on `.studio-panel`. | Synthetic `dblclick` on the outer
  resizable shell produced no animation; the real handler is on the inner
  wrapper (`resizable-panel-wrapper.tsx:103`).
- 2026-11-25 | Static-export file import/playback failures? | Record as ground
  truth, do not simulate success. | Console shows `Native blob ingest is
  unavailable outside the desktop app` and no backend WS on 9876. These are
  environment limits, not React editor bugs; transport parity needs the desktop build.
- 2026-11-25 | Image metric? | Manual-landmark comparator writing only into the
  new behavioral tree. | Existing `compare_manual.py` writes into old atlas dirs
  (user work). Its methodology is sound, so a local variant was created; the
  88.29% figure is explicitly labelled indicative, not geometry proof.
