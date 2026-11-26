# Truth and safety rules

These rules govern the entire run. They are not suggestions.

## 1. Real things only

- Media = real encoded files on disk, produced by the repo's ffmpeg binary or copied
  from real repo assets. No `example.com` URLs, no broken links, no zero-byte stubs.
- Backend = the real Tauri shell and/or the real native export runtime. A static
  browser export may be used only as an explicitly labelled secondary lane.
- Actions = real CDP input (`Input.dispatchMouseEvent` with real `clickCount`,
  `Input.dispatchKeyEvent`, real file input/DOM drop) against the real page.
  Direct `localStorage` writes are allowed **only** to build the fixture, never to
  fake the outcome of an action under test.
- Logs = stdout/stderr from the actual processes, captured from process start.

## 2. No hidden data

- All artifacts live under `docs/70_ULTIMATE_STRESS_TEST/07_RAW/<run_id>/`.
- No artifact is written to `%TEMP%`, `node_modules`, or an ignored path. The only
  exception is the native runtime's own temp staging, which must be copied into
  `07_RAW/` before teardown and recorded with its original path.
- All console output is tee'd: PowerShell `Tee-Object -FilePath`, or shell redirection
  `> stdout.log 2> stderr.log`. A command whose output is not captured is not run.
- A failed capture produces a `FAILED_<artifact>.txt` record; it is never silently skipped.
- `07_RAW/media/` binaries are not committed (GitHub 100 MB blob limit), but every
  file is hashed and inventoried in `02_FIXTURE/INVENTORY.md` and the evidence manifest.

## 3. Protect existing user work

1. At P0, dump `localStorage["acs_project_v1"]` and any on-disk `.octavius` /
   pretty-JSON project near the active workspace to
   `07_RAW/<run_id>/snapshots/pre_test/`, with SHA-256.
2. Work on a **candidate project**: clone the active project, apply stress edits to the
   clone, publish only after validation (repo rule §5 candidate-project rule).
3. Never delete a file to make validation pass. Never overwrite a user project with a
   fixture. The fixture is a separate project id / separate localStorage key.
4. At teardown, restore the pre-test project state and verify its hash matches.

## 4. Data integrity during the test

- Hash the canonical project at each checkpoint: before edit, after edit, after save,
  after crash, after reopen in a fresh process.
- Any hash change without a corresponding intentional edit is a **P0 finding**.
- Do not "repair" invalid data to continue a step — record the error and stop that step.
- Distinguish process-crash guarantees from power-loss guarantees. Only the former is tested.

## 5. Secrets and sensitive information

"Extract all sensitive information" means diagnostic detail, not credentials.

- Capture: console messages, CDP events, perf probes, store snapshots, native command
  payloads, WS frames, file paths, error stacks, env *names*.
- Never publish token values, API keys, passwords, or full credential blobs into
  committed docs. Raw local logs may contain them but stay in `07_RAW/` and are not
  committed; published reports reference them by path and redacted identifier.
- If a secret appears in a screenshot or log intended for a report, redact a *copy*;
  never modify the original captured artifact.

## 6. Reproducibility

- Run id format: `ULT-<YYYYMMDD>-<HHMMSS>-<lane>` e.g. `ULT-20261126-093000-TAURI`.
- Every script invocation is recorded with exact arguments and working directory.
- ffmpeg generation uses fixed seeds and fixed flags so the matrix can be regenerated.
- Environment snapshot includes OS build, CPU, RAM, GPU, WebView2 version, Node, pnpm,
  Rust, ffmpeg, git HEAD, and Defender status.

## 7. Stop conditions

Stop the run immediately if:

- A user project is at risk of overwrite.
- More than 90% of free disk is consumed (currently ~60 GB free on D:).
- A process becomes unresponsive in a way that threatens the machine rather than the test.
- A native command corrupts the candidate project.

Record the stop reason and preserve all artifacts collected up to that point.
