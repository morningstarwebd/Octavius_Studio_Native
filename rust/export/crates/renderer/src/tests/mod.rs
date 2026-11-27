//! Timeline renderer test suite.

pub(crate) mod helpers;
pub(crate) use helpers::*;

use super::*;
use anyhow::Result;
use ner_decoder::FrameProvider;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

mod color_lut_tests;
mod curve_adoption_tests;
mod effects_shadows_tests;
mod effects_tests;
mod gpu_device_loss_tests;
mod input_lut_tests;
mod matte_mask_tests;
mod matte_refine_tests;
mod recordly_backdrop_tests;
mod recordly_content_map_tests;
mod recordly_group_tests;
mod recordly_overlay_tests;
mod recordly_test_support;
mod shapes_masks_tests;
mod temporal_live_tests;
mod transform_composite_tests;
mod transition_gate_tests;
mod transitions_tests;
