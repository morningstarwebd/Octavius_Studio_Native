# Native Export Technology Gap Audit

**Date:** 2026-08-22
**Scope:** Foreground read-only forensic audit of `caption-tool-master` — the Video Editor (TypeScript, `video-editor/`) Preview path and the Native Export runtime (Rust, `native-export-runtime/`).
**Method:** Six parallel deep-trace investigations across Preview, snapshot bridge, effects/registry, native visual pipeline, audio, and timeline/temporal systems. Every conclusion is cited to exact files/functions.
**Status:** No files were modified during the audit. This document is the consolidated deliverable.

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical gap audit (2026-08-22). Its audio items are superseded as follows:
> - The G-series audio entries are resolved in the current tree: fades/volume/mute are consumed natively (`automation_helpers.rs`; corrected inline in `PIPELINE_SUBSYSTEM_AUDIT_2026-10-27.md`), rack effects exist for the 20 audio kinds, and live preview runs on the native `AudioSession` with a zero-DSP callback.
> - "Audio goes from 'distorted when touched' to trustworthy (G2/G3)" — implemented and block-parity-tested (`rack_block_parity_test`); re-verified 2026-11-09.
> - The "Broken/BROKEN" audio volume-units entry is historical; current code applies volume percent `%→linear` per block on both paths.
> - Audio loudness analysis exists natively (BS.1770-4, `analysis/loudness.rs`); the claim of no loudness measurement was stale at the time of this audit.
> - All figures in this audit (frame costs, decode times, gaps) are unrecorded-hardware point values from 2026-08-22; none were re-measured on 2026-11-09.

---

## A. Executive summary

| State | Systems |
|---|---|
| **CERTIFIED** | Transitions (rendering + parity + MP4 gate) · Typography (full L0→L6 chain) · Transforms/flip/crop-semantics (CPU) |
| **IMPLEMENTED — NOT CERTIFIED** | Compositing & all 16 blend modes · tint/color-balance/extract/asc-cdl effects · Adjustment layers (CPU path) · Shapes (fill-only rounded rect + colormatte) · Encoding/muxing (works, never validated for fidelity) |
| **PARTIAL** | Masks (GPU/CPU semantics diverge) · Video decoding/frame selection · Keyframes (time-base + easing splits) · Lumetri (basic correction only) |
| **BROKEN** | GlobalGrading (golden-tested but self-blocked by preflight) · 11 extended effects (GPU+CPU implemented, preflight-blocked, params discarded) · Audio volume units · markIn/markOut range (renders wrong content) · Speed/playbackRate (silently ignored) · Crop on GPU (unit mismatch) · Merged clips on GPU (blank) · Adjustment layer on GPU (always errors → silent CPU fallback) |
| **PREVIEW ONLY** | Distortion effects (lens/magnify/mirror/twirl/wave…) · 17 `fi-*-fx` stylize effects · Chroma key/HSL Secondary · CSS paint features (backdrop-filter glass, backgroundClip:text gradients, injected @keyframes text animations, SVG feather masks) · Spring transition timing · Cached-segment bake engine |
| **MISSING ENTIRELY** | Chroma key/green screen (both sides) · Audio crossfade primitive (both sides) |

The architecture itself is sound: loud fail-closed gates exist for unknown clip types, unknown effects, and unverified transitions (`validate.rs:151-167`, `job.rs:461-526,904-927`). The dominant problems are **stale capability registrations that false-block already-working features**, **a handful of unit/time-base mismatches that produce successful-but-wrong MP4s**, and **an audio stack that is far less complete than assumed**.

---

## B. Master technology matrix

