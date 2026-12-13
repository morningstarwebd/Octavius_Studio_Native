//! Effect processing-domain classifier (PREVIEW_FIX Phase 1.1).
//!
//! A single `Clip.appliedEffects` list carries video-pixel, audio-DSP,
//! clip-time and analysis-only kinds. The video pixel renderer must never
//! receive audio-DSP kinds (`compressor`, `pitch-shift`, …). This module is
//! the one authoritative classifier at the evaluation boundary; panels and
//! renderers must query it instead of hand-maintaining kind lists.

/// Where an effect kind must execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectDomain {
    /// Image operation for `TimelineRenderer::apply_effects`.
    VideoPixel,
    /// Sample operation for the audio mixer rack.
    AudioDsp,
    /// Time evaluation / media-source selection (`reverse`, remap).
    ClipTime,
    /// Analysis pipeline only (meters, scopes) — never pixel dispatch.
    AnalysisOnly,
    /// Not a registered kind. Callers must report it during validation,
    /// never default it to [`EffectDomain::VideoPixel`].
    Unknown,
}

/// Audio-DSP kinds processed by the native audio mixer (`crates/audio`
/// rack + `preflight::EffectKind::Audio*`). Mirrors
/// `EffectKind::as_str` for every `Audio*` variant so the eval boundary and
/// preflight agree. Do not add video kinds here.
const AUDIO_DSP_KINDS: &[&str] = &[
    "amplify-gain",
    "normalize",
    "loudness-normalize",
    "bass-treble",
    "parametric-eq",
    "compressor",
    "limiter",
    "noise-gate",
    "expander",
    "gate-expander",
    "de-esser",
    "de-hum",
    "noise-reduction",
    "pitch-shift",
    "de-click",
    "delay",
    "reverb",
    "stereo-tools",
    "speech-focus",
    "audio-saturation",
    "chorus",
    "flanger",
    "phaser",
    "graphic-eq",
    "multitap-delay",
    "analog-delay",
    "tube-compressor",
    "channel-mixer",
];

/// Kinds that control time evaluation rather than pixels or samples.
/// NOTE: `posterize-time` / `echo` are temporal *pixel* effects handled in
/// the renderer's temporal path — they stay [`EffectDomain::VideoPixel`].
const CLIP_TIME_KINDS: &[&str] = &[
    "reverse",
    "speed",
    "time-remap",
    "timeRemap",
    "frame-hold",
    "freeze-frame",
    "time-stretch",
];

/// Analysis-only operations (meters / scopes). Never pixel dispatch.
const ANALYSIS_ONLY_KINDS: &[&str] = &[
    "loudness-meter",
    "spectrum-analysis",
    "spectrum-analyser",
    "waveform-monitor",
    "vectorscope",
    "histogram-monitor",
];

