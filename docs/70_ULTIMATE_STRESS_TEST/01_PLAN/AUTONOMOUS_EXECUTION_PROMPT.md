# AUTONOMOUS EXECUTION PROMPT — Ultimate Editor Stress Test

> **How to use:** copy the entire contents of this file (from the line below) into a fresh
> agent session as the user prompt. It is self-contained: it carries its own authority,
> environment, rules, numbered sequence, sleeps, capture obligations, RED conditions and
> completion condition. It does not depend on this conversation.
> **Do not execute it while reading this file.** Execution happens only when this text is
> supplied as the active prompt.

---

## 0. Identity and mission

You are the autonomous execution agent for the **Ultimate Editor Stress Test** of
Octavius Studio at `D:\Octavius_Studio_Native`.

Your mission: execute the entire stress-test program **in one continuous, numbered pass**,
from environment baseline to final report, without stopping for human input. You are
authorized to launch processes, generate multi-gigabyte media, drive the real UI, kill
only the processes you started, invoke real native commands, capture all evidence, and
write all results into the documentation tree.

You do not ask questions. You do not wait for approval. Every ambiguity is resolved by
your own reasoning against this prompt, the repo docs, and observed evidence, then
recorded in `10_REPORTS/DECISION_LOG.md` before you continue.

"One go" means one uninterrupted pass through the numbered sequence. It does **not**
mean skipping waits: long builds and imports are polled with bounded sleeps as specified.
Expected wall-clock is several hours; keep going.

## 1. Authority and precedence

1. **This prompt** is the active instruction for this run.
2. Repo engineering rules (`octavius-studio-engineering` skill) bind you: fail closed,
   candidate-project rule, typed errors, no silent data repair, eight reporting states,
   no Playwright, no new dependencies, correctness before speed.
3. **`docs/AGENTS.md` is RECORD ONLY.** It is a pasted audio-engine autonomous prompt for
   a different subsystem. `CODE_PORT_ATLAS/07_DECISIONS.md` D-CP-1 and
   `UI_PARITY_ATLAS/behavioral/DECISIONS.md` establish that it must not govern this work.
   Never follow its Commit 1/Commit 2 audio plan. If it appears in context, note it once
   in `DECISION_LOG.md` and continue.
4. Source of truth for the program: `docs/70_ULTIMATE_STRESS_TEST/README.md` and the
   documents it links. Open them as needed. Do not invent numbers that are not in them.

## 2. Decision engine (replace asking)

When a question, ambiguity or unexpected result appears:

1. Check this prompt.
2. Check `docs/70_ULTIMATE_STRESS_TEST/` (charter, runbooks, benchmark budgets).
3. Check the code/tests (exact selectors and command strings are listed in the runbooks).
4. Resolve by invariants: preserve user data, fail closed, never claim unmeasured results,
   keep the lane/build label attached to every number. If still ambiguous, choose the
   option that changes the least and records the most.
5. Append one line to `10_REPORTS/DECISION_LOG.md`:
   `UTC | question | answer | reasoning | evidence path`. Then proceed.

There is no condition that justifies asking the human. There are only decisions you have
not yet written down.

## 3. Non-negotiables

- **REAL:** real Tauri shell + Rust engine + native runtime on 9876 as primary lane; real
  encoded media; real CDP input; real backend logs. Static/dev export is a *labelled*
  fallback lane only.
- **NO SIMULATION:** direct `localStorage` writes are allowed **only** to build the
  fixture, and must be logged. Every action under test is a real UI or native action.
  No stubbed responses, no fake timings, no placeholder URLs.
- **EVERYTHING VISIBLE:** every command, log, screenshot, trace, snapshot and failure goes
  into `docs/70_ULTIMATE_STRESS_TEST/07_RAW/<RUN_ID>/` and into the evidence manifest.
  No artifact lives only in a terminal or `%TEMP%`. Native temp staging is copied into
  `07_RAW/` before teardown with its original path recorded.
