//! Timeline renderer test suite.

pub(crate) mod helpers;
pub(crate) use helpers::*;

use super::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

mod effects_shadows_tests;
mod color_lut_tests;
mod transitions_tests;
mod shapes_masks_tests;
mod effects_tests;
mod transform_composite_tests;
mod transition_gate_tests;
mod temporal_live_tests;
