# 11 — Creative Look native-equivalence audit (Phase A, read-only)

**Status: PHASE A COMPLETE. No code was changed for this audit.**
Continues from [`10_CREATIVE_LOOK_IMPLEMENTATION_PROGRESS.md`](10_CREATIVE_LOOK_IMPLEMENTATION_PROGRESS.md),
where Batch 1 established the canonical `CREATIVE_LOOK_OPTIONS` authority. This
document covers only the five Octavius-specific looks that have no FilmCraft
donor formula: `cinematic`, `vintage`, `vibrant`, `muted`, `high-contrast`.

---

## 1. Audited CSS definitions

Source: `apps/editor-ui/src/features/editor/data/video-effects/categories/color.ts`,
`LUMETRI_COLOR.buildFilter`, creative block **477–524**. `creativeEnabled`
gates the block; `look` is read at **478** and `intensity` at **479**;
`intMult = intensity / 100` is computed at **485** and **never used** — the
look string is pushed at full strength (**522–524**). The module itself says at
**679–683**: "Lumetri is a Rust-first effect: pixels are rendered by the native
engine. The CSS fallback below only feeds the TS evaluation mirror."

| Semantic id | Exact CSS filter string | Line | Operations, in order |
|---|---|---|---|
| `none` | *(no string)* | — | identity |
| `cinematic` | `contrast(1.15) saturate(0.85) sepia(0.12)` | 491 | contrast → saturate → sepia |
| `vintage` | `sepia(0.5) contrast(0.9) saturate(0.8) brightness(1.05)` | 494 | sepia → contrast → saturate → brightness |
| `bw` | `grayscale(1) contrast(1.1)` | 497 | grayscale → contrast |
| `vibrant` | `saturate(1.5) contrast(1.15)` | 500 | saturate → contrast |
| `muted` | `saturate(0.6) contrast(1.1)` | 503 | saturate → contrast |
| `film` | `sepia(0.15) contrast(1.08) saturate(0.85)` | 506 | sepia → contrast → saturate |
| `warm` | `sepia(0.4) saturate(1.2) hue-rotate(-10deg)` | 509 | sepia → saturate → hue rotate |
| `cool` | `hue-rotate(-20deg) saturate(0.9) brightness(1.05)` | 512 | hue rotate → saturate → brightness |
| `high-contrast` | `contrast(1.4) brightness(1.1)` | 515 | contrast → brightness |
| `faded` | `brightness(1.15) contrast(0.75) saturate(0.8)` | 518 | brightness → contrast → saturate |

**Batch 2 targets** (five): `cinematic`, `vintage`, `vibrant`, `muted`,
`high-contrast`. The other four non-identity looks (`bw`, `film`, `warm`,
`cool`, `faded`) already have donor mappings in Batch 1 and are outside this
batch's scope; their visual review remains a separate item.

### Intended visual characteristics (from the CSS values, not from guesswork)

- **cinematic** — modest contrast lift, saturation pulled to 85 %, a light
  warm sepia wash (12 %). Should remain a colour look, not a monochrome one.
- **vintage** — pronounced sepia (50 %), slightly reduced contrast (0.9) and
  saturation (0.8), with a small brightness lift (1.05): warm, faded print.
- **vibrant** — saturation pushed to 150 % with a contrast lift (1.15); no hue
  or tonal shift.
- **muted** — saturation reduced to 60 % with a slight contrast lift (1.1);
  deliberately *not* a lift/compress fade.
- **high-contrast** — strong contrast (1.4) and brightness lift (1.1); no
  colour shift.

---

## 2. Consumer trace — is the CSS path live?