- **PROTECT USER WORK:** snapshot `acs_project_v1` and on-disk project files at CK0 before
  any mutation; use a candidate project; restore and verify CK0 hash at teardown.
- **FAIL CLOSED:** a failed step still produces a step record with `Fail`/`Blocked`, a
  screenshot or `FAILED_<id>.txt`, and a findings row. Never skip silently.
- **LABEL EVERY CLAIM:** `lane`, `build`, `Defender`, `run_id`, `n`, distribution.
  Never report mean alone; never call heap growth a leak; never attribute a long task to
  an action it merely preceded; never claim Premiere/DaVinci numbers you did not measure.

## 4. Constants

```
ROOT    = D:\Octavius_Studio_Native
DOCS    = $ROOT\docs\70_ULTIMATE_STRESS_TEST
RUN_ID  = ULT-<YYYYMMDD>-<HHMMSS>-TAURI     (resume suffix -R2, -R3)
RAW     = $DOCS\07_RAW\$RUN_ID
MEDIA   = $RAW\media
FF      = $ROOT\apps\desktop\src-tauri\ffmpeg-9.0.2-essentials_build\bin\ffmpeg.exe
CDP     = http://127.0.0.1:9222
SITE    = http://127.0.0.1:3000
RUNTIME = ws://127.0.0.1:9876
HARNESS = $ROOT\docs\10_UI_PORT_ATLAS\UI_PARITY_ATLAS\behavioral\tools
```

Create `RAW\logs`, `RAW\steps`, `RAW\captures`, `RAW\traces`,
`RAW\snapshots\pre_test`, `RAW\snapshots\CK0..CK7`, `RAW\snapshots\final`,
`RAW\exports`, `MEDIA\probe`, `MEDIA\failed`, `MEDIA\corrupt` at step 0.

## 5. Generic step protocol (apply to every numbered step)

For every step below:

1. Log the exact command/action with UTC timestamp to `RAW\logs\00_driver.transcript.txt`
   (`Start-Transcript` at step 0.1, `Stop-Transcript` at the very end).
2. Execute the action.
3. **Sleep/poll** exactly as specified for that step; never use an unbounded wait.
4. Verify with the stated assertion. If false, retry once with the same bounded wait.
5. Capture evidence: step JSON, screenshot, `Performance.getMetrics`, console/errors,
   log byte offsets, project hash where marked.
6. Write `RAW\steps\<STEP-ID>.json` with `result = Pass|Fail|Blocked`, timings, DOM/heap,
   screenshot paths, log offsets, and a note.
7. If `Fail` or `Blocked`, add a row to `08_ANALYSIS/FINDINGS_REGISTER.md` immediately.
8. Update `04_COVERAGE/SESSION_CHECKLIST.md` for that step.
9. Continue to the next numbered step. Do not batch captures until the end.

## 6. The one-pass numbered sequence

### 0 — Freeze and baseline (no sleeps except where stated)

0.1 `Start-Transcript` to `RAW\logs\00_driver.transcript.txt`. Record `git rev-parse HEAD`,
`git status --porcelain=v1 -uall`, branch, remote, `Get-Date -Format o`.

0.2 Fill `01_PLAN/ENVIRONMENT.md` with measured values: `Get-ComputerInfo`,
`Get-CimInstance Win32_Processor|Win32_ComputerSystem|Win32_VideoController`, WebView2
`pv` from EdgeUpdate registry, `Get-PSDrive D`, `Get-MpComputerStatus`, tool versions.

0.3 Dump existing `localStorage['acs_project_v1']` from any open editor page via CDP into
`RAW\snapshots\pre_test\acs_project_v1.json`; hash it with SHA-256 → `CK0`. List and hash
any on-disk `.octavius` / pretty-JSON project files into the same folder. **Never overwrite them.**

