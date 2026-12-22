# KEYFRAME-01 - Contract Findings and Golden Corpus Plan

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Acceptance rule:** evaluated output must be proven, not storage.

## 1. The actual implementations (source-verified)

| Implementation | Location | Role |
|---|---|---|
| Canonical numeric core | `rust/export/crates/curves/src/sampler.rs:25 segment_progress` | Left-keyframe interpolation mode; out-handle of `a`, in-handle of `b`; clamps `u` to [0,1] |
| Structured Rust sampler | `rust/export/crates/evaluation/src/keyframe_eval.rs:245-247` | `segment_progress_snapshot` → `ner_curves` (canonical) |
| Legacy Rust sampler | `keyframe_eval.rs:249-293 interpolate_keyframes` | **Reads the RIGHT keyframe's interpolation** (`let (t1, v1, interp) = keyframes[i+1]`) |
| TS sampler | `apps/editor-ui/src/features/editor/engine/keyframe-engine/part_01.ts:171-195 segmentProgress` | Left-keyframe mode (matches canonical) |
| Engine authoring model | `rust/engine/crates/octavius-core/src/keyframes.rs` | Add/remove/move/update/handles - **not a sampler** |

## 2. Established divergence

`ner_curves::segment_progress` and TS `segmentProgress` both use the **left** keyframe's interpolation.
`evaluation::interpolate_keyframes` uses the **right** keyframe's interpolation.

Consequence: for any segment whose two endpoints have different interpolation modes, the legacy path returns a different eased progress than the canonical path. This is a specific, testable defect - not a style difference.

Also observed: the TS `bezier` default handles are `(0.42, 0.0, 0.58, 1.0)`; `ner_curves` defaults are `out [0.42, 0.0]`, `in [0.58, 1.0]` - the same. The TS `ease-in-out` is `(0.42, 0, 0.58, 1)` and canonical `ease-in-out` is the same. `ease` differs: TS default falls through to linear for `"ease"` (`segmentProgress` has no `ease` case), while `ner_curves` maps `"ease"` to `ease-in-out`. Another edge to pin.

## 3. Existing golden infrastructure (reuse, do not replace)

- `rust/export/tests/fixtures/easing-golden.json` (64 KB, CLEAN) - grid of 65 u values × preset easing curves.
- `apps/editor-ui/tests/easing-parity.test.ts` (CLEAN) - TS evaluates presets against the fixture (≤ 1e-6).
- Rust consumers evaluate the same fixture (preset paths in `ner_curves`).

This already proves **preset** easing parity. KEYFRAME-01 needs the **segment and track** dimensions it does not cover.

## 4. Corpus plan (extend the existing harness)

New fixture: `rust/export/tests/fixtures/keyframe-segment-golden.json` (new file), sections:

```json
{
  "version": 1,
  "segments": [
    { "name": "linear", "k0": { "time": 0, "value": 0, "interp": "linear" },
      "k1": { "time": 100, "value": 10, "interp": "linear" },
      "samples": [ { "t": -10, "expected": 0 }, { "t": 0, "expected": 0 },
                   { "t": 50, "expected": 5 }, { "t": 100, "expected": 10 },
                   { "t": 110, "expected": 10 } ] },
    { "name": "hold-left", "k0": { "interp": "hold" }, "k1": { "interp": "linear" }, "...": "expected = k0.value through the segment" },
    { "name": "mode-ownership", "k0": { "interp": "linear" }, "k1": { "interp": "hold" }, "...": "expected = linear (canonical) - the legacy path returns hold" }
  ]
}
```

Expected values are derived from the documented canonical rule (left-key mode, handle defaults), not produced by a sampler.

Tests:
- Rust: a new integration test in `ner-curves` (or `ner-evaluation`) reading the fixture and asserting `segment_progress` output and `sample_track` boundaries.
- TS: a new test file `apps/editor-ui/tests/keyframe-segment-parity.test.ts` reading the same fixture and asserting `segmentProgress` (new file - does not edit the concurrently owned easing test).

