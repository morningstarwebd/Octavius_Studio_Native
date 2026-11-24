# Volume 3 — The Effects System (catalogue, controls, interconnections)

Companion to `ALL_ABOUT_FRONTEND.md` and `UX_AND_INTERACTIONS.md`.
All data from `apps/editor-ui/src/features/editor/data/video-effects/`, `data/audio-effects/`,
`data/adopted-transitions/`, `panels/components/`, `panels/effect-controls/`, and
`panels/effects-tab/`. Screenshots: `effects-tab.png` (crop `24`), `clip-selected-state.png`,
`effect-controls-detail.png`, `workspace-color.png`.

---

## 1. Where effects live in the UI

| Surface | Location | What it is |
|---|---|---|
| **Effects tab** in Project panel | Left column, bottom panel, tab `Effects` at (198,558,198×34.5) | Browser with three sub-tabs **EFFECTS 122 / AUDIO 32 / TRANSITIONS 112**; search `Search effects…`; cards; footer `Double-click to apply · Drag to clip` |
| **Applied Effects section** | Right sidebar, Effect Controls tab, below Motion/Opacity/etc. | Stack of applied effects with bypass, reorder, per-effect rows, masks, keyframes |
| **Custom effect panels** | Right sidebar, replaces the generic row list for 10 effects | Bespoke UI (Lumetri, ASC CDL, Color Balance, Tint, Extract, Camera Blur, Directional Blur, Gaussian Blur, Reduce Flicker, Unsharp Mask) |
| **Keyframe Panel → Keyframes / Curve tabs** | Centre top-right | Animated effect properties, 24 px lanes, curve graph |
| **Keyframe Editor strip** | Bottom of timeline (hidden by default) | Frame-aware lanes for all animated properties |
| **Preset / Animation galleries** | Subtitle tab → Presets/Animations; right sidebar → text properties | Caption templates, 12 text animations, per-effect presets |

---

## 2. The complete catalogue

### 2.1 Video effects — **122 definitions in 21 categories**
Registry: `VIDEO_EFFECTS_BASE` (`data/video-effects/base-catalog.ts:39-64`), exported as
`VIDEO_EFFECTS`; **105 kinds carry a `[Rust]` suffix** in the UI (native-adopted).
**17 Film Impact effects are disabled** (`opacity-40 cursor-not-allowed`, badge `Disabled`,
tooltip `… — disabled (coming soon)`). Category labels/order from `constants.ts:3-33`.

