//! **The contract between React layout and the native browser child.**
//!
//! The embedded browser is a child `HWND` of the Octavius window. React owns
//! layout; native owns the window. The only thing that crosses the boundary is
//! a rectangle, and this module is the whole of that contract — deliberately
//! pure arithmetic with no Win32, no COM and no Tauri, so every rule below is
//! pinned by ordinary unit tests instead of by launching a window.
//!
//! ## What crosses the boundary, and in what units
//!
//! React reports CSS pixels relative to the **webview's** client-area origin,
//! because that is the coordinate space a `getBoundingClientRect()` actually
//! returns. The child window must be positioned in device pixels relative to the
//! **parent window's** client area, because that is what `SetWindowPos` with a
//! `WS_CHILD` style takes. Three conversions therefore have to happen, and
//! getting any of them wrong produces a browser that is subtly, maddeningly
//! offset rather than obviously broken:
//!
//! ```text
//!   CSS px, webview-client        x scale        device px, webview-client
//!   ┌──────────────────────┐      ───────►      ┌──────────────────────┐
//!   │ CssRect              │                   │ PhysicalRect         │
//!   └──────────────────────┘                   └──────────────────────┘
//!                                                     │ + origin
//!                                                     ▼
//!                                            device px, parent-client
//!                                            (what SetWindowPos wants)
//! ```
//!
//! * `scale` is the window scale factor (`Window::scale_factor`), so a 150%-scaled
//!   display does not get a browser at two-thirds size.
//! * `origin` is the webview's client-area origin expressed in the parent's
//!   client area. Tauri decorates the window, so the webview does not start at
//!   (0, 0); assuming it does is the single most likely way to place a child
//!   window a titlebar's height too high.
//!
//! ## Why the result is always clamped
//!
//! The composition gate proved the browser stays confined to its own `HWND`
//! region. That guarantee is only as strong as this clamp: React can and does
//! transiently report a region that overhangs the window during a resize or a
//! panel animation, and an unclamped child window would paint over the editor —
//! the one failure mode this architecture exists to prevent. So the plan is
//! **intersected with the viewport**, never trusted verbatim, and a region that
//! survives clamping with no area at all becomes *hidden* rather than a
//! zero-sized window that still swallows clicks.
//!
//! ## Hidden is not destroyed
//!
//! `visible: false` means "hide, keep the session". Cookies, auth state, tabs,
//! scroll position and any in-flight human takeover all live in the WebView2
//! controller and user-data folder, so tearing the controller down to express
//! "the React panel is not on screen right now" would throw away exactly the
//!   state the user is meant to keep. `plan` therefore distinguishes *degenerate*
//!   (hidden) from *invalid* (an error the caller must see).

use serde::Serialize;

/// A rectangle as React reports it: CSS pixels, relative to the webview's
/// client-area origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CssRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl CssRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// A region React measured while its panel was collapsed.
    ///
    /// Worth naming: a `display: none` panel reports zeros, and a collapsed
    /// drawer reports a sliver. Both must mean "hide", never "make a 0x0 window".
    pub fn collapsed() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0)
    }

    fn is_finite(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
    }

    fn has_negative_extent(&self) -> bool {
        self.width < 0.0 || self.height < 0.0
    }

    /// Degenerate in CSS space, before scaling.
    ///
    /// `MIN_VISIBLE` is a half-pixel: after scaling and rounding, anything
    /// smaller rounds to a zero-sized window, and a zero-sized child window is
    /// not merely invisible — it is still a hit-test target at the top-left of
    /// the parent, stealing the first click of the editor underneath.
    pub fn is_degenerate(&self) -> bool {
        self.width.round() < MIN_VISIBLE || self.height.round() < MIN_VISIBLE
    }
}

/// Smallest CSS extent that still produces a clickable browser region.
/// One device pixel at 100% scale; the scale factor is applied on top.
const MIN_VISIBLE: f64 = 1.0;

/// A rectangle in device pixels, relative to the parent window's client area.
/// This is the coordinate space `SetWindowPos` and `ICoreWebView2Controller`
/// bounds both speak, so this is the only rectangle the host ever stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl PhysicalRect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn area(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

/// The parent window's client area, in device pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
}

impl Viewport {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

/// What is wrong with a reported region badly enough that it cannot be planned.
///
/// A degenerate region is **not** an error (see [`CssRect::collapsed`]); only a
/// region whose numbers cannot mean anything at all is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionError {
    /// A field was `NaN` or infinite. Nothing downstream can be trusted.
    NonFinite,
    /// Negative width or height. Not "scrolled off screen" — off-screen is
    /// handled by clamping; a negative extent means the producer is confused.
    NegativeExtent,
    /// A scale factor that is not finite and strictly positive.
    InvalidScale,
}