## 5. Policies still to define (evidence needed)

| Question | Current state |
|---|---|
| Duplicate timestamps | **RESOLVED (policy established)** - see §7. |
| Final segment boundary | `sample_track` holds the last value past the end (documented in `sampler.rs`). |
| `"ease"` mode | TS falls through to linear; canonical maps to ease-in-out. |
| Speed-ramp integration | Closed: shared `speedCases` fixture runs in both runtimes. |

## 6. Status (updated - cross-language corpus executed)

- **Shared fixture:** `verify/fixtures/keyframe-segment-golden.json` - 5 cases (linear + clamp, hold-left, left-key mode ownership, ease-in-out symmetric midpoint, reverse-order samples). Expected values derive from the documented rule.
- **Rust consumer:** `rust/export/crates/evaluation/tests/keyframe_segment_golden.rs` - **PASS** (`sample_track` over every case/sample).
- **TypeScript consumer:** `apps/editor-ui/tests/keyframe-segment-golden.test.ts` - **PASS** (`sampleKeyValue` over the same cases).
- **Cross-language parity is EXECUTED**, not source-inspected: both runtimes ran the same corpus within 1e-6.
- **Speed-ramp composition parity EXECUTED**: `linear-speed-ramp-100-to-200` (samples at 0, 250, 500, 1000, 1200 ms) matches in both `compute_source_time_at_frame` (Rust) and `computeSourceTimeAtFrame` (TS) - Rust 2/2, TS 2/2. One fixture expectation of mine was wrong at first (t=1200: 1900 ms, not 1540, since 200% speed advances 2 ms per ms); the samplers were correct and the fixture was fixed.
- **Remaining (explicitly deferred, recorded not silently accepted):**
  - Wider Bézier handle and preset coverage (default-handle `ease-in-out` is covered by the corpus).
  - Reverse-playback *time* mapping (owned by TIME-01).
- **Required acceptance scope is closed**: the shared corpus runs in both runtimes for segment semantics and speed-ramp composition, and the legacy Rust sampler is consolidated onto the canonical rule with a demonstrated before/after regression.

## 7. Duplicate-timestamp policy (established 2026-12-22)

**Policy:**

1. **Authoring - add:** adding a key at an existing timestamp REPLACES the key there
   (new id) in both runtimes: `octavius-core/src/keyframes.rs:385-389`,
   `apps/editor-ui/src/features/editor/engine/keyframe-engine/part_01.ts:321-327`.
2. **Authoring - move:** moving a key onto an occupied timestamp leaves BOTH keys.
   No runtime deletes the target, so duplicates can only arise here or from
   hand-authored / serialized tracks.
3. **Sampling:** with keys sorted by time (stable sort), the segment ENTERING a
   timestamp interpolates to the FIRST key at that time; an EXACT sample and the
   segment LEAVING use the LAST key at that time.
   - TS: `sampleKeyValue` binary-searches for the last `time <= t` and documents
     "last keyframe at this timestamp wins" (`part_01.ts:259-273`).
   - Rust (export): `ner_evaluation::keyframe_eval::sample_scalar_track` uses
     `partition_point(|k| k.time <= time_ms)` (`keyframe_eval.rs:34-40`).

**Executed evidence:** the shared fixture now carries `duplicateCases`
(`duplicate-pair`, `duplicate-triple`) with analytically derived expectations
(t=25 -> 5, exact t=50 -> last key, t=75 -> from the last key). Both runtimes
execute them: `ner-evaluation --test keyframe_segment_golden` 3/3 and
`tests/keyframe-segment-golden.test.ts` 3/3.

**Not a parity surface:** `octavius_core::keyframes::sample_number` delegates to
`ner_curves`; it has no production caller in this repository (grep: only its own
unit tests), so its duplicate resolution does not affect preview/export parity.
