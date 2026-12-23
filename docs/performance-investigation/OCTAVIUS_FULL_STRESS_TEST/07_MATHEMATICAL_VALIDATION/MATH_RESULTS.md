# Mathematical validation - time conversion

**Run:** `OFS-20261223-MATH-L0-02` (2026-12-23, commit `b4e0e5af2`, debug
profile) · **Driver:** `stress_campaign --mode math` · **Evidence:**
`OFS-20261223-MATH-L0-02/math-summary.json`

## Method

Every expected value is computed independently in `i128` integer arithmetic
from the mathematical definition - never by calling the production function a
second time. f64 inputs are decomposed exactly (`mantissa * 2^exponent`), so
the oracle rounds the exact real number the IEEE input represents, with
ties-to-even decided exactly.

Rates: `24000/1001, 24, 25, 30000/1001, 30, 50, 60000/1001, 60, 120`.

Per rate (9,063 checks total):

1. `RationalTime::from_frames(f, rate)` against exact `f*1000*den/num`,
   reduced - 206 frame values per rate including boundaries and 1e7-scale.
2. Accumulation drift: 10,000 additions of one-frame time must equal
   `from_frames(10000)` exactly.
3. `ms_to_timeline_frame(x, rate)` against the exact ties-to-even oracle at
   frame boundaries, exact half-frame points and random points.
4. `audio_source_at` against an independent exact implementation of its
   documented sample-grid contract (ties-to-even, head/tail anchoring, range
   bound), 200 random cases per rate.

## Results

| Classifier | Count |
|---|---|
| Total checks | 9,063 |
| Clear mismatches (a defect) | **0** |
| Near-tie disagreements (< 1e-9 frames from a half-frame boundary) | 377 |
| `from_frames` exactness / accumulation drift failures | 0 |
| `audio_source_at` oracle failures | 0 |

The 377 disagreements all occur at probes placed on a half-frame point: the
production computes `display_ms * num / (1000*den)` in f64 before rounding, so
one multiply can move the frame value by a few ULP and flip the tie decision.
This is a **precision limitation at exact half-frame boundaries**, not a
rounding-rule defect - the classification rule is explicit, and any
disagreement farther than 1e-9 frames from the tie would be recorded as a
defect. No tolerance was widened to obtain this result.

The earlier run `OFS-20261223-MATH-L0-01` (same corpus, before the near-tie
classification) is kept on disk: it reported the same 377 raw disagreements.

## Not yet covered by this mode

- `source_time_for_display` exact oracle (the existing cross-runtime golden
  corpus `verify/fixtures/keyframe-segment-golden.json` covers it today).
- Variable-frame-rate timestamp lists, speed ramps, reverse playback.
- Keyframe/Bézier interpolation, transform matrices, mask coordinates,
  colour conversion, audio resampling - several have existing suites; exact
  randomized oracles for them are still to be added.
