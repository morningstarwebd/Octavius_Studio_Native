//! Renderer-backend ownership for effect kinds.
//!
//! These kinds have a CPU kernel but no single-sample WGSL implementation.
//! They are pinned here so preflight, backend selection and the renderer agree
//! on exactly which frames must run on the CPU compositor. Never add a kind
//! here to hide a missing shader: add the shader and remove the entry instead.

/// CPU-only effect kinds, with the reason they cannot yet run on the GPU.
pub const GPU_UNSUPPORTED_EFFECTS: &[(&str, &str)] = &[
    (
        "posterize-time",
        "needs neighbouring source frames; the GPU effect executor decodes one frame per media node",
    ),
    (
        "echo",
        "composites neighbouring source frames; needs a second frame texture in the GPU effect pipeline",
    ),
    (
        "simple-text",
        "needs glyph rasterisation; the GPU executor has no font atlas",
    ),
    (
        "timecode",
        "needs glyph rasterisation; the GPU executor has no font atlas",
    ),
    (
        "clip-name",
        "needs glyph rasterisation; the GPU executor has no font atlas",
    ),
    (
        "metadata-burnin",
        "needs glyph rasterisation; the GPU executor has no font atlas",
    ),
];

/// True when the kind is explicitly CPU-only.
#[must_use]
pub fn is_gpu_unsupported_effect(kind: &str) -> bool {
    GPU_UNSUPPORTED_EFFECTS
        .iter()
        .any(|(name, _)| *name == kind)
}
