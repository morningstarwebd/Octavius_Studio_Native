//! EO08 Increment 4 — read-only verification probes for effects/transitions.
//!
//! These helpers drive the **existing production pipelines** on explicit
//! RGBA8 input frames and return the readback. They do not add, replace or
//! modify any effect/transition kernel, shader, parameter mapping, texture
//! format or renderer call site. They exist only so parity tests can compare
//! the real CPU kernels with the real GPU pipelines on identical inputs.
//!
//! Inputs are wrapped through the EO08 canonical compatibility boundary
//! (`Rgba8` / sRGB / straight alpha / full range / Rec.709) before upload, so
//! no pixel bytes are reinterpreted.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{bail, Result};
use ner_evaluation::types::{EffectParams, PipelineStage};
use ner_render_graph::types::{EffectOp, Port};

use crate::canonical::{gpu_readback_to_canonical, upload_canonical_texture};
use crate::device::GpuDevice;
use crate::executor::RenderGraphExecutor;

/// Acquire the process's high-performance GPU device for a synchronous probe.
/// The probe API is synchronous so callers do not need a tokio runtime; the
/// short-lived runtime is used only to drive `GpuDevice::new()`.
fn acquire_device() -> Result<GpuDevice> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    match runtime.block_on(GpuDevice::new())? {
        Some(device) => Ok(device),
        None => bail!("no GPU adapter available for the parity probe"),
    }
}

/// Run one effect through the production GPU effect pipeline on `input_rgba`
/// and return the packed RGBA8 readback.
///
/// `kind` and `params` are passed unchanged to `EffectOp` →
/// `render_effect_stack`, so the shader selection and uniform packing are
/// exactly the production ones. No masks are applied.
pub fn render_effect_probe(
    kind: &str,
    params: &EffectParams,
    input_rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<Vec<u8>> {
    let device = acquire_device()?;
    let mut exec = RenderGraphExecutor::new(device.clone());

    let frame = gpu_readback_to_canonical(input_rgba, width, height)?;
    let texture = upload_canonical_texture(&device, &frame, "eo08_4_effect_input")?;
    let mut previous = HashMap::new();
    previous.insert("src".to_string(), Arc::new(texture));

    let op = EffectOp {
        effect_id: format!("eo08_4_probe_{kind}"),
        kind: kind.to_string(),
        params: *params,
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
    };
    let output = exec.render_effect_stack("eo08_4_effect", &Port::new("src"), &[op], &previous)?;
    exec.readback_texture(&output, width, height, 0)
}

/// Run a transition through the production GPU transition pipeline on two
/// explicit RGBA8 frames and return the packed RGBA8 readback.
///
/// This is the general-input counterpart of the existing solid-colour
/// `render_transition_probe`; both call the same `render_transition` path.
pub fn render_transition_probe_with_frames(
    kind: &str,
    progress: f64,
    params: &HashMap<String, f64>,
    a_rgba: &[u8],
    b_rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<Vec<u8>> {
    let device = acquire_device()?;
    let mut exec = RenderGraphExecutor::new(device.clone());

    let frame_a = gpu_readback_to_canonical(a_rgba, width, height)?;
    let frame_b = gpu_readback_to_canonical(b_rgba, width, height)?;
    let tex_a = upload_canonical_texture(&device, &frame_a, "eo08_4_transition_a")?;
    let tex_b = upload_canonical_texture(&device, &frame_b, "eo08_4_transition_b")?;
    let mut previous = HashMap::new();
    previous.insert("a".to_string(), Arc::new(tex_a));
    previous.insert("b".to_string(), Arc::new(tex_b));

    let output = exec.render_transition(
        "eo08_4_transition",
        &Port::new("a"),
        &Port::new("b"),
        progress,
        kind,
        params,
        None,
        None,
        width,
        height,
        0,
        &previous,
    )?;
    exec.readback_texture(&output, width, height, 0)
}
