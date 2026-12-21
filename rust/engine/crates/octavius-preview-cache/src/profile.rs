//! The preview render profile: "how a preview frame is rendered".
//!
//! Every field in this struct changes the PIXELS, so every field is part of
//! the profile hash. A profile change therefore invalidates every segment
//! rendered under the old profile — which is exactly right: a 720p proxy and
//! a 1080p proxy are different pictures and must never be confused.

use serde::{Deserialize, Serialize};

use ner_protocol::rendering_profile::RenderingProfile;

use crate::canonical::{sha256_hex, CanonicalWriter};
use crate::codec::PreviewCodecPolicy;
use crate::error::PreviewError;
use crate::fps::FpsKey;

/// The default maximum edge of a preview profile, in pixels.
pub const DEFAULT_PROFILE_MAX_EDGE: u32 = 1280;

/// The preview quality tiers.
///
/// The tier scales the SEQUENCE CANVAS — not the monitor's device pixels.
/// Decoupling the two is what stops a zoom change from invalidating the
/// cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreviewQualityTier {
    Quarter,
    Half,
    Full,
}

impl PreviewQualityTier {
    /// The scale factor applied to the sequence canvas.
    pub fn scale(self) -> f64 {
        match self {
            Self::Quarter => 0.25,
            Self::Half => 0.5,
            Self::Full => 1.0,
        }
    }

    /// A stable label for the UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Quarter => "Quarter",
            Self::Half => "Half",
            Self::Full => "Full",
        }
    }
}

impl Default for PreviewQualityTier {
    fn default() -> Self {
        Self::Full
    }
}

/// The identity of "how a preview frame is rendered".
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRenderProfile {
    /// The DELIVERED output size. Every frame in a segment is exactly this.
    pub width: u32,
    pub height: u32,
    /// The canonical frame rate.
    pub fps: FpsKey,
    /// The quality tier the size was derived from.
    pub tier: PreviewQualityTier,
    /// The maximum edge the size was clamped to.
    pub max_edge: u32,
    /// The pixel format the renderer emits.
    pub pixel_format: String,
    /// The colour space the renderer works in.
    pub color_space: String,
    /// The codec id.
    pub codec_id: String,
    /// Bumped when the codec policy changes.
    pub codec_profile_version: u32,
    /// The SHA-256 of the encoder argv (excluding the output path, which
    /// varies per artifact).
    pub encoder_args_hash: String,
    /// The renderer implementation version.
    pub renderer_build_id: String,
    /// The raster scale the bake renders at, in milli-units (1000 = 1.0).
    ///
    /// A bake ALWAYS renders at 1.0 — a baked segment is the true profile
    /// resolution, not a governor-degraded approximation of it.
    pub bake_raster_scale_milli: u32,
    /// The authoritative rendering profile the bake runs under (R0-B2,
    /// audit E-01). The bake applies the app profile and only then converts
    /// to RGBA8 for the encoder, so FP16- and RGBA8-baked pixels differ;
    /// without this field both profiles shared one artifact identity.
    /// `#[serde(default)]` keeps pre-field manifests readable (they were
    /// baked under the fast profile).
    #[serde(default)]
    pub rendering_profile: RenderingProfile,
}

impl PreviewRenderProfile {
    /// The number of bytes one RGBA frame occupies.
    pub fn frame_bytes(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }

    /// The number of frames a chunk of `chunk_frames` frames holds.
    pub fn chunk_bytes(&self, chunk_frames: i64) -> u64 {
        self.frame_bytes() as u64 * chunk_frames.max(0) as u64
    }

    /// The profile hash — the part of the cache key that describes HOW the
    /// frame was rendered.
    ///
    /// The chunk's frame range is NOT here: it belongs to the key, not the
    /// profile.
    pub fn profile_hash(&self) -> String {
        let mut w = CanonicalWriter::new();
        w.u64(self.width as u64);
        w.u64(self.height as u64);
        w.u64(self.fps.bits());
        w.tag(self.tier_code());
        // `max_edge` is intentionally NOT hashed: it is a derivation clamp
        // used to SIZE the output, not a property of the rendered pixels.
        // Including it split one rendered output (e.g. 1280x720 Full) into
        // two identities (fallback max_edge=1280 vs monitor max_edge=3840),
        // so monitor-configured sessions could never resolve artifacts
        // baked under the fallback derivation (proven by flip-flop test).
        w.str(&self.pixel_format);
        w.str(&self.color_space);
        w.str(&self.codec_id);
        w.u64(self.codec_profile_version as u64);
        w.str(&self.encoder_args_hash);
        w.str(&self.renderer_build_id);
        w.u64(self.bake_raster_scale_milli as u64);
        // R0-B2/E-01: the working precision the bake ran under. An artifact
        // baked in FP16 quality must never satisfy an RGBA8-fast lookup (or
        // the reverse), even though both encode to the same RGBA8 codec.
        w.str(self.rendering_profile.as_str());
        sha256_hex(w.as_slice())
    }

