//! Canonical ripple-delete planner/applier, ported from the frozen TS
//! `src/features/editor/engine/ripple-delete/*` behavior.
//!
//! This is intentionally pure document state → plan → state. It does not
//! dispatch UI commands, emit browser events, or mutate the golden source.
//! The reducer consumes it only after a plan is valid and has semantic work.

pub use crate::commands::RippleScope;
pub use crate::model::{
    transition_interval_ms, Clip, Project, TimeRange, Track, Transition, TransitionAlignment,
    TransitionPlacement, UiState,
};
pub use serde_json::{Map, Value};
pub use std::cmp::Ordering;
pub use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub mod intervals;
pub mod planner;
pub mod scope;
pub mod state;
pub mod transitions;
pub mod types;

#[cfg(test)]
mod tests;

pub use intervals::*;
pub use planner::*;
pub use scope::*;
pub use state::*;
pub use transitions::*;
pub use types::*;
