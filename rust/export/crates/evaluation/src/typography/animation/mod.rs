//! Animation technologies.
//!
//! Two producers fold into one canonical output (`TypographyDynamicState`):
//! - Caption karaoke timeline — already ported in `crate::word_animation`,
//!   flows through `WordLayout.anim_*`.
//! - Gallery family (`animations.{in,out,loop}` + per-word entry + reveals) —
//!   ported here from `video-editor/src/features/editor/player/animated/
//!   css-keyframes.ts` + `player/animated/AnimationOverlay.tsx` +
//!   `player/items/text.tsx` (per-word path), frame-exact.

pub mod gallery;

pub use gallery::evaluate_dynamic;
