# TXT-035 — Native environment provisioning + Tauri GUI qualification

Baseline `3407fb16bb50` (TXT-034 close, ledger 290); slice identity
`78319f534a73`. Isolated binary:
`D:\octavius-tauri-target-035\debug\octavius-tauri-shell.exe`
(141,670,400 B, SHA-256 `F5C48A69426F32AD17A094B279D687924CEDEC2BF15AC7CF6BB23103770A3BBB`).

## Environment (PASS)

- MSVC: VS2026 BuildTools 18.8 + MSVC 14.51.36231 (`cl.exe`, `vcvars64.bat`)
  verified under `C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools`
  via vswhere (prior audits checked the wrong root).
- libclang: PyPI wheel `libclang 18.1.1` user-scope installed to Temp;
  `libclang.dll` 83,988,992 B, SHA-256 `B13EC96D9A036D6C6C36DD09E00415EAD7ACC7FCFD40E721BF33EA86B3490F9D`,
  loads OK. Used via `LIBCLANG_PATH` env for the build process only.
  Whisper feature/config untouched; no source changes
  (`evidence/TXT-035-env-provisioning.json`).
- Runtime launch also requires the GStreamer SDK `bin` on PATH
  (static imports `gst*-1.0-0.dll` etc., `dumpbin /dependents` verified;
  missing → `0xC0000135` STATUS_DLL_NOT_FOUND at load). Same env as
  Desktop `run-tauri-gstreamer.bat` (GST_PLUGIN_PATH/SCANNER, decoder=gstreamer).

## Build (PASS)

- Attempt 1 (shared target `D:\octavius-tauri-target`): all crates
  compiled (whisper-rs-sys/bindgen passed with provisioned libclang),
  link failed only removing the running concurrent-session exe
  (os error 5). That app was not terminated for the build.
- Attempt 2 (isolated `CARGO_TARGET_DIR=D:\octavius-tauri-target-035`):
  `cargo build` exit **0**, dev profile, 41m31s. Logs preserved in
  `evidence/TXT-035-build3-{stdout,stderr}.log`;
  `evidence/TXT-035-build-record.json`. Frontend not rebuilt:
  `out/` verified current (BUILD_ID `6gawhnCjFjQtu2SaTzQio`,
  `__effectsMigratedV1` chunk present).

## Native GUI (PASS for dock drives; persistence PASS)

Driven inside the real Tauri WebView2 window of the isolated exe via
CDP (browser-input evidence, not OS-pointer). Dock drives ran on the
`http://[::1]:3000` origin (see Deviations): fresh project, single
clip. Results identical in method/values to TXT-034 browser proof:

- Create clip via Text Tool + timeline click; seed stuck attempt 2
  (attempt 1 = known autosave race, preserved).
- Selection verified: dock `B1` 27px `rgb(255,0,0)`, Size input `80`,
  Fill `#FF0000`.
- Size Plus button 80→**81**, Minus→**80** (storage polled);
  NumericField typed **96** (dock 32px);
  Fill popover hex `00FF00`+Enter+OK → storage **`#00ff00`**, dock
  `rgb(0,255,0)`.
- **Restart read-back PASS:** exe stopped and relaunched (new PID);
  storage `B1`/96/`#00ff00`/marker true; reselected dock verified
  (32px `rgb(0,255,0)`, Size `96`, Fill `#00ff00`).
  (`evidence/TXT-035-gui-probe.json`, `TXT-035-gui-restart.json`.)

## Visual — dock PASS / monitor PARTIAL

Dock screenshots `TXT-035-00…04,06-restart-launch,07-after-restart`
(1925×1055) inspected; values above corroborated by computed styles.

Monitor (correct `localhost:3000` origin, default profile):
- Native preview gate confirmed (always-on loop): state progressed
  `off` ([::1] origin, IPC origin-bound) → `Buffering preview…` →
  **live frames**: screenshot `TXT-035-10-monitor-play.png` shows a
  decoded video frame (ocean/HDR source) mid-playback at
  00:00:12:09; pixel analysis: crop 638×359 = **229042/229042
  non-black px** (`TXT-035-monitor-pixels.json`).