| Category | Count | Effects (with key control defaults) |
|---|---:|---|
| Adjust | 4 | **Extract ★** (Black Input 0, White 255, Softness 0–100, Invert), Levels (Input Black/White 0/255, Gamma 1.0, Output Black/White), Lighting Effects (Intensity 100%, Ambient 30%, Type spot/directional/omni, Light Color), ProcAmp (Brightness/Contrast/Saturation −100..100, Hue Rotate ±180°) |
| Blur & Sharpen | 10 | **Camera Blur ★** (Blur Percent 0–100%), **Directional Blur ★** (Angle 0–360°, Length 10 px), **Gaussian Blur ★** (Bluriness 0–100/0.5 px, Dimensions both/h/v, Repeat Edge Pixels on), Sharpen (Amount 0–100), **Unsharp Mask ★** (Amount 0–500%, Radius 0.1–64 px, Threshold 0–255), Bokeh Blur (Blur 10–500 px, Iris Shape 6 options, Rotation, Highlight Brightness/Threshold), Channel Blur (R/G/B/A 0–1000 px), Compound Blur (Max Blur 20–500 px, Invert), Focus Blur (Focus Shape, X/Y, Angle, Focus Size 200–4000, Feather 200–4000, Blur Amount), Median (Radius 0–4) |
| Color Correction | 9 | **ASC CDL ★** (Slope/Offset/Power R,G,B + Saturation), Brightness 0–200%, Contrast 0–200%, Saturation 0–200%, Brightness & Contrast, **Color Balance ★** (View Mode 3, Threshold/Softness, 9 Shadow/Midtone/Highlight RGB rows, Preserve Luminosity), **Lumetri Color ★** (58 controls — see §3.1), **Tint ★** (Map Black/White colours, Amount 0–100%), Vignette (Amount ±100%, Midpoint, Roundness, Feather, Colour) |
| Channel | 1 | Invert (0–100%) |
| Distort | 9 | Lens Distortion (Curvature/offsets ±100), Magnify (10–600%, centre, size, shape, feather, opacity, blend), Mirror (Reflection Angle, centre), Offset (Shift ±2000 px, blend), Spherize, Turbulent Displace (12 controls), Twirl (±999°, radius), Wave Warp (4 wave types), Corner Pin (8 corner coordinates) |
| Film Impact | 17 | **All disabled:** FI Alpha FX, Blur FX, Vignette FX, Mosaic FX, Rounded Crop FX, Stroke FX, Long Shadow FX; FI RGB Split FX, Edge Glow FX, Echo Glow FX, Bokeh Blur FX, Focus Blur FX, Glint FX, Light Leaks FX, Volumetric Rays FX, Wonder Glow FX; FI Camera Shake FX |
| Generate | 8 | Gradient (start/end X/Y, colours, shape 4, scatter, midpoint, blend), 4-Color Gradient, Ramp, Grid, Circle, Ellipse, Checkerboard, Cell Pattern |
| Image Control | 8 | Black & White (no controls), Color Pass (colour, similarity, reverse), Gamma Correction (1–28, 10=identity), Channel Mix (12 numeric rows + monochrome), Color Replace, Leave Color, Change to Color, Rounded Crop (4 edges, roundness, feather, border) |
| Keying | 5 | Ultra Key (19 controls incl. Key Color, Output, Setting, Transparency/Spill/Choke/CC rows), Color Key, Luma Key, Alpha Adjust, Logo Cutout |
| Lights | 9 | Echo Glow, Edge Glow, Glint, Light Leaks, RGB Split, Volumetric Rays, Wonder Glow, Lens Flare, Alpha Glow — all with colour/direction/intensity/threshold sliders |
| Noise & Grain | 1 | Noise (Amount 0–100%, colour noise, clipping, grain size 1–10 px) |
| Perspective | 3 | Long Shadow, Drop Shadow, Basic 3D (Swivel/Tilt ±90°, Distance) |
| Stylize | 15 | Posterize (2–64), Sepia, Brush Strokes, Color Emboss, Roughen Edges, Mosaic, Find Edges, Strobe Light, Glow, Bevel Alpha, Block Dissolve, Lightning, Paint Bucket, Replicate, Linear Wipe |
| Time | 2 | Posterize Time (1–60 fps, reuses frames), Echo (Echo Time −2..2 s step .001, 0–30 echoes, operator 7 options) |
| Transform | 13 | Horizontal Flip, Vertical Flip (no controls), Grow, Shrink, Move, Spin, Wiggle, Camera Shake, 3D Rotate (X/Y/Z ±180°, perspective, Z position), Spacer, Crop, Edge Feather, Transform (anchor, position ±4000 px, scale 0–600%, skew ±70°, rotation ±360°, opacity) |
| Utility | 8 | Simple Text, Timecode, Clip Name, Metadata Burn-in, Stroke, Cineon Converter, Clone, Auto Align |

`★` = has a bespoke control panel; almost every other control is a generated generic
range/select/toggle/color row. Properties marked `A` in the source are **animatable** and
show the 18 × 18 stopwatch.

### 2.2 Audio effects — 45 definitions / 8 categories in the data registry, **32 shown in the browser**
Categories: Volume, EQ, Dynamics, Repair, Spatial, Time & Pitch, Creative, Analysis.
Card statuses: `analysis` → italic *Analysis*, `stub` → *Soon*, `preview` → amber *Preview*,
disabled rows `opacity-40 cursor-not-allowed`. **25 kinds carry `[Rust]`.** Rack presets:
Voice Cleanup, Podcast Voice, Music Under Voice, Telephone, Small Room Ambience, Broadcast
Loudness (locked until loudness normalization reaches production).