impl RegionError {
    /// Stable code for logs and for the error surfaced to React. The UI matches
    /// on the prefix, exactly as it does for every other browser refusal.
    pub fn code(&self) -> &'static str {
        match self {
            RegionError::NonFinite => "BROWSER_REGION_NOT_FINITE",
            RegionError::NegativeExtent => "BROWSER_REGION_NEGATIVE_EXTENT",
            RegionError::InvalidScale => "BROWSER_REGION_INVALID_SCALE",
        }
    }
}

impl std::fmt::Display for RegionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

/// The native-side consequence of one reported region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionPlan {
    /// Where the child window goes, already clamped into the viewport.
    pub bounds: PhysicalRect,
    /// Whether the child window should be on screen.
    ///
    /// `false` means **hide, do not destroy**: the WebView2 controller, its
    /// cookies, its tabs and any paused human takeover survive. See the module
    /// docs.
    pub visible: bool,
}

impl RegionPlan {
    pub fn hidden() -> Self {
        Self {
            bounds: PhysicalRect::default(),
            visible: false,
        }
    }
}

/// Turn one React-reported region into one native placement.
///
/// `origin` is the webview client-area origin in the parent's client area, in
/// device pixels. Pass `(0, 0)` only when the caller has established that the
/// webview fills the parent client area.
pub fn plan(
    rect: CssRect,
    scale: f64,
    viewport: Viewport,
    origin: (i32, i32),
) -> Result<RegionPlan, RegionError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(RegionError::InvalidScale);
    }
    if !rect.is_finite() {
        return Err(RegionError::NonFinite);
    }
    if rect.has_negative_extent() {
        return Err(RegionError::NegativeExtent);
    }
    // A panel that is not laid out is not an error and not a zero-sized window.
    if rect.is_degenerate() {
        return Ok(RegionPlan::hidden());
    }

    let scaled = CssRect::new(
        rect.x * scale,
        rect.y * scale,
        rect.width * scale,
        rect.height * scale,
    );
    if !scaled.is_finite() {
        return Err(RegionError::NonFinite);
    }

    // Intersect with the viewport. Clamping here rather than in the host keeps
    // the confinement guarantee a property of this function, which is the one
    // place it can be unit-tested.
    let left = scaled.x.round() + f64::from(origin.0);
    let top = scaled.y.round() + f64::from(origin.1);
    let right = left + scaled.width.round();
    let bottom = top + scaled.height.round();

    let x = clamp_origin(left, viewport.width);
    let y = clamp_origin(top, viewport.height);
    let right = right.min(f64::from(viewport.width));
    let bottom = bottom.min(f64::from(viewport.height));
    let width = right - x;
    let height = bottom - y;

    if width.round() < MIN_VISIBLE || height.round() < MIN_VISIBLE {
        // Wholly outside the window: there is nothing to show, and the honest
        // answer is hidden rather than a sliver pinned to an edge.
        return Ok(RegionPlan::hidden());
    }

    Ok(RegionPlan {
        bounds: PhysicalRect::new(
            clamp_i32(x),
            clamp_i32(y),
            width.round().max(0.0) as u32,
            height.round().max(0.0) as u32,
        ),
        visible: true,
    })
}

/// Keep a leading edge at or after the viewport origin without overflowing it
/// into a negative coordinate the host would have to special-case.
fn clamp_origin(value: f64, extent: u32) -> f64 {
    let max = f64::from(extent);
    value.max(0.0).min(max)
}