| Technology | Preview impl | Snapshot support | Evaluation | IR | Renderer | Parity evidence | Real-MP4 evidence | Status | First missing layer | Risk |
|---|---|---|---|---|---|---|---|---|---|---|
| Source video decode + frame select | Remotion `<Video>` seek | ✅ src via runtime://sha256 | provider per frame | texture node | GPU+CPU | av_sync fixture (synthetic silence only) | ✅ basic | **PARTIAL** | decoder quality (gray-frame fallback, VFR, per-frame process spawn) | MED |
| Image assets | `<img>` DOM | ✅ | ✅ | ✅ | GPU+CPU | none dedicated | ❌ | **DEGRADED** | L5 — no EXIF orientation; CPU nearest-neighbor vs browser bilinear | LOW |
| Video transforms (x/y/scale/rot/flip/anchor/opacity) | CSS transform | ✅ full 10 fields | ✅ | ✅ | GPU+CPU identical contract | golden_parity_test.rs:811 + regression tests | ✅ via typography cert | **CERTIFIED** | — | LOW |
| Crop | `clip-path: inset` (styles.ts:109) | ✅ fractions | ✅ clip_eval.rs:546-610 | ✅ | CPU ✅ · **GPU broken** (executor.rs:2092 divides fraction by px width ≈ no-op; dest rect un-cropped) | none | ❌ | **BROKEN (GPU)** | L6 GPU shader math | HIGH |
| Blend modes | `mixBlendMode` (video.tsx:144,925) | ✅ details.blendMode | clip_eval.rs:399-421 | EffectStack/composite | WGSL shaders.rs:1988-2183 (all 16) + CPU lib.rs:1801-1838 | feature_coverage 6 blends | ❌ | **IMPL-NOT-CERTIFIED** | validation only; CPU blends Normal in gamma space, GPU in linear space | MED |
| Compositing/z-order | zIndex = track*1000 (compile-scene.ts:180,253) | ✅ | clip_eval.rs:286-299 (+500 adjustment) | stable sort builder.rs:139 | both | indirect | ✅ | **IMPL-NOT-CERTIFIED** | adjustment z divergence; same-track tie unspecified | MED |
| Masks (rect/oval/polygon/feather/invert/opacity) | SVG data-URI feGaussianBlur (video.tsx) | ✅ details.masks validated | clip_eval.rs:460-465 | MaskNode (media only) | GPU sequential chain (executor.rs:3326-3431) vs CPU union-max (types.rs:854-865) | golden-mask*, mask-feather, mask-opacity | ❌ | **PARTIAL** | multi-mask semantics diverge; unknown type silently skipped; not applied to text | HIGH |
| Color effects core (blur/brightness/contrast/saturate/sepia/grayscale/invert/hue-rotate) | CSS filter + WebGL | ✅ | from_browser types.rs:427-438 | EffectStack | GPU fs_effect + CPU | feature_coverage 7/7 + golden-brightness | ❌ | **CERTIFIED** (per-family tests; no MP4) | — | LOW |
| tint/color-balance/extract/asc-cdl | WebGL pipeline | ✅ | ✅ | ✅ | GPU+CPU | ❌ none | ❌ | **IMPL-NOT-CERTIFIED** | — | LOW |
| levels/procamp/posterize/video-limiter/lighting/glow/brightness-contrast/camera-blur/directional-blur/unsharp/reduce-flicker (11 kinds) | WebGL/CSS | ✅ | ❌ `from_browser` lacks arms → params replaced by defaults (types.rs:496 `_ => {}`) | EffectStack | GPU executor.rs:4238-4420 + CPU lib.rs:915-999 **fully implemented** | ❌ | ❌ | **BROKEN** | L-preflight registry insert + L-eval param normalization | HIGH |
| Distortions (lens/magnify/mirror/offset/spherize/turbulent/twirl/wave) | CSS approximations only | parsed only | ❌ | generic | ❌ | ❌ | ❌ | **PREVIEW-ONLY** | L-eval (first missing: `EffectParams::from_browser`) | LOW |
| fi-*-fx stylize (17 kinds) | CSS approximations only | parsed only | ❌ | generic | ❌ | ❌ | ❌ | **PREVIEW-ONLY** | L-eval | LOW |
| Lumetri color | Full multi-pass WebGL (curves/HSL/LUT/vignette) | ✅ | ⚠️ 7 basic fields only (types.rs:471-481) | EffectStack | GPU 4189-4225 basic only | ❌ | ❌ | **PARTIAL** | L-eval (curves→scalar reduction exists only in global grading) | MED |
| GlobalGrading | gpu-video-wrapper.tsx global uniforms | ✅ schema | grading.rs:193-252 | RenderNode::GlobalGrading | GPU 3737 + CPU renderer/grading.rs | golden-grading ✅ | ❌ | **BROKEN — self-blocked** | L-preflight (`analyzer.rs:193-207` declares unsupported both backends) | HIGH |
| Adjustment layers | transparent layer + synced effects | ✅ incl. keyframes `effect.{id}.{param}` | effect_eval.rs:26-49 | Adjustment node | CPU ✅ · GPU always errors (`__composite_accumulator` port never bound, executor.rs:3677) | indirect | ❌ | **BROKEN (GPU) / IMPL-NOT-CERT (CPU)** | L6 GPU input binding | MED |
| Chroma key / green screen | absent (nearest: per-clip HSL Secondary) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **NOT IMPLEMENTED (both)** | L-preview + everything below | — |
| Shapes/background | DOM divs | ✅ | shape fill validated (validate.rs:338-369) | SolidColor/shape | GPU via CPU raster upload; fill only, no stroke | golden-shape-rounded, golden-colormatte | ❌ | **IMPL-NOT-CERTIFIED** | stroke missing | LOW |
| Typography | certified shared evaluator | ✅ | ✅ 71/71 | ✅ | ✅ | gallery goldens, canonical 71/71 | ✅ final.mp4 | **CERTIFIED** | glow=5-tap ring, stroke=8-neighbor, shadow=elliptical, glass≈word blur (documented DEGRADED_FIDELITY diag.rs:761-786) | LOW |
| Transitions (rendering) | WebGL compositor + CSS | ✅ resolved_controls | transition_eval.rs | shader nodes | GPU 2687-3297 + bespoke pipelines | 18 legacy goldens + MSE harness 106 | ❌ (no dedicated real-MP4 cert for transitions) | **CERTIFIED (gate)** | see registry audit below | LOW |
| Keyframed properties | engine keyframe system (clip-local times) | ✅ canonicalized | keyframe_eval.rs | per-property | both | canonical parity for caption fields | ✅ (typography only) | **PARTIAL** | L-eval time base: 3 conflicting bases | HIGH |
| Speed / playbackRate | Remotion playbackRate prop | field sent; keyframe deferred | ❌ seek math has no rate term (clip_eval.rs:231) | — | — | ❌ | ❌ | **BROKEN** | L-eval | HIGH |
| Time remap / freeze / reverse-play | absent in preview | — | — | — | — | — | — | **N/A** | — | — |
| Audio mixing | Remotion element mixing | ✅ details.volume/fades | mixer lib.rs | — | — | av_sync (synthetic silence) | ❌ | **PARTIAL** | multiple (see §E) | CRITICAL |

---

## C. Technology architecture maps (incomplete technologies only)

```text
GLOBAL GRADING (blocked despite complete plumbing):
Preview shader → snapshot.global_grading ✅ → parse_global_grading (grading.rs:193) ✅
→ RenderNode::GlobalGrading ✅ → GPU render_global_grading (executor.rs:3737) ✅ golden'd
→ ✗ FIRST MISSING LAYER: preflight/analyzer.rs:193-207 marks unsupported on BOTH backends
→ job.rs:918 hard-fails. Fix = one registry declaration + curve/HSL fidelity work.

EXTENDED EFFECTS (11 kinds — brightness-contrast…reduce-interlace-flicker):
Preview → snapshot.applied_effects ✅ → analyzer recognizes kind (capability.rs:186-199)
→ ✗ MISSING 1: not inserted into any CapabilityRegistry (capability.rs:863-877 etc.) → false dual-backend block
→ ✗ MISSING 2 (if unblocked): EffectParams::from_browser (types.rs:423-499) has NO arm → params become defaults
→ IR/GPU/CPU: fully implemented (builder.rs:318, executor.rs:4238-4420, lib.rs:915-999)

CROP ON GPU:
canonicalizeCropDetails ✅ → Clip.crop ✅ → render_crop (executor.rs:2092): uv_min_x = fraction/src_w ✗ UNIT BUG
+ builder passes dest rect None (builder.rs:256) → composite box stays uncropped. CPU path correct.

PLAYBACK RATE:
Remotion playbackRate (video.tsx:504-509) → snapshot.details.playbackRate ✅ →
✗ clip_eval.rs:231 source-time = trim.from + (t − display.from) — no rate term. Only transition handle sizing reads it (transition_eval.rs:14-42).

MARKIN/MARKOUT:
snapshot.ts:61-65 computes startFrame/endFrame → validate.rs:250-255 checks range only →
✗ job.rs:1031,1058 loop `for frame_idx in 0..total_frames`, t starts at 0. start_frame never offsets rendering.

AUDIO FADES/AUTOMATION/MUTE:
fadeInMs/fadeOutMs constants declared (protocol/snapshot.rs:44-45) → ✗ zero consumers in crates/audio.
keyframes_by_clip.volume written by browser exporter (audio-renderer.ts:76-91) → ✗ native never evaluates.
tracks[].muted (snapshot.rs:118) → ✗ mixer (lib.rs:37-187) never reads tracks.
```