    /// Set the authoritative rendering profile this profile bakes under.
    /// Production construction goes through `build_profile` (fast default)
    /// followed by this setter at the single shell construction site, so
    /// the hash below always reflects the profile the bake will use.
    pub fn with_rendering_profile(mut self, profile: RenderingProfile) -> Self {
        self.rendering_profile = profile;
        self
    }

    fn tier_code(&self) -> u8 {
        match self.tier {
            PreviewQualityTier::Quarter => 0,
            PreviewQualityTier::Half => 1,
            PreviewQualityTier::Full => 2,
        }
    }
}

/// Scale a canvas to a tier, clamped to `max_edge`, preserving aspect.
pub fn scaled_canvas(canvas: (u32, u32), tier: PreviewQualityTier, max_edge: u32) -> (u32, u32) {
    let (w, h) = canvas;
    if w == 0 || h == 0 {
        return (max_edge.max(2), max_edge.max(2));
    }
    let mut width = ((w as f64 * tier.scale()).round() as u32).max(1);
    let mut height = ((h as f64 * tier.scale()).round() as u32).max(1);
    let longest = width.max(height);
    if longest > max_edge {
        let scale = max_edge as f64 / longest as f64;
        width = ((width as f64 * scale).round() as u32).max(1);
        height = ((height as f64 * scale).round() as u32).max(1);
    }
    (width, height)
}

