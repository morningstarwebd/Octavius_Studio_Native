# Migration Report

Status: **strategy only; no migration implemented and no project data was touched.**

## Legacy representations at risk

- Font/style aliases: `fontFamily`/`fontUrl` vs engine font catalog; `fontWeight` as string or number.
- Fill: `color` + `textGradient` vs `gradientEnabled/gradientType/gradientAngle/gradientStops`.
- Background: canonical `box*` vs `backgroundColor`/`borderWidth`/`boxShadow` vs `wordBackgrounds`.
- Effects: `effects.{shadow,glow,stroke,outline}` vs `glow`/`boxShadow`/`borderWidth` vs per-word effect maps.
- Transform: `clip.transform` vs `details.xPos/yPos/scaleX/scaleY/rotation/anchor`.
- Animation: `details.animation` vs `details.animations.{in,out}` vs template `animation.entry`.
- Word overrides: 21 index-keyed maps.
- Fonts: `project.fonts` records vs catalog entries vs bundled families.

## Rules

1. Dual-read first: canonical reader falls back to legacy keys.
2. Dual-write: canonical values written, legacy keys left untouched.
3. Unknown keys are preserved verbatim; nothing is deleted.
4. Conflicting representations keep the losing value under recoverable `legacy` metadata plus a warning.
5. Index-keyed maps migrate only when `words[]` exists and the index is valid; otherwise preserved untouched.
6. Deterministic and idempotent: running twice equals running once.
7. Clip, track, keyframe, effect ids and selection are never recreated.
8. `Project.captions` is preserved as-is and never merged into clip details.
9. Unknown newer `schemaVersion` opens read-only; no downgrade.
10. Manifest: open original -> migrate -> resolve -> save -> reopen -> compare.

## Blockers

The canonical model must land in shared state files (`engine-core/types`, `octavius-core/src/model.rs`) owned by the active state-machinery workstream (`docs/STATE_MACHINERY_AUDIT_2026-12-07.md`). Until that interface is agreed, migration code would create a third representation.

## Fixtures

Required before implementation: projects covering each template family, per-word overrides, animations, keyframes, multi-track captions and mixed Hindi/English text. No fixture was captured in this session.
