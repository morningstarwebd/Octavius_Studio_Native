# TXT-031 — Export fidelity qualification (report)

Qualification-only slice: actual exports were produced and inspected; no
migration, renderer, export-pipeline, golden or unrelated source changes.
Tauri GUI behaviour is never inferred from library/export renders.

## Identity and method

- Frozen baseline: TXT-030 close identity `ee76aa89b293` (148 files,
  BUILD_ID `pV_xUTIB_ZIUWzPg3GrrM`, ledger 218, golden `75EC58B5…CD7C2`).
  Slice freeze `d4142e519017`; snapshot
  `evidence/TXT-031-baseline-identity-ee76aa89b293.json`.
- Harness: probe crate `tools/text-subtitle-qc/txt031-export-probe/`
  (allowed path; no pipeline edits) calling the canonical export boundary
  `ner_runtime::run_export_job` (preflight → evaluate → CPU render →
  ffmpeg libx264 encode → mux → ffprobe validate → atomic promote).
- Fixtures (snapshot identity preserved per-fixture as `*.snapshot.json`):
  640×360, 30 fps, 5000 ms / 150 frames, black background —
  `f1-migrated` (TXT-029 migrated canonical caption),
  `f1-softfocus` (same + `animations.in.name=softFocus`, `animDurationMs=400`),
  `typo-grid` (TXT-029 grid), `f1-audio` (F1 + generated 440 Hz sine WAV clip).
- Exact commands:
  `cargo run --offline` in `tools/text-subtitle-qc/txt031-export-probe`
  (first online attempt failed on crates.io DNS; offline cache used —
  recorded in `evidence/TXT-031-export-run.log`), then Python
  ffprobe/ffmpeg-decode/Pillow analysis (`txt031_analyze.py`, this slice).
- Expected values were established independently **before** measuring
  exports: TXT-029 browser dock values, TXT-030 library-render values, and
  the stroke contract in `specs/canonical-text-schema/CONTRACT.md:46`
  (`effects.stroke.layers[0]` when enabled — first eligible layer).

## Export executions

| Fixture | Exit | Frames | MP4 bytes | ffprobe |
|---|---|---|---|---|
| f1-migrated | 0 | 150 | 6233 | mov/mp4, h264 640×360@30, 5.000 s, video only |
| f1-softfocus | 0 | 150 | 10578 | mov/mp4, h264 640×360@30, 5.000 s, video only |
| typo-grid | 0 | 150 | 7588 | mov/mp4, h264 640×360@30, 5.000 s, video only |
| f1-audio | 0 | 150 | 130201 | + AAC stereo 48 kHz stream, 4.967 s |

Two harness faults were found and fixed in the probe only (settings
width/height 0 → panic; ffmpeg PATH resolution) — no pipeline changes.
Job `durationMs` in the manifest is wall-clock (11.8–25.7 s per export,
first run slowest); container durations above are ffprobe-measured.
Audio integrity (f1-audio): volumedetect mean −21.1 dB, max −17.8 dB,
477184 samples — non-silent, integral (level is gain-staged below the
full-scale sine source; documented, not normalised away).

## Decoded-frame results (ffmpeg decode, Pillow measures)

### Static migrated effects (f1-migrated, f1-audio identical video)

- t=0/100/200/400/1000/2500/4900: non-black 576–578 px, `#A0D83E` core
  95 px, greenish halo 320–332 px; t=0 vs t=2500/4900 diff = **0 px**
  (encode-stable static). PASS vs TXT-030 library structure (active-colour
  core + glow present; white base fill is the browser-dock state — N2).
- Audio variant video frames measure identically (audio does not perturb video).

### Animation (f1-softfocus) — B5 export side

| t (ms) | 0 | 100 | 200 | 400 | 1000 |
|---|---|---|---|---|---|
| non-black px | 0 | 137 | 287 | 572 | 577 |
| diff vs settled (>24/ch) | 873 | 873 | 568 | **0** | — |

Settled frame (t=400 onward) vs f1-migrated export @1000: **0 px differing**
— the exported settled animation frame is encode-identical to the static
export. Animation progression and settle exactly as independently expected.

### Typography grid — stroke contract (N1)

Exported pixels: red core 576 px `(255,0,0)`-exact ✓; green glow strong
(958 greenish px) ✓ present; **yellow (second layer) 57–58 px visible;
blue (first layer) 0 px**. Established intended contract
(`CONTRACT.md:46`, evaluation `word_resolve.rs:511` first-layer rule, render
IR carries all layers `text_render_ir/builder.rs:627` with later wider
layers painted over earlier narrower ones) expects the first layer to
surface. Export therefore **deviates from the intended stroke contract** —
same observed behaviour as TXT-030 library render, now confirmed on the
export surface. No expected value was adjusted; N1 remains open and is the
reason the export dimension is PARTIAL, not PASS.

