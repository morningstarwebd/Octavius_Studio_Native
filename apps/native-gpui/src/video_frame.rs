//! Pure presentation geometry for the Program Monitor.
//!
//! SurfacePresenter blits a texture to the full swapchain, so Fit and Native
//! are implemented by sizing the child HWND to the computed destination rect;
//! the surrounding letterbox is GPUI's own dark background. Fill requires a
//! compose pass with UV cropping and is explicitly deferred — it is not
//! silently implemented by stretching the child window.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitMode {
    Fit,
    Fill,
    Native,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FramePlacement {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl FramePlacement {
    pub fn intersects(&self, viewport: (f32, f32)) -> bool {
        self.x < viewport.0 && self.y < viewport.1 && self.x + self.width > 0.0 && self.y + self.height > 0.0
    }
}

/// Compute the destination rectangle of a frame inside a viewport.
/// Coordinates are logical pixels relative to the viewport origin.
pub fn place(
    frame: (u32, u32),
    viewport: (f32, f32),
    mode: FitMode,
    zoom: f32,
    pan: (f32, f32),
) -> FramePlacement {
    let (fw, fh) = (frame.0 as f32, frame.1 as f32);
    let (vw, vh) = viewport;
    if fw <= 0.0 || fh <= 0.0 || vw <= 0.0 || vh <= 0.0 {
        return FramePlacement { x: 0.0, y: 0.0, width: 0.0, height: 0.0 };
    }

    let base_scale = match mode {
        FitMode::Fit => (vw / fw).min(vh / fh),
        FitMode::Fill => (vw / fw).max(vh / fh),
        FitMode::Native => 1.0,
    };
    let scale = base_scale * if zoom > 0.0 { zoom } else { 1.0 };
    let width = fw * scale;
    let height = fh * scale;

    // Center first, then apply pan, then clamp so a corner of the frame always
    // remains inside the viewport (no full loss of the video surface).
    let mut x = (vw - width) / 2.0 + pan.0;
    let mut y = (vh - height) / 2.0 + pan.1;
    if width <= vw {
        x = x.clamp(0.0, vw - width);
    } else {
        x = x.clamp(vw - width, 0.0);
    }
    if height <= vh {
        y = y.clamp(0.0, vh - height);
    } else {
        y = y.clamp(vh - height, 0.0);
    }

    FramePlacement { x, y, width, height }
}

/// Safe-action/title margins as a fraction of the placed frame.
pub fn safe_margins(placement: FramePlacement, percent: f32) -> FramePlacement {
    let p = percent.clamp(0.0, 45.0) / 100.0;
    let inset_x = placement.width * p;
    let inset_y = placement.height * p;
    FramePlacement {
        x: placement.x + inset_x,
        y: placement.y + inset_y,
        width: (placement.width - 2.0 * inset_x).max(0.0),
        height: (placement.height - 2.0 * inset_y).max(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn fit_preserves_aspect_and_letterboxes() {
        let p = place((4, 3), (1280.0, 720.0), FitMode::Fit, 1.0, (0.0, 0.0));
        assert!(close(p.width, 960.0));
        assert!(close(p.height, 720.0));
        assert!(close(p.x, 160.0));
        assert!(close(p.y, 0.0));
    }

    #[test]
    fn fit_exact_aspect_fills_viewport() {
        let p = place((1920, 1080), (1280.0, 720.0), FitMode::Fit, 1.0, (0.0, 0.0));
        assert!(close(p.width, 1280.0));
        assert!(close(p.height, 720.0));
        assert!(close(p.x, 0.0));
        assert!(close(p.y, 0.0));
    }

    #[test]
    fn fill_crops_vertically() {
        let p = place((4, 3), (1280.0, 720.0), FitMode::Fill, 1.0, (0.0, 0.0));
        assert!(close(p.width, 1280.0));
        assert!(close(p.height, 960.0));
        assert!(close(p.y, -120.0));
        assert!(p.intersects((1280.0, 720.0)));
    }

    #[test]
    fn native_is_one_to_one_and_centered() {
        let p = place((1920, 1080), (1280.0, 720.0), FitMode::Native, 1.0, (0.0, 0.0));
        assert!(close(p.width, 1920.0));
        assert!(close(p.height, 1080.0));
        assert!(close(p.x, -320.0));
        assert!(close(p.y, -180.0));
    }

    #[test]
    fn zoom_scales_around_center() {
        let p = place((1920, 1080), (1280.0, 720.0), FitMode::Fit, 2.0, (0.0, 0.0));
        assert!(close(p.width, 2560.0));
        assert!(close(p.height, 1440.0));
        assert!(close(p.x, -640.0));
        assert!(close(p.y, -360.0));
    }

    #[test]
    fn pan_is_clamped_to_keep_frame_visible() {
        let p = place((4, 3), (1280.0, 720.0), FitMode::Fit, 1.0, (9999.0, -9999.0));
        assert!(close(p.x, 320.0));
        assert!(close(p.y, 0.0));
    }

    #[test]
    fn safe_margins_are_symmetric() {
        let p = FramePlacement { x: 100.0, y: 50.0, width: 1000.0, height: 500.0 };
        let m = safe_margins(p, 10.0);
        assert!(close(m.x, 200.0));
        assert!(close(m.y, 100.0));
        assert!(close(m.width, 800.0));
        assert!(close(m.height, 400.0));
    }

    #[test]
    fn degenerate_inputs_are_zero() {
        let p = place((0, 1080), (1280.0, 720.0), FitMode::Fit, 1.0, (0.0, 0.0));
        assert_eq!(p.width, 0.0);
        assert_eq!(p.height, 0.0);
    }
}
