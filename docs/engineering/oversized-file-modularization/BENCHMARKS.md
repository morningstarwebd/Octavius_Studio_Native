# BENCHMARKS

**Status: NOT RUN.**

This pilot is a layout-only restructuring of three TypeScript files. It changes
no runtime code path: the built output is the same declarations initialized in
the same order, reached through the same import graph (a directory facade that
re-exports them). There is no subsystem with benchmark infrastructure affected by
this diff.

- No pre-existing benchmark harness measures registry-data modules.
- No runtime measurements (test duration is the only timing data recorded:
  `duration_ms 237191` baseline full suite vs `duration_ms 227741` after split —
  within run-to-run noise of a 3.8k-test suite and **not** evidence of a performance
  change either way).
- No performance claim is made. No benchmark code was added.
- When later batches split hot-path modules (e.g. render/export pipelines),
  before/after benchmark records will be required gate evidence in that batch's
  reports, per the project brief.