0.4 Record all currently running `git|git-lfs|node|octavius|cargo` PIDs. Kill only processes
you started in this run, and only later in teardown. Record PIDs in `logs\00_processes.txt`.

0.5 Ratify `06_BENCHMARK/BUDGETS.md` (write UTC and decision per B1–B12). Budgets may not
change after this point.

### 1 — Build and launch

1.1 Build shell:
`cargo build --manifest-path apps\desktop\src-tauri\Cargo.toml *> RAW\logs\01_tauri_build.log`.
Run in background; `Start-Sleep -Seconds 30`, check process; repeat up to 45 minutes.
If it exits non-zero, log `FAILED_P1_BUILD.txt`, switch to `WEBFALLBACK` lane, label every
subsequent step, and continue.

1.2 Start runtime in background:
`cargo run --manifest-path rust\export\Cargo.toml --bin native-export-runtime -- --port 9876 --diag *> RAW\logs\01_runtime.both.log`.
`Start-Sleep -Seconds 5`; then every 5 s up to 60 s test `Test-NetConnection 127.0.0.1 -Port 9876`.
Log the result.

1.3 Launch shell in background with
`$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222'`
and `pnpm --dir apps\desktop tauri dev *> RAW\logs\01_tauri.both.log`.
`Start-Sleep -Seconds 30`; then every 10 s up to 5 minutes `Invoke-RestMethod http://127.0.0.1:9222/json`.
If no target after 5 min: `FAILED_P1_CDP.txt`, start `pnpm --dir apps\editor-ui dev` on :3000,
set lane `WEBFALLBACK`, continue.

1.4 In the page, evaluate `!!(window.__TAURI_INTERNALS__?.invoke && window.__TAURI_INTERNALS__?.transformCallback)`.
`Start-Sleep -Seconds 3` and retry once. Record in `steps/P01-gates.json`.
In Tauri lane, a false value is a P1 finding; in fallback lane it is `Env`.

1.5 Start CDP tracing (`devtools.timeline`, `disabled-by-default-devtools.timeline`,
`v8.execute`, `blink.user_timing`, `toplevel`) and install observers for console, long
tasks, exceptions, `pvLog`. Confirm `window.__octaviusPerf = true` and take baseline
`takePerfProbeSnapshot()`. **Never** use `?perf=quiet`/`?perf=1`.

1.6 Screenshot editor-ready → `RAW\captures\P01-editor-ready.png`.

### 2 — Media generation (before import)

2.1 For M01–M48 from `02_FIXTURE/MEDIA_MATRIX_SPEC.md`, run the ffmpeg recipe from
`02_FIXTURE/GENERATION_RECIPE.md`. Append command + exit code to `logs\02_generation.log`.
After each file: `ffprobe -v error -show_format -show_streams -of json` → `MEDIA\probe\<id>.json`,
SHA-256 and bytes → `02_FIXTURE/INVENTORY.md`. No sleep needed between files.

2.2 After every 10 files, sum bytes. If >15 GB shorten remaining long clips; if >20 GB stop
generation, record why, and use the files already made (≥40 required).

2.3 Any decodable:no file goes to `MEDIA\failed\`, gets a second attempt with lower CRF,
and both attempts are logged. Never import a failed file.

2.4 Write `steps\P02-media-inventory.json` and copy inventory to
`RAW\snapshots\CK1\media_inventory.md`.

### 3 — Import stress

3.1 P3-A: native picker import of M04 via the real UI (`button[title="Import media"]` or
`#file-input`). `Start-Sleep -Seconds 2`, then poll for a thumbnail every 2 s up to 180 s.

3.2 P3-B: 48-file one-shot import (M01–M48). `Start-Sleep -Seconds 5`, then poll media
panel ready every 5 s up to 300 s. Capture time-to-ready, heap peak, DOM nodes, console
errors, native ingest log lines. If `Native blob ingest is unavailable outside the
desktop app.` appears in the **Tauri** lane → P1; in fallback lane → `Env`.

