# Alias & Normalization Contract

Date: 2026-12-07 · [S] source-inspected, [A] unverified, [P] proposed.
Principle: a deterministic rule is adopted only where source evidence shows precedence; otherwise both representations are preserved and reported.

| Alias family | Carriers | Current evidence | Rule |
|---|---|---|---|
| Glow | `details.glow` ↔ `effects.glow.layers` ↔ `wordGlows` | Player styles prefers `effects.glow`, falls back to `glow` (`player/styles/part_01.ts:267-285`); per-word checked first in preview (`caption-preview.tsx:307-321`) | Per-word > canonical layered > legacy flat. Legacy kept. |
| Shadow | `details.boxShadow` ↔ `effects.shadow.layers` ↔ `boxShadow2` (box) ↔ `wordShadows` | Same precedence pattern (`part_01.ts:249-266`); `boxShadow2` is box-level, distinct | Glyph: per-word > effects.shadow > legacy `boxShadow`. Box: `boxShadow2` is separate and never merged with glyph shadow. |
| Stroke | `borderWidth/borderColor` ↔ `effects.stroke.layers` ↔ `wordStrokes` | `part_01.ts:298-311` | Per-word > canonical > legacy. |
| Outline | `effects.outline.layers` ↔ `wordOutlines` | `caption-preview.tsx:366-383` | Per-word > global; no legacy flat outline. |
| Background | `backgroundColor` ↔ `box*` ↔ `wordBackgrounds` | Both panel and preview read `box*`; legacy neutralized by preset migration (`text-preset-picker.tsx:213-228`) | `box*` renders; `backgroundColor` preserved, not deleted. Container-level and per-word are distinct scopes. |
| Text gradient | `textGradient` ↔ `gradientEnabled/Type/Angle/Stops` ↔ `wordGradients` | Preview renders `textGradient` (`caption-preview.tsx:538-548`); SubtitleColors writes legacy (`subtitle-colors.tsx:23-29`); no shared consumer found | **Unresolved.** Keep all; render `textGradient`; report legacy as unconsumed. Do not convert until a consumer trace proves equivalence. |
| Transform | `clip.transform` ↔ `details.xPos/yPos/scaleX/scaleY/rotation/anchor` | Transform section and VCS own the clip field; aliases read by dead/legacy controls | `clip.transform` authoritative; aliases preserved read-only. |
| Animation | `details.animation` ↔ `details.animations.{in,out}` ↔ template `animation.entry` | Different shapes and purposes (`caption-template-apply.ts:156-158`; `animation-caption.tsx:70-76`) | Keep separate typed fields; no winner. |
| Opacity | `clip.transform.opacity` ↔ `details.opacity` ↔ `wordOpacities` | Transform is validated; details.opacity is not | Transform is authority; word map is a word-level override; `details.opacity` preserved. |
| Word timing | `details.words` ↔ `metadata.words` | Both written by auto-caption (`use-auto-caption.ts:173-178`) | `details.words` render-authoritative; metadata preserved read-only. |
| Caption records | `Project.captions` ↔ caption clips | No editor writer for the map [S]; VCS validates it | Never merge. Preserve the map as-is. |

## General rules

1. Canonical layered representation wins over legacy flat only where a consumer proves it.
2. Per-word overrides outrank global for that word.
3. Unresolved aliases: keep both, render the canonical one, emit a warning with both paths.
4. Unknown keys are never dropped; a migration may move them under `legacy` only with provenance.
5. Defaults are not unified until product semantics are established. Current recorded defaults: `boxOpacity` 0.8 in `player/styles/part_01.ts:329-332`, 1 in `caption-preview.tsx:236-237` and `subtitle-background-box.tsx:35`; padding 16/8 in the preview vs caller-supplied values in `caption-box-style.ts`. [S]
6. No alias conversion is implemented in this slice.