---

## D. Gap register

| ID | Technology | Preview does | Native does | First missing layer | Key files | Why it matters | Scope |
|---|---|---|---|---|---|---|---|
| G1 | Export range | Renders marked region only | Ignores start_frame; renders [0, totalFrames) | L-runtime render loop | job.rs:1031,1058; validate.rs:250-255 | **Wrong content exported** whenever markIn>0; audio placed at absolute display.from then truncated away | S: add time offset to eval grid |
| G2 | Audio gain units | volume÷100 | Raw ×volume (0–100 as linear gain) | L-audio mixer | audio/lib.rs:93-98 vs audio.tsx:25-27 | Severe distortion for any non-default volume | XS |
| G3 | Audio completeness | fades/mute/enabled/rate automation | All ignored; mix failure → silent `-an` export | L-audio mixer | lib.rs:37-187, job.rs:649-657, muxer/lib.rs:204 | Wrong/missing soundtrack in successful MP4 | M |
| G4 | Playback rate | Remotion rate prop | Rate term absent from source-seek math | L-eval | clip_eval.rs:231 | Sped/slowed clips export at wrong pacing, silently | S-M |
| G5 | Preflight registry drift | — | 11 implemented effects + most of 108 transitions absent from CapabilityRegistries (17 entries); iris-round unparsed; star/rectangle rendered but unverified-gated | L-preflight | capability.rs:863-1052, 529-643 | Guaranteed false export failures for working features | S |
| G6 | Extended-effect params | Slider values | Discarded to defaults | L-eval normalization | types.rs:423-499 | Even after fix, outputs ignore user settings | S per kind |
| G7 | GlobalGrading | Full shader | Blocked by its own analyzer despite goldens | L-preflight | analyzer.rs:193-207 | Any graded project fails outright | S + fidelity M |
| G8 | Multi-mask semantics | Sequential CSS/SVG masks | GPU multiply-chain vs CPU union-max; disjoint masks erase each other on GPU | L6 shader vs L5 CPU | executor.rs:3326-3431, types.rs:854-865 | Cross-backend output differs structurally | M |
| G9 | Keyframe time base | Panel authors clip-local vs display.from | Native adds spurious `+trim.from`; TS export uses absolute time | L-eval | clip_eval.rs:136-140, preview-evaluation.ts:401-419, keyframe-panel.tsx:91 | Animated properties shift when trim>0 or clip not at 0 | M |
| G10 | Easing families | smoothstep/quadratic/spring/bezier | CSS beziers; ease-in-out-cubic→linear; steps count TODO; bezier handles dropped; spring absent | L-eval | keyframe_eval.rs:31-41,85-90, transition_eval.rs:425-434 | Motion character differs | M |
| G11 | Crop GPU | object-fit inset | Fraction divided by pixels ≈ no-op; dest rect uncropped | L6 GPU shader | executor.rs:2092-2099, builder.rs:256 | Cropped clips wrong on GPU backend | S |
| G12 | Merged clips GPU | Nested layered composition | Blank SolidColor node on GPU (CPU OK) | L6 GPU executor | builder.rs:593-603, manifest.rs:35 | Layered comps blank unless CPU-forced | M-L |
| G13 | Adjustment GPU | Works in preview | Input port never bound → every affected frame errors → silent CPU fallback | L6 GPU binding | builder.rs:552-572, executor.rs:3677, pipeline.rs:318-325 | Hidden performance/consistency cliff; warn-only log | S |
| G14 | Transition reverse flag | Reversed playback | Dropped in ProjectState (no field); zero consumers | L-project-state | project_state.rs:93-107, manifest.rs:32 | Reversed transitions play forward | XS |
| G15 | Decode failure | Browser shows real frame | Gray placeholder frame vec![16u8] into export | L-decoder policy | decoder/lib.rs:424-432 | Successful MP4 containing gray blocks | S policy + M infra |
| G16 | Image EXIF orientation | Browser auto-rotates | No EXIF handling | L-decoder | decoder asset providers | Rotated photos export sideways | S |
| G17 | Fonts | Loaded webfonts | Download failure → bundled Inter, warn-once | L-font store | job.rs:895-898, text_renderer.rs:195-198 | Wrong glyph shapes silently | S |
| G18 | Embedded video audio | Plays in preview | Never decoded natively; relies on extraction companion clip | L-audio (by design) + guard | job.rs:986, audio/lib.rs:45-48 | Projects without extraction export silent | S guard |

---

## E. Silent-fallback report (successful-but-wrong export paths)

Confirmed paths where an MP4 is produced successfully despite incorrect content:

1. **markIn>0** → wrong time range encoded (G1).
2. **Volume ≠ default** → distorted audio (G2).
3. **playbackRate ≠ 1** → wrong pacing (G4).
4. **Decode failure after 3 attempts** → gray frame baked into MP4 (decoder/lib.rs:424-432).
5. **Font download failure** → Inter substitution (job.rs:878-887).
6. **Audio mix error** → `MixedAudio::empty()` → `-an` video-only MP4 (job.rs:649-657; muxer/lib.rs:204).
7. **Unknown blendMode string** → `BlendMode::Normal`, no warning (clip_eval.rs:420).
8. **Unknown mask type** → mask silently skipped (clip_eval.rs:460-465 `_ => continue`).
9. **Transition `reverse: true`** → exported forward (G14).
10. **Per-frame GPU failure** → silent CPU fallback; warn never reaches UI log channels (pipeline.rs:296-325).
11. **Merged clips on a GPU-selected project** → blank layers (G12) — partially mitigated because preflight usually forces CPU.
12. **colormatte malformed hex** → color silently None (project_state.rs:170-177).
13. **`ease-in-out-cubic` / custom bezier handles / steps-count / spring** → linearized (keyframe_eval.rs:38-41,85-90; transition_eval.rs:425-434).
14. **Unsupported sample formats** (planar int24/U32) → samples dropped → silent clip (audio/lib.rs:314-317).

