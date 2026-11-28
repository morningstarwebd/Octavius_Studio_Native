//! Octavius Lumetri Input LUT wire values mapped to donor-backed colour spaces.
//!
//! The old UI offered twelve camera-LUT names but none had a pixel path. This
//! module is the single owner of the mapping from those persisted wire values
//! to a real FilmCraft colour transform. Only curves the donor actually
//! implements are mapped; unsupported legacy values fail closed to "none"
//! (identity) instead of silently approximating a different curve.
//!
//! Two new options (`arri-logc4`, `apple-log`) are backed by donor curves that
//! were previously not offered in Octavius.

use crate::spaces::ColorSpace;

/// Stable numeric index stored in `EffectParams` (a `Copy` struct, so it cannot
/// own a `ColorSpace`). Index 0 is always identity.
pub const INPUT_LUT_NONE: u32 = 0;

/// All wire values, in UI order, with the donor colour space backing each.
/// `None` means the curve is not implemented by the donor — it must not be
/// offered as an active transform.
pub const INPUT_LUT_OPTIONS: [(&str, Option<ColorSpace>); 14] = [
    ("none", None),
    ("arri-logc", Some(ColorSpace::LogC3Awg3)),
    ("arri-logc2-rec709", Some(ColorSpace::CLog2CinemaGamut)),
    ("sony-slog", Some(ColorSpace::SLog3SGamut3Cine)),
    ("sony-slog2", None), // not implemented by the donor — legacy value only
    ("canon-clog", Some(ColorSpace::CLog3CinemaGamut)),
    ("canon-clog3", Some(ColorSpace::CLog3CinemaGamut)),
    ("red-log", None),    // not implemented by the donor — legacy value only
    ("red-log3g", None),  // not implemented by the donor — legacy value only
    ("panasonic-vlog", Some(ColorSpace::VLogVGamut)),
    ("fuji-flog", None),  // not implemented by the donor — legacy value only
    ("dji-dlog", Some(ColorSpace::DLogDGamut)),
    ("arri-logc4", Some(ColorSpace::LogC4Awg4)),
    ("apple-log", Some(ColorSpace::AppleLog)),
];

/// Wire value → stable numeric index. Unknown and unsupported values return
/// [`INPUT_LUT_NONE`], so an old project can never select an unimplemented
/// transform.
pub fn input_lut_index(wire: &str) -> u32 {
    INPUT_LUT_OPTIONS
        .iter()
        .position(|(id, _)| *id == wire)
        .unwrap_or(INPUT_LUT_NONE as usize) as u32
}

/// Numeric index → donor colour space. Out-of-range and unsupported indices
/// return `None` (identity), never an approximation.
pub fn input_lut_color_space(index: u32) -> Option<ColorSpace> {
    INPUT_LUT_OPTIONS.get(index as usize).and_then(|(_, cs)| *cs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_values_have_stable_indices() {
        assert_eq!(input_lut_index("none"), 0);
        assert_eq!(input_lut_index("arri-logc"), 1);
        assert_eq!(input_lut_index("sony-slog"), 3);
        assert_eq!(input_lut_index("dji-dlog"), 11);
        assert_eq!(input_lut_index("apple-log"), 13);
    }

    #[test]
    fn unsupported_and_unknown_values_fail_closed() {
        // Legacy unsupported wire values keep a stable slot (old projects still
        // round-trip) but that slot carries NO colour space, so the renderer
        // treats it as identity — never an approximation of another curve.
        for wire in ["sony-slog2", "red-log", "red-log3g", "fuji-flog"] {
            let idx = input_lut_index(wire);
            assert_ne!(idx, 0, "{wire} keeps its legacy slot");
            assert_eq!(input_lut_color_space(idx), None, "{wire} must not transform");
        }
        assert_eq!(input_lut_index("made-up"), 0);
        assert_eq!(input_lut_index(""), 0);
        assert_eq!(input_lut_color_space(0), None);
        assert_eq!(input_lut_color_space(999), None);
    }

    #[test]
    fn every_active_option_maps_to_a_real_donor_curve() {
        for (wire, cs) in INPUT_LUT_OPTIONS {
            if let Some(cs) = cs {
                assert!(cs.is_log(), "{wire} must map to a log colour space");
                assert_eq!(input_lut_color_space(input_lut_index(wire)), Some(cs));
            }
        }
    }
}
