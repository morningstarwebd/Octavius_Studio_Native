//! Numeric geometry contract for `components/color-picker/*` (N2).
//!
//! Every constant cites its TS source (colorpicker.css, gradient-panel/*,
//! color-panel/*). Tests assert both `slint literal present` (color-picker.slint
//! uses the same px values) and `TS source file literal present` (the numbers
//! match the actual React reference; plan §0 anti-hallucination).

/// `color-panel/board.tsx`: fixed CSS height and 14px pointer.
pub const BOARD_H: f64 = 154.0;
pub const POINTER_D: f64 = 14.0;
pub const POINTER_BORDER: f64 = 2.0;
/// `color-panel/index.tsx`: h-2.5 track and gap-4 container.
pub const TRACK_H: f64 = 10.0;
pub const PANEL_GAP: f64 = 4.0;
pub const INPUT_GAP: f64 = 16.0;
pub const TRACK_RADIUS: f64 = 4.0;
/// `alpha.tsx`: checker tile `background-size: 6px`.
pub const CHECKER: f64 = 6.0;
/// `popover.tsx`: w-72 rounded-md border bg-popover p-4.
pub const POPOVER_W: f64 = 288.0;
pub const POPOVER_P: f64 = 16.0;
pub const POPOVER_RADIUS: f64 = 6.0;
/// `tabs.tsx`: h-10 p-1 list, rounded-sm triggers px-3 py-1.5.
pub const TAB_H: f64 = 40.0;
pub const TAB_P: f64 = 4.0;
pub const TAB_RADIUS: f64 = 6.0;
pub const TAB_TRIGGER_RADIUS: f64 = 4.0;
pub const TAB_TRIGGER_PX: f64 = 12.0;
pub const TAB_TRIGGER_PY: f64 = 6.0;
/// `color-control.tsx` uses shadcn `Input` h-9.
pub const INPUT_H: f64 = 36.0;

/// `colorpicker.css .gradient-result`: height 74px, width 100%, rounded 6px,
/// flex-grow 1, font-size 16px.
pub const GRAD_RESULT_H: f64 = 74.0;
pub const GRAD_RESULT_RADIUS: f64 = 6.0;
pub const GRAD_RESULT_FONT: f64 = 16.0;
/// `colorpicker.css .gradient-mode`: 32×32, top 20 left 16, border 2,
/// radius 0.15em ≈ 2.4px (at font-size 16px), opacity 0.25 (hover 1).
pub const GRAD_MODE_SIZE: f64 = 32.0;
pub const GRAD_MODE_TOP: f64 = 20.0;
pub const GRAD_MODE_LEFT: f64 = 16.0;
pub const GRAD_MODE_BORDER: f64 = 2.0;
pub const GRAD_MODE_RADIUS: f64 = 2.4; // 0.15em
pub const GRAD_MODE_OPACITY: f64 = 0.25;
pub const GRAD_MODE_OPACITY_HOVER: f64 = 1.0;
pub const GRAD_MODE_LINE_H: f64 = 2.0; // linear ::before 2px h
pub const GRAD_MODE_LINE_W_PCT: f64 = 0.70; // 70% width
pub const GRAD_MODE_LINE_ROT: f64 = 45.0; // rotate 45deg
pub const GRAD_MODE_CIRCLE_PCT: f64 = 0.50; // radial ::before 50%×50%
/// `colorpicker.css .gradient-angle`: 0.35em dot centered; child line 2px h
/// 2em w (transform-origin left, rotate(modifier - 90deg)).
pub const GRAD_ANGLE_DOT: f64 = 5.6; // 0.35em @ 16px
pub const GRAD_ANGLE_LINE_H: f64 = 2.0;
pub const GRAD_ANGLE_LINE_W: f64 = 32.0; // 2em @ 16px
pub const GRAD_ANGLE_OPACITY: f64 = 0.25;
pub const GRAD_ANGLE_OPACITY_HOVER: f64 = 1.0;
/// `colorpicker.css .gradient-pos`: 5em × 5em, 3×3 grid; cell 15×15 border-2
/// transparent; dot 5×5 white opacity 0.25 (active 1).
pub const GRAD_POS_SIZE: f64 = 80.0; // 5em @ 16px
pub const GRAD_POS_CELL: f64 = 15.0;
pub const GRAD_POS_CELL_BORDER: f64 = 2.0;
pub const GRAD_POS_DOT: f64 = 5.0;
pub const GRAD_POS_DOT_OPACITY: f64 = 0.25;
pub const GRAD_POS_DOT_OPACITY_ACTIVE: f64 = 1.0;
/// `gradient-panel/index.tsx` outer container: flex-col gap-16.
pub const GRAD_PANEL_GAP: f64 = 16.0;
/// `gradient-panel/Markers.tsx` GradientStopPreview: h-10 w-full rounded-6,
/// ::before checkerboard 8px tile.
pub const GRAD_STOP_PREVIEW_H: f64 = 10.0;
pub const GRAD_STOP_PREVIEW_RADIUS: f64 = 6.0;
pub const GRAD_STOP_CHECKER: f64 = 8.0;
/// GradientMarker: 14×14, border 2 (3 active) #fff, margin -11 top / -7 left,
/// checker 4px inside; container position:relative; z-index 1.
pub const GRAD_MARKER_SIZE: f64 = 14.0;
pub const GRAD_MARKER_BORDER: f64 = 2.0;
pub const GRAD_MARKER_BORDER_ACTIVE: f64 = 3.0;
pub const GRAD_MARKER_MARGIN_TOP: f64 = -11.0;
pub const GRAD_MARKER_MARGIN_LEFT: f64 = -7.0;
pub const GRAD_MARKER_CHECKER: f64 = 4.0;