/// Build a profile.
///
/// The dimensions are CONSTRAINED BY THE CODEC before the profile is
/// constructed, so the profile always describes a size the codec can
/// actually carry. The profile hash therefore always agrees with the
/// artifact.
pub fn build_profile(
    tier: PreviewQualityTier,
    canvas: (u32, u32),
    fps: f64,
    codec: &PreviewCodecPolicy,
    max_edge: u32,
    renderer_build_id: &str,
) -> Result<PreviewRenderProfile, PreviewError> {
    let fps = FpsKey::from_fps(fps)?;
    let (raw_w, raw_h) = scaled_canvas(canvas, tier, max_edge);
    let (width, height) = codec.constrain_dimensions(raw_w, raw_h);

    // The encoder argv hash covers the ENCODING half of the profile; the
    // output path is excluded because it varies per artifact.
    let argv = codec.encoder_argv(width, height, fps, std::path::Path::new("x"));
    let mut argv_writer = CanonicalWriter::new();
    argv_writer.u64(argv.len() as u64);
    for arg in &argv {
        argv_writer.str(&arg.to_string_lossy());
    }
    let encoder_args_hash = sha256_hex(argv_writer.as_slice());

    Ok(PreviewRenderProfile {
        width,
        height,
        fps,
        tier,
        max_edge,
        pixel_format: "rgba8".into(),
        color_space: "srgb".into(),
        codec_id: codec.codec_id().into(),
        codec_profile_version: crate::codec::CODEC_PROFILE_VERSION,
        encoder_args_hash,
        renderer_build_id: renderer_build_id.into(),
        bake_raster_scale_milli: 1000,
        rendering_profile: RenderingProfile::Rgba8Fast,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(tier: PreviewQualityTier, codec: &PreviewCodecPolicy) -> PreviewRenderProfile {
        build_profile(
            tier,
            (1920, 1080),
            30.0,
            codec,
            DEFAULT_PROFILE_MAX_EDGE,
            "test-v1",
        )
        .unwrap()
    }

    #[test]
    fn tier_scales_the_sequence_canvas() {
        let codec = PreviewCodecPolicy::ProxyH264 { crf: 18 };
        assert_eq!(
            profile(PreviewQualityTier::Full, &codec),
            profile(PreviewQualityTier::Full, &codec)
        );
        let full = profile(PreviewQualityTier::Full, &codec);
        let half = profile(PreviewQualityTier::Half, &codec);
        // 1920x1080 clamps to the 1280 edge at full scale...
        assert_eq!((full.width, full.height), (1280, 720));
        // ...and scales from the CANVAS, not from the clamped size, so
        // half is 960x540 — NOT half of 1280x720.
        assert_eq!((half.width, half.height), (960, 540));
    }

    #[test]
    fn the_profile_dimensions_are_already_codec_legal() {
        // An odd canvas must be constrained BEFORE the profile is built.
        let codec = PreviewCodecPolicy::ProxyH264 { crf: 18 };
        let p = build_profile(
            PreviewQualityTier::Full,
            (1921, 1081),
            30.0,
            &codec,
            2000,
            "test-v1",
        )
        .unwrap();
        assert_eq!(p.width % 2, 0);
        assert_eq!(p.height % 2, 0);
    }

    #[test]
    fn a_max_edge_change_alone_does_not_change_the_profile_hash() {
        // The 2026-12-10 channel-A defect: fallback derivation
        // (canvas 1920x1080 clamped by max_edge=1280) and monitor
        // derivation (exact 1280x720 with max_edge=3840) render IDENTICAL
        // pixels but hashed differently while max_edge was an identity
        // input. Output properties stay hashed; the clamp must not.
        let codec = PreviewCodecPolicy::ProxyH264 { crf: 18 };
        let fallback = build_profile(
            PreviewQualityTier::Full,
            (1920, 1080),
            30.0,
            &codec,
            DEFAULT_PROFILE_MAX_EDGE,
            "test-v1",
        )
        .unwrap();
        let monitor = build_profile(
            PreviewQualityTier::Full,
            (1280, 720),
            30.0,
            &codec,
            3840,
            "test-v1",
        )
        .unwrap();
        assert_eq!((fallback.width, fallback.height), (1280, 720));
        assert_eq!((monitor.width, monitor.height), (1280, 720));
        assert_ne!(fallback.max_edge, monitor.max_edge);
        assert_eq!(fallback.profile_hash(), monitor.profile_hash());
        // A genuine output difference still changes the hash.
        let other_size = build_profile(
            PreviewQualityTier::Full,
            (1920, 1080),
            30.0,
            &codec,
            3840,
            "test-v1",
        )
        .unwrap();
        assert_ne!(other_size.profile_hash(), fallback.profile_hash());
    }

    #[test]
    fn a_tier_change_changes_the_profile_hash() {
        let codec = PreviewCodecPolicy::ProxyH264 { crf: 18 };
        assert_ne!(
            profile(PreviewQualityTier::Full, &codec).profile_hash(),
            profile(PreviewQualityTier::Half, &codec).profile_hash()
        );
    }

    #[test]
    fn a_codec_change_changes_the_profile_hash() {
        let h264 = profile(
            PreviewQualityTier::Full,
            &PreviewCodecPolicy::ProxyH264 { crf: 18 },
        );
        let ffv1 = profile(PreviewQualityTier::Full, &PreviewCodecPolicy::LosslessFfV1);
        assert_ne!(h264.profile_hash(), ffv1.profile_hash());
    }

    #[test]
    fn a_crf_change_changes_the_profile_hash() {
        let a = profile(
            PreviewQualityTier::Full,
            &PreviewCodecPolicy::ProxyH264 { crf: 18 },
        );
        let b = profile(
            PreviewQualityTier::Full,
            &PreviewCodecPolicy::ProxyH264 { crf: 23 },
        );
        assert_ne!(a.profile_hash(), b.profile_hash());
    }

    #[test]
    fn a_renderer_build_change_changes_the_profile_hash() {
        let codec = PreviewCodecPolicy::ProxyH264 { crf: 18 };
        let a = build_profile(
            PreviewQualityTier::Full,
            (1920, 1080),
            30.0,
            &codec,
            1280,
            "v1",
        )
        .unwrap();
        let b = build_profile(
            PreviewQualityTier::Full,
            (1920, 1080),
            30.0,
            &codec,
            1280,
            "v2",
        )
        .unwrap();
        assert_ne!(a.profile_hash(), b.profile_hash());
    }

    #[test]
    fn an_fps_change_changes_the_profile_hash() {
        let codec = PreviewCodecPolicy::ProxyH264 { crf: 18 };
        let a = build_profile(
            PreviewQualityTier::Full,
            (1920, 1080),
            30.0,
            &codec,
            1280,
            "v1",
        )
        .unwrap();
        let b = build_profile(
            PreviewQualityTier::Full,
            (1920, 1080),
            29.97,
            &codec,
            1280,
            "v1",
        )
        .unwrap();
        assert_ne!(a.profile_hash(), b.profile_hash());
    }

    #[test]
    fn frame_bytes_matches_the_rgba8_arithmetic() {
        let codec = PreviewCodecPolicy::ProxyH264 { crf: 18 };
        let p = profile(PreviewQualityTier::Full, &codec);
        assert_eq!(p.frame_bytes(), 1280 * 720 * 4);
    }

    #[test]
    fn a_rendering_profile_change_changes_the_profile_hash() {
        // R0-B2 / audit E-01: the bake runs under the app rendering profile
        // and converts to RGBA8 only at the encoder, so FP16-baked and
        // RGBA8-baked artifacts are different pixels and must never share
        // an identity.
        let codec = PreviewCodecPolicy::ProxyH264 { crf: 18 };
        let fast = profile(PreviewQualityTier::Full, &codec);
        assert_eq!(fast.rendering_profile, RenderingProfile::Rgba8Fast);
        let quality = fast.clone().with_rendering_profile(RenderingProfile::Rgba16FloatQuality);
        assert_ne!(quality.profile_hash(), fast.profile_hash());
        // And the fast profile is stable: rebuilding it hashes identically.
        assert_eq!(profile(PreviewQualityTier::Full, &codec).profile_hash(), fast.profile_hash());
    }
}