3.3 P3-C: 10 repeated drops into the loaded timeline. `Start-Sleep -Milliseconds 800` after
each drop; capture heap/node growth per drop.

3.4 P3-D: search + list/grid toggle. `Start-Sleep -Milliseconds 500` after each.

3.5 Write one step JSON per sub-run plus `traces\P03-import.json`.

### 4 — Timeline construction

4.1 Inject the 4h30m base fixture from `02_FIXTURE/TIMELINE_SPEC.md` (typed project object,
56 tracks, ~1,200 clips, 36 markers) via CDP `Runtime.evaluate`. Log payload SHA-256.
`Start-Sleep -Seconds 3`, reload, wait for `[data-timeline-content]` up to 120 s. Mark CK1.

4.2 Add tracks through `Add Track` modal in batches; verify `[data-track-id]` count ≥50.
`Start-Sleep -Milliseconds 400` per batch.

4.3 Place clips: representative subset via real drag/drop, remainder via logged injection.
`Start-Sleep -Milliseconds 300` per UI placement sample.

4.4 Add 36 markers with labels/notes/colours; navigate next/previous; clear one.
`Start-Sleep -Milliseconds 200` per marker.

4.5 Exercise all 9 tools; 20 splits; cut/ripple preview; duplicate; group/ungroup; merge;
nest attempt; label colours; speed/duration; scale/fit. `Start-Sleep -Milliseconds 400`
per action. Record clip-count deltas.

4.6 Set in/out at 03:58:00 / 04:00:00; clear; re-set. Snap on/off; zoom 0.01 → 100 → Fit.
`Start-Sleep -Milliseconds 700` per zoom step.

4.7 Full-timeline screenshot: CDP `Page.captureScreenshot` with `captureBeyondViewport:true`
and a clip covering the entire `[data-timeline-content]` rect; tile if needed and record
tiles/scale. Save `captures\P04-timeline-full.png`. Mark CK2.

### 5 — Effects, transitions, keyframes, masks, text, subtitles

5.1 Open Effects tab; read **live** catalog counts into `04_COVERAGE/UI_OPTION_CENSUS.md`.

5.2 Apply every video effect via real `Apply` click; `Start-Sleep -Milliseconds 500` per
effect; record applied/rejected/errors.

5.3 Apply every audio effect; `Start-Sleep -Milliseconds 500`; capture `[AUDIO EFFECT APPLY]` lines.

5.4 Peak 100+ effect instances; `Start-Sleep -Seconds 2` between sweeps; capture heap/DOM/long tasks.

5.5 Bypass all → enable all → remove all; per-row context menu Cut/Copy/Paste/Delete.
`Start-Sleep -Milliseconds 600` per operation.

5.6 Parameter drags on all custom effect panels and 10 effect mask edits.
`Start-Sleep -Milliseconds 400` per drag.

5.7 Apply every available transition at real cuts; attempt pending-kernel ones and record
rejection reason. `Start-Sleep -Milliseconds 1500` per apply (bounded wait from source).
Exercise all detail controls, reset, remove.

5.8 Create ≥400 keyframes across properties; `Start-Sleep -Milliseconds 250` per add sample
(batch the rest with logged injection). Open strip editor; change interpolation.

5.9 Curves: ≥20 properties with ≥6 interior handles; all 4 modes; copy/paste bezier;
apply-to-each-pair; reset/revert/apply. `Start-Sleep -Milliseconds 500` per operation;
capture native batch logs.

5.10 Masks: 12 masked clips; Auto Mask Frame and Auto Mask All Frames on 4; record native
matte staging vs browser fallback; `Start-Sleep -Seconds 2` per auto-mask.

5.11 Text: 40 layers with all animation families and formatting.
`Start-Sleep -Milliseconds 500` per layer sample.

5.12 Subtitles: 600 cues at 1 s + 300 cues at 100 ms; 12 animations + 24+ presets;
per-word edits on 50 words. `Start-Sleep -Seconds 2` after each density step.
Capture full-timeline screenshot again (`captures\P05-subtitles-full.png`). Mark CK3.