### 2.3 Transitions — 112 rows / 10 groups
Groups: Dissolve, Wipe, Slide, Lights, Text, Grunge, Animation, Transformers, Smart,
Immersive. Badges: *Approx* (closest match), *Soon* (pending kernel, never applied). The
Keyframe Panel's Transitions tab shows the first browser list with groups DISSOLVE (Cross
Dissolve, Dip to Black, Non-Additive Dissolve, Burn Alpha, Dip to Color, Luma Fade, Film
Dissolve, Dip to White, legacy variants…) and WIPE (Linear, Clock, Iris Round, Star, Radial,
Iris Box, Iris Diamond, Iris Cross, Inset…).

### 2.4 Text animations — 12 entries
Slide Up/Down/Left/Right (250 ms / 40 ms stagger), Pop Up/Down (250/35), Zoom In/Out
(220/35), Typewriter (400/0), Spin (1000/0 loop), Flip (1000/0 loop), Rotation (300/50).
Preview words: `Your Text Here`.

### 2.5 Presets
- Per-effect presets: built-ins Warm Sunset, Cool Night, Cinematic, Faded Look, Orange &
  Teal (Lumetri); High Contrast, Subtle Brighten, Dramatic Dark (Brightness & Contrast);
  Soft Focus, Dreamy, Blur Background (Gaussian Blur). Storage keys
  `fyap-effect-presets`, `fyap-favorite-presets`, `fyap-recent-presets`.
- Caption template gallery cards render **live 120 px canvases** with entry animations
  (fadeIn, slideUp, scalePop, bounce, pulseGlow, wordReveal, karaoke, staggeredLineReveal).
- Text style presets: Clean, Inverse, Black Stroke, White Stroke, Purple Pill, Caption,
  Blue Pop, Shadow Punch, Mint Block, Neon Glow, Offset Green, Retro Gold, Comic, Cloud
  Stroke, plus a **None** button.
- Text effects (separate from the 122 video effects): **Text Shadow, Glow, Stroke**, each
  with an `+ Add Layer` button. Outline UI was removed by product decision; native parsing retained.

---

## 3. Custom effect panels — every control

**Live images:** `screenshots/panel-effects-all-custom-top.png` (Applied Effects (8), Lumetri
expanded), `panel-effects-all-custom.png` (scrolled to Gaussian Blur + mask editors), and
`panels/60`–`61`. The inspector was populated by applying eight effects to an injected
`video`-type clip — the Applied Effects section is gated to
`video | image | adjustment | colormatte | audio` clips (`effect-controls-inner.tsx:126-136`).
Measured with all eight effects present: **73 sliders, 72 numeric inputs, 5211 characters** of
inspector text.

All ten share a header: `flex items-center gap-1 px-1.5 py-1`, 16 × 16 chevron button
(12 px icon, titles `Expand`/`Collapse` or `Expand effect`/`Collapse effect`), `FX` badge
(`text-[8px] font-bold`, muted = line-through), name `text-[9px]`, `MoreHorizontal` 12 px
with an `Effect options` menu (min width 100 px) containing Reset (`RotateCcw` 10 px) and
Remove (red `Trash2`). Muted effects render the whole panel at 50% opacity.
Parameter rows: `flex items-center gap-1.5 px-1.5 py-0.5 hover:bg-white/5 rounded`,
18 px stopwatch, label `text-[9px]`, Radix slider `h-0.5`, numeric input `w-12 h-4 text-[10px]`,
hover-reset `RotateCcw` 8–10 px. Every custom panel embeds **EffectMaskEditor** at the bottom.

