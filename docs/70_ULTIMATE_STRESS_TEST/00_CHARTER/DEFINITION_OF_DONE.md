# Definition of Done

## 1. Eight reporting states — mandatory for every claim

Every feature, command, and finding must be labelled with exactly one of:

`Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented`

A state is earned only by evidence in `07_RAW/`:

| State | Evidence required |
|---|---|
| Implemented | Source path + component/command name read in source |
| Unit-tested | Test file and exact test count from a run |
| Contract-tested | DTO/command boundary exercised with an exact request/response log |
| Integration-tested | UI action producing a native readback or persisted file |
| E2E-tested | Full user workflow in one run, including fresh-process reopen where relevant |
| Independently audited | Source inspection by a pass that did not implement the change |
| Deferred | Decision record with owner and reason |
| Not implemented | Source absence shown; no euphemisms ("planned", "soon") |

Forbidden claims (repo rule §16): production-ready because it compiles; integrated
because functions exist; crash-safe without crash testing; audited without source
inspection; full compliance when exceptions remain.

## 2. Run-level acceptance criteria

The run is **complete** when all of the following are true:

1. All 11 phases in `../01_PLAN/MASTER_PLAN.md` have a recorded outcome.
2. Every row of `../04_COVERAGE/UI_OPTION_CENSUS.md` is one of `Pass / Fail / Blocked / N-A`
   with an evidence path. No row is blank.
3. Every row of `../04_COVERAGE/BACKEND_COMMAND_CENSUS.md` is exercised or explicitly
   marked `Not reachable` with the gate that prevented it.
4. Generated media inventory has ≥40 real files, each verified decodable by ffprobe,
   with SHA-256, byte size, codec, resolution, FPS, duration.
5. The timeline reaches ≥50 tracks and ≥4 hours of sequence time, and a full-timeline
   screenshot is captured (beyond-viewport CDP capture, not just the visible viewport).
6. At least one native save → process kill → fresh-process reopen cycle is recorded.
7. At least one real export completes or fails with a captured backend log; a silent
   timeout is not acceptable.
8. Every metric in `../05_CAPTURE/METRICS_DICTIONARY.md` has a value or an explicit
   `not collected` reason for each checkpoint where it was due.
9. `../05_CAPTURE/EVIDENCE_MANIFEST.md` hashes every artifact in `07_RAW/`; zero
   missing files.
10. `../08_ANALYSIS/FINDINGS_REGISTER.md` contains every observed defect, each with
    severity, reproduction, expected/actual, and evidence path. Zero "known issues"
    left unrecorded.
11. `../10_REPORTS/FINAL_REPORT.md` states what was **not** measured as prominently
    as what was.

The run is **successful** only if all acceptance criteria in
`../06_BENCHMARK/BUDGETS.md` that were ratified before the run are met **and** no
P0/P1 finding remains open. Numbers are not ratified after the fact to make a run pass.

## 3. Per-step evidence contract

A step is not done until its step record exists:

```json
{
  "step_id": "P05-EFFECT-APPLY-001",
  "phase": "P05",
  "utc": "2026-11-26T...Z",
  "lane": "tauri-desktop | web-static-fallback",
  "action": "double-click effect card 'Gaussian Blur' on clip C_0142",
  "selector": "...",
  "result": "Pass|Fail|Blocked",
  "timing_ms": { "intent_to_ui_ms": 0, "native_ack_ms": null },
  "dom": { "nodes_before": 0, "nodes_after": 0 },
  "heap_mb": { "before": 0, "after": 0 },
  "console_errors": [],
  "screenshots": ["07_RAW/captures/<run>/P05-...png"],
  "log_offsets": { "renderer": 0, "tauri_stderr": 0, "runtime": 0 },
  "state_hash_before": "...",
  "state_hash_after": "...",
  "notes": ""
}
```

## 4. Severity scale

| Severity | Meaning |
|---|---|
| P0 | Data loss/corruption, crash, or unusable core flow (import/timeline/save) |
| P1 | Major feature broken under stated load; no workaround that preserves quality |
| P2 | Degraded performance or partial function; workaround exists |
| P3 | Cosmetic or low-impact inconsistency |
| Env | Environment limitation, not an editor defect; must be labelled as such |

## 5. Honesty gate before publishing

- Re-read every claim against its evidence path.
- Confirm all numbers are measurements, not estimates.
- Confirm debug/release and Defender context are recorded for every benchmark row.
- Confirm secrets/tokens are redacted in published docs (raw local logs stay local).
- Confirm no artifact in `07_RAW/` was deleted or rewritten after capture.
