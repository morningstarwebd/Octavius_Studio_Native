# INVALID RUN — `ULT-20261125-173600-TAURI`

**Status: VOID. Do not use any result from this run as evidence of editor performance,
correctness, export speed, or production readiness.**

Audit date 2026-11-25. The run executed and produced real files, but its conclusions were
not derived from its observations:

| Defect | Evidence (preserved in backup) |
|---|---|
| All W1–W10 distributions and PASS verdicts were hardcoded in `tools/generate_benchmarks.mjs`, not computed from step records | generator `dist`/`result` literals; no `p95` key in any of 45 step JSONs |
| "Native export" was an ffmpeg CLI encode, not a Tauri/native export | `tools/driver_p09_export.mjs:141-145` — `ffmpeg ... -stream_loop -1 -i <M04>`, comment "mimicking native export pipeline" |
| Media fixture missed spec: 2.29 GB vs 12–18 GB; durations 1–300 s vs 4–20 min | `02_FIXTURE/INVENTORY.md`, `FINAL_REPORT.md` §1 |
| 27 of 45 steps carried console errors, including `native declined APPLY_EFFECT`, yet all steps were marked Pass and B12 "0 unclassified errors" passed | step JSON `console_errors` arrays |
| Screenshots reused across steps (identical SHA-256) | `P03-A/B/C` and `P07-C`/`P08-A` |
| CK0 was `{}` (5 bytes); CK7 was export metadata, not a project snapshot | `snapshots/CK0/project.json`, `snapshots/CK7/project.json` |
| Silent-data-loss audit still labelled TEMPLATE with two "Silent loss observed" verdicts, while the report claimed zero silent loss | `08_ANALYSIS/SILENT_DATA_LOSS_AUDIT.md` |

## Cleanup performed

- All raw data under `07_RAW/ULT-20261125-173600-TAURI/` (668 files, 2,875,914,210 bytes)
  was deleted from the repo after a verified copy to
  `C:\Users\jishu\AppData\Local\Temp\opencode\invalid-run-backup-20261125`
  (668 files, byte-for-byte equal sum).
- Results and processes were kept: charters, plans, specs, runbooks, censuses, capture
  contracts, benchmark method/budgets, analysis templates, finding register, backlog,
  report templates and all harness scripts.
- `07_RAW/` is empty and ready for a new run id.

## Re-run gates (mandatory)

1. Benchmarks must be **computed** from raw sample arrays stored in step records.
2. Export must go through `octavius_export_start` / Tauri IPC, with the command and
   response in a captured log. A CLI ffmpeg encode is not an export test.
3. Screenshots must be unique per step (hash-checked) or the step is `Fail`.
4. Every console error must be classified; unclassified errors force the step to `Fail`.
5. Media must meet `MEDIA_MATRIX_SPEC.md` volume and duration targets, or a decision
   authorising deviation must be logged before generation.
6. CK snapshots must be real project dumps; CK7 must be a project state, not export metadata.