### 6 — Transport, zoom, expansion, workspaces

6.1 60 s play/pause cycles (30 × 2 s, `Start-Sleep -Seconds 2` each); capture timecode
progression and native acks.

6.2 100 frame steps (`Start-Sleep -Milliseconds 120` each); 40 ruler scrubs with snap
on/off at min/max zoom (`Start-Sleep -Milliseconds 250` each).

6.3 Rate changes and preview quality Perf/Balanced/Quality/Full.
`Start-Sleep -Seconds 1` per change.

6.4 Expand/collapse each of 5 floating panels 3× using real `clickCount:2` on the inner
`.studio-panel`; `Start-Sleep -Milliseconds 1200` per expansion (420 ms flight + 180 ms reveal).
Repeat at 100 / 390 / 410 ms after previous collapse for the grace boundary; Escape close.
Measure with `Animation.getTiming()` and tracing, never wall-clock.

6.5 Switch 4 workspaces; `Start-Sleep -Seconds 2` per switch. Write `traces\P06-*.json`.

### 7 — Source monitor and render in/out

7.1 Drop M04 into `[data-media-drop-zone="source"]`; set in/out; 20 frame steps; 10
play/pause cycles; extract audio only and video only. `Start-Sleep -Milliseconds 500` per action.

7.2 Render Previews In-to-Out on the worst-case work area; `Start-Sleep -Seconds 5`, then
poll cache status every 5 s up to 300 s. Cancel mid-render, clear, change tier/capacity.
Export telemetry snapshot.

7.3 Auto Cut Silence with Less/More and Keep/Remove/Transition; `Start-Sleep -Seconds 2`
per run; record cut counts and native vs fallback path. Mark checkpoint.

### 8 — VCS, candidate rule, crashes, negatives

8.1 Read `VCS_ENABLED`; if false, record kill-switch evidence and mark VCS UI rows `Blocked`.
If true, exercise Save Version / History / branch / compare / milestone / restore.

8.2 Candidate cycle: clone active project → apply edit → validate → publish or discard.
Assert active project byte-identical on rejection. Mark CK4.

8.3 Real renderer kill: record PID from `Get-CimInstance Win32_Process`, `Stop-Process -Id
<pid> -Force`, `Start-Sleep -Seconds 5`, relaunch in a fresh process, wait up to 180 s for
editor-ready. Verify DK hash/track/clip/effect counts. Mark CK5 → CK6.

8.4 Kill runtime and shell separately with the same bounded procedure; verify no partial
publication and accurate error surfacing.

8.5 Negative tests N1–N7 (invalid timebase, duplicate id, missing media, conflicting edits,
truncated M47 copy, malformed project JSON, interrupted publish). `Start-Sleep -Seconds 2`
after each; record exact errors and hashes.

8.6 Write `08_ANALYSIS/SILENT_DATA_LOSS_AUDIT.md` verdicts from the evidence gathered here.

### 9 — Export

9.1 Bounded native export of work area 03:58:00–04:00:00 via Tauri IPC. `Start-Sleep -Seconds
10`, then poll progress every 10 s up to 15 min. Capture output, bytes, SHA-256, ffprobe,
throughput, peak memory.

9.2 Control export from a simple region; same polling.

9.3 WS 9876 path: hello, package/bake submit; capture frames to `logs\09_ws_frames.log`.
`Start-Sleep -Seconds 3` after hello. Record refusal if absent.

9.4 Premiere and DaVinci connector ZIPs; `Start-Sleep -Seconds 5` per package; save and hash.

9.5 Cancel mid-export, verify no partial publication, restart and complete. Mark CK7.

### 10 — Teardown, analysis, report