Counter-evidence (fail-closed, working): unknown clip types bail (`project_state.rs:165-167`); visible motion-graphic/illustration/overlay clips error (`validate.rs:56-58`); unknown effects reject even on CPU (`renderer/lib.rs:1002-1007`); unverified transitions abort with `UNSUPPORTED_TRANSITION` (`job.rs:461-526`). Note `normalize_transition_kind`'s cross-dissolve fallback (types.rs:1519-1526) is unreachable in production because the gate runs first.

---

## F. Registry/capability audit — incorrect claims

1. Three `CapabilityRegistry`s claim to mirror `SUPPORTED_TRANSITION_KINDS` ("MUST stay in sync", capability.rs:898-904) but contain **17 of 108 entries** → virtually all modern verified transitions are falsely reported unsupported by `analyze_project_requirements`.
2. `iris-round`: rendered (`executor.rs:2802`), in SUPPORTED+VERIFIED sets, but missing from `TransitionKind::from_str` (capability.rs:529-643) → false block.
3. `star`/`rectangle`: rendered and catalogued (108 ≠ advertised 106) but excluded from `VERIFIED_TRANSITION_KINDS` → submission-gate rejection of rendered kinds.
4. 11 extended effects reported unsupported while GPU+CPU implementations exist (G5/G6).
5. `BrowserFeatureManifest.compare()` reports 48 effects "parsed_by_native" — parsing ≠ rendering; ~24 kinds have no renderer; manifest also omits producible `blur`/`hue-rotate`/`saturate`.
6. Contradiction: capability.rs:891-896 says HSL blends "implemented on GPU and CPU"; manifest.rs:39-40 KNOWN_LOSSES says they fall back to Normal. Code shows they ARE implemented (shaders.rs:2146-2169, lib.rs:1170-1174) — manifest entry stale. Conversely manifest's "unknown effects silently skipped on CPU" is stale too (now hard-errors).
7. `transition-coverage-report.json` artifact: claims 38/14; code reality 106/108 — stale committed report.
8. `feature_registry.rs` marks `strokeColor/strokeWidth` + gallery keys `"mapped"` while `coverage-report.json` records evaluator-stage MISSING and DEGRADED glow/shadow/stroke stages.
9. `ExtractEffect` defined but unregistered in `EffectRegistry` (effects/src/lib.rs:27-51 vs definitions.rs:325) — currently harmless (registry unused on hot path).
10. `schema_version` handshake field is declared, advertised, sent — **never checked anywhere** (messages.rs:82, session.rs:48, adapter:669); version safety rests solely on snapshot-version equality (validate.rs:95-100). Unknown serde fields are silently dropped everywhere (no `deny_unknown_fields`).

### Detailed effect taxonomy (from the effects/registry investigation)

**Editor effect catalog** lives in `video-editor/src/features/editor/data/video-effects.ts` (`VIDEO_EFFECTS`, line 1650, 50 defs; `EffectCategory` 35-55; `GPU_CAPABLE_EFFECTS` 1614-1640) plus `engine/adjustment-effects.ts:ADJUSTMENT_DEFS` (blur/brightness/contrast/saturate quick adjustments) and per-clip Lumetri schema (`engine/lumetri-types.ts:LumetriColorParams`).

Keyed families:

| Family | Kinds |
|---|---|
| Color processing | extract, levels, lighting-effects, procamp, invert, asc-cdl, color-balance, lumetri-color, tint, video-limiter, posterize, sepia, brightness, contrast, saturation, brightness-contrast |
| Blur/sharpen | camera-blur, directional-blur, gaussian-blur, sharpen, unsharp-mask, reduce-interlace-flicker + quick-adjustment blur |
| Distortion | lens-distortion, magnify, mirror, offset, spherize, turbulent-displace, twirl, wave-warp |
| Stylize/FI-FX | glow + 17 `fi-*-fx` (alpha, blur, vignette, mosaic, rounded-crop, stroke, long-shadow, rgb-split, edge-glow, echo-glow, bokeh-blur, focus-blur, glint, light-leaks, volumetric-rays, wonder-glow, camera-shake) |
| Keying | category declared, **zero** effects registered — no chromaKey anywhere |
| Time-based | category declared, **no** effects registered |

**Native path provenance:**
- Core ~15 color/blur kinds: preflight recognizes + inserts into all 3 registries (`capability.rs:162-177`, `863-877/963-977/1038-1052`); eval `effect_eval.rs:evaluate_effect` (9-63) resolves keyframes on `effect.{effectId}.{param}`; `EffectParams::from_browser` (types.rs:423-499) has arms; IR `builder.rs:map_effect` (188) → `EffectStack` (318); GPU `executor.rs:render_effect_stack` (2124) + WGSL `effect_fragment_shader` (4059-4421); CPU `renderer/lib.rs:815-1000`.
- 11 extended kinds: preflight recognizes (`capability.rs:186-199`) but **not inserted** into registries ⇒ false block; canonical fields exist in `types.rs` but `from_browser` has no arms (match ends `_ => {}` at 496) ⇒ user values become defaults; IR/GPU/CPU fully implemented.
- Distortion + fi-*-fx: recognized (`capability.rs:191-216`) but no eval/IR/GPU/CPU ⇒ correctly blocked ⇒ PREVIEW-ONLY.
- GlobalGrading: parser `grading.rs:parse_global_grading` (193-252), IR `builder.rs:151-156`, GPU `executor.rs:3737`, CPU `renderer/grading.rs`, golden `golden-grading` — but `analyzer.rs:193-207` blocks on both backends ⇒ self-blocked.
- Adjustment: snapshot canonicalizes keyframes to `effect.{id}.{param}` (`snapshot-canonicalize.ts:147-168`); native consumes via `effect_eval.rs:26-49` + `builder.rs:552-555` (`RenderNode::Adjustment`) + `executor.rs:render_adjustment` (3663); GPU path errors on the unbound `__composite_accumulator` port.

**Parity evidence gaps:** golden fixtures exist for brightness, colormatte, dissolve, grading, mask*, multi, shape, transition-parity-18. No committed golden/parity for tint, color-balance, extract, lumetri, asc-cdl, levels, procamp, posterize, video-limiter, lighting, glow, camera-blur, directional-blur, unsharp, reduce-flicker, distortions, fi-*-fx. Real-MP4 certification exists only for typography (`final.mp4`) and AV-sync — **not for any effect or transition family**.

---

## G. Determinism audit

