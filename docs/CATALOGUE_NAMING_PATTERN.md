# Catalogue Naming Pattern

## Purpose

This file gives naming rules for all new catalogue items.
Rules apply to effects, transitions, and caption presets.
Rules apply to audio effects too.
New items must follow this pattern.
Old patterns must not return.

## General rules

1. Use the `ocx-` prefix for new ids.
2. Use simple descriptive words in ids.
3. Use a cool display name for effects.
4. Use an aristocratic display name for caption presets.
5. Do not use creator names.
6. Do not use brand names.
7. Do not use donor words.
8. Do not reuse an old id.

Forbidden name parts:

- donor
- filmcraft
- film-impact
- FI:
- lumetri-color
- kalakar
- hormozi
- mr-beast
- ali-abdaal
- iman-gadzhi

## Caption presets

The id pattern is `ocx-cap-<descriptive-words>`.

Examples:

- `ocx-cap-imperial-lime`: Imperial Lime
- `ocx-cap-amethyst-pulse`: Amethyst Pulse
- `ocx-cap-golden-thunder`: Golden Thunder
- `ocx-cap-venetian-glass`: Venetian Glass

The display name must describe color, font, or motion.
The display name must not name a person.

Steps for a new preset:

1. Add the template in `apps/editor-ui/src/features/editor/data/caption-templates.ts`.
2. Run `node rust/engine/tools/migration/extract-caption-template-inventory.cjs`.
3. Run the caption tests.

## Transitions

The id pattern is `ocx-tr-<slug>`.
The host kind pattern is `ocx-<slug>`.
Basic kinds keep these names: fade, slide, wipe, flip, clockWipe, star, circle, rectangle, none.
Display names keep standard descriptive words.

Examples:

- `ocx-tr-cross-dissolve`: Cross Dissolve, host kind `ocx-cross-dissolve`
- `ocx-tr-panel-wipe`: Panel Wipe, host kind `ocx-panel-wipe`

Steps for a new transition:

1. Add the row in `apps/editor-ui/src/features/editor/data/adopted-transitions/catalog-base.ts`.
2. Add the kind to the Rust kind lists.
3. Run the transition parity tests.

## Video effects

The id pattern for new special effects is `ocx-fx-<descriptive-words>`.
Basic effect kinds keep standard words.
Examples are Gaussian Blur, Sharpen, Sepia, and Brightness.
The grade kind is `ocx-color-grade`.
The display name for the grade kind is Color Grading.

Category slugs must come from this list:

- regal-essentials
- luminous
- kinetic
- atelier-tools
- essential-looks
- smart-looks
- transformer-looks
- animation-looks
- distortion-looks

Examples:

- `ocx-fx-diamond-glint`: Diamond Glint
- `ocx-fx-aurora-leaks`: Aurora Leaks
- `ocx-fx-tempest-shake`: Tempest Shake

Steps for a new effect:

1. Add the definition in `apps/editor-ui/src/features/editor/data/video-effects/categories/`.
2. Add the kind to the TS capability lists.
3. Add the kind to the Rust dispatch lists.
4. Run the effect capability tests.

## Audio effects

Audio kinds keep basic DSP words.
Examples are compressor, reverb, chorus, and limiter.
Audio names must not contain creator names.
Audio names must not contain brand names.

## Old projects

Old ids resolve in alias tables.
Alias tables live in these files:

- `apps/editor-ui/src/features/editor/data/caption-templates.ts`
- `apps/editor-ui/src/features/editor/data/video-transitions/transitions-extended.ts`
- `rust/engine/crates/octavius-core/src/caption_templates.rs`
- `rust/export/crates/evaluation/src/types/transitions.rs`
- `rust/export/crates/evaluation/src/effect_eval/bridges.rs`

Add a new alias line for each old spelling.
Keep alias lines in one place per file.

## Checks before commit

1. Run `pnpm --dir apps/editor-ui typecheck`.
2. Run `node --import tsx --test tests/adopted-transitions.test.ts` in `apps/editor-ui`.
3. Run `cargo test --manifest-path rust/export/Cargo.toml -p ner-evaluation -p ner-preflight`.
4. Search the diff for forbidden name parts.
5. Update `docs/PRODUCTION_RENAME_TRACKER.md`.
