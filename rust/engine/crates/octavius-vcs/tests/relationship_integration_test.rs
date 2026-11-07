//! Root integration test runner for relationship integrity (§7, §8, §20.3).

#[path = "relationships/dual_projections.rs"]
mod dual_projections;

#[path = "relationships/validation_boundaries.rs"]
mod validation_boundaries;

#[path = "relationships/composite_keyframes.rs"]
mod composite_keyframes;

#[path = "relationships/keyframe_precision.rs"]
mod keyframe_precision;

#[path = "relationships/normative_scenario.rs"]
mod normative_scenario;
