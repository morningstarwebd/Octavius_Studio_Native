# TXT-032E — Final lifecycle qualification (TXT-032 reconciliation)

Qualification only: no source changes by this slice (one user-directed
out-of-slice change during execution is attributed below). This report
closes TXT-032 only to the extent its evidence supports. It does **not**
certify the full Text & Subtitle workstream.

## Baseline integrity note (attributed changes during execution)

- Freeze: source verified identical to TXT-032D close `0311537b6b40`
  (158 files); `.next` BUILD_ID had moved `FChhENa3… → 9qHX2ZBLoCzkW96MvIrxm`
  by an external rebuild between slices (zero source mismatches) —
  recorded as slice freeze `86c6d7f4ef8b`.
- Mid-slice, on explicit user instruction: the bottom horizontal bar
  panel (`ControlItemHorizontal` mounts in `editor.tsx`) was removed and
  the mount test rewritten to assert absence; user then rebuilt via
  `pnpm build:tauri`. Perf/visual runtime evidence in WP1/WP2 was
  captured from the pre-removal served build (dock/cards unaffected by
  the bar's presence except total DOM baseline). Close identity records
  the final state; the removal is inventoried in the close diff.

## WP1 — Independent visual inspection (raw artifacts re-inspected)

All counts re-measured this slice from preserved PNG/RGBA/MP4 artifacts
(thresholds: red r>150,g<110,b<110; blue b>120,b>r+40,b>g+40; yellow
strict r>180,g>180,b<120 / loose r>110,g>110,b<110,r>b+35,g>b+35).
Dock crops include the selection border (light-blue rect) in blue counts;
asc≡desc hash identity is the clean signal there.

| Surface / case | Result |
|---|---|
| Native HD asc post-032B | red 567, blue 31, yellow 39 — frame SHA `176B0ED7…` |
| Native HD desc post-032B | **identical SHA** `176B0ED7…` |
| Native HD asc pre-fix (TXT-032A) | blue **0**, yellow 70 (SHA `9BEA5BCA…`) — defect state preserved |
| Export asc/desc post-032B | identical MP4 SHA `E5853337…`; decoded blue 12, yellow 21/82 loose, red 576 |
| Export asc pre-fix (TXT-031) | blue **0**, yellow 57 (SHA `063C59BC…`) |
| Dock asc/desc post-032D | **identical screenshot SHA** `21C6D1FE…`; blue 110, yellow 6 strict/27 loose, red 75 |
| Dock equal post-032D | blue 104, yellow 21/46 (AA-fringe mixture at dock scale; DOM order proves D1 last-on-top) |
| Dock disabled-first | yellow 48/85, single-span path (legacy) |
| Dock both-present | magenta 41 (border layer), blue 147 |
| Dock single | blue 177 (6px stroke + selection border), legacy path |
| Dock pre-032D (TXT-029 grid) | blue 211 (first-layer only, yellow 0) — defect state preserved |
| Animation cards N=2/N=5 (new captures) | Layered copies render (multicolour fringe visible); tile-scale strokes are subpixel — strict counts identical (blue 731 incl. chrome, yellow 28) so cards pixel evidence is PARTIAL, DOM/probe evidence carries the claim |

Crops preserved: `TXT-032E-dock-{equal,both,single}-crop.png`,
`TXT-032E-native-grid-crop.png`, `TXT-032E-export-grid-crop.png`,
`TXT-032D-dock-asc-crop.png`, `TXT-032E-cards-N{2,5}.png`,
`TXT-032E-dock-N{1,2,3,5}.png`. Visually confirmed: nested rings on
native (blue inner + yellow outer), export (blue segment + yellow ring +
green glow), dock (yellow fringe asc; magenta fringe both-present).

## WP2 — Performance measurement (1/2/3/5 layers, 3 runs each, median)

Same environment (Edge headless CDP, production build from frozen
source, 1600×1000). Raw data: `evidence/TXT-032E-perf.json`.

| Layers | DOM total (median) | Word subtree | JS heap median (range) | Reflow median/p95 | Anim frame median/p95 |
|---|---|---|---|---|---|
| 1 | 1057 | 1 | 17.8 MB (16.2–28.3) | 0 / 0.1 ms | not sampled* |
| 2 | 1082 | 4 | 20.6 MB (17.8–29.0) | 0 / 0.1 ms | 6.9 / 7.1 ms |
| 3 | 1090 | 5 | 18.1 MB (18.1–20.6) | 0 / 0.1 ms | not sampled* |
| 5 | 1106 | 7 | 29.4 MB (18.0–29.4) | 0 / 0.1 ms | 6.9 / 7.1 ms |

- **DOM overhead is the quantifiable cost:** +25 nodes (N1→N2), +49
  (N1→N5) over 8 words ≈ +1 node/layer/word (+copy+fill restructure).
  ≈4.6% document nodes at 5 layers on this fixture.
- Heap ranges overlap across all N (GC noise dominates; no monotonic
  trend) — retained-node memory effect is below measurement noise here.
- Forced-reflow times indistinguishable (≤0.1 ms timer resolution).
- Animation frame deltas identical N=2 vs N=5 (6.9 ms median ≈ vsync cap
  in headless) — no measurable frame-time regression at tile scale.
- Edge CPU delta over whole probe: 107.4 s (includes idle sleeps; not
  per-fixture attributable — recorded, not used as a benchmark claim).
- Initial-render wall times ≈21.4–22.3 s all N (dominated by fixed probe
  sleeps; nav timing fields null due to poll design — recorded as-is).
- *Anim frames sampled only on run 1 for N=2/N=5 (probe design).
- **Before/after limitation (explicit):** the pre-TXT-032D production
  build artifact no longer exists (overwritten by 032D rebuild and later
  external/user rebuilds), so an app-level temporal before/after is
  **NOT REPRODUCIBLE**. The comparison above is component-level within
  one build: legacy single-span path (N=1) vs layered path (N≥2) — the
  actual added cost of the correction. Elapsed-time parity from earlier
  slices is not claimed as a benchmark anywhere here.

## WP3 — Requirement reconciliation (TXT-032 lifecycle)

| Requirement | Disposition | Evidence |
|---|---|---|
| N1 root cause identified (TXT-032A) | PASS | `TXT-032A_N1_INVESTIGATION.md` discriminating experiment |
| Product ruling Option A + D1–D3 recorded | PASS | Approval records in 032A/032C reports + ledger |
| Native/library painter correction visible rings | PASS | TXT-032B HD asc≡desc identical frames, blue 31/yellow 39 |
| Export correction on actual MP4 | PASS | TXT-032B identical MP4 SHA asc/desc, decoded rings |
| Browser dock multi-layer parity | PASS | TXT-032D/032E dock asc≡desc identical screenshots, rings present |
| Browser animation-cards parity | PARTIAL | Copies render (visual fringe + DOM), tile-scale pixel evidence subpixel-limited |
| Equal-width tie D1 (browser) | PARTIAL | DOM order proven; dock pixels AA-mixture at scale |
| Disabled-layer eligibility (all surfaces) | PASS | Variant matrices 032C/032D/032E |
| Border interaction D2 (browser) | PASS | Both-present dock magenta layer; migration-neutralised excluded (unit) |
| IR retention TXT-013 / authored data preserved | PASS | Rust suites green; golden unchanged |
| TXT-022 animation / TXT-024 single-producer regressions | PASS | TXT-032B full-suite runs (Rust untouched since) |
| Golden + certification integrity | PASS | Hashes unchanged `75EC58B5…` / cert byte-for-byte PASS at 032D close (re-verified 032E gates) |
| Independent visual inspection | PARTIAL | This slice re-inspected raw artifacts; inspector is the same agent — no human-independent inspection |
| Performance qualification | PARTIAL | Component-level before/after measured (DOM/heap/frametime); app-level temporal before/after NOT REPRODUCIBLE (artifact overwritten) |
| B1 fontSize/fill controls | NOT TESTED (carried defect) | No runtime has driven them; unchanged |
| B2 browser monitor text | FAIL-carried (known discrepancy) | Browser monitor renders no caption text (TXT-029); unchanged |
| N2 timed-colour semantics | UNSUPPORTED (unclassified) | Dock base-white vs timed active-colour documented, no ruling requested/taken |
| Tauri GUI qualification | NOT TESTED | N3 libclang + N4 stale-frontend blockers unchanged |
| Overall Text & Subtitle certification | NOT ESTABLISHED | Explicitly not claimed |

## Gates

TS focused (txt032a/c/d + clip-compat + migration + shorthand +
writers): PASS (run at 032D; editor.tsx panel removal re-verified with
tsc clean + horizontal-bar/animation-drivers/selection tests 13/13).
Golden hash unchanged; certification untouched; QC gate PASS.
`check` scope FAIL structural (B4) kept separate.

## Approval record

- **User assessment accepted:** TXT-032E accepted; TXT-032 lifecycle
  **closed with qualifications** (032A–D closed, 032E complete this
  report). Performance wording kept honest: component-level impact
  limited under tested conditions — not proof of zero overhead;
  app-level temporal comparison NOT REPRODUCIBLE. Bottom-panel removal
  preserved as separately identified user-directed change, not merged
  into stroke verdicts. Full certification NOT ESTABLISHED.
- Post-close user-directed fix: stale-`.next` copy in the first
  `build:tauri` left the removed panel visible; rebuilt properly
  (BUILD_ID `6gawhnCjFjQtu2SaTzQio`, `out/` refreshed) and verified by
  CDP screenshot (`TXT-032E-panel-removed.png`: no Preset/Words/Styles/
  Colors/Stroke/Shadow bar). Identity re-frozen on the rebuilt artifact.

## Lifecycle disposition

TXT-032 (multi-layer stroke defect lifecycle A–E): **closed with
qualifications** — implementation correctness PASS on native/export/
browser-dock; cards PARTIAL at tile scale; visual inspection PARTIAL
(no human-independent inspector); performance PARTIAL (component-level
measured, temporal app-level not reproducible). B1, B2, N2, N3/N4 and
full-workstream certification remain open items outside TXT-032.