| Path | Role | Live CSS look consumer? | Evidence |
|---|---|---|---|
| `data/video-effects/categories/color.ts:477-524` | Produces the filter string | Producer only | `intMult` unused at 485; string pushed at 522-524 |
| `utils/video-effects-utils.ts:397-430` | `buildEffectStyle` calls `def.buildFilter` at 412 | Mirror; helpers have no external consumers | targeted grep: `mergeEffectFilter`, `splitEffectsByExecution`, `buildCssEffectStyle` used only inside this file |
| `utils/video-effects-utils.ts:65-395` | `processLumetriColor` with its own look switch at 160-206 | **No caller at all** | targeted grep; intensity branch at 199-205 applies the same CSS either way |
| `player/styles/part_02.ts:15,17-20,106,109` | Only DOM `filter:` application of effect styles | **Dead helper** — `calculateContainerStyles` has no callers | grep finds only definition and re-export (`styles/index.ts:10`) |
| `player/scene/native-preview-surface.tsx:88-91,342-348` | Program Monitor | **No** — paints Rust renderer output | "no second, ungraded raster behind it" |
| `player/webgpu-preview-canvas.tsx:6-13,196-198` | Fallback canvas | **No** — idle in the native shell | "Rust owns decode → evaluation → composition → frame generation"; browser shell returns early |
| `apps/desktop/src-tauri/src/commands/preview.rs:281-298,538-600`; `state/render.rs:307-317` | Native frame delivery | **No** | PNG/RGBA delivered from `RenderPipeline` |
| `export/snapshot.ts:136-141` | Snapshot builder | **No** | copies raw `appliedEffects[].params`, never a CSS string |
| `runtime/src/job.rs:1033,1056`; `runtime/src/pipeline.rs:159-163,725-732` | Export | **No** | `eval_engine.evaluate` → `pipeline.render_frame`, the same renderer as preview |

**Conclusion:** the CSS strings are dead preview decoration. Removing them
does not change the visible Program Monitor or any exported frame. More
importantly, the five look IDs are currently **inert in both preview and
export**, because no native code reads `creative.look` or `creative.intensity`
(`evaluation/src/effect_eval/params.rs:179-207` flattens only adjustments,
tints and `tintBalance`; `renderer/src/lumetri.rs:584-628` implements only
those numeric controls). Batch 2 therefore adds real behaviour rather than
changing an existing native look.

---

## 3. Colour domain and insertion point

The CPU Lumetri pass works on **display-encoded 0..1 RGB**: pixels are divided
by 255 at `renderer/src/lumetri.rs:376-378`, the Input LUT converts to linear
and immediately re-encodes with `linear_to_srgb` at **383-388**, and curves and
hue/sat curves operate on those encoded values (**423-497**). The WGSL pass
does the same (`shader.rs:298-300`, curves at **321-335**, hue/sat at
**340-389**).

Approved order is **Basic → Curves → Creative Look**. The correct insertion
point is therefore:

- CPU: after the hue/sat curve block (`lumetri.rs:497`) and before creative
  sharpen (`lumetri.rs:499`).
- WGSL: after the hue/sat curve block (`shader.rs:389`) and before creative
  sharpen (`shader.rs:391`).

This matches the established section order recorded in
`evaluation/src/types/effects/params.rs:748-752` and does not change any
existing output when the look is `none` or intensity is 0.

Because CSS filter functions are defined on sRGB display values, operating at
this point reproduces the intended appearance without introducing a second
colour-management path. No change to Input LUT semantics or output transforms
is needed.

---

## 4. Required native operations and reusable primitives

Each CSS function reduces to a per-pixel operation on display-encoded RGB:

| CSS function | Native operation |
|---|---|
| `brightness(k)` | multiply RGB by `k` |
| `contrast(k)` | affine `(c - 0.5) * k + 0.5` |
| `saturate(k)` | 3×3 CSS saturation matrix (Rec.709 luma weights 0.2126/0.7152/0.0722) |
| `sepia(k)` | 3×3 CSS sepia matrix (identity lerped toward the sepia matrix by `k`) |
| `grayscale(k)` | 3×3 CSS grayscale matrix (luma weights) |
| `hue-rotate(d)` | 3×3 CSS hue-rotation matrix built from `cos/sin(d)` |

Functions compose **left to right** exactly as written in the CSS string;
final output is clamped to 0..1. No intermediate clamp is introduced.

**Reusable Octavius primitives:**
- `ner_color::luma709` (`color/src/lib.rs:262`) and the 3×3 matrix helper
  `spaces::apply3` (`color/src/spaces.rs:127`) for matrix application.
- `ner_color::linear_to_srgb` / `srgb_to_linear` (`lib.rs:191,195`) only if a
  future caller needs a different domain — not needed at the insertion point.
