//! GPU render graph executor and hardware accelerated pass pipeline.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use wgpu::{self, BufferUsages, CommandEncoderDescriptor, TextureFormat, TextureUsages};

use ner_decoder::FrameProvider;
use ner_render_graph::types::*;
use ner_render_graph::validate;

use crate::device::GpuDevice;
use crate::readback_ring::ReadbackRing;
use crate::resource_budget::{GPU_LAST_GOOD_MEDIA_MAX_ENTRIES, GPU_MEDIA_TEXTURE_BUDGET_BYTES};
use crate::shader_cache::ShaderCache;
use crate::shaders;

pub mod composite;
pub mod core;
pub mod effects;
pub mod fp16;
pub mod matte_texture;
pub mod media;
pub mod passes;
pub mod pipelines;
pub mod text;
pub mod transform;
pub mod transitions;
pub mod types;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod matte_tests;

pub use types::*;