| Risk | Evidence | Impact |
|---|---|---|
| HashMap-ordered BFS in graph execution | executor.rs:5073-5074 | Node *execution* order varies run-to-run; composite result z-sorted so pixels stable; traces/diags non-reproducible |
| Font cache conditional GETs | job.rs:243-284 | Same input can pick up updated font bytes on a later run → pixel-level change |
| ffmpeg encode metadata | muxer/lib.rs:159-237 (no `-fflags +bitexact`) | Byte-nondeterministic MP4s; pixels unaffected |
| GPU vendor variance | f32 pipelines, sRGB round-trips (shaders.rs header note) | Cross-vendor differences mitigated by integer-hash noise design (shaders.rs:3264+, types.rs:1573-1579) |
| CPU Normal-blend gamma-space vs GPU linear-space | lib.rs:1812-1817 | Backend-dependent pixels for semi-transparent stacking (correctness more than determinism) |
| `deepCopyDetails` shallow below depth 2 | snapshot.ts:292-311 | Exported snapshot can alias live engine objects — mutation hazard, not yet observed nondeterminism |
| Audio/video length derivations independent | audio/lib.rs:154-162 vs job.rs grid | Tail mismatch ≤ ~1 frame, plus fps skew below |

---

## H. Timeline/source-frame audit

- **Range selection (critical):** confirmed — `start_frame` is validated then ignored; the render clock starts at timeline t=0 (`job.rs:1058`). markIn=5000/markOut=10000 @30fps produces a 150-frame MP4 spanning [0s,5s) — pre-markIn content included, post-5s marked content lost; audio placement (absolute `display.from`, audio/lib.rs:91) lands outside the truncated video and vanishes.
- **Source-frame formula mismatch:** preview seeks `trim.from + elapsed·rate` (video.tsx:504-509); native computes `trim.from + (t − display.from)` with no rate term (clip_eval.rs:231) — correct only for rate=1.
- **fps split:** adapter sends unrounded fps in snapshot (:441) but `Math.round(fps)` in export settings (:674); runtime takes the rounded value for eval grid/encoder/muxer (job.rs:408,665) while `total_frames` was derived from unrounded fps (snapshot.ts:63-65) → 29.97 Hz projects get ~0.1% short outputs and ~1 ms/sec eval drift.
- **Frame-count conventions:** native exclusive loop = N frames; browser export inclusive loop = N+1 (`export-controller.ts:218`); bake engine rounds — three conventions coexist.
- **Boundary windows:** native clip visibility half-open `[from,to)` (clip_eval.rs:17) vs preview epsilon window `[from−0.5ms, to+ε)` (filter-active-clips.ts:21,94); epsilon window includes each clip's first frame; transition shader attached only while `0 < progress < 1` (transition_eval.rs:335) so first/last transition frames lose the shader blend; preview applies presentations at endpoints.
- **Decoder accuracy:** input-seek with 0/0.5/2.0 s two-stage retry, stdout truncation, EOF clamp — reasonable; but cache keys quantize `(time_ms·fps/1000).round()` (decoder/lib.rs:441-442), VFR sources collapse to rounded average fps at probe time (browser-probe.ts:105), and `source_fps` is carried but never read by evaluation/renderer.
- **Same-track overlap resolution:** unspecified on both sides — native decides by clips-vector order after identical z (clip_eval.rs:286-299), preview by separate sort; divergence possible.
- **Transition timing** is otherwise genuinely ported 1:1 (overlap model `transition-overlap.ts:computePresentationWindow` ⇄ `transition_eval.rs:81-106`; ease-in-out progress shape matches) — but easing families differ (preview smoothstep/quadratic; native CSS beziers; `ease-in-out-cubic` → linear; `spring` preview-only, no native counterpart).

---

## I. Performance observations (reported only, not optimized)

1. **One ffmpeg process spawn per decoded frame** including binary lookup inside `decode_frame_sync` (decoder/lib.rs:327-379); `PrefetchProvider` exists but is wired nowhere (prefetch.rs unreferenced) — dominates export time.
2. **Entire movie buffered in RAM before muxing**: `VideoEncoder` accumulates every RGBA frame in a `Vec` until `take_frames` (`encoder/lib.rs:17-82`, called `job.rs:1230`) — 1080p@30fps ×60s ≈ 14 GB before encoding starts.
3. **Per-frame texture uploads**: text rasterized and re-uploaded every frame even when unchanged (`executor.rs:1528-1560`); media uploaded per node occurrence per frame (shared `src` shares one provider but not the upload).
4. **Blocking font downloads on export path** (`job.rs:789-893`, reqwest with CDN revalidation).
5. **O(n²)-ish graph build**: linear scan pairing transition clips per clip (`builder.rs:79`).
6. **Double render under forensic capture**: each captured frame also runs a full CPU reference render (`pipeline.rs:334-337`).
7. **Dead prefetch infrastructure**: `PrefetchProvider`/`PrefetchBuffer` (`decoder/src/prefetch.rs`) referenced nowhere — the intended fix for bottleneck #1 exists but is unwired.

---

## J. Recommended implementation order (missing technologies only)

