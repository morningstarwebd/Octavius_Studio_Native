//! Integration tests for ner-evaluation: effects, keyframes, transitions, masks, temporal.

#[path = "evaluation_test/helpers.rs"]
mod helpers;

#[path = "evaluation_test/effects.rs"]
mod effects;

#[path = "evaluation_test/effect_canonicalization.rs"]
mod effect_canonicalization;

#[path = "evaluation_test/transitions.rs"]
mod transitions;

#[path = "evaluation_test/masks.rs"]
mod masks;

#[path = "evaluation_test/temporal.rs"]
mod temporal;
