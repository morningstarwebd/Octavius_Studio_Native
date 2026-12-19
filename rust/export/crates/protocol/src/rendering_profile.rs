//! Authoritative rendering profile selection.
//!
//! One typed profile drives the render graph working format, GPU execution
//! path and rendered-frame metadata. Subsystems must not introduce their own
//! independent format settings: they derive everything from the profile that
//! reached them through the production pipeline.
//!
//! * [`RenderingProfile::Rgba8Fast`] — the historical and default profile:
//!   RGBA8 sRGB straight-alpha working pixels (4 bytes/pixel).
//! * [`RenderingProfile::Rgba16FloatQuality`] — linear-light, premultiplied
//!   RGBA16F working pixels (8 bytes/pixel).

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Rendering profile selected for a production render session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderingProfile {
    /// RGBA8 sRGB straight-alpha working format. Default.
    #[default]
    Rgba8Fast,
    /// RGBA16F linear premultiplied working format.
    Rgba16FloatQuality,
}

impl RenderingProfile {
    /// Every supported profile, in display order.
    pub const ALL: [RenderingProfile; 2] = [
        RenderingProfile::Rgba8Fast,
        RenderingProfile::Rgba16FloatQuality,
    ];

    /// Stable spelling used in settings, logs and error messages.
    pub const fn as_str(self) -> &'static str {
        match self {
            RenderingProfile::Rgba8Fast => "rgba8_fast",
            RenderingProfile::Rgba16FloatQuality => "rgba16_float_quality",
        }
    }

    /// Working precision in bits per channel.
    pub const fn bits_per_channel(self) -> u8 {
        match self {
            RenderingProfile::Rgba8Fast => 8,
            RenderingProfile::Rgba16FloatQuality => 16,
        }
    }

    /// True for the linear FP16 quality profile.
    pub const fn is_quality(self) -> bool {
        matches!(self, RenderingProfile::Rgba16FloatQuality)
    }

    /// Parse a profile spelling. Accepts the canonical snake_case names and
    /// the enum identifiers, case-insensitively.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "rgba8_fast" | "rgba8fast" | "rgba8" => Some(RenderingProfile::Rgba8Fast),
            "rgba16_float_quality" | "rgba16floatquality" | "rgba16_float" | "fp16" => {
                Some(RenderingProfile::Rgba16FloatQuality)
            }
            _ => None,
        }
    }
}

impl fmt::Display for RenderingProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for RenderingProfile {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value).ok_or_else(|| {
            format!(
                "unknown rendering profile '{value}' (expected one of: rgba8_fast, rgba16_float_quality)"
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_is_rgba8_fast() {
        assert_eq!(RenderingProfile::default(), RenderingProfile::Rgba8Fast);
        assert!(!RenderingProfile::Rgba8Fast.is_quality());
        assert!(RenderingProfile::Rgba16FloatQuality.is_quality());
    }

    #[test]
    fn profile_roundtrips_through_serde_and_text() {
        for profile in RenderingProfile::ALL {
            let json = serde_json::to_string(&profile).unwrap();
            let back: RenderingProfile = serde_json::from_str(&json).unwrap();
            assert_eq!(back, profile);
            assert_eq!(profile.to_string().parse::<RenderingProfile>().unwrap(), profile);
            assert_eq!(RenderingProfile::parse(profile.as_str()), Some(profile));
        }
        assert!(serde_json::from_str::<RenderingProfile>("\"rgba16_float_quality\"").is_ok());
        assert!("bogus".parse::<RenderingProfile>().is_err());
    }

    #[test]
    fn export_settings_without_profile_field_default_to_rgba8_fast() {
        let mut value =
            serde_json::to_value(crate::messages::ExportSettings::default()).unwrap();
        value.as_object_mut().unwrap().remove("rendering_profile");
        let parsed: crate::messages::ExportSettings = serde_json::from_value(value).unwrap();
        assert_eq!(parsed.rendering_profile, RenderingProfile::Rgba8Fast);

        let mut explicit = crate::messages::ExportSettings::default();
        explicit.rendering_profile = RenderingProfile::Rgba16FloatQuality;
        let roundtrip: crate::messages::ExportSettings =
            serde_json::from_str(&serde_json::to_string(&explicit).unwrap()).unwrap();
        assert_eq!(
            roundtrip.rendering_profile,
            RenderingProfile::Rgba16FloatQuality
        );
    }
}
