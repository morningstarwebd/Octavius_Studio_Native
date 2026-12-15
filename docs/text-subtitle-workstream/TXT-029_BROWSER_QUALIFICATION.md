# TXT-029 — Browser rendering qualification (report)

Qualification-only slice: no source, migration, native, export or golden
changes. Discrepancies are documented below, never adjusted to force a PASS.

## Identity and method

- Frozen baseline: identity `ac1e665169ff` (128 files, BUILD_ID
  `pV_xUTIB_ZIUWzPg3GrrM`, HEAD `1b45ba323787`, ledger 203, first-120 prefix
  unchanged, golden spec SHA-256 `75EC58B5…CD7C2`). Slice freeze recorded as
  `27696dfec96d` (only `contracts.json` moved).
- Browser surface: production build `pV_xUTIB_ZIUWzPg3GrrM` (TXT-028 build,
  source-identical for `apps/editor-ui` at freeze; no rebuild) served on
  port 3100, driven by CDP (Edge headless, port 9342) — browser-input
  evidence only, never OS-pointer verification.
- Three probes: main (`TXT-029-probe.json`), retry (`TXT-029-retry.json`),
  retry2 (`TXT-029-retry2.json`). Expected values were computed independently
  from fixture constants before comparison (canonical caption glow
  `min(blur,14)*intensity+spread`, passes r and r×0.4; D1 stroke
  `0.06 × 32 = 1.92px`).

## Results by section

### A — Migrated-clip editing

| Edit | Expected | Observed | Verdict |
|---|---|---|---|
| Font size `+` (dock) | 32 → incremented | Control not located (main); retry/retry2 never reached selected state | NOT DRIVEN (harness) |
| Fill hex → `#00FF00` | `details.color` updates | No hex input reached (selection failure in retries) | NOT DRIVEN (harness) |
| Horizontal-bar stroke 1.92 → 6 | `effects.stroke.layers[0].width = 6`, other layer data preserved | Storage read-back: `{"width":6,"color":"#000000","opacity":1}`; bar shows `6` / `#000000` | PASS |

### B — Persistence / reopen ×2

Post-edit state (stroke 6, glow canonical, `blur:2`, `borderWidth:0`,
`__effectsMigratedV1:true`) is semantically identical after two full
navigations (`stable12=true`, `stable23=true`). Marker prevents
re-migration; no drift. **PASS.**

### C — Preview surfaces

- Dock computed (post-migration, fontSize 32): textShadow
  `rgb(160,216,62) 0px 0px 14px, rgb(160,216,62) 0px 0px 5.6px`
  (= min(18,14)×1+0 = 14, ×0.4 = 5.6), `-webkit-text-stroke: 1.92px
  rgb(0,0,0)`, font Inter-Bold/700. **Exact PASS.**
- Monitor: playhead parked mid-clip (timecode `00:00:02:15 / 00:00:05:00`);
  monitor crop non-black pixels = 106 / 121900 (≈ timecode artefact). The
  browser build has no text renderer on the program monitor — monitor text
  is **NOT TESTED** in this environment (pre-existing TXT-018 finding,
  unchanged; see discrepancy B2).

### D — Animations across timestamps

- Gallery: 12 preview cards discovered; first 4 sampled over a 400 ms window
  showed no style variation (inconclusive in that window; see B5).
- Preset apply: first preset card applied → storage read-back
  `animations.in.name = "softFocus"`, `animDurationMs = 400`. **PASS**
  (corpus-name read-back; browser stores the name — motion evaluation is the
  Rust template path qualified in TXT-022, not re-proven here).

### E — Typography/effects grid

Seeded canonical clip (80px Inter italic 700, letterSpacing 2px, red fill;
shadow 2/3/4 black 0.5; glow blur10 intensity1 spread2 green 0.8; 2-layer
stroke blue 3px / yellow 6px). Dock computed observed:

- textShadow: `rgba(0,0,0,0.5) 2px 3px 4px, rgba(0,255,0,0.8) 0px 0px 12px,
  rgba(0,255,0,0.8) 0px 0px 4.8px` — shadow exact; glow
  min(10,14)×1+2 = 12, ×0.4 = 4.8 exact. **PASS.**
- Stroke: `3px rgb(0,0,255)` — first layer only (TS single-slot `text-stroke`
  slot). Expected as-is under known D2 (TS stroke single-slot limitation);
  not a new discrepancy. **PASS (known D2 behaviour).**
- Font Inter/700/italic, letterSpacing `2px`, colour `rgb(255,0,0)` exact.

### F — Pixel measurements (captures, Pillow)

| Capture | Measurement |
|---|---|
| `TXT-029-monitor-retry.png` | monitor non-black 106 / 121900 px |
| `TXT-029-monitor.png` | monitor non-black 2972 / 121900 px (timecode artefact region) |
| `TXT-029-typography-grid.png` dock | red core 84 px; strict green halo 14 px |
| `TXT-029-dock-migrated.png` dock | glow-green 124 px |

