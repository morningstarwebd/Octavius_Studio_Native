# TXT-034 — B1 browser control qualification (font-size + fill)

Baseline frozen at `c42b18b64508` (ledger 283); slice identity
`3407fb16bb50` after contract freeze. Served the preserved production
build (BUILD_ID `6gawhnCjFjQtu2SaTzQio`, `next start` :3100) — **no
rebuild performed**; artifact snapshot recorded before any drive in
`evidence/TXT-034-artifact-preservation.json`. Qualification only: no
product source, test-expectation, golden, or TXT-032 changes (identity
diff vs baseline = `tools/text-subtitle-qc/contracts.json` only).

## Attempt 1 (harness failure, preserved)

Single-attempt seed was overwritten by app autosave before reload
(known TXT-029 race pattern); all drive steps correctly refused to
proceed without verified selection. Preserved as
`evidence/TXT-034-attempt1-01-seeded-selected.png`,
`TXT-034-attempt1-05-after-reload.png`, `TXT-034-attempt1-b1-probe.json`.
Not a product defect: no source change, retry succeeded on same build.

## Attempt 2 — actual drives (CDP browser input, fresh profile)

Seed retry loop stuck on attempt 2: caption clip `B1`, fontSize 80,
color `#FF0000`, `__effectsMigratedV1=true`.

**Selection verified before editing:** dock word `B1` computed 28px
`rgb(255, 0, 0)`; Size input (`aria-label "Font size"`) value `80`;
Fill row value `#FF0000`; storage type caption, marker true.

| Interaction | Drive (actual CDP input) | Canonical storage after | Dock rendering after |
|---|---|---|---|
| Size increment | Plus icon button click (`text-section.tsx:468-476`) at (1455,579) | fontSize 80 → **81** | — (polled storage) |
| Size decrement | Minus icon button click (`text-section.tsx:446-457`) at (1355,579) | fontSize 81 → **80** | — (polled storage) |
| Size typed entry | Font-size NumericField click, Ctrl+A, insertText `96`, Enter (`text-section.tsx:458-467`, `numeric-field.tsx:141-156`) | fontSize → **96** | word 34px; ratio vs seed 1.214 (expected 1.2; integer rounding of `round(fontSize*scale)`, `caption-preview.tsx:82-83`) |
| Fill colour | Fill row click opens popover (`colors-section.tsx:168-177`); hex `#ff0000` clicked, Ctrl+A, insertText `00FF00`, Enter submits pending (`color-control.tsx:49-65,108-118`), **OK** commits (`colors-section.tsx:50-53,104-118`) | color `#FF0000` → **`#00ff00`** | word `rgb(0, 255, 0)`, 34px |
| Reload read-back | `Page.navigate` reload, re-select clip in dock | fontSize **96**, color **`#00ff00`**, marker true (persisted) | Size input `96`, Fill row `#00ff00`, word 34px `rgb(0, 255, 0)` — identical to pre-reload |

Chain traced per edit: control → `onPropertyChange("fontSize"|"color", …)`
→ `dispatchToAll(updateDetails)` → persisted `acs_project_v1` → dock
computed style. Every step above was polled from storage and/or dock
computed values, not inferred.

## Screenshots (1600×1000, inspected: 03 + 05 directly)

| File | SHA-256 (16) | Shows |
|---|---|---|
| `TXT-034-01-seeded-selected.png` | `D32D46DAD8323153` | Seeded red `B1` selected in dock |
| `TXT-034-02-after-size.png` | `FCA82ADC63C35FDF` | After typed size 96 |
| `TXT-034-03-fill-popover-open.png` | `33B810ECB12233FF` | Fill popover open, Hex `#ff0000`, red `B1`; Fill row `#FF0000` |
| `TXT-034-04-after-fill.png` | `55090053BA335E89` | After OK commit |
| `TXT-034-05-after-reload.png` | `DA77B98FCF5873BB` | Reloaded: green `B1`, Size `96 px`, Fill `#00ff00` |

Probe log: `evidence/TXT-034-b1-probe.json`
(SHA-256 `CE117A30CAD74AD1…`). Probe script: Temp
`cdp_txt034_b1.mjs` (TXT-032D/029 skeleton adapted).

## Regression evidence

- TS suites (`text-canonical-writers`, `legacy-migration`,
  `caption-selection-targets`, `header-shorthand`): **37/37 pass**.
- `tsc --noEmit`: exit **0**.
- Golden spec SHA-256 `75EC58B513971BC4…` and certification
  `final.mp4` `FB9FA8445C0B6A5B…` — unchanged (no regeneration).
- No genuine application defect found; stop-condition not triggered.

## Dimension verdicts (independent)

| Dimension | Verdict | Basis |
|---|---|---|
| source | PASS | No source changes in slice; identity diff = contracts only |
| unit | PASS | 37/37 TS suites + tsc exit 0 |
| contract | PASS | QC gate (see ledger) |
| runtime | PASS | All four drives (plus/minus/type/fill) actually driven via CDP input; storage polled per step; reload read-back identical |
| visual | PASS (dock, browser build) | Screenshots 01–05 preserved with hashes/dims; 03/05 inspected directly. Monitor surface NOT TESTED in this slice (B2 separate, TXT-036) |

## Limitations (not promoted)

- CDP `Input.dispatchMouseEvent`/`insertText` is browser-input
  evidence, **not** OS-pointer or native-GUI evidence. Tauri GUI
  remains NOT TESTED here (TXT-035).
- Single canonical caption fixture (`B1`, plain word behaviour, no
  gradient/per-word overrides). Other modes inherit the same dispatch
  path but were not driven in this slice.
- Performance not measured (global `performance` dimension NOT TESTED
  in TXT-034; TXT-038 protocol separate).
- B2 (browser monitor), N2 (timed colour — confirmed by D2, no code),
  N3/N4/Tauri GUI explicitly out of scope and untouched.