## Cross-surface comparison (identical effect values)

| Surface | F1 core | F1 glow | Grid stroke |
|---|---|---|---|
| Browser dock (TXT-029) | white base fill | CSS stack 14/5.6 px | blue first-layer 3px |
| Native library (TXT-030) | `#A0D83E` active | halo ~19px beyond core (HD) | yellow last-layer; blue 0px |
| Export MP4 (TXT-031) | `#A0D83E` active (95px) | greenish 332px @640×360 | yellow 57px; blue 0px |

Export matches the native library render structurally (same evaluation +
renderer core); it does not match the browser dock on timed colour (N2) or
multi-layer stroke (N1). Library/export agreement is **not** Tauri GUI
evidence (N3/N4 unchanged).

## Gates

- Focused TS 40/40 PASS; `tsc --noEmit` exit 0.
- Golden `caption_template_suite_resolves` ok; spec hash unchanged.
- QC gate TXT-031 PASS (regressions=0); `check` scope FAIL structural (B4,
  kept separate).
- Certification fixtures untouched: hashes identical to slice start
  (manifest `C4D1D9E9…`, frame-019 `90BED695…`, final.mp4 `FB9FA844…`).

## Discrepancy disposition

| ID | Disposition |
|---|---|
| B1 fontSize/fill | Open, unchanged (no runtime has driven them) |
| B2 monitor | Open: browser no-text stands; native app surface unproven (N3) |
| B3 freeze exception | See close record (identity diff at close) |
| B4 scope vs gate | Stands separate (gate PASS / scope FAIL structural) |
| B5 animation | **Export side resolved** (ramp + settled identity). Browser motion still NOT TESTED |
| N1 stroke layers | **Confirmed on export surface** vs `CONTRACT.md:46` first-layer contract. Open |
| N2 timed core colour | Documented surface-semantics difference (dock base vs timed active). Unclassified |
| N3 libclang / N4 stale frontend | Unchanged; GUI leg still blocked |

## Dimension verdicts (kept separate)

| Dimension | Verdict | Basis |
|---|---|---|
| Source | PASS | No source/pipeline edits (probe harness in allowed `tools/` only) |
| Unit | PASS | TS 40/40; tsc clean |
| Contract | PASS | Golden untouched; gate PASS; certification hashes unchanged |
| Integration | PASS | Full `run_export_job` pipeline executed 4× end-to-end (preflight→promote) |
| Browser | PARTIAL | Carried TXT-029 verdict; no new browser run |
| Native | PARTIAL | Carried TXT-030 (library proven; GUI NOT TESTED) |
| Visual | PARTIAL | Agent-inspected exported crops + measures; independent inspection pending |
| Export | PARTIAL | Containers/streams/durations exact; static + animation + settled + audio proven; **N1 stroke-contract deviation** (blue first layer absent) |
| Performance | NOT TESTED | Wall-clock timings observed only (11.8–25.7 s/job); no perf criteria qualified |

## Evidence hashes (SHA-256[:16], `evidence/txt031-export-out/`)

| File | Bytes | Hash |
|---|---|---|
| manifest.json | 871 | BDB93000981D47BE |
| f1-migrated.mp4 | 6233 | E7DEE9CA2199BD7F |
| f1-softfocus.mp4 | 10578 | C70E9E83BEC9737E |
| typo-grid.mp4 | 7588 | 159ED7AF8B791E7D |
| f1-audio.mp4 | 130201 | C0068310E08838CF |
| sine440.wav | 480078 | 5C61C61F629C61DE |
| frames/f1-migrated-t1000.png | 4379 | 79565F9AAEB49CD3 |
| frames/typo-grid-t1000.png | 4990 | 063C59BC170C7D41 |
| frames/f1-softfocus-t200.png | 3319 | E3FB6FCD121162A5 |

Per-fixture `*.ffprobe.json`, `*.snapshot.json`, all decoded frames
(7 timestamps × 4 fixtures) and the run log are preserved alongside.

## Open items (unchanged, separate authorisation)

TXT-032 lifecycle campaign; Tauri GUI qualification (needs libclang +
frontend regeneration authorisation); N1 stroke-layer semantics decision;
B1 controls; B2 app monitor surface.
