# Preview / Export Parity Report

Date: 2026-12-07 · No rendered output was produced. Visual parity is **unverified**.

## Implementations

1. DOM style resolver: `player/styles/part_01.ts:181-…` (`calculateTextStyles`), only consumer `caption-preview.tsx:94` [S].
2. DOM caption preview re-derivation: `caption-preview.tsx` (per-word maps 96-127, shadows 293-345, stroke 347-364, outline 366-383, gradient 538-548, box 257-291) [S].
3. Second DOM resolver: `caption-review-panel.tsx:56-76` (dead) [S].
4. Shared box helper: `render/shared/caption-box-style.ts:60-138` [S].
5. Rust: `text_render_ir` → `typography_eval` → `text_renderer` → renderer/export [S].

## Property comparison (semantic, from source)

| Family | DOM | Rust IR | Rust renderer | Status |
|---|---|---|---|---|
| Text/words | yes | `WordIR` | yes | aligned in shape |
| Font family/size/weight/style | yes | `FontIR` | yes | defaults differ for box only |
| Letter/word spacing, line height | yes | `FontIR` | yes | aligned |
| Alignment | yes | `FontIR.alignment` | yes | aligned |
| Solid fill | yes | `FillIR` | yes | aligned |
| Gradient | yes (`textGradient` only) | `FillIR` | yes | legacy alias unverified |
| Box | yes | `BoxIR` | yes | **default drift** |
| Shadow/glow/stroke | yes | `ShadowIR/GlowIR/StrokeIR` | yes | clamp formulas differ |
| Outline | yes | layers | yes | aligned |
| Per-word overrides | 15 maps | `WordIR` | yes | 6 validated |
| Transform | partial | `TransformIR` | yes | aliases bypass |
| Animation | gallery | not in IR (`dynamic` after) | yes | contract gap |
| Karaoke | yes | word times | yes | aligned |
| Line overrides | no | no | no | missing |

## The 0.8 vs 1 box-default discrepancy

- `player/styles/part_01.ts:329-332`: `boxOpacity = details.boxOpacity !== undefined ? Number(...) : 0.8`.
- `caption-preview.tsx:236-237`: default `1`, with a comment claiming it mirrors the player renderer.
- `subtitle-background-box.tsx:35`: default `0.8` (dead component).
- `caption-box-style.ts`: no default; the value is supplied by the caller.

Trace: in `caption-preview.tsx`, `calculateTextStyles` produces a `backgroundColor` with the 0.8 default, then `containerBoxStyle` from `buildCaptionBoxStyle` is spread after it and overrides `backgroundColor` with the 1-default value. So the visible preview path may not actually show 0.8 in the common box-enabled case; the discrepancy is real in the resolver but its visible impact is **not established** [A]. No normalization or inheritance layer was found. No change is recommended until a rendered A/B comparison exists.

## Verdict

Semantic gaps identified: line overrides, animation contract, transform aliases, legacy gradient, validation coverage, box defaults. Pixel-level parity is not claimed. The authoritative semantics should be decided from rendered evidence, then encoded once in the shared resolver.