### 3.1 Lumetri Color — 58 catalogue controls / 6 UI sections
| Section | Controls |
|---|---|
| **Basic Correction** | 14 px checkbox, reset 12 px; Input LUT native select (None, ARRI LogC, ARRI LogC2 Rec.709, Sony S-Log/S-Log2, Canon C-Log/C-Log3, RED Log/Log3G, Panasonic V-Log, Fuji F-Log, DJI D-Log); Temperature ±100, Tint ±100, Saturation 0–200%, Exposure ±5/0.01, Contrast/Highlights/Shadows/Whites/Blacks ±100. Row = label `w-16` 9 px, slider `h-1`, input `w-12 h-5 text-[9px]`, unit `w-4 text-[8px]` |
| **Creative** | Look select (None, Cinematic, Vintage, B&W, Vibrant, Muted, Film, Warm, Cool, High Contrast, Faded), Color Space (Rec.709/2020, P3 DCI/D65, sRGB), Intensity 0–100%, Faded Film, Sharpen, Vibrance ±100, Saturation −100..200, two **80 px colour wheels with 100 px outer rings** (shadow/highlight tints), Tint Balance ±100 |
| **Curves** | Master/R/G/B channel dots 20 × 20; `CurveGraph` height 200; identity diagonal; grid at 0/51/102/153/204/255; control points 12 × 12 white, hit radius 15, double/right-click removes; Hue-Sat curves in green `#22c55e`, yellow `#eab308`, violet `#8b5cf6`; eyedropper (Chrome/Edge only); `+` inserts a 3-point kernel; RAF sync ~33 ms |
| **Color Wheels** | Match checkboxes Comparison View / Face Detection, Apply Match button; three 80 px wheels + outer rings, each with a vertical 20 × 80 px amount slider (aria labels `Shadows amount`, `Midtones amount`, `Highlights amount`) |
| **HSL Secondary** | Set/Add/Remove key buttons with 12 px Pipette and hint text; dual-thumb Hue 0–360 / Sat 0–100 / Luma 0–100 range sliders (double-click resets); mask badge Gray/Color/Coloured with 12 px swatch + hex; Show Mask / Color|Gray|Coloured / Invert / Reset; Refine Denoise/Blur/Feather 0–100 (default 2); 60 px correction colour wheel, Temperature/Tint/Contrast ±100, Sharpen, Saturation |
| **Vignette** | Amount ±100 (default 0), Midpoint 0–100 (50), Roundness ±100 (0), Feather 0–100 (50), 14 px Invert checkbox |

### 3.2 Other custom panels
- **ASC CDL:** four collapsible sections (checkbox 12 px, title 10 px, reset 12 px). Rows: label `text-[9px] w-5`, slider `h-1`, input `w-14 h-5 text-[9px]`. Slope R/G/B `1.0;0..4/.01`; Offset R/G/B `0;−0.25..0.25/.01`; Power R/G/B `1.0;0.1..4/.01`; Saturation `1.0;0..4/.01`. Menu offers only **Remove**.
- **Color Balance:** View Mode select (Color / Monochrome Preview / High Contrast Preview); when high-contrast: Threshold/Softness 0–100 with `w-8 h-4` inputs; three groups × R/G/B rows: label `text-[8px] w-4`, slider `h-1` −100..100, input `w-8 h-4 text-[9px]`; Preserve Luminosity checkbox; Reset All.
- **Tint:** Map Black To / Map White To native `<input type=color>` 20 × 16 px + 10 px Pipette (EyeDropper API; `alert("Eyedropper requires Chrome or Edge")` otherwise) + 12 px reset; Amount to Tint 0–100% with RAF-coalesced gesture. Header also has PresetDropdown.
- **Extract:** Black Input / White Input 0–255 step 1, Softness 0–100, Invert checkbox 12 px. WebGL profile.
- **Camera Blur:** `Percent Blur` 0–100%, input `w-10 h-4`, `%` suffix, reset→0.
- **Reduce Flicker:** `Softness` 0–1 step 0.01, `w-12 h-4`, `.toFixed(2)`, reset→0.
- **Directional Blur:** `Direction` 0–360° reset→0; `Blur Length` 0–200 px reset→10; both `.toFixed(1)`.
- **Gaussian Blur:** `Blurriness` 0–100 step 0.5 reset→0; `Blur Dimensions` native select (Horizontal and Vertical / Horizontal / Vertical) reset→both; `Repeat Edge Pixels` checkbox 12 px reset→**true**.
- **Unsharp Mask:** `Amount` 0–500%, `Radius` 0.1–64 px (`.toFixed(3)`), `Threshold` 0–255 (`.toFixed(2)`).

