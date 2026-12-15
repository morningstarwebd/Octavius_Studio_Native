# TXT-038 — Application-level performance qualification

Baseline `b85e858b0a56` (ledger 312); slice identity `1d554e056283`.
Preserved production build served (`next start` :3100, BUILD_ID
`nWT_lcJBA7sdkj8EZ5D5-`); no rebuild (`TXT-038-artifact-preservation.json`).
Headless Chromium 155, 8 cores, 1600×1000. No optimisation, no
post-hoc targets. Raw runs: `evidence/TXT-038-perf.json`;
interaction supplement: `evidence/TXT-038-interaction.json`.

## Protocol

Per N ∈ {1,2,3,5} stroke layers (widths 2/3/4/6/8 subsets, same
fixtures as TXT-032E) × 3 runs: seed → navigate → select dock →
DOM/heap/task/reflow (30 forced) → Size+ interaction attempt →
Animations-tab rAF frames (120). **Run 1 = warm-up** (all raw values
preserved; tables below use runs 2–3 measured). Interaction ±1
method failed by design rounding (see below) and was replaced by a
typed 48→96 supplementary measurement at the N=5 fixture.

## Measured (runs 2–3, median of 2; raw in JSON)

| Metric | N=1 | N=2 | N=3 | N=5 | Trend |
|---|---|---|---|---|---|
| DOM total | 1048 | 1073 | 1081 | 1097 | +49 nodes N1→N5 (first-word subtree 1/4/5/7) |
| JS heap (MB) | 24.7 (18.2–31.1) | 29.0 (27.9–30.2) | 24.8 (17.9–31.6) | 28.2 (28.17–28.17) | none separable from GC variance |
| TaskDuration (s, cum.) | 6.05/3.45 | 1.23/1.23 | 3.97/2.71 | 2.56/3.42 | no layer trend |
| Forced reflow p95 (ms) | 0.1 | 0.1 | 0.2 | 0.1 | flat (median 0 everywhere) |
| Anim frame median (ms) | 16.7 | 16.7 | 16.7 | 16.7 | **flat — 60Hz vsync cap** |
| Anim frame p95 (ms) | 16.8/16.7 | 16.8/16.8 | 33.3/**183.3** | **50**/16.8 | isolated single-frame hitches, no median effect |
| Wall-to-dock (ms) | 27053 | 21651 | 24418 | 22853 | protocol-bound (fixed sleeps/polling); no layer trend claimed |

## Interaction responsiveness

Main-probe ±1 click: **not measured** (12/12 timeouts) — at
fontSize 48 the dock's integer-rounded scaled size stays 17px for
48 and 49, so the watcher predicate can never fire; method flaw,
not app latency. Supplementary typed 48→96 (detectable 17→33px):
**31.5 / 40.2 / 15.5 ms** (median 31.5ms, insertText→computed-style
change via rAF watcher, N=5 fixture) — roughly 1–2 frames.

## Navigation timing

`domContentLoaded`/`load` entries: **NOT MEASURED** (null in all
runs — words only exist after selection, so the poll never captures
them; inherited 032E method limitation, disclosed). Wall-to-dock
above includes fixed protocol sleeps and must not be read as app
load latency.

## Comparison with TXT-032E (equivalent measures only)

- DOM totals/subtree: same pattern and near-identical counts
  (032E runs2–3: 1057/1082/1090/1106, subtree 1/4/5/7 vs now
  1048/1073/1081/1097 — small offset consistent with layout-build
  differences, −9 nodes uniformly). **Equivalent measure, consistent.**
- Anim frame median: 032E measured 6.9ms (their headless rAF was
  uncapped ~144Hz); TXT-038 measures 16.7ms (60Hz vsync cap in this
  Chromium configuration). **Not equivalent environments — no
  regression or improvement is claimed from this delta**; within
  TXT-038, layer count has no median effect.
- Heap/reflow: 032E heap ranges overlap TXT-038's; reflow median 0
  in both. No scaling concern measurable at component or app level
  for N≤5 in this protocol.

## Scaling conclusion

Within this protocol's resolution: DOM cost grows linearly and
tiny (+49 nodes total, subtree +6 for the first word at N=5);
frame medians, reflow, heap and task duration show **no measurable
layer-count scaling** for N=1…5. Isolated p95 frame hitches
(183ms once) were single-frame events during tab/screenshot
transitions, not median shifts. No optimisation indicated by this
evidence; no target was set or missed.

## Dimension verdicts

| Dimension | Verdict |
|---|---|
| source | PASS (no changes; diff vs baseline = contracts only) |
| unit | RECORDED-carried (gate suites; perf probe is runtime evidence) |
| contract | PASS (gate at close) |
| runtime | PASS (12 runs + interaction supplement executed on preserved build) |
| visual | RECORDED (dock/cards screenshots per fixture preserved; legibility itself is TXT-037) |
