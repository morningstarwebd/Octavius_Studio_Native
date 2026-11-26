# Comparison context — what "Premiere-like" can and cannot mean here

The user's target is: import and editing should feel "instant" / "seamless" like
Premiere Pro or DaVinci Resolve. This document prevents that target from becoming an
unfalsifiable claim.

## What we can measure

- Octavius Studio on this machine, this build, this lane, these 48 files, this 56-track
  4h30m sequence: import time, seek latency, long tasks, frame delivery, effect apply
  latency, caption render cost, export throughput, crash recovery.
- Whether a given action completed correctly and whether data survived.

## What we cannot claim without doing it

- Any numeric Premiere Pro or DaVinci Resolve timing.
- Any statement that Octavius is faster/slower than either.
- Any claim about full 4–5 h export performance from a 2 min bounded export.
- Any claim about power-loss safety from process-kill tests.

## If a real comparison is performed

Requirements: same 48 media files, same sequence structure, same output settings,
same machine, recorded product versions, all logs captured in `07_RAW/comparison/`.
Otherwise the report says `not measured`.

## Language rules for the final report

| Avoid | Use |
|---|---|
| "seamless like Premiere" | "W3 p95 = X ms; no long task >250 ms attributable to seek" |
| "handles everything instantly" | "48-file import reached usable state in X s (lane/build labelled)" |
| "no bugs" | "N findings; P0=…, P1=…; untested surfaces listed" |
| "production ready" | "Eight-state list per feature; remaining P0/P1 items listed" |
