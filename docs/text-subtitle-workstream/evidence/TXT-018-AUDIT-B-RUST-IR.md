# TXT-018 Audit B — Rust evaluation / render-IR pipeline (source-level, read-only)

Provenance: subagent `ses_d8dacf836ffeRnFPAU5M7TXq0S`, completed. All findings
source-level (no build/runtime/pixels in that audit). TXT-011 matrix read in
full (`TXT-011_DISCREPANCY_MATRIX.md:1-335`) by the auditor.

## 1. Inspected-file manifest (fully read)

| Path | Lines | Responsibility |
|---|---|---|
| `rust/export/crates/evaluation/src/text_render_ir.rs` | 1-21 | Module re-exports |
| `.../text_render_ir/types.rs` | 1-204 | IR structs incl `StrokeIR/ShadowIR/GlowIR` (`types.rs:62-81`) |
| `.../text_render_ir/builder.rs` | 1-907 | `build_text_render_ir` (`:415`), `read_effect_layers` (`383-410`), `parse_words` (`823-900`) |
| `.../text_render_ir/typography.rs` | 1-106 | `ir_to_typography_style` (`:8`); defaults Inter/32/400/#fff/center |
| `.../text_render_ir/validation.rs` | 1-46 | `validate_text_render_ir` (`:13-46`), no inference |
| `.../text_render_ir/consumption.rs` | 1-418 | `ConsumptionVerdict` (`9-26`), `consumption_matrix` (`99-220`), `verdict_for` (`252-287`) |
| `.../text_render_ir/parity.rs` | 1-631 | `ParityStatus` (`6-22`), `parity_matrix` (`250-631`) |
| `.../typography_eval.rs` | 1-14 | Module root |
| `.../typography_eval/builder.rs` | 1-857 | `build_layout` (`19-111`), caption layout (`182-663`), per-word animation (`704-837`) |
| `.../typography_eval/layout.rs` | 1-640 | `layout_with_style_full` (`151-640`) |
| `.../typography_eval/word_box.rs` | 1-443 | `resolve_word_box` (`20-320`), `infer_clip_font` (`412-443`) |
| `.../typography_eval/words.rs` | 1-388 | `parse_word_data` (`9-388`), `first_layer_obj` (`203-223`) |
| `.../typography_eval/color.rs` | 1-68 | `parse_css_color` (`3-68`), fallback white (`66`) |
| `.../text_renderer/mod.rs` | 1-20 | module list |
| `.../text_renderer/pipeline.rs` | 1-702 | `render_text` (`25-702`), dynamic fold (`172-205`) |
| `.../text_renderer/word_run.rs` | 1-612 | `render_word_with_font` (`131-495`), ab_glyph advances, faux-bold/italic |
| `.../text_renderer/layout.rs` | 1-821 | `render_word_block` (`10-253`), `word_block_bounds` (`461-599`) |
| `.../text_renderer/background.rs` | 1-571 | `render_box_at` (`142-245`), `box_gradient_at` (`548-571`) |
| `.../text_renderer/blur_raster.rs` | 1-363 | 3-pass box blur (`77-115`), `stamp_dilated` (`300-326`) |
| `.../text_renderer/font_store.rs` | 1-429 | Fallback chain (`229-282`), measurer no kerning (`354-390`) |
| `.../text_renderer/decorations.rs` | 1-150 | underline/strike rects (`60,111`) |
| `.../text_renderer/bundled_fonts.rs` | 1-66 | Embedded Inter (5 faces) + JetBrainsMono (`17-66`) |
| `.../clip_eval/typography.rs` | 1-254 | `evaluate_typography`: IR once (`26`), glyph-shadow `first()` (`117-121`) |
| `.../types/typography.rs` | 1-195 | `EvaluatedTypography` carrier |
| `.../word_resolve.rs` | 280-479, 680-859 (+grep) | group box resolution, TXT-016 canonical padding (`753-769`) |
| `.../word_animation.rs` | 300-419 (+grep) | Template switch (`314-356`) |
| `.../typography/animation/gallery.rs` | 100-359, 390-599 | Gallery modes, 3D degraded (`142-170`) |
| `.../feature_registry.rs` | 1-120 (+grep) | `Coverage::Unsupported` (`594-629` grep) |
| `.../evaluation/src/lib.rs` | 1-261 | `EvaluationEngine` (`75-254`) |
| `rust/export/crates/render-graph/src/builder.rs` | 620-779 | Text node emission verbatim (`731-739`) |
| `rust/export/crates/renderer/src/timeline/clips.rs` | 380-559 | CPU `render_text` (`418-429,513-523`) |
| `rust/export/crates/gpu/src/executor/text.rs` | 1-441 | GPU path CPU-rasterizes then uploads (`128-261`) |
| `rust/export/crates/renderer/src/fonts.rs` | 327-526 | `build_font_store`: HTTP GET+cache from `font.url` (`437-512`) |
| `rust/export/crates/runtime/src/main.rs` | 1-196 | Binary `native-export-runtime` (`29,54`), WS server (`190`) |
| `rust/export/crates/runtime/src/lib.rs` | 1-62 | `run_export_job` re-export (`59-61`) |
| `rust/export/crates/runtime/src/pipeline.rs` | 100-189, 760-889 (+grep) | rational `frame_time_ms` (`122-126`), frame loop (`836,858-866`) |
| `rust/export/crates/bootstrap/src/main.rs` | 1-36 | `trimora-bootstrap` (excluded from workspace) |
| `rust/engine/crates/octavius-playback/src/scene/rendering.rs` | 1-379 | `render_monitor` (`31-67`), raster half/full (`167-174`) |
| `.../scene/projection.rs` | 100-179, 660-699 | monitor measurer font-store (`111-127`) vs `evaluate_scene` None (`689-698`) |
| `.../scene/context.rs` | 1-792 | `PreviewRenderContext` GPU-first (`342-536`) |
| `.../export_chain.rs` | 1-300 | `export_project_to_mp4_with_providers` (`145-236`), `fps: u32` (`153`) |
| `docs/text-subtitle-workstream/TXT-011_DISCREPANCY_MATRIX.md` | 1-335 | D1–D15 re-verified |
Script-inventoried (regex counts): tests.rs files — see §6 of subagent report summary below.