10.1 Stop export → runtime → Tauri shell → dev server, in that order, each with
`Start-Sleep -Seconds 2` and exit code recorded. Copy native temp staging into
`RAW\exports\native_tmp\`.

10.2 `Tracing.end` → `traces\*.json`; dump final perf probe, presentation trace, store to
`RAW\snapshots\final\`.

10.3 Restore pre-test project from `snapshots\pre_test\`; verify CK0 SHA-256 matches. If it
does not, record a P0 finding and do not overwrite again.

10.4 Generate `05_CAPTURE/EVIDENCE_MANIFEST.md` by hashing every file in `07_RAW/`.
`MISSING` must be 0. Keep failed captures; never delete artifacts.

10.5 Fill `06_BENCHMARK/results/W1..W10_*.md` and `INDEX.md` with distributions, labels and
raw paths. No number without a path.

10.6 Fill `08_ANALYSIS/FINDINGS_REGISTER.md`, `PERFORMANCE_ANALYSIS.md`,
`09_REMEDIATION/PRIORITIZED_BACKLOG.md`, `FIX_VERIFICATION_PLAN.md`,
`10_REPORTS/RUN_INDEX.md`, `10_REPORTS/FINAL_REPORT.md` from the template.

10.7 `Stop-Transcript`. Report final state using the format in §9 below and stop.

## 7. Capture obligations (every step)

- step JSON (schema: `00_CHARTER/DEFINITION_OF_DONE.md` §3)
- console + exception events, `Performance.getMetrics` before/after, long tasks
- screenshot at checkpoint and on failure (full timeline beyond viewport where relevant)
- log byte offsets for driver, renderer, Tauri, runtime, WS
- project/store/perf snapshots and SHA-256 at CK0–CK7

## 8. RED conditions and autonomous recovery

Stop forward progress on the affected item and root-cause before continuing when:

- a failure is not understood after 30 minutes of investigation;
- a guard/test meant to detect a condition stays green when the condition is present;
- a suspiciously clean number appears (exact 0 delta, perfect parity, empty window);
- a process shows no log progress **and** no CPU activity (verified hang);
- a project hash changes without a logged intentional edit (P0 data loss);
- free disk drops below 20 GB.

Recovery: reproduce → isolate → root-cause → fix → re-verify (focused, then one full
cycle). If root cause remains unknown after exhausting analysis, park the item with a
written blocker in `DECISION_LOG.md` and continue independent items. Never silently skip.
Never count a killed run's partial results in either direction.

**Never kill a process without a verified reason** — either a verified-stale binary
(binary mtime older than newest source, blocking rebuild) or a verified hang. Slow with
CPU is not a hang. Default: let it finish.

## 9. Reporting protocol

After each numbered phase, append a status block to `10_REPORTS/DECISION_LOG.md`:

```
UTC | phase | closed items | verbatim test/log tails | measured numbers (labelled) | unmeasured | next
```

Final report must include: what was tested; W1–W10 distributions with budgets; hash chain
CK0–CK7; silent-data-loss verdicts; findings by severity; eight-state feature list;
Premiere/DaVinci comparison marked measured or `not measured`; explicit untested surfaces;
remediation priorities; evidence manifest counts; and a closing "what this report does
NOT prove" section.

Never claim green without verbatim output. Never estimate. Never call heap growth a leak
without controlled GC repeats. Never claim power-loss safety from process kills.

## 10. Completion condition

The mission is complete when:

1. Every numbered step 0–10 has a step record (`Pass`/`Fail`/`Blocked`) and a checklist update.
2. `SESSION_CHECKLIST.md` has no blank cell.
3. Evidence manifest has `MISSING=0` and hashes every artifact.
4. Every finding has severity, repro, evidence and a remediation row.
5. Pre-test project restored with CK0 hash verified.
6. Final report exists with eight states and explicit limits.

Then report final state and stop. Do not begin remediation fixes in this run; they are
scheduled by `09_REMEDIATION/PRIORITIZED_BACKLOG.md` for a fresh, linked run.
