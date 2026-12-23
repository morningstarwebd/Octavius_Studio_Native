# Renderer branch and performance diagnosis

**Date:** 2026-12-23 · **Commit:** `b4e0e5af2` · **Profile:** debug · Evidence
root: this directory (`OFS-...` run folders).

## Task 1 - four-hour ablation resolved

At `t = 1,875,000 ms` in `project-4h-v3.json`, the driver counted the ACTIVE
clips before ablating:

```
ablation context: active clips with effects=0, with masks=1 at t=1875000.0ms
ablation effects ... 880 clips touched, 0 differing bytes -> INERT
```

The zero-diff result is a **sampling artifact**: no effect-bearing clip was
active at the sampled timestamp. The minimal fixture (`renderer_probe`) already
proves effects, masks and keyframed opacity execute on media clips with
measured pixel differences. The earlier "features INERT" statement is
retracted for media clips.

## Task 2 - media vs procedural branch (partial)

`renderer_probe` on a reduced project:

| Feature | Media clip | Colormatte solid |
|---|---|---|
| transform opacity | EXECUTED | EXECUTED |
| brightness / contrast | EXECUTED | INERT |
| mask | EXECUTED | EXECUTED |
| keyframed opacity | EXECUTED | INERT |

The branch difference is real but its cause is **not yet traced**. Hypotheses
(not tested): the solid path may bypass the effect/keyframe chain, or effect
params/keyframe data may not be evaluated for procedural sources. No production
code was changed.

## Task 3 - stage attribution (executed)

Measured at `t = 1,875,000 ms`, 16 real decoders, full 1080p canvas:

| Stage | Time |
|---|---|
| `project_to_state` (whole project conversion) | 72 ms |
| render with no media providers bound | 572 ms |
| render with media | 2,049 ms |
| media acquisition/decode share | **1,477 ms (72%)** |

Caveat: the production preview loop caches the project state per snapshot
(`render_preview_cancellable_with_state`); this driver calls the uncached entry
point, so the 72 ms conversion is paid per frame here but is not paid per frame
by the app. The 572 ms non-media cost (evaluation + compositing + rasterization
of the full canvas + scaling, debug) and the 1,477 ms media share are the
meaningful attribution.

## Task 4 - memory (executed, two processes)

| Run | Frames | Final ws | Private | Peak/observed |
|---|---|---|---|---|
| `OFS-20261223-CONTINUOUS-30F-01` | 30 | 415.5 MB | 420.0 MB | - |
| `OFS-20261223-MEMORY-100F-01` | 100 | 327.5 MB | 424.9 MB | - |

100 frames did NOT end higher than 30 frames - the evidence does not support
continuous growth. Consistent with cache/allocator high-water retention that
plateaus, but these are different processes; a within-process checkpoint series
is still needed for a final verdict. **Not a proven leak.**

## Task 5 - diagnosis

| Class | Finding |
|---|---|
| Confirmed functional defect | None new from this investigation. `OFS-D-001` (ULP history), `OFS-D-002` (roll panic), `OFS-D-003` (>1080p export) remain open |
| Confirmed performance bottleneck | Media acquisition/decode = ~72% of a composed frame; sustained 0.65-0.78 fps at 1080p with 5 active layers (debug); decoder concurrency cliff at 12 streams |
| Architectural inefficiency | Procedural solids skip effects/keyframed opacity while media clips do not (cause untraced) |
| Test-fixture limitation | 4h ablation sampled an effect-free timestamp (now corrected by active-clip counting) |
| Unresolved hypothesis | Memory plateau vs retention; solid-vs-media branch cause; CPU/GPU split (GPU path not measured here) |

Highest-impact next steps: trace the solid branch, measure the release profile
for the same workload, and get within-process memory checkpoints.