- Existing CPU creative section (`renderer/src/lumetri.rs:584-628`) and WGSL
  creative section (`shader.rs:447-492`) for parity conventions.
- Existing golden infrastructure (`integration-tests/tests/golden_parity_test.rs`,
  `snapshot_lumetri_phase_b` at **943-1020** and `render_frame` at **818-841**).

**New code required:** one `ner-color` module for the pure look math and the
matching WGSL helper functions; two free uniform slots
(`gpu/.../params.rs:70-71`, the padding of `l_hsl_d`, precedent: the HSL
feather already uses slot 69 at `params.rs:124`).

---

## 5. Per-look implementation inventory (planned locations)

| Look | Native operations to implement | CPU location | WGSL location | Known limitation |
|---|---|---|---|---|
| `cinematic` | contrast(1.15), saturate(0.85), sepia(0.12) | new `color/src/look.rs`; called from `renderer/src/lumetri.rs:497+` | new `lc_apply_look` helper in `shader.rs`, called at `shader.rs:389+` | CSS filter functions are defined on 8-bit sRGB; native f32 output will differ by rounding at most |
| `vintage` | sepia(0.5), contrast(0.9), saturate(0.8), brightness(1.05) | same | same | same |
| `vibrant` | saturate(1.5), contrast(1.15) | same | same | `brightness`/`contrast` can exceed 1 before final clamp; must match CSS clamp behaviour |
| `muted` | saturate(0.6), contrast(1.1) | same | same | distinct from `faded`; no lift/compress should be introduced |
| `high-contrast` | contrast(1.4), brightness(1.1) | same | same | highlights will clip at 1; clipping is expected CSS behaviour, must be documented |

The semantic IDs from Batch 1 are unchanged; no numeric index is exposed as an
identity. A numeric selector internal to the shader is derived from the
semantic ID via one shared table (documented as a shader selector, not an
identity), and unknown IDs fail closed to identity.

---

## 6. Phase C test plan (defined before implementation)

Deterministic inputs: neutral grey `#808080`, saturated red/green/blue, shadow
`#1a1a1a`, midtone `#666666`, highlight `#e6e6e6`, and representative skin
tones `#c68642`, `#8d5524`, `#f1c27d`.

- **Unit table (`ner-color`)** — exact expected output per look per sample,
  identity for unknown ID, disabled state, and intensity 0 / 50 / 100.
- **Intensity semantics** — `out = c + (look(c) - c) * (intensity / 100)` in
  the display-encoded domain; explicitly tested, not assumed.
- **Finiteness / clipping** — no NaN or infinity; values within 0..1 after the
  final clamp; highlight clipping for `high-contrast` recorded as expected.
- **CPU/WGSL parity** — golden-style cases on the same samples and intensities
  using the existing 1 LSB mean / 7 LSB max tolerance; tolerance justified by
  f32 vs texture quantization, not loosened for convenience.
- **Regression** — existing 9 golden parity cases, 30 `ner-color`, 85
  evaluation, 451 renderer, input-LUT authority/E2E and Batch 1 authority
  tests remain green.
- **No LUT regression** — an active Input LUT case with a look applied must
  still route to CPU and keep the documented LUT result.

---

## 7. Risks and limitations to record during implementation

1. CSS filter matrices are specified for sRGB; implementing them on the
   renderer's display-encoded f32 values is a faithful mathematical port, but
   8-bit browser quantization means exact visual equality cannot be claimed.
2. `intensity` was inert in the CSS mirror. There is no prior native behaviour
   to compare against; the 0–100 blend semantics must be defined by this batch
   and verified by tests rather than treated as a restoration.
3. The approximate donor mappings `film → warm_film` and `warm → golden_hour`
   are Batch 1 items and remain open for visual review; this batch must not
   silently alter them.
4. `creative.colorSpace` remains metadata-only; the UI must not imply a
   colour-space conversion.
5. No FilmCraft runtime dependency, wrapper or bridge may be introduced.

**Phase A verdict:** proceed to Phase B. The five looks are currently inert in
both native preview and export; their CSS definitions are dead mirror code and
can be removed without changing visible output. Implementation will add, not
replace, native behaviour.