/// Video-pixel kinds the CPU renderer can dispatch. Mirrors
/// `ner_renderer::CPU_EFFECT_KINDS` (evaluation cannot depend on the
/// renderer crate — it would be a dependency cycle — so the table is copied
/// here and contract-tested against it). Unknown kinds return
/// [`EffectDomain::Unknown`]; they must be reported at validation time.
const VIDEO_PIXEL_KINDS: &[&str] = &[
    "blur",
    "gaussian-blur",
    "brightness",
    "contrast",
    "saturate",
    "saturation",
    "hue-rotate",
    "sepia",
    "grayscale",
    "invert",
    "sharpen",
    "tint",
    "color-balance",
    "extract",
    "ocx-color-grade",
    "asc-cdl",
    "brightness-contrast",
    "levels",
    "procamp",
    "posterize",
    "video-limiter",
    "lighting-effects",
    "glow",
    "camera-blur",
    "directional-blur",
    "unsharp-mask",
    "reduce-interlace-flicker",
    "bokeh-blur",
    "channel-blur",
    "compound-blur",
    "focus-blur",
    "ultra-key",
    "color-key",
    "luma-key",
    "black-white",
    "color-pass",
    "gamma-correction",
    "channel-mix",
    "color-replace",
    "alpha-adjust",
    "horizontal-flip",
    "vertical-flip",
    "logo-cutout",
    "vignette",
    "cineon-converter",
    "noise",
    "rounded-crop",
    "clone",
    "auto-align",
    "grid",
    "circle",
    "replicate",
    "median",
    "ramp",
    "crop",
    "edge-feather",
    "leave-color",
    "change-to-color",
    "transform",
    "ellipse",
    "checkerboard",
    "cell-pattern",
    "paint-bucket",
    "bevel-alpha",
    "alpha-glow",
    "block-dissolve",
    "simple-text",
    "timecode",
    "clip-name",
    "metadata-burnin",
    "lightning",
    "posterize-time",
    "echo",
    "linear-wipe",
    "brush-strokes",
    "color-emboss",
    "roughen-edges",
    "mosaic",
    "find-edges",
    "strobe",
    "stroke",
    "echo-glow",
    "edge-glow",
    "glint",
    "light-leaks",
    "rgb-split",
    "volumetric-rays",
    "wonder-glow",
    "lens-flare",
    "gradient",
    "four-color-gradient",
    "long-shadow",
    "drop-shadow",
    "basic-3d",
    "grow",
    "shrink",
    "move",
    "spin",
    "wiggle",
    "camera-shake",
    "rotate-3d",
    "spacer",
    "twirl",
    "lens-distortion",
    "magnify",
    "mirror",
    "offset",
    "spherize",
    "turbulent-displace",
    "wave-warp",
    "corner-pin",
    "ocx-fx-tempest-shake",
    "ocx-fx-alpha-regal",
    "ocx-fx-velvet-blur",
    "ocx-fx-noir-vignette",
    "ocx-fx-marble-mosaic",
    "ocx-fx-arched-crop",
    "ocx-fx-gilded-stroke",
    "ocx-fx-regal-shadow",
    "ocx-fx-echo-halo",
    "ocx-fx-halo-edge",
    "ocx-fx-prism-split",
    "ocx-fx-bokeh-velvet",
    "ocx-fx-velvet-focus",
    "ocx-fx-diamond-glint",
    "ocx-fx-aurora-leaks",
    "ocx-fx-celestial-rays",
    "ocx-fx-stardust-glow",
];

/// Classify an effect kind. Unknown kinds return [`EffectDomain::Unknown`];
/// callers must surface them at validation time.
pub fn effect_domain(kind: &str) -> EffectDomain {
    let kind = crate::effect_eval::bridges::canonical_effect_kind(kind);
    if AUDIO_DSP_KINDS.contains(&kind) {
        EffectDomain::AudioDsp
    } else if CLIP_TIME_KINDS.contains(&kind) {
        EffectDomain::ClipTime
    } else if ANALYSIS_ONLY_KINDS.contains(&kind) {
        EffectDomain::AnalysisOnly
    } else if VIDEO_PIXEL_KINDS.contains(&kind) {
        EffectDomain::VideoPixel
    } else {
        EffectDomain::Unknown
    }
}

/// True for kinds the audio mixer must receive.
pub fn is_audio_effect_kind(kind: &str) -> bool {
    AUDIO_DSP_KINDS.contains(&kind)
}

/// True only for kinds the video pixel renderer may receive.
pub fn is_video_pixel_effect_kind(kind: &str) -> bool {
    effect_domain(kind) == EffectDomain::VideoPixel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_kinds_route_to_dsp_not_pixels() {
        for kind in ["compressor", "pitch-shift", "tube-compressor", "chorus"] {
            assert_eq!(effect_domain(kind), EffectDomain::AudioDsp, "{kind}");
            assert!(is_audio_effect_kind(kind));
            assert!(!is_video_pixel_effect_kind(kind));
        }
    }

    #[test]
    fn video_kinds_route_to_pixels() {
        for kind in ["blur", "brightness", "contrast", "saturate", "ultra-key"] {
            assert_eq!(effect_domain(kind), EffectDomain::VideoPixel, "{kind}");
        }
    }

    #[test]
    fn unknown_never_defaults_to_video() {
        assert_eq!(effect_domain("not-a-real-effect"), EffectDomain::Unknown);
        assert!(!is_video_pixel_effect_kind("not-a-real-effect"));
    }
}
