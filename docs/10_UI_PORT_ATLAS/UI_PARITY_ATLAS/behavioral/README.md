# Behavioral parity program — React ground truth → GPUI

This tree is the evidence record for a new, behavior-first pass on the
React → GPUI editor port. It is deliberately separate from the older static
`captures/` and `measurements/` atlas, which records *pictures*; this tree records
*what actually happens* when the editor is driven like a real editing session.

## Reading order

1. `00_CHARTER.md` — what this program is, why it exists, what "done" means.
2. `DECISIONS.md` — every autonomous decision taken, with reasoning.
3. `01_ACTIVITY_LOG.md` — chronological log of what was executed and observed.
4. `source-studies/` — four parallel source investigations (React behavior + GPUI gap).
5. `tools/` — the raw-CDP harness that drives the deployed React build.
6. `runs/<run-id>/` — per-run logs, screenshots, DOM/animation/performance JSON.
7. `gaps/` — measured React↔GPUI difference reports and remediation tracking.

## Current results (2026-11-25)

- Authoritative React session: `runs/FULL-REAL-20261125-02/` — 21 steps, 28.3 s,
  330 real-media clips on 13 tracks, 764 CDP events, 0 page exceptions.
  Read `BEHAVIOR_REPORT.md` in that run directory first.
- Four source studies: `source-studies/A_TIMELINE_AND_DATA_MODEL.md`,
  `B_PANEL_EXPANSION_AND_MOTION.md`, `C_MEDIA_IMPORT_AND_TRANSPORT.md`,
  `D_EDITING_FEATURES.md`.
- Measured React↔GPUI delta: `gaps/GAP_REGISTER.md` with the authoritative
  superimposition under `runs/FULL-REAL-20261125-02/compare/`.
- Systemic conclusion: the GPUI port cannot yet load the same project, so most
  "visual parity" numbers compare different data. Hydration and timebase come
  before animation polish.

## Ground rules

- Ground truth is the **deployed React build** at `http://127.0.0.1:3000/` served from
  `apps/editor-ui/out` (the visual source of truth per `UI_PARITY_ATLAS/00_MASTER_INDEX.md`).
- The only browser driver is **raw CDP on `127.0.0.1:9222`**, matching repo policy
  (`apps/desktop/src-tauri/Cargo.toml:122-124`: "No Playwright … raw CDP only").
  No Playwright, no Selenium, no new dependencies.
- Every run writes: a human-readable log, a structured JSON event/state log,
  screenshots at named checkpoints, and a machine-comparable measurement file.
- Nothing here is committed. All artifacts are new files; existing user work is untouched.
- Percentages from image comparison are **indicative triage only**, never proof of
  pixel geometry, per `UI_PARITY_ATLAS/01_METHODOLOGY.md:118-130`.
