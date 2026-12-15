# Typography Rework — Phase 0F Correctness and GPU Probe

## Scope

1. Phase 0F changes no production code.
2. Phase 0F upgrades no workspace dependency.
3. Phase 0F keeps the current renderer as control.
4. Phase 1 stays blocked behind missing measurements.

## Blocker 1 — Variable-font correctness: resolved

1. Path paint applies the wght 700 gvar instance correctly.
2. Default-instance blob paint diverges with RMS 13.38.
3. Variation-cloned blob paint matches paths with RMS 3.47.
4. Significant pixels drop from 0.462 percent to 0.166 percent.
5. The clone uses FontArguments variation design position.
6. The clone calls Typeface clone_with_arguments at wght 700.
7. Blob paint averages 3.08ms against 3.68ms for paths.
8. Residual RMS reflects hinting differences between painters.
9. The first timing run included PNG encoding and stays discarded.

## Blocker 2 — Ganesh qualification: compile only

1. The gl feature compiles inside the isolated crate.
2. No GL context harness exists in the prototype.
3. Runtime GPU surfaces stay unmeasured.
4. Graphite features target wgpu 30 and 31.
5. The workspace pins wgpu 0.19 in export and GPUI.

## Blocker 3 — GPU sharing costs: blocked

1. Upload costs need a running Ganesh surface.
2. Synchronization costs need a running Ganesh surface.
3. Readback costs need a running Ganesh surface.
4. Zero-copy paths need the wgpu upgrade decision first.

## Blocker 4 — Editor captures: blocked

1. Manual editor captures at 1080p and 4K remain pending.
2. Playwright stays forbidden under project rules.
3. Prototype frames never substitute for editor frames.

## Blocker 5 — Preview/export parity: blocked

1. Application export frames above 256px remain pending.
2. Preview versus export diffs need those frames first.
3. Existing renderer control runs stay untouched.

## Evidence

1. Results live in `evidence/typo-phase0f/bench-results-varfix.json`.
2. P1, P2, and P3 frames live beside the results file.
3. Phase 0 through 0E evidence stays unchanged.

## Decision inputs

1. External shaping plus variation clone paints correctly.
2. Path paint also paints the correct instance today.
3. GPU integration remains the largest open risk.
4. Application parity remains the largest evidence gap.
