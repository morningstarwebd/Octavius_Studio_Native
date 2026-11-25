# Verification plan — how to run the dual-bag system per panel

## Sequence (one panel at a time)

1. **Write the scripted interaction** (`scripts/<panel>.json`): an ordered list of inputs
   (pointer/key/wheel) + waits + observation checkpoints. Same script plays on web (CDP) and native
   (GPUI verify harness). No random ids in the script.
2. **Start passive taps** before the script: web CDP hooks on `engineStore.dispatch`,
   `nativeContentRouter.dispatch`, `octavius://project-changed`, transport events, panel visibility;
   native `tracing` subscriber + `EngineBridge` hooks.
3. **Play the script** on both. Emit bag A (events) and bag B (state snapshots) to
   `01_READ_LOGS/../verification_runs/<panel>/`.
4. **Run `compare_bags.mjs <panel>`** → applies `detection-rules.json`, writes
   `verification_runs/<panel>/diff.json`.
5. **Classify each divergence** as bug / documented-approximation / deferred-native-surface with a
   decision citation. Bugs block; the other two are recorded and allowed only with citations.
6. **Mutation-check the detectors** used for that panel: inject a synthetic divergence, confirm
   RED, restore, confirm GREEN. Save verbatim tails.
7. **Record** in `04_SUPERIMPOSITION/` comparison matrix and update `06_EVIDENCE_INDEX/`.

## Script format (draft)

```json
{
  "id": "P01.media-bin.add-to-timeline",
  "fixture": "acs_project_v1 (3 uploads, 2 video + 1 audio)",
  "steps": [
    { "action": "settle", "ms": 400 },
    { "action": "click", "target": "[data-panel-id=projectPanel] [data-no-panel-toggle]", "index": 0 },
    { "action": "checkpoint", "label": "after:select-row-0" },
    { "action": "dblclick", "target": "[data-panel-id=projectPanel] [data-no-panel-toggle]", "index": 0 },
    { "action": "waitEvent", "event": "command:DROP_MEDIA|ADD_CLIP", "timeoutMs": 2000 },
    { "action": "checkpoint", "label": "after:add-to-timeline" }
  ]
}
```

Native targets use stable GPUI element ids (e.g. `asset-row-v1`, `bar-1`) mapped from the same
logical element in the script. The mapping is recorded per panel, not guessed.

## Acceptance gate for a panel (behavioural)

- Bag A command sequences are exact after transport-mirror filtering (D02, D03, D04 pass).
- Bag B state hashes match at every checkpoint (D01 passes), or mismatches are cited.
- No silent decline (D05), no revision stall (D06).
- Finite-state diffs (panel visibility D08, quirks D12) pass.
- Animation timing differences (D09) and latency differences (D10) are either within tolerance
  or recorded as documented approximations.
- Mutation tails for the detectors used are saved verbatim.

## What this system does NOT claim

- It does not prove ≤1 px geometry — that still comes from manual rect measurement.
- It does not prove visual colour fidelity — that is the indicative crop metric.
- It does not exercise native-only surfaces (real frames, audio, export, VCS, recording, connectors).
- It is a passive observer; it never drives state itself, so it cannot mask a bug by "fixing" it.

## Current status

Designed, not implemented. Implementation is phase 4 of the overall plan and starts only after
the analysis folder passes its gate.
