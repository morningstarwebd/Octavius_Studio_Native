# P04 — independent audit (fresh session)

A separate general agent inspected the source without modifying files. Its verdict was **FAIL**
with two production defects plus five lower-severity issues. All were remediated and re-verified.
This is the durable record.

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | **critical** | The four style glyphs were rendered with `Format(index,index)`, so B→Bold, I→Strike, U→`textAlign:right`, S→case cycle. Three glyphs wrote unrelated properties. | **Fixed** — introduced pure `style_glyph_edit(index)` used by the renderer and the test; group 0 indexes 0..3 map B/I/U/S. Mutation `Format(index,index)` → RED (1 failed), restored GREEN. |
| 2 | **high** | Text Shadow/Glow/Stroke toggles wrote `layers: []`, destroying stored layers and enabling an effect with no layers. React preserves layers when disabling and creates a default layer when none exist (`effects-section/part_02.tsx:24-44,65-82,102-117`). | **Fixed** — `effect_toggle_command` clones existing non-empty layers, otherwise inserts React's exact default layer per group. Mutation to `layers: []` → RED (1 failed), restored GREEN. |
| 3 | medium | Fill/Gradient rows were clickable with no command — a false affordance. | **Fixed** — only the three actionable labels get a pointer cursor and click handler; Fill/Gradient remain static (Deferred). |
| 4 | medium | No test covered `commands_for_edit` or the render mapping; decorative presets unguarded; "mutation-checked" overstated. | **Fixed** — added `style_glyphs_map_to_four_distinct_format_edits`, `effect_toggle_preserves_layers_and_creates_defaults`, `decorative_presets_carry_exact_react_keys`, inert-glyph and Fill/Gradient assertions. Three mutation tails recorded. |
| 5 | low | `boxRadius` forwarded a non-numeric stored value instead of defaulting to 8. | **Fixed** — filter to numeric values only. |
| 6 | low | "panels.rs unchanged" was inaccurate (one callback wired). | **Fixed** — docs now say line count unchanged (1314), one callback wired. |
| 7 | low | Static `CASE_LABEL` never reflects the cycled case; no editable NumericField for font size. | Carried as cosmetic limitation. |
| 8 | low | `text_commands` derivation differs from React's `caption-text.ts` (unwired, no production effect). | Carried as Deferred with honest note. |

## Confirmed by the audit (no defect)

- All 11 preset payloads match React's exact keys/values; top-level `mergeEffects` semantics correct.
- Format payload values, font-size clamp/serialization, multi-selection and event-time snapshot correct.
- Production path `panels.rs → apply_text_edits → BridgeEntity.update → EngineBridge::dispatch → store.dispatch` and re-render notification correct.
- Empty ids fail closed; line limits (294 / 144 / 320 / 1314) compliant; 4th align glyph intentionally inert.

## Carry-forward

Text box editing, font picker/favourites/loadFonts, Fill/Gradient pickers, static case label and
the derived `words`/`lineBreaks` algorithm remain Deferred or cosmetic. No GPUI click-driver E2E.