Glow is measurably rendered in the dock on both fixtures. All captures are
agent-inspected only; no independent visual inspection.

## Screenshots (SHA-256 prefixes, preserved in `evidence/`)

| File | Bytes | SHA-256[:16] |
|---|---|---|
| TXT-029-dock-migrated.png | 122886 | 79D72C12720193FB |
| TXT-029-after-edits.png | 117054 | 612E4B751EA72F3D |
| TXT-029-typography-grid.png | 118701 | B84CEBD43F8AC477 |
| TXT-029-presets.png | 121057 | E6BBC35486F106C0 |
| TXT-029-monitor.png | 118419 | B673E39EFCEDA106 |
| TXT-029-monitor-retry.png | 98983 | 152B4FD756C033D6 |
| TXT-029-retry-seeded.png = TXT-029-retry-edited.png = TXT-029-retry2-selected.png | 97393 | BC55E58F197F5FAC |

The three retry captures are byte-identical: all show the unselected
"Select a caption clip to edit subtitles" state (see B1).

## Gates

- Focused TS (legacy-migration, header-shorthand, text-canonical-writers,
  clip-compat-layers): **40/40 pass**.
- `tsc --noEmit`: exit 0.
- Golden: spec hash unchanged `75EC58B513971BC4A8DD742543C17CBB5AFB5D66C77037AF66256A54C28CD7C2`;
  `cargo test -p integration-tests --test caption_template_suite_resolves` ok.
- QC gate `--slice TXT-029`: **PASS** (regressions=0, unresolved=0).
- `check --slice TXT-029` scope: FAIL — structural (whole uncommitted tree
  vs HEAD: all prior slices + external files; see B3/B4). TXT-029-attributable
  changes are confined to allowed paths (`docs/**`, `tools/**`).
- Certification fixtures: not modified by this slice (TXT-025 state preserved).

## Discrepancies

- **B1 — fontSize/fill UI edits not driven.** Main probe could not locate the
  dock `+` button / hex input by DOM heuristics; retry and retry2 probes
  failed to reach clip-selected state (4 selection attempts, dock word never
  present; captures byte-identical unselected state). This is a harness
  reliability limit, recorded as NOT DRIVEN — not a product PASS. Those
  controls' behaviour remains covered at unit dimension (TXT-028) only.
- **B2 — browser monitor renders no caption text.** Mid-clip playhead monitor
  ≈ 106 non-black px. Browser monitor qualification is limited to the dock
  preview; monitor text stays NOT TESTED (no TS monitor text renderer).
- **B3 — mid-slice external source movement.** During the slice, non-TXT-029
  work modified/created 5 files (17:19–17:21 local):
  `menu-adoption/actions.ts`, `catalog.ts`, `useMenuAdoptions.tsx`,
  `menu-bar.tsx`, `tests/menu-adoption.test.ts`. `verify-build-id` therefore
  FAILs against the slice freeze at close. The subtitle-relevant sources are
  untouched (identity diff confined to those 5 files), the served production
  build predates the edits, and `tsc` is clean including the new files.
  Identity rebuilt at close: `eec0998eea9d` (132 files; diff vs TXT-028
  close confined to the 5 B3 files + `contracts.json`), verify PASS.
- **B4 — scope check structural FAIL** (see Gates). Not caused by TXT-029.
- **B5 — animation card sampling inconclusive.** 4 cards static over a short
  window; loop/settle behaviour not characterised. Preset read-back PASS is a
  storage-shape result, not motion evidence.

## Dimension verdicts (kept separate)

| Dimension | Verdict | Basis |
|---|---|---|
| Source | PASS | No TXT-029 source changes; external diff confined to B3 files |
| Unit | PASS | 40/40 focused TS |
| Contract | PASS | Golden untouched (hash), QC gate PASS, certification untouched |
| Integration | PASS | Load-time migration + autosave + reopen×2 in real app |
| Browser runtime | PARTIAL | Dock computed/edit/persistence proven; fontSize/fill NOT DRIVEN; monitor not a text surface; animation motion not tested |
| Visual | PARTIAL | Agent-inspected captures + pixel measurements; independent inspection pending |
| Native | NOT TESTED | No Tauri/native session run |
| Export fidelity | NOT TESTED | No export run in this slice |
| Performance | NOT TESTED | — |

## Open items (unchanged, need separate authorisation)

TXT-030 native rendering qualification; TXT-031 export fidelity; TXT-032
full lifecycle campaign. Known limitations carried forward: D2 TS stroke
single-slot, B1 fontSize/fill browser-drive gap, B2 monitor text surface,
D5–D15/N-series remainder.