---

## 4. Shared control primitives — exact geometry

| Primitive | Geometry / math |
|---|---|
| **FieldRow / SliderInputRow** | label 56 px (`w-14`), slider track 2 px (`h-0.5`), numeric 52 px, unit 12 px (`text-[9px]`), reset 16 × 16 with 10 px icon, title `Reset to default`; `hasChanged` threshold 0.001; `commitOnRelease` holds a draft until `onValueCommit`; panel container `gap-1.5 px-1.5 py-0.5 hover:bg-white/5` |
| **Radix Slider** | default track 2 px, thumb **7 × 7 px**, violet range, disabled 50% |
| **StudioSlider** | track 3 px, thumb **9 px**, range `#A78BFA`, thumb `#1B1430` |
| **NumericField** | no permanent box; height 28 px, 11 px tabular nums, right-aligned; hover bg white/4, focus violet border `rgba(167,139,250,0.55)`; unit column 24 px `text-[9px]`; **scrub math**: 3 px dead zone, drag `value = startVal + dx*step*factor`, Shift ×0.1, Alt ×10, snaps to step; Enter commits, Escape cancels |
| **FX primitives** | header height **38 px**, param row **26 px** (label min 64 px), toggle **30 × 18 px** with 12 px thumb (150 ms), badge **28 × 22 px** (`FX` 10 px), input 56 × 24, unit 26 px, segmented control 24 px, advanced row 28 px; card gap 6 px, card pad X 10 px |
| **StudioSection** | header 28 px (`h-7`), 9 px uppercase 0.08em, 12 px chevrons |
| **StudioTooltip** | 250 ms delay, bg `#1E1E24`, 10 px text |
| **ParamStopwatch (keyframe)** | **18 × 18 px**, radius 4 px, Diamond **9 × 9 px**; filled violet `#A78BFA` on `bg-[#A78BFA]/10`, animated unfilled `#A78BFA/60`, idle white/25; **220 ms debounce** click, double-click removes; tooltips `Keyframe at playhead — click to remove` / `Animated — click to add keyframe at playhead` / `Enable keyframing — click to add first keyframe` |
| **KeyframeTimelineLane** | 24 px tall, diamond 7 px (violet selected, white/42 otherwise), playhead 1 px white/60; double-click empty creates, double-click diamond removes, drag = one undo batch |
| **Effect colour control** | 20 × 20 px swatch; popover 176 px (`w-44`) with 32 px `<input type=color>`, hex text input, Cancel / OK |

---

## 5. Applied Effects section — structure and behaviour