## 2. IR emission map (builder.rs) — key proven facts
- Font: family `fontFamily/font_family`; weight parser incl keywords (`64-87`); align parser left/center/centre/right only (`184-191`) — **justify → None**.
- Gradient: only `colorA/colorB` → stops (0,a),(1,b), angle ??90 (`218-227`); **`stops[]` never read**.
- Legacy slots: stroke only if width>0 (`485-506`); glow caption `min(blur,14)*intensity+spread` vs plain raw (`553-557`).
- Modern layers: kind-level `enabled==true` required, missing ⇒ false ⇒ none (`390-394`); per-layer explicit false excluded (`397-407`).
- Glow layers: caption R then R×0.4; plain R then R×0.5 (`706-734`).
- **D13 legacy append**: top-level stroke pushed after effects layers unconditionally (`678-695`).
- Box shadow layers: only legacy `boxShadow` object, **no enabled check** (`739-752`).
- Padding scalar: first finite of boxPaddingX, box_padding_x, containerPaddingX, padding else 16 (`595-607`, TXT-016).
- Per-word IR: `stroke/shadow/glow/transform` hardcoded `None` (`890-894`); layout re-reads details via `parse_word_data` index maps, first-layer only (`words.rs:196-223`); embedded `words[].fontSize/fontFamily` NOT read in layout (`words.rs:34,38` None).
- Layout: caption = manual breaks only + `layoutMode=="break"` (`builder.rs:118-175,132-151`), no width wrap; plain greedy wrap `min(cssMax ??600, box)−2*padX` (`layout.rs:236-273`). Per-word align stored not placed (`builder.rs:588-591`).
- Mapper defaults: Inter/32/400/#ffffff/center; unset spacing → NaN sentinel (`typography.rs:87-96`).

## 3. Degraded/unsupported classifications (proven, source-level)
- `ConsumptionVerdict::Degraded` for stroke/glow/textShadow/outline/fill.gradient (`consumption.rs:262-270`) → `ClosureStatus::Algorithm`.
- Gradient sampled at glyph CENTER, one flat color per glyph (`consumption.rs:258-261`, `word_run.rs:448-455`).
- Stroke dilation 32-dir stamps (`blur_raster.rs:300-326`); glow 3-pass box blur σ=radius/2 (`blur_raster.rs:77-115`).
- Gallery 3D modes degraded: `"DEGRADED: 3D rotateY → fade fallback + warning"`, `parity_verified:false` (`gallery.rs:142-170`).
- Per-word first-layer-only (`words.rs:198-223`); clip glyph-shadow stamp `first()` (`clip_eval/typography.rs:117-134`) though all layers painted by renderer.
- Box gradient 2-stop fixed (`background.rs:546-571`); font fallback → bundled Inter (`font_store.rs:276-282`).
- `Dead`/`GeometryMismatch`/`SourceMismatch` verdicts defined but no rows assigned (`consumption.rs:10-26,217,285` default Consumed).
- No Rust canvas-tile renderer found in evaluation/src.

