# Ultimate editor stress test — documentation tree

**Status: PLANNED. Nothing in this tree has been executed yet.**
Created 2026-11-25 after the docs regroup. This is a new top-level category
consistent with `docs/STRUCTURE.md` (00–60 governance through release).

This tree is the *single place* where the entire-editor stress test is planned,
driven, captured, analysed and reported. Nothing about the run may live only in
a terminal, a scratch file, a temp directory or one person's memory.

## Read in this order

1. [`00_CHARTER/CHARTER.md`](00_CHARTER/CHARTER.md) — what we are trying to prove, scope, non-negotiables.
2. [`00_CHARTER/DEFINITION_OF_DONE.md`](00_CHARTER/DEFINITION_OF_DONE.md) — acceptance criteria and reporting states.
3. [`00_CHARTER/TRUTH_AND_SAFETY_RULES.md`](00_CHARTER/TRUTH_AND_SAFETY_RULES.md) — no simulation, no hidden data, no destroyed user work.
4. [`01_PLAN/MASTER_PLAN.md`](01_PLAN/MASTER_PLAN.md) — the 11 phases and what each produces.
5. [`01_PLAN/EXECUTION_SEQUENCE.md`](01_PLAN/EXECUTION_SEQUENCE.md) — exact ordered driver.
6. [`01_PLAN/AUTONOMOUS_EXECUTION_PROMPT.md`](01_PLAN/AUTONOMOUS_EXECUTION_PROMPT.md) — **self-contained prompt** for a fresh agent to execute the whole program in one numbered pass with bounded sleeps and full capture.
6. [`01_PLAN/ENVIRONMENT.md`](01_PLAN/ENVIRONMENT.md) — exact launch commands for web, Tauri shell, native runtime, CDP.
7. [`02_FIXTURE/`](02_FIXTURE/) → [`03_RUNBOOK/`](03_RUNBOOK/) → [`05_CAPTURE/`](05_CAPTURE/) → [`06_BENCHMARK/`](06_BENCHMARK/) → [`08_ANALYSIS/`](08_ANALYSIS/) → [`10_REPORTS/`](10_REPORTS/).

## Folder contract

| Folder | Holds | Committed? |
|---|---|---|
| `00_CHARTER/` | Scope, DoD, truth rules | Yes |
| `01_PLAN/` | Master plan, sequence, matrix, environment, risks | Yes |
| `02_FIXTURE/` | Media matrix, timeline spec, ffmpeg recipes, inventory schema | Yes |
| `03_RUNBOOK/` | One runbook per feature area; exact actions and selectors | Yes |
| `04_COVERAGE/` | Exhaustive UI-option and native-command census, session checklist | Yes |
| `05_CAPTURE/` | Artifact contract, metric dictionary, log sources, manifest schema | Yes |
| `06_BENCHMARK/` | Method, budgets, results template; `results/` holds measured data | Yes (results are small) |
| `07_RAW/` | Every screenshot, trace, log, snapshot, export, generated media | **Binaries/media NOT committed** (GitHub 100 MB limit); inventoried with SHA-256 |
| `08_ANALYSIS/` | Findings, performance analysis, silent-data-loss audit | Yes |
| `09_REMEDIATION/` | Prioritised fix backlog and verification plan | Yes |
| `10_REPORTS/` | Run index, final report template | Yes |
| `tools/` | Harness policy; reuses existing raw-CDP tools, adds no dependency | Yes |

## Invariants

- **Real editor, real backend.** The primary lane is the Tauri desktop shell with the
  Rust engine and the native export runtime. Static export is a labelled fallback,
  never the basis for a pass/fail claim about native features.
- **Real media.** 40–50 real encoded files, multiple GB, multiple codecs/resolutions/FPS.
  No placeholder URLs, no mocked responses, no synthetic store state substituted for a UI action.
- **Everything visible.** Every command, every log line, every screenshot, every metric
  and every failure lands in `07_RAW/` and is listed in the evidence manifest.
- **Never claim what was not measured.** Eight reporting states are mandatory
  (`05_CAPTURE` / `DEFINITION_OF_DONE.md`). "Looks fine" is not a result.

## Relationship to earlier work

The prior 30-minute behavioural program lives at
`docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/`. Its harness and measured limits
are reused, not repeated; see [`tools/README.md`](tools/README.md) and
`01_PLAN/RISK_REGISTER.md`. That program covered ~28 minutes and 330 clips. This
program covers a 4–5 hour sequence, ~50 tracks, 40–50 media files, every effect
family, and the **backend** paths that the static export could not reach.
