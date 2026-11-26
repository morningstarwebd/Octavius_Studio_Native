# Results template — copy per workload into `results/`

File name: `results/W<n>_<short_name>.md`. One file per workload.

```markdown
# W<n> — <workload name>

Run id: ULT-...  UTC: ...  Lane: TAURI|WEBFALLBACK
Build: debug|release|web artifact
Defender: ACTIVE|disabled (state how verified)
Machine: <CPU / RAM / GPU / WebView2>
Instrumentation: tracing on/off, perf probe armed yes/no, control run yes/no

## What was measured
<exact operation, selectors, fixture state>

## Raw data
Path: 07_RAW/<RUN>/...   n = <n>

## Distribution
| Metric | min | p50 | p95 | p99 | max | mean | unit |
|---|---|---|---|---|---|---|---|

## Budget
Budget id: B<n>  Threshold: <value>  Result: PASS|FAIL|NOT RATED

## Caveats
- <GC, warmup, CDP overhead, lane limits, Defender, debug build>

## Evidence
steps: ...  captures: ...  traces: ...  logs: ...

## Reporting state
E2E-tested / Integration-tested / Blocked / Not implemented (pick one)
```

## Consolidation

`results/INDEX.md` lists one row per workload with budget result and findings id.
No workload file may contain a number without a raw-data path.
