# Charter — Ultimate Editor Stress Test

## 1. Objective

Prove, with measured evidence from the **real product**, whether the Octavius Studio
TypeScript editor + Rust engine + native runtime can edit a feature-film/podcast-scale
project **seamlessly, without silent data loss, without breaking under load, and with
production-grade responsiveness**.

This is not a visual-parity exercise and not a unit-test exercise. It is an end-to-end,
front-to-back stress test driven through the actual UI while every process is logged.

## 2. The question we must answer

> Can one 4–5 hour sequence containing tens of gigabytes of mixed-resolution,
> mixed-FPS, mixed-codec footage, ~50–60 tracks, every effect, transition, keyframe,
> curve, mask, text animation and millisecond-dense subtitles, be edited in Octavius
> Studio with the fluidity expected of Premiere Pro or DaVinci Resolve — and can that
> state be saved, recovered, branched and exported without losing or corrupting data?

Sub-questions:

1. **Ingest** — does the media panel accept 40–50 large real files at once and become
   usable immediately? What is the actual time-to-ready, and what blocks it?
2. **Scale** — do 50–60 tracks with ~1,000 clips stay responsive for zoom, scrub,
   play/pause, panel expansion, selection, split and ripple?
3. **Preview** — does the native preview surface keep up with mixed FPS/resolution,
   and what do the frame-drop and latency numbers say?
4. **Editing completeness** — does *every* exposed option actually work under load
   (effects, audio effects, transitions, keyframes, curves, masks, text, captions,
   markers, snap, in/out, render in/out, source monitor, VCS/export)?
5. **Integrity** — after cuts, deletes, merges, saves, branch switches, crashes and
   reopens in a fresh process, is the project bit-for-bit intact? Where is silent
   edit loss still possible?
6. **Recovery** — what happens when the renderer, the runtime, or the save is killed
   mid-operation? Is the active project preserved?
7. **Observability** — can we extract the performance and diagnostic data needed to
   fix every defect we find?

## 3. Scope

### In scope

- `apps/editor-ui` React/Next.js editor (real UI, real clicks/keys/drops).
- `apps/desktop/src-tauri` Tauri 2 shell (`octavius-tauri-shell`) with WebView2.
- Rust engine crates reached by the shell: `octavius-core`, `octavius-format`,
  `octavius-vcs`, `octavius-app`, `octavius-media`, `octavius-preview-cache`, and
  the native commands registered in `src-tauri/src`.
- Native export runtime (`rust/export/crates/runtime`, port 9876) and connector export.
- Generated real media on local disk, local project files, localStorage project state.
- Native VCS: save version, history, branch, compare, restore, fresh-process reopen.

### Out of scope / explicitly blocked unless proven reachable

- `VCS_ENABLED = false` in `apps/editor-ui/src/features/editor/bridge/native-vcs-client.ts:29`
  makes the VCS UI hidden and all VCS commands no-ops. **We do not change source during
  the stress test.** We test what is reachable, record the kill-switch as a blocking
  finding, and put "enable + retest" in remediation.
- Python caption backend (`power-word-detection/`, uvicorn :8000) is an existing external
  component. It is tested only as an observed dependency, never modified or added to.
- No competitor binary is assumed installed. Premiere/DaVinci are *targets*, not
  measured baselines. If no licensed install exists, write "not measured" — never
  invent a comparison number.
- No OS power-loss testing. Process termination is testable; power loss is not claimed.

## 4. Non-negotiables

1. **No simulation.** No synthetic store state in place of a UI action, no stubbed
   backend response, no fake media, no fabricated timings. Fixture injection of
   *project data* is allowed only to build the timeline faster; every action under
   test must then be a real UI or real backend action, and injection must be logged.
2. **No hidden data.** Every artifact goes into `07_RAW/` and into the manifest.
   Terminal output is tee'd to a log file from process start. Failures are recorded
   as artifacts, never skipped silently.
3. **No destruction of user work.** Before touching localStorage `acs_project_v1` or
   any project file, snapshot it to `07_RAW/snapshots/pre_test/`. Restore afterwards.
4. **Fail closed.** If a step cannot be executed honestly, mark it `Blocked` with the
   exact reason and evidence. Do not substitute a proxy test and call it a pass.
5. **Correctness before speed.** A fast but data-losing path is a defect, not a win.

## 5. Deliverables

- A completed `04_COVERAGE/SESSION_CHECKLIST.md` with a result and evidence path per step.
- A populated `07_RAW/` tree plus `05_CAPTURE/EVIDENCE_MANIFEST.md` with hashes.
- `06_BENCHMARK/results/` with measured, build-labelled numbers and distributions.
- `08_ANALYSIS/FINDINGS_REGISTER.md` with severity, repro, and evidence pointer.
- `08_ANALYSIS/SILENT_DATA_LOSS_AUDIT.md` per repository engineering rule §16.
- `09_REMEDIATION/PRIORITIZED_BACKLOG.md`.
- `10_REPORTS/FINAL_REPORT.md` using all eight reporting states.

## 6. Authority and prior evidence

- Repo engineering rules: `octavius-studio-engineering` skill; especially §5 (fail closed,
  candidate-project rule), §10 (real process crash tests), §14 (UI/native separation),
  §16 (eight reporting states).
- Prior measured limits: `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/runs/FULL-REAL-20261125-02/BEHAVIOR_REPORT.md`.
- Prior gap register: `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/gaps/GAP_REGISTER.md`.
