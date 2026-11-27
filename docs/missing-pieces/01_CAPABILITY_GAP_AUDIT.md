# 01 — Capability gap audit: FilmCraft vs Octavius

Read-only comparison performed before any code was changed. Paths are relative
to each repository root unless stated. Counts marked "verified" were re-measured
directly from source, not inferred.

## 1. Executive verdict

| Subsystem | More mature implementation | Reason |
|---|---|---|
| Audio DSP algorithms | **FilmCraft** (slight edge) | 49 real DSP effects, analytic filter design (757-line `design.rs`), BS.775 channel matrices, BS.1770 loudness validated against an ffmpeg oracle. |
| Audio UI / graphs / probing | **Octavius** | 1,748-line graph panel, 15 native curve probes, live parameter writes, range effects, ~4,379 lines of Rust audio integration tests. |
| Colour science & colour management | **FilmCraft (decisively)** | 2,228-line `color` crate with published-spec math, HDR PQ/HLG, BT.2390, ACES gamut compression, 8 log curves, 16 colour spaces, `.cube`/`.3dl` LUTs. Octavius had no colour-science crate at all. |
| Lumetri pixel grading | **FilmCraft** | 60 parameters, HDR-accurate tests, Oklab Apply-Match solver, 16 presets, 8 looks, median-filter refine. |
| Colour curves | **FilmCraft** | Monotone-cubic 1,024-entry LUT + periodic hue LUT + HDR curve range; Octavius had piecewise-linear ≤8 points. |
| Scopes | **FilmCraft (depth) / Octavius (breadth)** | FilmCraft: 5 kinds, HLS vectorscope, HDR axis, 8 presets, numeric agent API. Octavius: 4 real native scopes + false-color + 6-up UI + Tauri command, but static CIE scope and synthetic seed data. |
| Animation/keyframe curves | **Roughly tied** | FilmCraft: 7 interpolation modes + cubic-bezier solver. Octavius: 39 easing presets compiled to WASM with golden parity tests. |

## 2. Audio effects

### 2.1 Verified counts

| Measure | FilmCraft | Octavius (before adoption) |
|---|---:|---:|
| DSP registry effects | **49** (46 `entry!` + 3 explicit routing effects) | **44** native DSP kinds |
| Project-level effect definitions | 55 (`crates/project/src/effect/audio.rs`) | 46 TS `AudioEffectDef`s |
| `#[test]` markers in DSP crate | **≈122** across `audio-dsp/src` | ~4,379 lines of Rust integration tests |
| Stub / TODO markers in DSP | **0** (`deny(clippy::todo, unimplemented)`) | 1 hard stub (WSOLA time-stretch) + 2 dead controls + 8 kinds excluded from live streaming |
| Graphical curve probes | ~12 analytic responses, 6 in editor | 15 native curve probes |

### 2.2 What FilmCraft had that Octavius did not

- Full **9-band parametric EQ** DSP (`parametric_eq_full`, 24 dB/oct slopes) — Octavius had 7 bands. (Caveat: in FilmCraft the user-facing `parametric_eq` maps to `simple_eq`, so the full PEQ is unreachable from the UI — a donor wiring defect, not an advantage.)
- **Convolution reverb** with 7 generated impulse responses and uniformly partitioned overlap-save.
- **`ducking.rs`** (229 lines) plus an Essential Sound command that generates volume keyframes. No chainable ducking effect in Octavius.
- **`sync.rs`** GCC-PHAT audio sync (505 lines) and **`remix.rs`** beat-splice engine (859 lines) — whole features, absent in Octavius.
- Discrete `invert` / `swap_channels` / `fill_left` / `fill_right` / `stereo_expander` DSP effects (Octavius bundles several into "Stereo Tools").
- Audio transitions as DSP: constant-power, constant-gain, exponential fade (Octavius had timeline fade-curve UI).
- Richer presets: 8 EQ + 7 reverb + 21 Essential Sound presets (Octavius: 9 audio presets + 6 rack recipes).
- **ffmpeg `ebur128` loudness oracle** (`audio-dsp/tests/loudness_oracle.rs`) with M/S/I/LRA/TP tolerances.

### 2.3 What Octavius had that FilmCraft did not

- Chainable **Normalize (Peak)** and **Loudness Normalize (LUFS)** effects.
- First-class **Spectrum Analyzer** and **Loudness Meter** analysis tools with a live tap.
- **Range effects** — non-destructive time-windowed effects with equal-power crossfades (`range_effects/mod.rs`, 214 lines).
- **Live parameter writes** to a running preview session (`audio-param-sync.ts`, frame-coalesced).
- A larger, more honest graph surface: native probe curves vs explicitly labelled "MODEL" graphs.

### 2.4 Audio maturity ranking (files/functions)

**FilmCraft, most mature:** `audio-dsp/src/loudness.rs` (693 lines, 14 tests + oracle), `design.rs` (757), `effects/filters.rs::scientific_filter`, `effects/dynamics.rs`, `effects/multiband.rs`, `effects/eq.rs`, `src/channels.rs`, `render/src/audio_fx.rs`.

