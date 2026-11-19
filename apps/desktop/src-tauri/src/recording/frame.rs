//! Pure capture-rectangle geometry: clipping a window to the desktop and
//! cropping a source to a requested output aspect. No OS calls here.

use ner_evaluation::recordly::parse_aspect_ratio;

use crate::recording::types::{CaptureRect, MIN_AREA_SIDE};

impl CaptureRect {
    /// Intersect with the virtual screen. Windows report DWM frame bounds that
    /// can extend past the desktop edge (maximized windows include invisible
    /// resize borders); ffmpeg's desktop grab refuses any rect outside the
    /// screen, so a window source must be clipped before it reaches the encoder.
    pub fn intersect_screen(self, screen: CaptureRect) -> Option<Self> {
        let left = self.x.max(screen.x) as i64;
        let top = self.y.max(screen.y) as i64;
        let right = (i64::from(self.x) + i64::from(self.width)).min(
            i64::from(screen.x) + i64::from(screen.width),
        );
        let bottom = (i64::from(self.y) + i64::from(self.height)).min(
            i64::from(screen.y) + i64::from(screen.height),
        );
        let (width, height) = (right - left, bottom - top);
        if width < i64::from(MIN_AREA_SIDE) || height < i64::from(MIN_AREA_SIDE) {
            return None;
        }
        Some(Self {
            x: left as i32,
            y: top as i32,
            width: width as u32,
            height: height as u32,
        })
    }

    /// Crop to a requested output aspect. The long side stays at its native
    /// size (never upscaled) and the crop is centered. "Vertical 9:16" is
    /// therefore a real vertical capture, not a landscape frame padded into a
    /// tall project canvas.
    pub fn with_aspect(self, aspect: Option<&str>) -> Self {
        let Some(value) = aspect else { return self };
        let Some((aw, ah)) = parse_aspect_ratio(value) else { return self };
        if !aw.is_finite() || !ah.is_finite() || aw <= 0.0 || ah <= 0.0 {
            return self;
        }
        let target = aw / ah;
        let current = f64::from(self.width) / f64::from(self.height);
        let (width, height) = if target > current {
            (f64::from(self.width), f64::from(self.width) / target)
        } else {
            (f64::from(self.height) * target, f64::from(self.height))
        };
        // yuv420p needs even dimensions; never grow beyond the source rect.
        let even = |v: f64, max: u32| -> u32 {
            let v = (v.round() as u32).min(max).max(MIN_AREA_SIDE);
            if v % 2 == 0 { v } else { v - 1 }
        };
        let width = even(width, self.width);
        let height = even(height, self.height);
        Self {
            x: self.x + ((self.width - width) / 2) as i32,
            y: self.y + ((self.height - height) / 2) as i32,
            width,
            height,
        }
    }
}