## 4. Consumers / runnable paths (source-level existence only)
- Pixel path shared preview+export: IR → TypographyStyle → EvaluatedTypography → RenderNode::Text verbatim (`render-graph/builder.rs:731-739`) → `render_text` CPU rasterizer in both CPU (`renderer/.../clips.rs:418-429`) and GPU (`gpu/.../text.rs:128-261`, CPU-rasterized upload) backends.
- `BoxIR` padding/radii parity-checked but renderer paints from `resolve_word_box` re-resolution, not BoxIR. `validate_text_render_ir` invoked via contract_report/tests; no gating call found in `evaluate_typography` (hypothesis H3).
- Native preview library path EXISTS: `octavius-playback::render_monitor` (`rendering.rs:31-67`), `PreviewRenderContext` (`context.rs:246-275`). Caveat: no caller found in `octavius-app` (grep); project­or tests exercise it (`text_chain.rs:121-229` grep).
- Export paths EXIST (not executed): binary `native-export-runtime` (WS server, `runtime/src/main.rs:54,190`) → `run_export_job`; library `export_project_to_mp4_with_providers` (`export_chain.rs:145-236`, `fps:u32`).

## 5. D1–D15 Rust-side re-verification
| # | Verdict | Proof |
|---|---|---|
| D1 | FIXED effects+per-word; PARTIAL residual | `builder.rs:397-407`; residual legacy boxShadow no enabled check (`741-752`) |
| D2 | FIXED clip-level; per-word single-slot remains | `pipeline.rs:317-337`; `words.rs:198-223` |
| D3 | FIXED source-level | `builder.rs:706-734,545-557`; pixels NOT TESTED |
| D4 | FIXED main paths | `builder.rs:595-607`, `word_box.rs:266-303`; caveat `caption_group_box_for` no container fallback (`word_resolve.rs:319-323`, usage H2) |
| D5 | PRESENT | justify→None (`builder.rs:184-191`); caption no wrap; plain greedy |
| D6 | PRESENT per-word | parsed `words.rs:181` never consumed in layout items |
| D7 | PRESENT (breakMode/isolatePower/breakRowScale/balance absent); `layoutMode:"break"` implemented `builder.rs:132-151` | grep zero hits |
| D8 | N/A Rust (suppresses per-word when group box) | `clip_eval/typography.rs:106-110` |
| D9 | PRESENT structural | sum advances no kerning `font_store.rs:366-375`; faux-bold/italic `word_run.rs:161-171`; HTTP/cache supply `renderer/fonts.rs:437-512` |
| D10 | PARTIAL: names covered; gallery double-application PRESENT source-level | `pipeline.rs:157-205` folds both anim_* and dynamic, no dedup found; 3D degraded. Pixel severity H1 |
| D11 | PARTIAL: daemon rational+measurer fixed; `evaluate_scene` None + engine `fps:u32` remain | `pipeline.rs:122-126,836`; `projection.rs:689-698`; `export_chain.rs:153` |
| D12 | N/A Rust scope | no tile renderer in evaluation |
| D13 | PRESENT | `builder.rs:676-695` unconditional append |
| D14 | PRESENT golden; mid-anim unit tests exist | samples 1000/1900ms |
| D15 | PRESENT documented divergence | text `(sinθ,−cosθ)` glyph-center vs box `(cosθ,sinθ)` 2-stop; gradient opacity unread `builder.rs:210-227` |

## 6. Rust test inventory (script-extracted counts)
text_render_ir/tests.rs 42 (incl txt013×10, txt015×7, txt016×5, txt017×3 at `tests.rs:1326-1674`); typography_eval/tests.rs 34; text_renderer/tests/mod.rs 24; consumption_probe.rs 16; phase_h_effects.rs 16; word_animation.rs 11; gallery.rs 13; word_resolve.rs 11. Total 167. Builder/consumption/parity/types/typography/validation modules: 0 inline tests.

## Hypotheses (unproven, flagged by auditor)
- H1 D10 double-apply pixel impact (both folds proven; production co-occurrence unverified).
- H2 `caption_group_box_for` dead (no full-workspace caller search).
- H3 `validate_text_render_ir` not traced as export gate.
- H4 GPU SSAA canvas dims inconsistency at raster_scale≠1 (`gpu/text.rs:251-261`).
