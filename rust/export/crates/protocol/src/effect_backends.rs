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
    // F-08-Alias: the 16 plain alias kinds share names with the fi-* CSS-FX
    // looks, but their CPU implementations are donor kernels with their own
    // parameters (echo_*, long_*, vignette_*, shake_*…). The generic GPU
    // shader packs only fx_* fields, which from_browser never fills for
    // plain kinds — so GPU rendered these as identity while CPU rendered
    // the full donor effect. Pin them CPU-only (per-frame routing) until a
    // real WGSL donor port exists; do not re-add to shader coverage without one.
    (
        "edge-glow",
        "donor kernel (edge_* params); generic CSS-FX shader cannot express it",
    ),
    (
        "wonder-glow",
        "donor kernel; generic CSS-FX shader cannot express it",
    ),
    (
        "bokeh-blur",
        "donor kernel; generic CSS-FX shader cannot express it",
    ),
    (
        "focus-blur",
        "donor kernel; generic CSS-FX shader cannot express it",
    ),
    (
        "glint",
        "donor kernel (glint_* params); generic CSS-FX shader cannot express it",
    ),
    (
        "light-leaks",
        "donor kernel; generic CSS-FX shader cannot express it",
    ),
    (
        "rgb-split",
        "donor kernel; generic CSS-FX shader cannot express it",
    ),
    (
        "volumetric-rays",
        "donor kernel; generic CSS-FX shader cannot express it",
    ),
    (
        "echo-glow",
        "donor layered glow (echo_* params); generic shader has no echo stages",
    ),
    (
        "camera-shake",
        "donor shake kernel (shake_* params); generic shader cannot express it",
    ),
    (
        "long-shadow",
        "donor shadow cast from subject matte (long_* params); generic shader has no shadow stage",
    ),
    (
        "mosaic",
        "donor block kernel (mosaic_bx/by); generic shader quantizes coordinates instead",
    ),
    (
        "stroke",
        "donor stroke kernel (stroke_* params); generic shader cannot express it",
    ),
    (
        "rounded-crop",
        "donor crop kernel; generic corner-alpha stage is not equivalent",
    ),
    (
        "vignette",
        "donor vignette (vignette_* params); generic vignette approximation differs",
    ),
    (
        "alpha-glow",
        "donor kernel (aglow_* params); generic CSS-FX shader cannot express it",
    ),
];

/// True when the kind is explicitly CPU-only.
#[must_use]
pub fn is_gpu_unsupported_effect(kind: &str) -> bool {
    GPU_UNSUPPORTED_EFFECTS
        .iter()
        .any(|(name, _)| *name == kind)
}
