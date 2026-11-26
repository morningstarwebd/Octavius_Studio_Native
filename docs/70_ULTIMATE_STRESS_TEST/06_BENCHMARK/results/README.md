# Results directory

Empty until the run. Each measured workload gets `W<n>_<short_name>.md` using
`../RESULTS_TEMPLATE.md`, plus `INDEX.md`.

No file here may contain a value without:
- a raw-data path under `07_RAW/`,
- lane / build / Defender labels, and
- a distribution (min/p50/p95/p99/max/mean) when n ≥ 5.

Missing workloads stay absent and are listed as `not collected` in `INDEX.md`;
they are never back-filled with estimates.
