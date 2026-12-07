# TextRenderIR Completeness

Source: `rust/export/crates/evaluation/src/text_render_ir/types.rs` (inspected), module docs, and the Phase 0 consumption trace. [S] unless marked.

## Represented directly in the IR

| Family | IR field |
|---|---|
| Text | `TextRenderIR.text`, `WordIR.text` |
| Font/typography | `FontIR`: family, postscript name, weight, style, size, line height, letter/word spacing, alignment |
| Fill/gradient | `FillIR` (solid/gradient, stops, angle, origin, units) |
| Decorations | `DecorationsIR` (underline, strikethrough) |
| Stroke | `StrokeIR` (width, color) |
| Shadow / glow | `ShadowIR`, `GlowIR` |
| Box | `BoxIR`: enabled, fill, opacity, paddings, four radii, border, shadow |
| Transform | `TransformIR`: x, y, scale, rotation, anchor, skew, flips, opacity |
| Words | `WordIR`: text, start/end ms, font, fill, stroke, shadow, glow, box override, transform |
| Layers | `stroke_layers`, `glow_layers`, `shadow_layers` |
| Raw color | `color_raw` (verbatim editor string) |
| Extra box | `background_color`, `background_opacity`, `border_radius`, `padding`, `box_shadow` |

The type comment states the design intent: `build_text_render_ir` is the **single reader of `clip.details`**, so no second resolver exists (`types.rs:179-181`).

## Not represented directly (resolved before or not modelled at all)

| Property | Why | Where it is handled |
|---|---|---|
| Keyframe references / evaluated values | Evaluated before IR construction | `EvaluatedClip` produced by evaluation; `KeyframeAdapter`/`use-keyframe-store` own tracks |
| Animation dynamic state (container/word reveal) | Computed after IR from the animation gallery | `EvaluatedTypography.dynamic` (`types/typography.rs:61-67`) |
| Karaoke state | Only word start/end exist; active/past styling is runtime-derived | Preview/export word activity |
| Line-level overrides | **No model exists** | Nothing; line selection only expands to word indices |
| Word identity | Words are positional | Nothing; migration module is unwired |
| Gradient aliases (`gradientEnabled/Stops`) | Legacy keys | Unverified whether the builder maps them; preserve both [A] |
| Transform aliases (`xPos/yPos/...`) | Legacy keys | Unverified builder mapping; `clip.transform` is authoritative [S] |
| Font fallback/resolution | Runtime font store | `text_renderer/font_store.rs` |
| Duplicated `metadata.words` | Metadata copy | Not read by IR |

## Gaps to close before integration

1. **Line-level representation**: add `line_index`/line override span to `WordIR` or a `LineIR` array.
2. **Word identity**: add a stable `word_id` so per-word IR entries can be matched back after edits.
3. **Animation descriptor**: pass the animation entry plus timing into the IR (or a typed pre-IR resolved structure) so dynamic evaluation is not a second reader.
4. **Provenance**: carry `source` per field family (canonical vs legacy) for parity diagnostics.
5. **Alias mapping**: prove `gradientEnabled/Stops`, transform aliases, `animation(s)` are either mapped by the builder or explicitly preserved and reported.

## Smallest architecture proposal

Keep `TextRenderIR` as the single details reader. Resolve keyframes and clip transform before construction; add line spans, word ids and an animation descriptor to the IR; add one `resolve_text_style(&TextRenderIR) -> ResolvedTextStyleV1` used by the renderer and serialized for the DOM preview. Do not create a second IR or a second details resolver.
