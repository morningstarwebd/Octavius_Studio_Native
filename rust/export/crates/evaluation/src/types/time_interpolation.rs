//! FilmCraft Time Interpolation modes.
//!
//! Ported from `filmcraft-main/crates/project/src/lib.rs:556-591` — the wire
//! names, labels, default and ordering are identical so old and new details
//! values interoperate. `OpticalFlow` is intentionally rendered as
//! `FrameBlending`: the donor's renderer still cross-fades two source frames
//! for that path (`filmcraft-main/crates/render/src/lib.rs:582`). No motion
//! estimation is claimed here.

use serde::{Deserialize, Serialize};

/// How in-between frames are made for a speed-changed clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimeInterpolation {
    /// Show the nearest source frame (repeats or drops frames).
    #[default]
    FrameSampling,
    /// Cross-fade the two source frames around the exact media time.
    FrameBlending,
    /// Motion-compensated in-between frames. Rendered as frame blending for now.
    OpticalFlow,
}

impl TimeInterpolation {
    /// Donor order: the order of the radio options in Time Interpolation.
    pub const ALL: [Self; 3] = [Self::FrameSampling, Self::FrameBlending, Self::OpticalFlow];

    pub fn is_default(self) -> bool {
        self == Self::FrameSampling
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::FrameSampling => "frameSampling",
            Self::FrameBlending => "frameBlending",
            Self::OpticalFlow => "opticalFlow",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::FrameSampling => "Frame Sampling",
            Self::FrameBlending => "Frame Blending",
            Self::OpticalFlow => "Optical Flow",
        }
    }

    /// Accepts both the wire name and the human label, case-insensitively,
    /// exactly like the donor's `from_name`.
    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|t| t.name().eq_ignore_ascii_case(s) || t.label().eq_ignore_ascii_case(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn donor_wire_names_and_labels_are_preserved() {
        assert_eq!(TimeInterpolation::FrameSampling.name(), "frameSampling");
        assert_eq!(TimeInterpolation::FrameBlending.name(), "frameBlending");
        assert_eq!(TimeInterpolation::OpticalFlow.name(), "opticalFlow");
        assert_eq!(TimeInterpolation::FrameSampling.label(), "Frame Sampling");
        assert_eq!(TimeInterpolation::FrameBlending.label(), "Frame Blending");
        assert_eq!(TimeInterpolation::OpticalFlow.label(), "Optical Flow");
        assert_eq!(TimeInterpolation::default(), TimeInterpolation::FrameSampling);
    }

    #[test]
    fn from_name_accepts_wire_names_and_labels_only() {
        for mode in TimeInterpolation::ALL {
            assert_eq!(TimeInterpolation::from_name(mode.name()), Some(mode));
            assert_eq!(TimeInterpolation::from_name(mode.label()), Some(mode));
        }
        assert_eq!(TimeInterpolation::from_name("FRAMEBLENDING"), Some(TimeInterpolation::FrameBlending));
        assert_eq!(TimeInterpolation::from_name("nearest"), None);
    }
}
