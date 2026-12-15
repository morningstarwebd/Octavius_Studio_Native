# TXT-042 — Shared resolver foundation (implementation)

Baseline `130604ec3f53` (ledger 340); slice identity at freeze
`a31a48484be5`. Red-first: `tests/txt042-shared-resolver.test.ts`
written and run failing (module missing) before implementation.

## Change

New `player/styles/text-style-defaults.ts` — the single canonical
TS resolution for text-style properties:
precedence canonical key > legacy alias (`fillColor`/`textColor`/
`fill_color`/`text_color`, `font_family`, snake_case keys — mirroring
Rust builder precedence) > shared default; malformed/empty/non-finite
values fall back without throwing; unknown keys ignored.
Wired consumers (only these):
- `calculateTextStyles` (`part_01.ts`) return defaults now come from
  `resolveSharedTextStyle` (fontFamily/Weight/Style, decoration,
  spacing, lineHeight, transform, align, color, fontSize, direction,
  writingMode; box-margin align checks use shared align).
- `caption-preview.tsx`: fontSize default (was `?? 64` inline), word
  color fallback (was `details.color ?? "#ffffff"`), container
  textAlign/alignItems dead `?? "center"` fallbacks removed (shared
  value now always defined).

Documented intended changes (D039-05 coherence): absent color
`#000000`→`#FFFFFF` (Rust `word_resolve` + dock word fallback),
absent textAlign `left`→`center` (dock justify + factory norm),
absent fontSize `"16px"`→`64` (dock canonical). Explicit values,
per-word overrides, legacy stroke/box chains untouched. Card tile
scaling (`animPreviewFontSizePx` absent→15 tile px) unchanged —
tile-specific by design, not clip-space resolution.

## Evidence

- New suite 7 tests (absent/explicit/legacy/conflict/malformed incl.
  numeric weight, `calculateTextStyles` integration) + parity suites:
  **40/40 pass** (`txt042`, `preview-style-parity`,
  `txt032d-stroke-resolver`, `legacy-migration`).
- `tsc --noEmit` exit 0.
- Golden: `caption_template_suite_resolves` **1 passed**; golden +
  certification hashes unchanged (verified at close).
- Browser/native/export: NOT TESTED in this slice (resolver is a
  pure function unit-proven; live browser re-qualification belongs
  to TXT-043's dock gate).

## Exclusions honoured

No layout (043), content (044), redo (045), control (046), sync
(047), export (048), compositor, Rust, or golden changes.
