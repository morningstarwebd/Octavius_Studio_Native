# Text / Caption Export Parity — Implementation Plan

**Status:** Property-resolution parity first (P1), then renderer fidelity (P3).
**Locked order:** `Phase 0 (fixture capture) → P1 Property Resolution → Manual Verification → P3 Renderer Fidelity → Transitions`.
**Scope:** `native-export-runtime` (evaluator / runtime loader / renderer / diagnostics).

## Round 2 — corrected diagnosis (full 5.2k-line export log) + fixes applied

The full export log changed several conclusions vs. the first pass. Key corrections:
- **Yellow fill, underline, line-through, box border (width 10), shadow are ALREADY resolving** — only some box fields and bold/italic/stroke/glow were wrong.
- **The red box IS rendering**, but its `color`/`opacity`/`padding`/`radius` were dropped because the editor sends them under **snake_case `box_*` keys** (`box_color`, `box_opacity`, `box_background_enabled`, `box_border_width`, `box_padding_y`, `box_radius_tl/tr/br/bl`) while the evaluator only read camelCase (`boxColor`, `boxOpacity`, …).
- **Font weight 700 → 400**: the editor serializes `fontWeight` as a **string `"700"`** (and/or stores weight in the font's PostScript name), so `as_f64()` returned `None` and defaulted to 400.

### Fixes implemented this round (verified, `cargo test -p ner-evaluation` green)
1. **Font weight/style resolution** — `parse_typography_style` now accepts `fontWeight` as number **or string** and snake `font_weight`; `evaluate_typography` infers weight/style from the clip's referenced font (`infer_clip_font`) when `details` has no explicit value; `job.rs` loader now registers each face with its **real inferred style** (was hardcoded `"regular"`), so Pacifico-Bold/Italic files load correctly.
2. **Synthetic faux-bold / faux-italic** — `text_renderer` detects when the requested weight/style fell back to a lighter/upright face (`get_font_key`) and shears glyphs (italic) / stamps at a small offset (bold) so a single shipped Regular file still reproduces the Preview look.
3. **Box model keys** — `resolve_word_box` + `parse_typography_style` now read **both** camelCase and snake_case `box_*` keys (color, opacity, enabled, border width/color, padding x/y, radius tl/tr/br/bl, radius linked, style, blur, gradient, shadow). Canonical `background_color`/`background_opacity`/`border_radius`/`padding` are now populated from `box_*` so the diagnostic no longer reports them as defaulted.
4. **Text stroke / glow fallbacks** — added `textStroke`/`text_stroke`/`stroke` (object) and `textGlow`/`text_glow` (object) readers so these properties resolve when the editor doesn't use the `effects.*` structure.
5. **Shadow** — left unchanged (confirmed resolving correctly); only renderer fidelity tuning remains (P3).
6. **Rotation** — input left unchanged (confirmed reaching GPU at 19°); transformed-output AABB/pivot geometry is a P3 follow-up (investigate using the full styled box as source geometry).
7. **Diagnostic** — box fields now reach canonical, shrinking the "no canonical counterpart" gap.

### Still to verify with fixtures (Phase 0 capture hook already wired: `NER_DUMP_SNAPSHOT=1`)
- Exact editor key names for **stroke** and **glow** (fallbacks added are best-guess; confirm against raw snapshot).
- Real transformed-AABB/pivot behavior for rotated styled box (P3).
- Whether `layout.box_height` should incorporate padding (currently reports content height; rendered envelope already expands via `WordBox`).

## Standing rule (apply everywhere, from now on)
**No property may silently default.** Whenever an editor value exists but the evaluator
chooses `0` / `null` / `default` / `fallback`, the trace MUST emit `DEFAULTED` and include
`expected value`, `actual value`, and `stage`. This prevents the current false
`0 property problems` signal while the export is visibly wrong. (Trace upgrade is tracked
under Phase 0 → diagnostics; the fixture capture below is the immediate first step.)

---

## 0. Diagnosis summary (manual tests + code investigation)

| Property | Manual result | Code finding | Class |
|---|---|---|---|
| Font family | works | `Editor→Snapshot→Evaluator→FontStore→Renderer` confirmed working | OK |
| Text color | works | `fillColor` reaches renderer | OK |
| Text case | works | typography props flowing | OK |
| **Bold** | no change | `job.rs` registers every font with hardcoded `style:"regular"` (lines 731, 753); only Regular face loaded | Property-resolution |
| **Italic** | no change | `get_font(weight, style)` exists but only Regular face is loaded | Property-resolution |
| **Background box** | color present, opacity `0`, box invisible | `typography_eval.rs:501` `backgroundOpacity` default `0`; `resolve_word_box` opacity not honored | Property-resolution |
| **Shadow** | moved far, nothing | `shadow` params arrive as `0` (key mismatch / not sent) | Property-resolution |
| Glow | appears, looks wrong | reaches renderer, math bad | Renderer-fidelity (DEGRADED) |
| Stroke | appears, wrong | reaches renderer, weak geometry | Renderer-fidelity (DEGRADED) |
| Gradient | appears, angle wrong | dispatch works, coordinate/angle convention wrong | Renderer-fidelity |
| **Rotation** | no rotation exported | `builder.rs` forwards `rotate` but `clip.transform.rotate == 0` upstream | Property-resolution |
| **Caption color** | exports yellow | `word_resolve.rs:161-165` defaults `active_color = #FFD700` | Property-resolution |
| **Caption whitespace** | `Caption Text` → `CaptionText` | `typography_eval.rs` uses `split_whitespace()` (lines 979, 912) | Property-resolution |
| Per-word styling | not working | `parse_word_data()` supports it; either editor not sending maps or maps not arriving | Property-resolution (verify) |

**Conclusion:** Most failures are wrong defaults / missing properties / incorrect mapping /
font-face registration / lost transform / whitespace destruction — **not** renderer capability.
Fix the pipeline first; fidelity after.

---

## Phase 0 — Minimal fixture capture (DO THIS FIRST)

**Why first:** Rotation, background box, caption yellow, and shadow all *looked* like renderer
problems but are actually upstream (snapshot mapping / default fallback / zero values). One
fixture capture prevents patching the wrong subsystem.

**How to capture (already implemented in `crates/runtime/src/job.rs`):**
Run a manual export with the env var set:
```
NER_DUMP_SNAPSHOT=1
# optional: NER_FIXTURE_DIR=/abs/path   (default: tests/fixtures, resolved against CWD)
```
`run_export_pipeline` serializes the **raw incoming `ExportSnapshot`** to
`tests/fixtures/raw-snapshot-<job_id>.json` and logs `[FIXTURE] wrote raw snapshot -> …`.

**Capture one fixture per failing property** and inspect the relevant fields:

- **Fixture A — Bold/Italic** (Inter / 700 / Italic): confirm `fontFamily`, `fontWeight`,
  `fontStyle` actually reach native.
- **Fixture B — Background Box** (purple, opacity 100%, radius, padding, border): inspect
  `backgroundColor`, `backgroundOpacity`, `boxOpacity`, `boxBackgroundEnabled` — we only know
  opacity becomes `0` somewhere.
- **Fixture C — Shadow**: capture the actual editor payload (not assumptions) for
  `boxShadow` / `effects.shadow.layers[]`.
- **Fixture D — Rotation** (most important): inspect `clip.transform.rotate`. If it is already
  `0` in the snapshot → **native runtime is innocent**, fix the editor/snapshot mapping.
- **Fixture E — Caption White**: inspect `color`, `activeColor` to see why yellow fallback wins.
- **Fixture F — Caption Spacing**: inspect `words[]` and raw caption text to confirm
  `split_whitespace()` is the culprit.

Each fixture tells us whether the gap is (a) editor not sending, (b) snapshot adapter dropping,
or (c) evaluator defaulting — which determines where the fix goes.

---

## P1 — Property resolution (implement in this exact order)

> Re-order note: implement Bold/Italic first (highest confidence — `style:"regular"` is the
> smoking gun), then Rotation (to stop wasting time in native if it's editor-side), then the
> easy high-visibility wins, then the rest.

### 1. Bold — `crates/runtime/src/job.rs` (font-face registration)
- **Root cause:** `job.rs:720` infers only `weight` (`infer_font_weight`); lines 731 & 753
  register **every** font with hardcoded `style: "regular"`. A Bold/Italic file is stored as
  Regular, so `text_renderer.rs:386-387` requesting `(family, 700, "italic")` falls back.
- **Fix:**
  1. Add `infer_font_style(post_script_name, family)` (detect `Italic` / `Oblique` / `BoldItalic`)
     and pass the **real** style into `store.load_font(&family, weight, style, bytes)` at 731 & 753.
  2. Confirm the snapshot font manifest carries a distinct URL/entry per `(weight, style)`.
  3. **Synthetic fallback** in `text_renderer.rs` (`FontStore.get_font` 113 + raster 386): when no
     exact face exists, synthesize **faux-bold** (expand regular glyph coverage) and
     **synthetic-italic** (shear) so bold/italic always render.
- **Verify:** golden test — `WordLayout.font_weight=700` / `font_style="italic"` selects a
  non-Regular face; exported glyph differs from Regular.

### 2. Italic — covered by #1 (`infer_font_style` + synthetic-italic).

### 3. Rotation — `clip_eval.rs` / protocol `snapshot.rs`
- **Root cause:** `evaluate_transform` (`clip_eval.rs:346-373`) reads `base.rotate` from
  `clip.transform` (protocol `snapshot.rs:172` `pub rotate: f64`); `builder.rs:488,511` forwards
  it. Failure ⇒ `clip.transform.rotate == 0` in the snapshot (editor sends rotation under a
  different key, e.g. `rotation` / `rotationDeg`, or omits it for text clips).
- **Fix:** confirm via Fixture D; add serde `alias` on `Transform.rotate` (e.g. `rotation`,
  `rotationDeg`) if the editor uses those, or fix the upstream snapshot mapping so text-clip
  rotation populates `clip.transform.rotate`. If the fixture shows the editor never sends it →
  **browser-side fix, document, don't fake in native.**
- **Verify:** golden test — text clip with rotation ≠ 0 produces a `RenderNode::Transform` with
  `rotate ≠ 0`.

### 4. Caption default color (yellow → white) — `crates/evaluation/src/word_resolve.rs`
- **Root cause:** `read_word_defaults` (153-177) hardcodes `active_color = "#FFD700"` when the
  editor doesn't send `activeColor` / `color`.
- **Fix:** make the editor's `details.color` / `details.activeColor` (read at 156-165)
  authoritative; only fall back to yellow when genuinely absent. Verify `resolve_word_color`
  (182-241) per-mode matches the browser `getWordColor`.
- **Verify:** golden test — white-default caption exports white (no yellow active word).

### 5. Background box opacity — `crates/evaluation/src/typography_eval.rs`
- **Root cause:** `parse_typography_style` reads `backgroundOpacity` (501, default `0.0`);
  `resolve_word_box` (568-689) sets opacity from `boxOpacity` / `bg_fallback.1`. Trace shows
  `#8120fd` + `opacity 0` → configured opacity isn't reaching `bg_fallback`.
- **Fix:** honor the editor's actual box opacity — align the key the editor sends
  (`backgroundOpacity` vs `boxOpacity` vs `boxBackgroundOpacity`) so `WordBox.opacity` is the
  configured value; keep `enabled = true` whenever a background color is present.
- **Verify:** golden test — configured purple box with opacity `1.0` reaches
  `WordLayout.word_box.opacity == 1.0` (not `0`).

### 6. Shadow parameters — `typography_eval.rs` → `WordLayout.word_shadow`
- **Root cause:** `parse_typography_style` reads `boxShadow` (311) and `effects.shadow` layers
  (449-468) into `shadow_layers`, landed on `WordLayout.word_shadow` (1228). Trace shows `0/0/0`
  → editor's shadow key differs from what's parsed (or isn't sent).
- **Fix:** using Fixture C, align key names (e.g. `effects.shadow.layers[].{x,y,blur,color}` /
  `boxShadow`), then confirm non-zero values reach `word_shadow`.
- **Verify:** golden test — shadow moved far → `word_shadow` shows non-zero `x/y/blur`.

### 7. Caption whitespace — `typography_eval.rs` tokenization
- **Root cause:** `layout_with_style_full` uses `split_whitespace()` (979, 912) which discards
  inter-word spacing → `Caption Text` → `CaptionText`.
- **Fix:** tokenize preserving word separators; render the space runs (or carry `word_spacing`
  between words) to match the Preview's whitespace semantics, rather than injecting a fixed px gap.
- **Verify:** golden test — `Caption Text` exports with the space preserved.

---

## P2 — Manual Verification (no renderer changes)
After P1, re-run the manual battery. Expected: Bold ✅, Italic ✅, Background box visible ✅,
Shadow appears ✅, Rotation works ✅, Caption stays white ✅, Spacing preserved ✅, Per-word
overrides work ✅. **Do not touch glow / stroke / gradient yet.**

## P3 — Renderer fidelity (only after P2 passes)
Now the right values arrive; fix the math for the items the audit already marks `DEGRADED`:
- **Gradient** angle / coordinate-space (`text_renderer.rs` gradient fill).
- **Glow** kernel (proper blurred mask + intensity, `word_glow`).
- **Stroke / Outline** real glyph-outline geometry + joins (`word_stroke` / `word_outline`).
- **Shadow** blur / falloff quality (`word_shadow`).
- **Background** rounded-rect SDF with per-corner radius, border, gradient, opacity (`WordBox`).
- **Rotation pivot** exactness (already forwarded; validate against fixtures).

---

## Execution notes
- One property at a time, each with a golden/regression test from its captured fixture; re-run
  `text_caption_coverage_audit` so the **56 OK / 3 DEGRADED** baseline holds. The 3 DEGRADED
  (glow / stroke / shadow) move to `RESOLVED` only in P3.
- All changes stay inside `native-export-runtime`. No new visual primitives in P1.
- If a P1 fixture shows the editor **doesn't send** the property at all (e.g. rotation key truly
  absent), that item is a browser-side fix — document it, don't fake it in native.
- **Standing rule:** any `editor value exists` but evaluator emits `0/null/default/fallback`
  → trace MUST emit `DEFAULTED` with expected/actual/stage.

## Immediate next step
Run manual exports with `NER_DUMP_SNAPSHOT=1` for Fixtures A–F and inspect the raw snapshots.
Begin code fixes with **P1 #1 (Bold/Italic)** only after confirming the editor actually sends
`fontWeight`/`fontStyle` (Fixture A) — which the `job.rs: style:"regular"` finding makes highly
likely, but the capture removes the last doubt.

## Round 3 — geometry fix (bottleneck moved to raster/transform bounds)

Full-export-log diagnosis confirmed: data resolution (fontWeight 700, box color/opacity/padding/
radius/border) now reaches `WordBox` correctly, but the **visual barely changed** because the
downstream geometry was still `source × scale` and the rotated text was being clipped.

### Root cause (log-proven)
- The clip-level 19° rotation is applied by the **Transform node**, but both the render-graph
  builder and the GPU `render_transform` sized the output to `source × |scale|` (⇒ `387×258`
  texture → `329×219` target) with **no rotation over-extent**. So the rotated styled box (incl.
  its 10px white border + red background) was clipped to that rectangle — exactly the
  "border doesn't match / layout compressed" symptom.

### Fixes applied (verified: `cargo test -p ner-render-graph` 16 pass; workspace builds)
1. **Rotation AABB expansion** — `render-graph/src/builder.rs`: when `rotate != 0`, the Transform
   node output rect is sized to the rotated AABB of the scaled source (matches `composite_rotated`'s
   math), and the expanded rect is centered on the source box center so rotation stays put. Pivot
   stays `anchor × source bbox` (GPU shader's fixed-point contract — existing test enforces this).
2. **GPU executor expansion** — `gpu/src/executor.rs: render_transform` now allocates
   `out_w × out_h` = rotated AABB of `source × |scale|` instead of `source × scale`, so the GPU
   output is no longer clipped to the un-rotated rectangle.

### Still to verify / consider
- Run the export and confirm the rotated box is no longer clipped (target should now be ~`449×370`,
  not `329×219`).
- **Per-word vs unified box**: clip-level box background currently resolves to a **per-word** `WordBox`
  (each word "New"/"Text" gets its own red box). If the Preview draws ONE box around the whole text
  line, that is a remaining fidelity gap to reconcile (rasterizer would draw one combined box behind
  all words). Revisit after the rotation clipping is confirmed fixed visually.
- Stroke/Glow: only fix mapping if the rerun actually enabled them (user may not have); my fallback
  readers (`textStroke`/`textGlow`/…) remain best-guess until confirmed against a raw snapshot.
- Diagnostic "0 property problems" is still optimistic — the trace should flag unresolved/unrendered
  primitives (stroke/glow when enabled, rotation AABB) rather than only comparing known fields.

## Round 4 — unified box + SSAA raster (approved)

Two highest-confidence defects from the investigation, addressed together (approved by user):

### WS-1 — forensic bisection
- `gpu/src/executor.rs: render_transform` now takes `frame_idx: u64` and, gated on
  `diag_enabled() && should_log_frame(frame_idx)`, dumps `diag_dump/text_<id>_f<idx>_transform.png`
  (post-upload bitmap) alongside the existing pre-upload `text_<id>_f0.png`. With `EXPORT_DIAG=1`
  this tells us whether the rasterizer or the GPU transform pass is at fault for soft edges.
- New `[TEXT_RASTER]` diagnostic in `render_text_node` reports texture size / memory at rs≠1.

### WS-2 — unified plain-text box (one run box, not per-word)
- `word_resolve.rs`: added `resolve_text_group_box(clip, bg_fallback, has_per_word_bg)` →
  `Some(group_box)` when a clip-level box exists and no word overrides it; `None` when any word
  carries its own background (per-word path preserved) or no box is configured.
- `clip_eval.rs`: `caption_group_box` now resolved for **all** modes via `resolve_text_group_box`
  (no mode gate) — plain text now rides the same unified group-box path as captions.
- `typography_eval.rs`: `resolve_word_box` made `pub(crate)`; `suppress_per_word_bg` =
  `caption_group.is_some() && !has_per_word_bg`, where `has_per_word_bg` detects `wordBoxes` /
  `wordBackgrounds` detail objects.
- `text_renderer.rs`: `draw_caption_group_background` unions all active words for `mode ==
  "splitBlocks" || mode == "plain"` (one continuous box behind the run). For multi-line plain text
  the current choice is block-level union — **MUST confirm against Preview before merge** (Decision 2).
- Test `resolve_text_group_box_unifies_plain_text_run` added.

### WS-3 — SSAA raster (fixes soft/resampled edges)
- `RenderNode::Text` gains `raster_scale: f64`. `builder.rs`: `raster_scale_env()` reads
  `NER_RASTER_SCALE` (default `2.0`; `0.85` isolates the raster for diagnostics, `1` = 1x).
- The texture is allocated `bounds × raster_scale`; the Transform node's **output size is unchanged**
  (`base × |clip_scale|` — rs cancels), only its scale is `clip_scale / raster_scale` (the SSAA
  downsample). Pivot stays `anchor × (rs×base)` (fixed point).
- `gpu/src/executor.rs: render_text_node` scales every word geometry by `raster_scale` so the
  high-res texture lines up; non-transform dest uses the original `dest_bounds` (placement unaffected).
- Pure helper `text_raster_transform_params` (output box = `base × |clip_scale|`, scale =
  `clip_scale / rs`) extracted + unit-tested `test_text_raster_transform_params_supersample_invariant`
  (no env/GPU race → the net-output-size invariant is regression-proof).
- 3 builder tests pinned to `NER_RASTER_SCALE=1`; `executor_error_test.rs` literal updated with
  `raster_scale: 1.0`.

### Verified
- `cargo test -p ner-evaluation` 130+63 pass; `-p ner-render-graph` 11+17 pass; `-p ner-gpu`
  20+34 pass. Workspace builds.

### Remaining before claiming parity
- **Manual visual check**: run `EXPORT_DIAG=1 NER_DUMP_SNAPSHOT=1` and compare
  `diag_dump/text_*_f0.png` (pre-upload raster) vs `text_*_f0_transform.png` (post-upload) and the
  Preview screenshot — confirm single unified box + sharper edges.
- Confirm multi-line plain-text box behavior in Preview (per-line vs block union).
- Known open gaps still tracked (NOT solved by Round 4): browser font metrics/kerning/hinting,
  glow algorithm, stroke algorithm, gradient angle/coordinate mapping, caption `split_whitespace`,
  `#FFD700` caption color fallback.
- Post-Round-4 parity estimate: ~70–85%, not 100%.

---

## Round 5 - Move SSAA entirely into the executor (graph = pure scene geometry)

### Decision (user-approved)
Render quality must never affect scene geometry. raster_scale (SSAA) is a RENDERER concern and is
removed from the render graph; RenderNode::Text.bounds is now the final output geometry (base,
no rs inflation). The Transform node stays 1x-identical (source_width = base, scale_x = clip scale).
NER_RASTER_SCALE is read inside RenderGraphExecutor (default 1.0 during bisect; restore 2.0 after).

### Changes
- render-graph/src/types.rs: RenderNode::Text no longer carries raster_scale.
- render-graph/src/builder.rs: removed raster_scale_env() and the rs-version
  text_raster_transform_params; added pub fn text_transform_params(base_w, base_h,
  clip_scale_x, clip_scale_y) -> (box_w, box_h, scale_x, scale_y) = base * |clip_scale|.
  bounds = clamped base (no rs inflation); Transform node uses text_transform_params(bounds...)
  with scale_x = clip_scale, source_width = bw (base); dest_bounds refs replaced by bounds;
  removed raster_scale from the Text push.
- gpu/src/executor.rs:
  - RenderGraphExecutor gains text_supersample: f64, initialized in new() from NER_RASTER_SCALE
    (default 1.0).
  - render_text_node reads self.text_supersample (param removed); allocates tex_w x tex_h = bbox*rs
    (ceil); scales word geometry AND box model (caption_group_box + per-word word_box) by rs via the
    new free fn scale_box_geometry; [TEXT_RASTER]/dump/upload/readback diagnostics use tex_w/tex_h.
  - Added downscale_text_raster(...) (reuses render_transform with scale = 1/rs) returning the
    base-size texture, so the returned node texture is scene-sized regardless of SSAA.
  - Caller updated to not pass raster_scale.
- render-graph/tests/builder_roundtrip.rs: removed 3 NER_RASTER_SCALE=1 pins; replaced
  test_text_raster_transform_params_supersample_invariant with test_text_transform_params_base_scale
  + test_build_graph_bounds_independent_of_raster_scale (builds graph at NER_RASTER_SCALE=1 and =2
  and asserts Text node bounds are byte-identical - the architectural guard).
- tests/tests/executor_error_test.rs: removed raster_scale: 1.0 from the RenderNode::Text literal.

### Bisect protocol (user-confirmed)
- Test A: EXPORT_DIAG=1 NER_DUMP_SNAPSHOT=1 NER_RASTER_SCALE=1 - verify box geometry, transform,
  shadow, placement; ignore sharpness.
- Test B: NER_RASTER_SCALE=2 - must produce IDENTICAL geometry (only sharper). If bounds differ
  between A and B => BUG (SSAA must never alter layout).

### Verified
- cargo test -p ner-render-graph 11+18 pass (incl. new bounds-invariant guard);
  -p ner-evaluation 130+63 pass; -p ner-gpu 20+34 pass.
- gpu_unknown_transition_errors (integration test) FAILS, but confirmed PRE-EXISTING: fails on
  clean HEAD via git stash - unrelated to Round 5 (transition validation, not text).

### Still open (unchanged from Round 4)
- resolved=16 defaulted=69 Snapshot->Evaluator propagation gap (shadows, typography variants,
  glow, box variants, caption styling) - NOT fixed by Round 5.
- Multi-line plain-text box behavior (block vs per-line) - needs Preview confirmation.
- Known renderer gaps: browser font metrics/kerning/hinting, glow/stroke algorithms, gradient
  angle/coord mapping, caption split_whitespace, #FFD700 caption color fallback.
- No browser/GPU/visual verification possible here; user must run the diagnostic export and compare
  diag_dump/text_*_f0.png (pre-upload) + text_*_f0_transform.png (post-transform) vs Preview.

---

## Round 6 - caption_group_box was being suppressed by a wrong per-word latch (native path)

### Context
Editor investigation (separate prompt) confirmed the editor is CORRECT for plain text: it draws ONE
unified container box (width: fit-content + padding from oxPaddingX). So the export mismatch is
a genuine native-side bug, not a faithful copy of a broken editor state. Native diagnostics showed
caption_group_box = None while word_box[i] = Some(...) - the exact opposite of the editor model.

### Root cause
In clip_eval.rs, caption_group_box is built via 
esolve_text_group_box(clip, bg, has_per_word_bg).
The latch has_per_word_bg was computed as words.iter().any(|w| w.background_color.is_some()). But
parse_typography_style maps oxColor -> style.background_color (typography_eval.rs:504-505), and
uild_layout inherits that into EVERY word's ackground_color (typography_eval.rs:1730). So a plain
clip-level box made word.background_color Some on all words -> latch fired -> group box suppressed ->
export fell back to two separate word boxes ([New][Text]).

Meanwhile 	ypography_eval.rs:1629 computes suppress_per_word_bg from the CORRECT latch
(wordBoxes/wordBackgrounds detail objects). The two latches disagreed; clip_eval's wrong one won
for caption_group_box.

### Fix
clip_eval.rs: has_per_word_bg now uses the same wordBoxes/wordBackgrounds detail-object latch as
	ypography_eval (not word.background_color). Result: plain clip-level box -> caption_group_box =
Some, all word_box = None (single unified box, matching the editor). A real per-word override
(wordBoxes present) still -> caption_group_box = None, per-word word_box = Some.

### Verified
- New regression test plain_text_clip_level_box_unifies_group_box_and_suppresses_per_word in
  clip_eval.rs: exercises evaluate_clip end-to-end; asserts unified group box + suppressed per-word
  boxes for clip-level box, and the inverse for a per-word override. Passes.
- cargo test -p ner-evaluation 131+63 pass (no regression).
- Compiles within existing evaluator signatures (no API change).

### Remaining
- Re-run EXPORT_DIAG=1 NER_DUMP_SNAPSHOT=1 NER_RASTER_SCALE=1 and confirm the export now paints ONE
  box [        New Text        ] (not two) and that caption_group_box = Some in the trace.
- Multi-line plain-text box (block vs per-line) still needs Preview confirmation.
- esolved=16 defaulted=69 propagation gap and renderer gaps (font metrics, glow/stroke, gradient
  mapping, #FFD700) still tracked separately.

---

## Round 7 - unify group-box path + attach clip-level shadow (native typography path)

Follow-up to the user's latest diagnostic log: caption_group_box now populated (Round 6 worked) with
color/border/radius, BUT words[0].word_box and words[1].word_box were STILL Some (both representations
alive) so output unchanged; caption_group_box.shadow = None though snapshot effects.shadow exists; and
caption_group_box.padding_x/y = 0 though the box inspector supports padding. Root-cause triage traced
three distinct native bugs.

### Bug 1 - group box still suppressed at the layout level (typography_eval.rs)
build_layout computed its own caption_group via `caption_group_box_for(clip)` (word_resolve.rs:287),
which REQUIRES the raw `boxBackgroundEnabled` boolean AND a non-transparent color, while the clip path
(resolve_text_group_box) enables a box whenever `boxColor` is present (ignores boxBackgroundEnabled).
They disagreed, so build_layout's suppress_per_word_bg stayed false -> word_box = Some for every word,
even though clip_eval's caption_group_box was Some. Two representations alive => render unchanged.

Fix: typography_eval.rs:1624 now uses `resolve_text_group_box(clip, (style.background_color.as_deref(),
style.background_opacity), has_per_word_bg)` - the SAME fn clip_eval uses. Now suppress_per_word_bg is
true for a clip-level box and all word_box = None. (has_per_word_bg is hoisted above the caption_group
computation so it is in scope.)

### Bug 3 - group box shadow dropped (clip_eval.rs)
resolve_text_group_box -> resolve_word_box only attached a per-word `boxShadow2` shadow. Clip-level
boxes carry their drop shadow via the editor's `effects.shadow` / `shadow_layers` (and legacy
`boxShadow`), which parse_typography_style collects into `style.shadow_layers`. So the unified group
box rendered with shadow = None.

Fix: clip_eval.rs after resolve_text_group_box, if the group box has no shadow, attach
`style.shadow_layers.first().cloned()`. Verified for both `effects.shadow = { enabled, layers:[...] }`
and legacy `boxShadow = { x, y, blur, color }`.

### Bug 2 - group box padding = 0 (UPSTREAM emission gap, NOT native typography_eval)
resolve_word_box reads padding from `per_word.boxPaddingX` (wordBoxes["0"]) then falls back to
`details.boxPaddingX` / `containerPaddingX` (typography_eval.rs:720-723). Unit tests prove this mapping
works (clip_eval.rs clip with boxPaddingX:24 -> caption_group_box.padding_x == 24; typography_eval.rs
boxPaddingX:6 -> 6). The native path is therefore CORRECT. The user's log shows padding_x=0 for BOTH the
group box and the per-word boxes, which is only possible if the export snapshot's clip.details lacks
boxPaddingX/boxPaddingY entirely. The snapshot DOES carry boxColor/boxRadius/boxBorderWidth (the group
box had color=#f70606, border 7, radius 120) but omits the padding keys -> a SELECTIVE emission gap in
the export payload (editor -> native), NOT in typography_eval. Out of the scoped native typography path
("do not touch editor code"); tracked as part of the resolved=16/defaulted=69 Snapshot->Evaluator gap.
Native regression test pins the mapping so it works the moment boxPaddingX reaches details.

### Verified
- New regression tests in clip_eval.rs:
  - plain_text_clip_level_box_attaches_shadow_to_group_box (effects.shadow + legacy boxShadow attach).
  - plain_text_clip_level_box_unifies_group_box_and_suppresses_per_word now also asserts
    caption_group_box.padding_x == 24 / padding_y == 12 (locks the padding mapping).
- cargo test -p ner-evaluation 132+63 pass (no regression). Suppress (Round 6) + shadow + padding-when-
  present all covered.
- No public API change; changes are internal to the evaluator.

### Remaining (user to confirm via diagnostic)
- Re-run EXPORT_DIAG=1 NER_DUMP_SNAPSHOT=1 NER_RASTER_SCALE=1. Expect: caption_group_box = Some,
  ALL word_box = None, caption_group_box.shadow = Some (x/y/blur from effects.shadow), and
  caption_group_box.padding_x/y = (editor boxPaddingX/Y) ONCE the export snapshot emits boxPaddingX/Y.
- Bug 2 (padding) requires the export snapshot to include boxPaddingX/boxPaddingY (currently only
  boxColor/boxRadius/boxBorderWidth are emitted). Fix lives in the editor->native snapshot emission,
  outside this round's scope; recommend adding boxPaddingX/boxPaddingY to the emitted clip.details.

---

## Round 8 - Renderer consumption audit (the real "output doesn't change" cause)

After Rounds 5-7 the evaluator was correct (caption_group_box = Some, word_box = None, shadow
attached) yet the image stayed a per-word red box. That is the classic signal: the renderer is not
consuming the structure we fixed. Audit walked BACKWARDS from the draw calls:

- gpu/src/executor.rs render_text_node (1055) builds an EvaluatedTypography from the RenderNode and
  calls ner_evaluation::text_renderer::render_text (1184). caption_group_box IS plumbed (builder.rs:491
  clones typo.caption_group_box into RenderNode::Text; executor passes it through).
- text_renderer::render_text (277): draw_caption_group_background (310) DOES draw the unified box via
  render_box_at -> fill + border + radius + padding. So "renderer ignores caption_group_box" is FALSE
  for those four properties.
- BUT two renderer bugs overrode it:
  1. Per-word pass (render_word_block 394-425) drew a LEGACY background from word.background_color
     whenever word.word_box was None. build_layout (typography_eval.rs:1730) inherits style.background_color
     (the clip-level boxColor) into EVERY word's background_color, so even with word_box = None each word
     repainted its own box on top of the single unified box. Net effect: two/per-word boxes, output
     unchanged. THIS is the bug that made all evaluator fixes invisible.
  2. Group-box SHADOW was never painted: render_box_at only draws fill + border; draw_caption_group_
     background did not draw a shadow. So the clip-level shadow (Round 7) sat in the data but never hit
     pixels.

### Fixes (text_renderer.rs)
- Generalized render_word_shadow -> render_rect_shadow (rect-based, reused by both per-word and group box).
- draw_caption_group_background now paints group_box.shadow via render_rect_shadow BEFORE render_box_at.
- render_word_block guards the per-word background block with `if typography.caption_group_box.is_none()`:
  when a unified group box exists, per-word backgrounds (box-model AND legacy background_color) are
  suppressed, so only the single unified box is drawn.

### Verified
- New renderer regression tests (text_renderer.rs::tests):
  - unified_caption_group_box_spans_gap_not_per_word_boxes: two words 270px apart; with group box the
    GAP between them is filled (proves ONE unified box, not two). Control: without group box the gap is
    empty (per-word legacy boxes).
  - unified_caption_group_box_draws_shadow: group box shadow is painted below the box (non-zero alpha
    outside the fill).
- cargo test -p ner-evaluation 134+63 pass.

### Remaining (user to confirm via diagnostic)
- Re-run EXPORT_DIAG=1 NER_DUMP_SNAPSHOT=1 NER_RASTER_SCALE=1. Expect: ONE box spanning the whole run
  (not per-word), with the clip-level shadow and border/radius; word_box = None; padding follows once the
  snapshot emits boxPaddingX/Y (Round 7 Bug 2).
- If the image STILL shows per-word boxes after this, the only remaining hypothesis is a second/legacy
  text rasterization path not going through text_renderer::render_text (suspect #3) - would need a grep
  for every render_text / draw_caption call site to confirm it is the sole path.

---

## Round 9 - whitespace fix + remaining clarifiers (from clean diagnostic log)

The latest diagnostic log separated three confirmations and one clarification:

### Fix A - missing whitespace advance (FIXED in native layout)
The log proved line width = width(New) + width(Text) with ZERO space advance; word_spacing=null,
canonical wordSpacing=0. Root cause: `text.split_whitespace()` discards the literal space, and both
layout paths used `gap = word_spacing` (defaults 0) with no space-glyph advance. So the renderer box was
correct but words stuck together.
- typography_eval.rs layout_with_style_full (plain path): line 1235/1277/1296 now use
  `space_advance + word_spacing` where `space_advance = measurer.measure(" ", font_size, weight, family)`.
- typography_eval.rs layout_caption_ts_parity (caption path, used when wordBehavior present): renamed
  `_word_spacing` -> `word_spacing`, added space_advance, and line 1793/1952 now include the inter-word
  gap. The trailing gap in `x += width + letter_spacing + gap` becomes the next word's leading space.
- New regression test layout_preserves_inter_word_space: two words "New"/"Text" must have a positive gap
  AND line width must exceed bare word-width sum. Passes.
- Note: export layout uses HeuristicTextMeasurer (0.6*font_size/char), so space_advance is heuristic
  (~0.6*font_size). Exact px parity with Preview depends on real-font metrics (known gap, separate).

### Verified - four-corner radius (no code change)
render_box_at (text_renderer.rs:1223) passes `radii = (radius_tl, radius_tr, radius_bl, radius_br)` to
rounded_rect_contains, which selects the per-quadrant radius. So all four independent radii ARE honored;
the renderer does not collapse to a generic rounded rect. The logged asymmetric values (TL=120, TR=0,
BL=0, BR=120) are therefore a MODEL-LEVEL question: if Preview renders all four corners rounded, the
snapshot's radius values differ (radiusLinked handling) - compare against Preview; not a renderer bug.

### Clarify - shadow semantics (RESOLVED: box shadow, no code change)
User confirmed the shadow is a black offset behind the box - a BOX-shadow halo (the box is the last/behind
entity, so the shadow peeks out around it). That is exactly caption_group_box.shadow, and Round 8 already
made the renderer paint it (blur=26, x=18, y=2, black matches the logged values). No glyph-shadow code is
needed. Current native state: box shadow = present in data + rendered. Glyph shadow = intentionally not
represented (not what Preview shows).

### Fix B - padding emission (confirmed upstream, NOT native)
Log + raw snapshot confirm boxPaddingX/Y are absent from the export snapshot (only boxColor/boxRadius/
boxBorderWidth arrive). Native resolver is correct (proven by unit tests). The emitter is NOT in
video-editor/src (no export serializer there; background-section.tsx writes boxPaddingX to the editor
clip model, but the 10 files referencing boxPaddingX are all preview/styling, none build the export
snapshot). The export snapshot is assembled by a bridge/package outside the editor TS inspected. Action:
locate that emitter and include boxPaddingX/boxPaddingY in the emitted clip.details. Out of the native
typography path; needs the editor/export-glue (or scope lift) to fix.

### Verified
- cargo test -p ner-evaluation 135+63 pass (whitespace test added; renderer tests from Round 8 intact).

### Remaining
- Re-run diagnostic: expect "New Text" with a visible gap; ONE unified box; box shadow painted; padding
  follows once boxPaddingX/Y emitted.
- Confirm shadow semantics vs Preview (box vs glyph).
- Locate + fix the export snapshot emitter for boxPaddingX/Y.
- resolved=15/defaulted=70 is now explainable by concrete missing values (padding, glyph shadow, font
  metrics), not a general evaluator failure.

================================================================================
PHASE 2.5 — FULL PROPERTY PARITY MATRIX (Snapshot/IR -> Eval/Graph)
================================================================================
Decision (user directive): STOP symptom-fixing the renderer. Before any
unified-compositor work (Phase 3), build the canonical TextRenderIR (DONE in
Phase 1) and a FULL per-property parity matrix that classifies every visual
property as MATCH / LOST / DRIFT / INFERRED / ABSENT across
Snapshot(IR) -> Eval(Renderer Input). Purpose: separate PROPAGATION bugs (the
value never reaches the renderer) from RENDERER-FIDELITY bugs (value arrives,
pixels wrong). This is the discipline that prevents re-running Rounds 4-8
(evaluator + renderer + diagnostics changed at once with no controlled blame).

Implementation (native-export-runtime/crates/evaluation/src/text_render_ir.rs):
- parity_matrix(ir, eval: &EvaluatedTypography, transform) -> Vec<ParityRow>
  walks: font.{family,weight,style,size}, fill.color, fill.gradient,
  underline, strikethrough, textShadow, glow, stroke, box.{enabled,fill,
  opacity,paddingX,paddingY,radiusTL/TR/BL/BR,border,shadow},
  word[0].{fill,weight,style,boxOverride}, transform.{x,y,scale,rotation,
  anchorX,anchorY,flipX,flipY}.
- Status logic:
    (None,None)=Absent  (Some,None)=LOST  (None,Some)=INFERRED
    (Some==Some)=Match  (Some!=Some)=DRIFT
  INFERRED = editor omitted but native invented a value (the silent-default
  antipattern). LOST/DRIFT/INFERRED = propagation bug. Match-but-wrong = renderer.
- format_parity_matrix(clip_id, rows) renders the readable table + summary
  verdict ("PROPAGATION BUGS PRESENT — do NOT touch the renderer" vs "all
  properties reach the renderer input; remaining wrongness is RENDERER FIDELITY").
- Wired into the real export path: diag::log_parity_matrix(clip, typography)
  called from evaluate_clip (clip_eval.rs), gated by EXPORT_DIAG=1. So a real
  `EXPORT_DIAG=1` export now emits a `[PARITY_MATRIX]` block per text clip.
- Harness test phase25_parity_matrix_full runs the REAL evaluate_clip pipeline
  through a feature-rich fixture and prints + asserts the matrix.

ACTUAL MEASURED RESULT (fixture: Bold 700 / Italic / white / stroke / textShadow
/ glow / box params / per-word red override + weight 900 / rotation 19):

  MATCH (renderer-fidelity candidates, NOT propagation):
    font.family, font.weight(700), font.style(italic), font.size
    fill.color(white), box.{enabled,fill,opacity,paddingX,paddingY,
      radiusTL/TR/BL/BR,border}, transform.{x,y,scale,rotation,anchor,flip}
  LOST (present in IR, NEVER reaches eval/renderer — true propagation bugs):
    underline        (IR set, eval absent)
    textShadow       (IR set, eval absent)
    stroke           (IR set, eval absent)
  DRIFT (present in IR, eval produced a DIFFERENT value):
    word[0].fill     (IR #ff0000 red override -> eval #ffffff: per-word override LOST)
    word[0].weight   (IR 900 -> eval 700: per-word weight override LOST)
  INFERRED (eval invented where IR was silent — benign here):
    word[0].style    (IR none -> eval italic, inherited clip style)
  ABSENT (editor didn't send, native didn't invent):
    fill.gradient, strikethrough, glow, box.shadow, word[0].boxOverride

KEY CONCLUSIONS (changes the debugging strategy):
1. Bold/Italic/Caption-white/Box(radius,border,padding)/Rotation ACTUALLY
   PROPAGATE correctly in this snapshot. The user's reported "Bold/Italic broken"
   must be because the EDITOR is not emitting those keys for the chosen presets
   (upstream snapshot-emission gap, same class as the boxPaddingX/Y finding from
   Round 8 Fix B) — NOT a renderer or evaluator collapse. Our Phase-1 validation
   contract would surface that as a hard ERROR (missing font.weight -> error, not
   Regular 400; missing color -> error, not #FFD700).
2. GENUINE native propagation bugs (independent of the renderer):
   underline, textShadow, and clip-level stroke are DROPPED between IR and Eval;
   per-word fill/weight overrides DRIFT (lost). These are evaluator gaps to fix
   in typography_eval — NOT renderer fidelity.
3. Therefore Phase 3 (unified compositor) must NOT start until LOST/DRIFT above
   are closed at the evaluator. The matrix is the gate.

Test status: 143 lib + 63 integration pass (serial). NOTE: the pre-existing test
property_trace_records_renderer_raster_composite_stages uses a process-global
STORE (begin_job/drain_json, no per-test isolation) and flakes ONLY under
parallel `cargo test` (passes with --test-threads=1). Unrelated to Phase 2.5
code (which is a no-op when EXPORT_DIAG is unset). Left as-is per "no symptom
fixes" — flag for separate test-isolation fix.

