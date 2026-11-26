# R13 — Teardown, manifest, restoration

**Phase:** P10 (after all other phases).

## Steps

1. Stop processes in order: export (if any), runtime, Tauri shell, dev server. Record PIDs and exit codes.
2. Copy any native temp staging artifacts (e.g. `%TEMP%/native-export/**`) into `07_RAW/<RUN>/exports/native_tmp/`, recording original paths. Never delete before copying.
3. Flush CDP tracing (`Tracing.end`) to `traces/*.json`; verify file size > 0.
4. Dump final perf probe snapshot, presentation trace, store snapshot to `snapshots/final/`.
5. Restore pre-test project state from `snapshots/pre_test/`; verify SHA-256 equals CK0. If it does not match, record a P0 finding and do not overwrite again.
6. Generate `05_CAPTURE/EVIDENCE_MANIFEST.md` by hashing every file under `07_RAW/`; check for zero missing.
7. Populate `06_BENCHMARK/results/` from step records; label build, Defender, lane.
8. Write `08_ANALYSIS/`, `09_REMEDIATION/`, `10_REPORTS/FINAL_REPORT.md`.
9. `Stop-Transcript`.

## Never

- Do not delete failed captures to make the manifest look clean.
- Do not rewrite historical evidence to fix a path string (repo migration rule).
- Do not commit `07_RAW/media/` binaries (GitHub 100 MB limit). Commit the manifest that inventories them.
- Do not leave the editor pointing at the fixture project after teardown.

## Evidence

`logs/13_teardown.transcript.txt`, `05_CAPTURE/EVIDENCE_MANIFEST.md`,
`snapshots/final/*`, `10_REPORTS/RUN_INDEX.md` row.
