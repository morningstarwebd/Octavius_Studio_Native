# OFS-D-002 - `roll_edit` panics when adjacent clips are shorter than 2x the frame duration

**Status:** CONFIRMED (panic observed; root cause read from code) ·
**Class:** stability · **Severity:** high - a dispatched editor command aborts
the process
**Subsystem:** `octavius-core/src/timeline_ops.rs::roll_edit` (line 738)

## Reproduction

Observed in run `OFS-20261223-TIMELINE-L0-05` (debug profile,
`--level L0 --ops 1000 --trace`, seed 12648430): after repeated `SPLIT`
operations produced adjacent clips of ~27.75 ms each on one track, a `ROLL`
operation panicked:

```
thread 'main' panicked at library\core\src\num\f64.rs:1545:
min > max, or either was NaN. min = 5.583333333333336, max = -5.583333333333336
   2: <f64>::clamp
   3: octavius_core::timeline_ops::roll_edit
   5: octavius_core::reducer::reduce::reduce
   6: <octavius_app::dispatch::Store>::dispatch
```

An earlier untraced run panicked the same way with
`min = 16.666666666667275, max = -16.666666666665456`.

## Root cause (proven by code reading)

```rust
let min_clip = sequence_min_clip_ms(project);   // one frame (33.33 ms @ 30 fps)
let min_delta = -(left_dur - min_clip);
let max_delta = right_dur - min_clip;
let clamped_delta = delta_ms.clamp(min_delta, max_delta); // panics if min > max
```

`min_delta > max_delta` exactly when `left_dur + right_dur < 2 * min_clip`.
`split_clip` (reducer) does not enforce a minimum duration - it only requires the
split point to be strictly inside the clip - so repeated mid-point splits can
create adjacent clips shorter than one frame. The reducer's own clip edits use
`MIN_CLIP_MS = 100`, a different minimum from `sequence_min_clip_ms` (one
frame), so the two layers disagree about what a legal clip length is.

## Impact

A user can reach a process panic through ordinary SPLIT + ROLL commands. On the
desktop this is an application crash, not a rejected command.

## Suggested correction (not applied during measurement)

Validate the bounds before clamping: if `min_delta > max_delta`, return
`Ok(0.0)` (dead drag) or a typed error. Separately decide one minimum clip
duration shared by the reducer and timeline operations.

## Required regression test

Roll between two adjacent clips whose combined duration is below two frame
durations must return cleanly, never panic.