fn clamp_i32(value: f64) -> i32 {
    if value.is_finite() {
        value.round() as i32
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: Viewport = Viewport {
        width: 1600,
        height: 900,
    };

    fn plan_default(rect: CssRect) -> Result<RegionPlan, RegionError> {
        plan(rect, 1.0, VIEWPORT, (0, 0))
    }

    #[test]
    fn a_plain_region_becomes_the_same_numbers_in_device_pixels() {
        let plan = plan_default(CssRect::new(100.0, 200.0, 800.0, 600.0)).unwrap();
        assert_eq!(plan.bounds, PhysicalRect::new(100, 200, 800, 600));
        assert!(plan.visible);
    }

    #[test]
    fn a_scaled_display_does_not_get_a_two_thirds_size_browser() {
        let plan = plan(CssRect::new(10.0, 20.0, 400.0, 300.0), 1.5, VIEWPORT, (0, 0)).unwrap();
        assert_eq!(plan.bounds, PhysicalRect::new(15, 30, 600, 450));
    }

    #[test]
    fn the_webview_origin_is_added_because_tauri_decorates_the_window() {
        let plan = plan(CssRect::new(0.0, 0.0, 400.0, 300.0), 1.0, VIEWPORT, (8, 31)).unwrap();
        assert_eq!(plan.bounds, PhysicalRect::new(8, 31, 400, 300));
    }

    #[test]
    fn a_collapsed_panel_hides_the_browser_instead_of_creating_a_zero_sized_window() {
        let plan = plan_default(CssRect::collapsed()).unwrap();
        assert!(!plan.visible);
        assert_eq!(plan.bounds.area(), 0);
    }

    #[test]
    fn a_sub_pixel_panel_hides_rather_than_becoming_a_click_thief() {
        // A `display: none` panel measured mid-transition can report a sliver
        // smaller than one device pixel. Rounding it to a 0x0 child window would
        // still make it a hit-test target over the editor.
        let plan = plan_default(CssRect::new(10.0, 10.0, 0.4, 0.4)).unwrap();
        assert!(!plan.visible);
    }

    #[test]
    fn a_region_overhanging_the_right_edge_is_truncated_to_the_window() {
        let plan = plan_default(CssRect::new(1400.0, 100.0, 400.0, 300.0)).unwrap();
        assert_eq!(plan.bounds, PhysicalRect::new(1400, 100, 200, 300));
        assert!(plan.visible);
    }

    #[test]
    fn a_region_scrolled_off_the_left_is_pulled_back_to_the_origin() {
        let plan = plan_default(CssRect::new(-300.0, 100.0, 400.0, 300.0)).unwrap();
        assert_eq!(plan.bounds, PhysicalRect::new(0, 100, 100, 300));
    }

    #[test]
    fn a_region_entirely_outside_the_window_hides_instead_of_pinning_to_an_edge() {
        let plan = plan_default(CssRect::new(2000.0, 100.0, 400.0, 300.0)).unwrap();
        assert!(!plan.visible);
    }

    #[test]
    fn the_browser_can_never_be_planned_outside_the_window() {
        // The confinement property the composition gate proved, asserted here as
        // arithmetic so it cannot regress without a failing unit test.
        let cases = [
            CssRect::new(-900.0, -900.0, 4000.0, 4000.0),
            CssRect::new(1599.0, 899.0, 4000.0, 4000.0),
            CssRect::new(0.0, 0.0, 1.0, 900.0),
            CssRect::new(-1.0, -1.0, 2.0, 2.0),
        ];
        for rect in cases {
            let planned = plan(rect, 1.0, VIEWPORT, (0, 0)).unwrap();
            if !planned.visible {
                continue;
            }
            assert!(planned.bounds.x >= 0, "{rect:?} produced x<0");
            assert!(planned.bounds.y >= 0, "{rect:?} produced y<0");
            assert!(
                u32::try_from(planned.bounds.x).unwrap() + planned.bounds.width <= VIEWPORT.width,
                "{rect:?} overflowed the viewport width"
            );
            assert!(
                u32::try_from(planned.bounds.y).unwrap() + planned.bounds.height <= VIEWPORT.height,
                "{rect:?} overflowed the viewport height"
            );
        }
    }

    #[test]
    fn a_negative_extent_is_refused_rather_than_clamped() {
        assert_eq!(
            plan_default(CssRect::new(0.0, 0.0, -10.0, 300.0)),
            Err(RegionError::NegativeExtent)
        );
        assert_eq!(
            plan_default(CssRect::new(0.0, 0.0, 300.0, -10.0)),
            Err(RegionError::NegativeExtent)
        );
    }

    #[test]
    fn a_nan_coordinate_is_refused_instead_of_becoming_a_zero() {
        assert_eq!(
            plan_default(CssRect::new(f64::NAN, 0.0, 300.0, 300.0)),
            Err(RegionError::NonFinite)
        );
        assert_eq!(
            plan_default(CssRect::new(0.0, 0.0, f64::INFINITY, 300.0)),
            Err(RegionError::NonFinite)
        );
    }

    #[test]
    fn a_scale_of_zero_or_less_is_refused() {
        let rect = CssRect::new(0.0, 0.0, 300.0, 300.0);
        assert_eq!(plan(rect, 0.0, VIEWPORT, (0, 0)), Err(RegionError::InvalidScale));
        assert_eq!(plan(rect, -1.0, VIEWPORT, (0, 0)), Err(RegionError::InvalidScale));
        assert_eq!(
            plan(rect, f64::NAN, VIEWPORT, (0, 0)),
            Err(RegionError::InvalidScale)
        );
    }

    #[test]
    fn every_refusal_carries_a_distinct_stable_code() {
        let codes = [
            RegionError::NonFinite.code(),
            RegionError::NegativeExtent.code(),
            RegionError::InvalidScale.code(),
        ];
        let unique: std::collections::BTreeSet<_> = codes.iter().collect();
        assert_eq!(unique.len(), codes.len());
        for code in codes {
            assert!(code.starts_with("BROWSER_REGION_"), "{code}");
        }
    }

    #[test]
    fn a_shrinking_region_tracks_the_new_size_exactly() {
        let mut rect = CssRect::new(100.0, 100.0, 800.0, 600.0);
        let mut last = plan_default(rect).unwrap().bounds;
        for width in [700.0, 500.0, 320.0, 140.0] {
            rect.width = width;
            let bounds = plan_default(rect).unwrap().bounds;
            assert_eq!(bounds.width as f64, width);
            assert!(bounds.width <= last.width);
            last = bounds;
        }
    }
}