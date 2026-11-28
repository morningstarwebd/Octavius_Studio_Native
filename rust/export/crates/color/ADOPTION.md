# ner-color — adoption provenance

## Source

All modules in this crate are a direct port of FilmCraft's `crates/color`
crate (commit present in `filmcraft-main/` in this repository), which is
dual-licensed `MIT OR Apache-2.0` (`filmcraft-main/LICENSE-MIT`,
`filmcraft-main/LICENSE-APACHE`).

No bridge, wrapper, subprocess or external adapter is involved: the code is
compiled directly into Octavius.

| Donor file | Octavius file |
|---|---|
| `crates/color/src/lib.rs` | `src/lib.rs` |
| `crates/color/src/grade.rs` | `src/grade.rs` |
| `crates/color/src/log.rs` | `src/log.rs` |
| `crates/color/src/spaces.rs` | `src/spaces.rs` + `src/spaces_tests.rs` |
| `crates/color/src/transform.rs` | `src/transform.rs` + `src/transform_tests.rs` |
| `crates/color/src/lut.rs` | `src/lut/{mod,cube,threedl,tests}.rs` |
| `crates/render/src/effects.rs:962-1027` (curve math) | `src/curve.rs` |
| `builtin.rs` is new Octavius code (no donor equivalent) | `src/builtin.rs` |

Files were split only to satisfy Octavius's 400-line file limit; formulas,
constants, wire ids, labels, error messages and tests are unchanged. The two
additional rows record that the monotone-curve math came from FilmCraft's
*render* crate, not its colour crate, and that the Input-LUT wire table is
Octavius-authored because the donor deliberately refuses MOGRT/foreign LUTs.

## Wiring into Octavius (not a dead crate)

Phase 2 — Input LUTs:
- `src/builtin.rs` is the single owner of the persisted Input-LUT wire values.
  Only curves FilmCraft actually implements are active; unsupported legacy
  values (`sony-slog2`, `red-log`, `red-log3g`, `fuji-flog`) keep their stable
  slot but resolve to no transform — no silent approximation.
- `ner-evaluation` encodes the string select into an f64 slot via the existing
  `effect_eval/bridges.rs` string-select bridge; `EffectParams.lumetri_input_lut`
  stays `f32` so the struct remains `Copy`.
- `ner-renderer::lumetri` builds a donor `InputTransform` once per frame and
  converts log footage to display Rec.709 in the real pixel path.
- UI option lists (TS `model.ts`, `basic-section.tsx`, Rust `lumetri_registry.rs`)
  now offer only donor-backed curves, plus LogC4 and Apple Log.

Phase 3 — Tone curves:
- `src/curve.rs` ports the donor Fritsch–Carlson monotone-cubic LUT and periodic
  hue curve. `ner-renderer::lumetri::rgb_curve_lut` uses it for the master and
  RGB channels, replacing the old piecewise-linear evaluator.

The renderer's sRGB transfer/luma helpers now re-export from `ner-color`
(`renderer/src/vendor/color.rs`), so there is one colour-science authority.

## Behaviour preserved

- 8 camera log curves (S-Log3, V-Log, CLog2/3, LogC3/4, Apple Log, D-Log).
- 16 colour spaces / 10 gamuts / 3 working spaces / 5 transfer functions.
- PQ (ST 2084), HLG (BT.2100), BT.2390 EETF tone mapping, ACES-style gamut compression.
- SDR/PQ/HLG `GradeSpace` encode/decode, HDR white normalisation, speculars above 1.
- `.cube` (1D/3D/shaper) and `.3dl` parse/write, tetrahedral interpolation.
- `DecodeTable`, `InputTransform`, `OutputTransform`.

## Deliberately NOT adopted

- DJI D-Log M: the donor does not implement it because DJI has not published
  the formula (only conversion LUTs). No placeholder is added here.
- Donor's GPU LUT path is 3D-only; 1D shapers remain CPU-side. GPU adoption is
  a separate phase and is not claimed here.

## Engineering posture

The crate carries the donor's fail-closed lint:
`#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used,
clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable))]`.
All 26 donor tests are ported verbatim as parity evidence (30 total with the
new builtin/curve modules).

## Remaining work (not claimed)

- GPU Lumetri WGSL now implements the monotone curve and is byte-exact against
  the CPU path on the golden test; the Input LUT, however, has no GPU stage and
  such frames are routed to the CPU compositor (`renderer/src/pipeline.rs`).
- FilmCraft's scopes (`crates/scopes`) and audio DSP (`crates/audio-dsp`) have
  not been ported in this phase.
- Creative `look` / `colorSpace` / `intensity` remain state-only; they were not
  wired here.
- `.cube`/`.3dl` parsing is available in `ner-color` but no UI/library path
  loads user LUT files into the renderer yet; only the built-in log curves are
  wired.