| # | Item | Effort | Unlocks |
|---|---|---|---|
| 1 | **G5** Preflight registry sync (insert 11 effects + 91 transitions into `CapabilityRegistry`s; parse `iris-round`; resolve star/rectangle verification status) | S | Un-blocks already-working features; removes false export failures |
| 2 | **G2+G3** Audio correctness: volume ÷100, respect track mute + clip enabled, implement fadeInMs/fadeOutMs, channel-count normalization, fail-loud on mix error instead of `-an` | M | Audio goes from "distorted when touched" to trustworthy |
| 3 | **G1** Honor start_frame as render time offset (shift eval grid by `start_frame/fps`; shift audio placement) | S | Correct export ranges |
| 4 | **G4** Add rate term to source-seek math (`clip_eval.rs:231`) + audio playbackRate resample | S-M | Speed changes |
| 5 | **G11** Crop GPU unit fix (`executor.rs:2092`: don't divide fraction by px width; pass dest rect) | XS | Crop correct on GPU |
| 6 | **G7** Unblock GlobalGrading in analyzer; then fidelity work (curves→LUT, HSL multi-key) | S then M | Graded projects export |
| 7 | **G13** Bind `__composite_accumulator` port for Adjustment nodes | S | GPU stays on adjustment projects |
| 8 | **G9** Unify keyframe time base (pick display-relative, remove `+trim.from`, align TS exporter) | M | Animated props stop shifting |
| 9 | **G6** `from_browser` arms for 11 extended effects (params already flow) | S per kind | Effects accept user values |
| 10 | **G8** Multi-mask semantics: define canonical model (union vs chain), port one side to match | M | Cross-backend mask parity |
| 11 | **G12** Merged clips in GPU executor (or force-CPU loudly) | M-L | Layered comps on GPU |
| 12 | **G10** Easing parity: ease-in-out-cubic, steps count, bezier handles, spring decision | M | Motion character |
| 13 | Policy batch: decode-failure fail-closed (G15), EXIF orientation (G16), surface font substitution (G17), embedded-audio guard (G18), reverse flag (G14) | S each | Eliminates silent-wrong class |

---

## K. Appendix: Preview rendering inventory (from the preview-side investigation)

**Entry / composition:** Remotion-based `composition.tsx` with explicit z-index formula `trackOrder*100 + typeOffset(text|caption=20, colormatte|adjustment=10, else=1) + BOUNDARY_HOLD_Z(50)` (older; current `compile-scene.ts` uses `zIndex: trackIndex*1000`). Root background painted via `background.value` wrapper (`player.tsx:321`).

**Per-clip renderers:**
- Video/images via `<Video>`/`<Img>` + `buildEffectStyle` CSS filters and WebGL for GPU-capable effects (`render/effect-executor.ts`, `color-grading-pipeline.ts`).
- Text/caption rendered in `caption-word-renderer.tsx` (behavior modes: plain/currentWord/keywordHighlight/bubbleHighlight/singleWordPunch/blurInactive/glass/splitBlocks/retroPixel/doubleLine/stackedLines). Per-word `<span>` paint: color/opacity, transform, textShadow, stroke (WebkitTextStroke), background boxes, blur for inactive words. `buildCaptionBoxStyle` for solid/gradient/glass fills + border + shadow.
- Layout via `caption-layout.ts` (`justifyContentForAlign`, `resolveLineAlignment`).
- Audio clips: Remotion `<Audio>` with volume normalization 0-100→0-1, track mute, trim, playbackRate (`audio.tsx:5-39`). Embedded video audio via `<Video volume=...>`.
- Waveforms via `@remotion/media-utils` FFT → SVG bars.

**Certified shared evaluator** `render/shared/caption-word-evaluator.ts`: `evaluateWordAnimationAtFrame` (:352) consumed by `caption-word-renderer.tsx:1100-1150` for animation state; `evaluateCaptionWordAtTime`/`resolvedWordToCanonical` consumed by `preview-evaluation.ts:14` for export serialization and parity harnesses. Preview consumes only the animation-state function; layout/colors are duplicated DOM-side.

**Other pixel mechanisms in preview only (not traced to any export adapter):** cached-segment bake engine (Canvas2D captureStream, lower fidelity), seam/boundary-hold machinery, DOM-measurement caption behaviors (`useStraightScale`), CSS-only paint (`mixBlendMode`, `backdropFilter` glass, `backgroundClip:text`), SVG feathered masks, runtime-injected `@keyframes` text animations, motion-graphic React preset components, SVG/CSS audio-bar visualizers, progressBar/progressFrame items.

**Vestigial:** `player/transitions/*` and `animated/text-animated*` trees have no live importers (verified by grep) — they do not affect preview pixels today.

---

## L. Appendix: Snapshot bridge findings (from the bridge investigation)

**Builder:** `createExportSnapshot()` (`video-editor/src/features/editor/render/export/snapshot.ts:43-285`) reads engine state, computes frame range from markIn/markOut, freezes tracks/clips/transitions/keyframes/fonts. `snapshot-canonicalize.ts` migrates keyframe aliases (positionX→x etc.), percent÷100, adjustment→`effect.{id}.{param}`, legacy `crop`→fractions. `convertClip`/`convertSnapshot` (`native-export-adapter.ts:364-479`) maps camelCase→snake_case with documented defaults.

**Properties NOT mapped (lost before/at bridge):**
1. Hidden-track filtering asymmetry (snapshot.ts:72) while clips remain.
2. Merge depth truncation at depth 3 — deeper merges lose layers.
3. UI state (playhead/marks/canvas) never serialized.
4. Sequence model flattened.
5. Font metadata (family/category) dropped.
6. Hardcoded export settings (codec h264, container mp4, quality high, `fps` rounded).
7. sceneRevision hardcoded 0.
8. `deepCopyDetails` shallow below depth 2 (mutates live state risk).

**Asset transfer:** blob: URLs recursively collected → SHA-256 → `POST /import` multipart → `runtime://sha256:<hash>` stored at `decoder/AssetStore`. Fonts: TTF URLs downloaded by Rust (reqwest, 10s timeout, ETag revalidation); weight/style inferred from PostScript name; **download failure → silent Inter fallback** (`job.rs:878-887`).

**Schema:** `crates/protocol/src/snapshot.rs` — `SNAPSHOT_VERSION=2`. Transform (10 fields + defaults), TimeRange (ms), Effect, ExportTransition, ExportKeyframeTrack, Font, GlobalGrading. Schema fields silently default when omitted (no `deny_unknown_fields`).

**`ProjectState::from_snapshot` (`crates/snapshot/src/project_state.rs`):**
- Loud rejection: unknown clip type bail; visible motion-graphic/illustration/overlay in range → error.
- Silent defaults: `is_merged` unwrap_or(false); colormatte bad hex→None; transition `reverse`/`shader`/`family` dropped; track `group/name/locked` dropped; keyframe `id` dropped; `evaluator_version`/`scene_revision` unused.
- Masks travel in `details` and are validated, NOT stripped.
- `normalize_snapshot` silently clamps negative ranges, forces fps≤0→30, etc.

**Version skew:** unknown JSON fields silently ignored (no deny_unknown_fields anywhere). `schema_version` declared/advertised/sent but never compared. Snapshot-version equality is the only real gate (validate.rs:95-100). New clip kinds rejected loudly. Capability gate (`analyze_project_requirements`) blocks unknown effects/blend modes/transitions. Unsupported transition gate replaced the old silent cross-dissolve fallback (`job.rs:461-526`).

**Timing units:** everything milliseconds f64; keyframe `time` compared directly to `ctx.time_ms`; word frames `round()`; encoder gets `Math.round(fps)`. **`start_frame` is render-dead** (validated only, never offsets the render loop at job.rs:1058).

---

## M. Appendix: Native visual pipeline findings (from the pipeline investigation)

**Production export flow:** `run_export_pipeline` (`job.rs:907-959`) runs `analyze_project_requirements`; `preferred_backend()` → None (GPU) or Some(Cpu); if no backend supports → hard fail before render. If GPU registry lacks features → forces CPU. `RenderPipeline::with_backend` then renders.

**Mid-export GPU failure:** `crates/renderer/src/pipeline.rs:296-325` — on `gpu.execute` Err, logs `tracing::warn!("[PIPELINE] GPU render failed for frame N ... falling back to CPU")` and falls through to `cpu.render_frame`. Next frame retries GPU (no sticky switch). Only if BOTH fail does `?` propagate → `PIPELINE_ERROR`. The warn never reaches UI/export-log channels.

**Video decode (per-frame ffmpeg spawn):** `VideoProvider::decode_frame_sync` (`decoder/lib.rs:352-379`) spawns a new ffmpeg per uncached frame. Seek: attempt 1 input-seek `-ss t -i file -frames:v 1`; attempts 2/3 two-stage `t-0.5`/`t-2.0` then output-seek for keyframe stability. Retry on nonzero exit / short stdout; EOF clamped before invocation; after 3 failures returns gray `vec![16u8; expected]` (`lib.rs:424-432`). Cache keys `(time_ms*fps/1000).round()`, capacity 32, evict min index.

**Blend modes:** names parsed (`clip_eval.rs:399-421`); unknown → `_ => Normal` (clip_eval.rs:420, no warning). GPU WGSL all 16 (`shaders.rs:1988-2183`); shader note: sRGB textures auto-convert to linear so blend math is linear-space. CPU `composite_blend` (`lib.rs:1801-1838`): Normal blends raw sRGB bytes in gamma space; non-Normal converts sRGB↔linear "matching GPU" — so the **Normal mode is the actual CPU/GPU divergence**.

**Multi-mask semantics:** GPU = sequential chain, each pass multiplies alpha by that mask's coverage (`executor.rs:3326-3431`, `shaders.rs:4310-4350`); CPU = union-max (`types.rs:854-865`). Divergence: two overlapping 0.5 masks → GPU ≈0.25, CPU =0.5; two disjoint half-coverage masks → CPU shows both halves, GPU second pass erases mask-1 region. Unknown mask type silently skipped (`clip_eval.rs:460-465`). Masks applied to media nodes only (no MaskNode for text/caption).

**Compositing order:** native `track_order*1000` (+500 adjustment) (`clip_eval.rs:286-299`), stable sort; preview current `zIndex = trackIndex*1000`. Divergences: adjustment +500 puts it above text natively (test only asserts weaker invariant); same-track tie order unspecified on both sides.

**Merged clips GPU:** still blank — `ClipType::Merged` → transparent `SolidColor` node (`builder.rs:593-603`); CPU has real `render_merged_clip` (`lib.rs:705+`).

**Adjustment GPU:** builder emits `RenderNode::Adjustment { input: Port::new("__composite_accumulator"), ... }`; `"__composite_accumulator"` is never a produced node id → `executor.rs:3677` always errors when effects present → silent CPU fallback (`pipeline.rs:318-325`).

**Text/caption composite:** GPU path CPU-rasterizes glyphs into bounding-box RGBA (ab_glyph), uploads as texture (`executor.rs:129-130,1451-1560`), internal SSAA downsample. Caption box backgrounds rendered in rasterizer; `glass` ≈ translucent white pill at opacity×0.15 (`typography_eval.rs:411-417`). Documented DEGRADED stages: glow=5-sample ring (amount×0.35, no gaussian), stroke=8-neighbor offset (not vector outline), shadow=soft elliptical (not gaussian box-shadow); per-word blur is real gaussian; glass backdrop approximated as word-primitive blur not true backdrop of underlying video (`evaluation/src/diag.rs:761-786`).

**Crop:** canonicalize → `Crop{top,right,bottom,left}` (`clip_eval.rs:546-610`); CPU skips inverse-mapped-out pixels (lib.rs:1052-1060, matching CSS `clip-path: inset`); **GPU `render_crop` divides fraction by px width ≈ no-op (executor.rs:2092-2099)** and passes `None` dest rect (builder.rs:256) → composite box stays uncropped.

**Silent fallback sweep (pixel-affecting):**
- `job.rs:648-657` audio mix failure → empty samples, video-only proceeds.
- `text_renderer.rs:195-198` missing font → bundled Inter fallback (warn-once).
- `job.rs:895-898` font download panic → empty FontStore → empty FontStore → all text in Inter.
- `render-graph/src/validate.rs:173-178` NaN in transition/opacity/positions = hard error; typography-space NaNs coerced to defaults (`text_render_ir.rs:840`, `typography_eval.rs:380-489` is_finite guards) — value substitution by design.
- `keyframe_eval.rs:38` `// TODO: steps count` — step easing ignores step count (1-step).
- `preflight/manifest.rs:31-48 KNOWN_LOSSES` self-documented losses (reverse dropped, non-numeric effect params dropped, unknown clip_type→Video, merged blank on GPU, easing spring→linear) — several entries now stale (HSL blends & unknown-effect handling actually implemented/corrected).

---

## N. Appendix: Audio stack findings (from the audio investigation)

**Preview:** audio clips `<RemotionAudio>` with `startFrom/endAt` from trim, `playbackRate`, `volume` normalized 0-100→0-1, track mute (`audio.tsx:5-39`). Video embedded audio via `<Video volume=...>`. **Fades NOT applied in timeline preview** (exist only in auto-cut-silence tooling, `engine/audio-preview.ts:14-38`).

**Native decode:** **symphonia 0.5** (`crates/audio/Cargo.toml`); `AudioMixer::decode_audio_file` (`audio/lib.rs:189-274`) probes by extension, default track only, packet loop; S16/S32/F32/F64→f32; **other formats silently dropped** (warn, lib.rs:314-317). Resample **rubato 0.14 SincFixedIn** to 48kHz stereo (`job.rs:648`). Channels from codec, default 2 — **no downmix/upmix** (mono mis-interleaved into stereo).

**Trim:** sample-exact skip after full decode (`lib.rs:103-111`); end bound clipped against decoded length (regression tested `audio_mixer_test.rs:192-245`).

**Mixing:** `render_audio` (`lib.rs:37-187`) iterates `snapshot.clips` Vec, filters `clip_type=="audio"`, additive summing `output[idx]+sample` (`lib.rs:406`), `soft_clip` per-sample (`lib.rs:413-420`), single scalar `details.volume` gain (`lib.rs:93-101`). **Track mute NOT read**; **clip enabled NOT read** (preview drops disabled clips; native plays them).

**Volume bug:** TS `details.volume` (0-100) passed raw; native multiplies raw (`lib.rs:93-98`) → gain ×50 for volume=50 → saturation; preview & browser export divide by 100. Canonical constants (`snapshot.rs:42-48 VOLUME "0..1"`) ignored by the reader.

**Fades:** `fadeInMs/fadeOutMs` declared (`snapshot.rs:44-45`) but **zero consumers** in crates/audio; also hardcoded 0 in TS SceneIR compiler (`compile-audio.ts:99-100`).

**playbackRate:** **never read** in crates/audio → sped clip plays full trimmed source at normal speed (wrong content/duration), silently.

**Embedded video audio:** mixer skips non-"audio" clips (`lib.rs:45-48`); frame pipeline skips audio assets (`job.rs:986`). Matches export contract that import extracts audio to companion clips — but no guard if extraction didn't happen.

**Encoding/muxing:** mixed PCM → temp WAV → ffmpeg `-f rawvideo -framerate <fps> -i pipe:0 -i audio.wav -c:v libx264 -pix_fmt yuv420p -crf 18 -preset ultrafast -c:a aac -b:a 192k -f mp4` (`muxer/lib.rs:159-237`); no `-shortest`, no first-PTS control; if no samples → `-an`. Both inputs start at t=0; duration = max(video,audio); mismatch undetected.

**AV-sync test:** `e2e_av_sync_fixture` (`e2e_export_test.rs:829-881`) — synthetic **silence** (vec![0.0]) mixed, checks duration within 1 frame and audio stream presence; no real content-sync; soft-passes if ffmpeg/ffprobe missing.

**Silent-vanish failure modes (12):** mix failure→empty samples video-only (job.rs:649-657); missing asset `continue`; decode error skip clip; packet error mid-stream partial; per-packet decode warn+continue; unsupported sample format dropped; empty samples→`-an`; trim beyond source→silence; audio/video duration mismatch unlogged; track mute/disabled ignored (wrong audio); volume ×100 bug; no embedded-audio fallback.

**Determinism:** deterministic within pure audio path (Vec iteration, ordered f32 adds, fixed rubato params, content-addressed assets). Only nondeterminism outside: ffmpeg encode threading, asset staging race.

---

## O. Final certification block

```text
CURRENT EXPORT CERTIFICATION

Transitions:        CERTIFIED (rendering + gate) — caveat: preflight registries falsely
                    block most verified kinds (capability.rs:863-1052 holds 17/108 entries)
Typography:         CERTIFIED
Audio:              PARTIAL/BROKEN — volume unit bug distorts any non-default volume;
                    fades/mute/enabled/playbackRate ignored; mix failure silently yields -an MP4
Video rendering:    IMPLEMENTED-NOT-CERTIFIED — decode works (per-frame ffmpeg spawn,
                    gray-frame fallback on failure); no real-MP4 fidelity certification
Effects:            SPLIT — core color/blur family CERTIFIED; tint/color-balance/extract/
                    asc-cdl IMPLEMENTED-NOT-CERTIFIED; 11 kinds BROKEN (implemented,
                    preflight-blocked, params discarded); distortions + fi-*-fx PREVIEW-ONLY
Compositing:        IMPLEMENTED-NOT-CERTIFIED — all 16 blend modes exist; CPU Normal-blend
                    gamma-space vs GPU linear-space divergence unvalidated
Masks:              PARTIAL — rect/oval/polygon+feather+invert+opacity work single-mask;
                    GPU multiply-chain vs CPU union-max diverge structurally; not applied to text
Transforms:         CERTIFIED (TRANSFORM_CONTRACT, golden_parity_test.rs:811)
Keyframes:          PARTIAL — three conflicting time bases across panel/TS-export/native;
                    easing families diverge; steps count TODO; bezier handles dropped
Time remapping:     N/A (absent both sides); playbackRate = BROKEN (ignored natively)
Assets/images:      DEGRADED — no EXIF orientation; CPU nearest-neighbor scaling
Timeline/frame eval:BROKEN for range/speed — markIn>0 exports wrong content; fps rounding skew
Encoding/muxing:    IMPLEMENTED-NOT-CERTIFIED — h264/aac mux works; whole movie RAM-buffered;
                    av_sync test validates synthetic silence only
Other technologies: Shapes IMPL-NOT-CERT (no stroke); chroma key NOT IMPLEMENTED (both sides);
                    audio crossfade primitive MISSING (both sides)
```

**ACTUAL REMAINING GAPS**
1. Export-range selection ignored (markIn/markOut) — wrong content in successful MP4s
2. Audio stack: volume units, fades, mute/enabled, playbackRate, failure modes
3. PlaybackRate absent from native source-seek math
4. Preflight/capability registry drift false-blocking implemented features
5. Extended-effect parameter normalization missing
6. GlobalGrading self-blocked despite goldens
7. Mask multi-mask semantic split GPU/CPU
8. Keyframe time base + easing family splits
9. GPU-specific defects: crop no-op, merged-blank, adjustment accumulator never bound
10. Silent-wrong policy class: gray frames, Inter substitution, unknown blend/mask values

**CRITICAL GAPS**: G1 (range), G2/G3 (audio), G4 (speed), G5 (registry false blocks) — all produce successful-but-wrong MP4s today.

**ARCHITECTURAL GAPS**: three coexisting frame-count conventions (N vs N+1 vs round); schema handshake dead (`schema_version` never checked, no `deny_unknown_fields`); caption-detail registry enforcement log-only in live pipeline (unlike hard gates elsewhere); same-track overlap resolution unspecified on both sides.

**NOT ACTUALLY GAPS**: unknown clip types (loud bail, tested); unsupported transitions (hard gate, replaces old dissolve fallback — `normalize_transition_kind` fallback unreachable in production); gaps between clips (both sides fall to background, parity OK); typography degraded stages (documented, intentional); `normalize_snapshot` repairs (defensive only).

**RECOMMENDED NEXT TECHNOLOGY**: **Preflight registry synchronization (G5)**.

**WHY**: It is pure registration data — hours, not weeks — yet every other capability unlocked downstream (extended effects, global grading path, modern transitions on GPU-selected projects) is currently *guaranteed to fail* at `job.rs:918-926` before a single frame renders. Fixing the audio volume unit (G2, ~2 lines) should land in the same change since it's the smallest critical-correctness fix in the codebase.