**Octavius, most mature:** `audio/src/rack/builder.rs` (596), `dynamics.rs` (633), `modulation_and_filters.rs` (802), `rack/adopted/` (~1,168 lines, 11 FilmCraft ports), `probe.rs` (436), `automation.rs` (428).

**Known donor defects (so they are not re-adopted):** user `parametric_eq` renders only 3 bands because of an unreachable mapping; `gate` DSP is orphaned; `hard_limiter.lookahead` and `loudness_radar.target` are dead parameters; `speech_enhance` is DSP, not ML.

## 3. Colour grading, curves and scopes

### 3.1 Verified counts

| Measure | FilmCraft | Octavius (before adoption) |
|---|---:|---:|
| Colour-science crate | 2,228 lines / 26 tests | **none** |
| Camera log curves | 8 implemented | 12 UI options, **10 inert natively** (no `.cube` reader) |
| Colour spaces / gamuts / working spaces | 16 / 10 / 3 | HUD "ACEScg" with no consumer |
| LUT formats | `.cube` (1D/3D/shaper) + `.3dl`, tetrahedral CPU + GPU 3D | **none** |
| Lumetri parameters | 60 | 38 scalar clamps; ~10 state-only |
| Colour curves | 9 tone curves + HDR range, PCHIP 1,024-entry LUT | 9 channels, piecewise-linear ≤8 points; global curves scalarised |
| Scopes | 5 kinds, 4 waveform + 3 parade + 2 vectorscope types, 8 presets | 4 real native + 1 browser-only + 1 static + synthetic seed |

### 3.2 What FilmCraft had that Octavius did not

- **Colour management pipeline**: PQ/HLG transfer functions, `GradeSpace` nit↔signal, BT.2390 EETF, ACES-style gamut compression, `InputTransform` / `OutputTransform`, cached renderer `colorman`. Octavius had only sRGB transfer and Rec.601/709 luma.
- **8 camera log curves** with published code-value tests (S-Log3, V-Log, CLog2/3, LogC3/4, Apple Log, D-Log). Octavius's Input LUT selector was persisted state with no pixel path.
- **LUT parsing/application**: `.cube` and `.3dl`, tetrahedral interpolation, GPU 3D LUT shader, 16 built-in LUTs, LUT library commands.
- **Lumetri extras**: HDR white/specular, `curves_hdr_range` (100–10,000 nits), Faded Film, Sharpen, Vibrance, split toning, **Apply Match** (Oklab damped Gauss–Newton solve in `color_match.rs`, 439 lines), 16 presets, 8 procedural looks, HSL Refine with median filter and blur plane, colour-bar vector targets and skin-tone line.
- **Scopes**: HLS vectorscope, HDR PQ axis, 8 layout presets, numeric `scopes.read` agent API, documented <3 ms performance budget.

### 3.3 What Octavius had that FilmCraft did not

- **False Color scope** UI (FilmCraft has no false-color scope).
- Dual **native + browser scope computation** with a registered Tauri command, 6-up grid, floating scopes panel and revision caching.
- **39 easing presets** compiled Rust→WASM with golden parity tests.
- RAF-synced Lumetri parameter bridge (~30 Hz) and an engine-facing grading-bridge flatten layer.
- A CPU **and** WGSL Lumetri twin.

### 3.4 Maturity ranking (files/functions)

**FilmCraft:** `crates/color/src/*` (`lib.rs` 334, `spaces.rs` 382, `transform.rs` 456, `lut.rs` 593, `log.rs` 303, `grade.rs` 160); `render/src/effects.rs` Lumetri (~1,295); `render/src/color_match.rs`; `scopes/src/*` (1,215 lines); `gpu/src/lut.rs` + `lut.wgsl`.

**Octavius (before adoption):** `renderer/src/lumetri.rs` (725) + WGSL twin; `effects/src/color_matrix.rs` (956); `octavius-core/src/scopes.rs` (190); `curves`/`curves-wasm`.

**Octavius immaturity inventory (before adoption):** state-only controls (`inputLut`, `creative.look`, `creative.colorSpace`, `creative.intensity`, `comparisonView`, `faceDetection`, `hsl.showMask`, `hsl.colorOrGray`); static CIE gamut scope; synthetic scope seed; dead PCHIP LUT generator with zero consumers; hard-coded spline dock; orphaned section panels; no ACES/OCIO and no `.cube` application.

## 4. Bottom line used to choose the work

The decisive missing capability was **colour science**: a whole spec-backed crate with LUT I/O and HDR transforms, absent in Octavius. That is why the adoption was sequenced colour-first. Audio DSP gaps were left for a later phase because Octavius already had real native DSP for the large majority of effects and better live-preview wiring; its gaps are narrower (ducking, full PEQ wiring, sync, oracle parity) than the missing colour foundation.