- Header `Applied Effects (n)` via StudioSection (28 px). **BYPASS** button 9 px, `h-5`, violet `Zap` 10 px; state text `BYPASS` / `BYPASSED`; bypassed = orange bg `rgba(245,158,11,0.15)`, text `#fb923c`, border `rgba(245,158,11,0.3)`; truth derived from every `params.__muted === true`.
- Empty state: `No effects applied. Drag effects from the Effects tab or use keyboard shortcuts.` + `Ctrl+Shift+C = Copy | Ctrl+Shift+V = Paste`.
- Reorder: `SimpleEffectList` with `ChevronUp`/`ChevronDown` 12 px, `p-0.5`, disabled at 30% opacity, content `pl-8`. (A drag-and-drop `EffectReorderList` with a Drag/Arrows toggle exists but is not used.)
- Each effect row: 32 px card header (14 px lightning icon, `text-[10px]` title, 14 px chevron), parameter rows, optional mask editor, and a `MoreHorizontal` menu (Reset / Remove for custom panels; Cut/Copy/Paste/Delete in the right-click context menu).
- Add: drag a card from Effects tab (`dataTransfer` `{type:"video-effect", effectKind, effectName}` or `audio-effect`) or double-click / hover **Apply** button → `APPLY_EFFECT` with defaults → `SET_SELECTION`.
- Remove: `removeEffect(index)` → `removeEffectParamTracks(clipId, effectId)` → `UPDATE_CLIP` splice; native log `fx-remove clip=… kind=… id=… remaining=…`.
- Copy/paste: `Ctrl+Shift+C/V`; new effect ids; adjustment effects synced via `syncAdjustmentEffects`.
- **Effect mask editor**: contract `output = input*(1-maskA) + effect(input)*maskA`; writes `effect.params.effectMasks` (NOT `clip.details.masks`) so it is the same masking architecture, not a second one; drawing target set via `setActiveMaskTarget({clipId,effectId})`; the preview overlay commits pen/rectangle masks through batches.
- **Audio health banner** with bypass (`enabled:false`) and reset (`_resetAt: Date.now()`).

---

## 6. Interconnections (the "which options are wired together" map)

| Source of truth | Connected surfaces | Effect of a change |
|---|---|---|
| `effect.params` in engine store | Applied Effects rows, custom panels, Program Monitor preview, native renderer, keyframe store | Slider → `UPDATE_EFFECT` → native mirror → new preview frame → graph/HUD update |
| `use-keyframe-store` singleton | ParamStopwatch, Keyframe Panel Keyframes/Curve tabs, Keyframe Editor strip, SelectedKeyframeDetail | Keyframe id = `effect.{effectId}.{paramPath}`; add/remove/dodge updates all four |
| `effectMasks` | EffectMaskEditor, preview drawing overlay, native compositor | Drawing on the monitor changes the effect's own mask, not a separate clip mask |
| Preset store | PresetDropdown, Save Preset modal, Effects tab Quick Presets | Apply writes all params at once; `__muted` is excluded; import/export JSON |
| `details.volume` | Media toolbar vertical slider, Effect Controls → Audio → Volume | Same 0–200% field, live two-way |
| Adjustment layers | Individual effect rows, `syncAdjustmentEffects` + `verifyAdjustmentSync` | Adjustment changes propagate to linked clips |
| Native IPC | `dispatch-facade.ts` → `octavius_dispatch` → Rust reducer → `octavius://project-changed` → engine store | One undo entry per gesture; fail-closed on native decline |
| Colour workspace | `globalGrading.enabled` toggled when workspace = color | Global grading params applied to the preview in that workspace only |

---

## 7. Effects-related files (for deeper reading)

- Catalogue: `features/editor/data/video-effects/{base-catalog,registry,constants}.ts`, `categories/*.ts`, `data/audio-effects/registry.ts`, `data/adopted-transitions/catalog*.ts`, `data/effect-capability-manifest.ts`.
- UI: `panels/effects-tab/{index,part_01,part_02}.tsx`, `panels/effect-controls/**`, `panels/components/{lumetri-color-panel,asccdl-panel,color-balance-panel,tint-panel,extract-panel,camera-blur-panel,directional-blur-panel,gaussian-blur-panel,reduce-flicker-panel,unsharp-mask-panel,effect-*.tsx,preset-dropdown.tsx,save-preset-modal.tsx}`.
- Math/store: `store/use-keyframe-store.ts`, `engine/effect-param-coalescer.ts`, `player/effect-drag.ts`, `engine/property-registry.ts`, `store/use-preset-store/part_01.ts`.
