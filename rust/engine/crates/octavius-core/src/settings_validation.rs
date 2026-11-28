//! Native-boundary validation for canonical sequence settings.
//!
//! Mirrors `apps/editor-ui/src/features/editor/settings/sequence-settings-model.ts`.
//! Rejects invalid input with an actionable message; never clamps or silently
//! repairs user values.

pub const MAX_CANVAS_SIDE: u32 = 16_384;
pub const MAX_CANVAS_PIXELS: u64 = 33_177_600;
pub const MAX_FPS: f64 = 1_000.0;
pub const MAX_PAR_COMPONENT: u32 = 1_000;

/// Validate all canonical sequence-setting fields at once.
pub fn validate_sequence_settings(
    width: u32,
    height: u32,
    fps_num: u32,
    fps_den: u32,
    par_num: u32,
    par_den: u32,
) -> Result<(), String> {
    if width == 0 {
        return Err("Width must be a positive whole number of pixels.".into());
    }
    if height == 0 {
        return Err("Height must be a positive whole number of pixels.".into());
    }
    if width > MAX_CANVAS_SIDE || height > MAX_CANVAS_SIDE {
        return Err(format!(
            "Each side must be at most {MAX_CANVAS_SIDE} pixels."
        ));
    }
    if u64::from(width) * u64::from(height) > MAX_CANVAS_PIXELS {
        return Err(format!(
            "Canvas area must not exceed {MAX_CANVAS_PIXELS} pixels."
        ));
    }
    if fps_num == 0 || fps_den == 0 {
        return Err(
            "Frame rate must have positive whole-number numerator and denominator.".into(),
        );
    }
    let fps = fps_num as f64 / fps_den as f64;
    if !fps.is_finite() || fps <= 0.0 {
        return Err("Frame rate must be a finite positive number.".into());
    }
    if fps > MAX_FPS {
        return Err(format!("Frame rate must not exceed {MAX_FPS} fps."));
    }
    if par_num == 0 || par_den == 0
        || par_num > MAX_PAR_COMPONENT
        || par_den > MAX_PAR_COMPONENT
    {
        return Err(
            "Pixel aspect ratio must use positive whole numbers no greater than 1000.".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_standard_presets() {
        assert!(validate_sequence_settings(1920, 1080, 24, 1, 1, 1).is_ok());
        assert!(validate_sequence_settings(1080, 1920, 24_000, 1_001, 1, 1).is_ok());
        assert!(validate_sequence_settings(3840, 2160, 60_000, 1_001, 1, 1).is_ok());
    }

    #[test]
    fn rejects_invalid_dimensions() {
        assert!(validate_sequence_settings(0, 1080, 24, 1, 1, 1).is_err());
        assert!(validate_sequence_settings(1920, 0, 24, 1, 1, 1).is_err());
        assert!(validate_sequence_settings(20_000, 100, 24, 1, 1, 1).is_err());
        assert!(validate_sequence_settings(16_384, 16_384, 24, 1, 1, 1).is_err());
    }

    #[test]
    fn rejects_invalid_rates_and_par() {
        assert!(validate_sequence_settings(1920, 1080, 0, 1, 1, 1).is_err());
        assert!(validate_sequence_settings(1920, 1080, 24, 0, 1, 1).is_err());
        assert!(validate_sequence_settings(1920, 1080, 2_000, 1, 1, 1).is_err());
        assert!(validate_sequence_settings(1920, 1080, 24, 1, 0, 1).is_err());
        assert!(validate_sequence_settings(1920, 1080, 24, 1, 1, 0).is_err());
        assert!(validate_sequence_settings(1920, 1080, 24, 1, 2_000, 1).is_err());
    }
}