- Native **text rendering in monitor proven** with the created text
  clip's default content: `TXT-035-11-monitor-text.png` shows
  `New Text` white italic over video at 00:00:02:28 (35139 non-black
  px, 513 white-glyph px).
- **B1-fixture monitor frame NOT captured:** seeded B1/96/`#00ff00`
  stuck in storage after reload (attempt 2), yet monitor showed the
  stale `New Text` frame (`TXT-035-12…`, 0 green px) — shell project
  snapshot lagging external localStorage seed, compounded by
  multi-clip selection ambiguity in the user's project (a click
  selected a different pre-existing text clip, Size 163). Recorded
  as monitor-fixture PARTIAL, not a renderer failure: the same
  pipeline demonstrably renders decoded video + native text.
  No parity claim is made from screenshots alone; TXT-030 library
  and TXT-031 export results remain separate evidence.

## Unit / contract (carried, explicitly)

- QC gate re-run at close (previous implemented slices' TS suites +
  structural checks) — carried evidence, identified as such.
- Shell-internal `cargo test` **not run** (out of TXT-035 scope per
  authorisation; no unrelated test expansion).
- Source: zero repo source/config/golden changes in slice; identity
  diff vs TXT-034 baseline = `contracts.json` only. Golden/
  certification hashes unchanged since TXT-034 (not re-regenerated).

## Deviations / environment incidents (evidence, not hidden)

1. Shared-target exe locked by concurrent session → isolated target.
2. Second-instance launches hung/exited: missing GStreamer DLLs on
   PATH (`0xC0000135`), then shared WebView2 profile lock held by the
   running instance. Resolved by stopping the old instance **with
   user authorisation** ("test whatever you want") and launching the
   isolated exe with full GStreamer env + CDP arg.
3. A zombie `127.0.0.1:3000` listener in a foreign PID namespace
   (accepts TCP, never responds, unkillable from this session)
   poisoned `localhost` navigation; dock drives therefore ran on
   `http://[::1]:3000` (identical `out/` build, different origin —
   storage is per-origin). Monitor legs ran on the correct
   `localhost:3000` origin after longer navigation fallback.
4. One test text clip was added to the running project's timeline
   during monitor attempts (seeded `B1`); it remains in that
   project. No pre-existing clips were modified (seed targeted only
   the newly created clip id).

## Addendum — concurrent-session changes during slice (21:09–21:12)

After the TXT-035 freeze (identity `78319f534a73`), the concurrent
session edited `editor.tsx`, `layout/editor-areas.tsx`,
`layout/sidebar-panels.tsx`, and `tests/source-panel-removed-contract.test.ts`
(mtimes 21:09:55–21:11:09) and rebuilt the frontend at 21:12:42
(BUILD_ID `6gawhnCjFjQtu2SaTzQio` → `nWT_lcJBA7sdkj8EZ5D5-`). The
isolated exe (freeze-time Rust, built exit 0) loads its frontend from
the dev URL in debug profile, so dock/monitor GUI evidence above was
produced with **freeze-time Rust shell + post-edit frontend build**.
Dock control paths exercised (`text-section`, `colors-section`,
`subtitle-edit-panel`, `caption-preview`, `part_01` styles) are **not**
among the changed files (identity diff vs TXT-034 baseline at close:
those 4 files + `contracts.json` only; no `rust/**` changes), so the
drive/persistence verdicts stand for those components; layout-level
visual differences attributable to the concurrent edits are not
qualified here. Current identity after close-out: `5ea140288adc`.
The earlier "identity diff = contracts only" statements describe the
freeze moment and are superseded by this addendum.

## Dimension verdicts

| Dimension | Verdict |
|---|---|
| Environment | PASS (MSVC + libclang + bindgen evidenced) |
| Build | PASS (isolated exe exit 0, hash recorded) |
| Native GUI (dock) | PASS (drives + computed/storage values) |
| Persistence | PASS (full restart read-back) |
| Visual dock | PASS |
| Visual monitor | PARTIAL (pipeline + video + default text proven; B1 fixture frame not captured) |
| Unit | RECORDED-carried (gate suites; shell cargo tests not run by scope) |
| Contract | PASS (QC gate at close) |
| Native/export fidelity | NOT RE-TESTED here (TXT-030/031 stand as their own evidence) |
