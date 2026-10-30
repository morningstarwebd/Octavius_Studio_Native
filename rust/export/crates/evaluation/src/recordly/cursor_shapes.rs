//! Procedural cursor artwork (clean room).
//!
//! Mirror of `recordly/cursor-shapes.ts`. No upstream cursor asset is shipped:
//! these are original polygons authored in a 0..100 box, so the browser preview
//! and the native renderer draw identical cursors. Hotspots are normalised to
//! the same box and follow the platform pointer conventions.

use super::frame::Hotspot;
use super::types::CursorType;

/// One vertex of a shape box (0..100 units).
pub type ShapePoint = [f64; 2];

/// One closed polygon in the 0..100 cursor box.
pub type CursorPolygon = Vec<ShapePoint>;

/// One disc in the 0..100 cursor box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorCircle {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
}

/// Everything a renderer needs to paint one cursor at one size.
#[derive(Clone, Debug, PartialEq)]
pub struct CursorShape {
    pub polygons: Vec<CursorPolygon>,
    pub circles: Vec<CursorCircle>,
    /// Hotspot normalised to the 0..1 cursor box.
    pub hotspot: Hotspot,
    pub fill: String,
    pub stroke: String,
    pub stroke_width: f64,
    /// `dot` style: a plain disc, no platform geometry.
    pub dot_only: bool,
}

const ARROW: &[ShapePoint] = &[
    [12.0, 4.0],
    [12.0, 86.0],
    [34.0, 64.0],
    [48.0, 94.0],
    [62.0, 87.0],
    [49.0, 58.0],
    [76.0, 58.0],
];

const TEXT: &[ShapePoint] = &[
    [34.0, 10.0],
    [66.0, 10.0],
    [66.0, 20.0],
    [56.0, 20.0],
    [56.0, 80.0],
    [66.0, 80.0],
    [66.0, 90.0],
    [34.0, 90.0],
    [34.0, 80.0],
    [44.0, 80.0],
    [44.0, 20.0],
    [34.0, 20.0],
];

const POINTER: &[ShapePoint] = &[
    [36.0, 6.0],
    [50.0, 6.0],
    [50.0, 46.0],
    [60.0, 42.0],
    [76.0, 56.0],
    [72.0, 68.0],
    [54.0, 58.0],
    [54.0, 92.0],
    [38.0, 92.0],
];

const CROSSHAIR: &[ShapePoint] = &[
    [46.0, 6.0],
    [54.0, 6.0],
    [54.0, 42.0],
    [90.0, 42.0],
    [90.0, 50.0],
    [54.0, 50.0],
    [54.0, 94.0],
    [46.0, 94.0],
    [46.0, 50.0],
    [10.0, 50.0],
    [10.0, 42.0],
    [46.0, 42.0],
];

const OPEN_HAND: &[&[ShapePoint]] = &[
    &[[30.0, 52.0], [70.0, 52.0], [74.0, 88.0], [26.0, 88.0]],
    &[[30.0, 24.0], [38.0, 24.0], [38.0, 56.0], [30.0, 56.0]],
    &[[42.0, 14.0], [50.0, 14.0], [50.0, 56.0], [42.0, 56.0]],
    &[[54.0, 18.0], [62.0, 18.0], [62.0, 56.0], [54.0, 56.0]],
    &[[66.0, 28.0], [73.0, 28.0], [73.0, 56.0], [66.0, 56.0]],
    &[[20.0, 60.0], [30.0, 56.0], [32.0, 72.0], [22.0, 76.0]],
];

const CLOSED_HAND: &[&[ShapePoint]] = &[
    &[[28.0, 44.0], [74.0, 44.0], [76.0, 86.0], [26.0, 86.0]],
    &[[30.0, 34.0], [42.0, 30.0], [44.0, 46.0], [30.0, 48.0]],
    &[[46.0, 30.0], [58.0, 30.0], [58.0, 46.0], [46.0, 46.0]],
    &[[60.0, 34.0], [72.0, 38.0], [70.0, 48.0], [60.0, 46.0]],
];

const RESIZE_EW: &[ShapePoint] = &[
    [8.0, 50.0],
    [30.0, 32.0],
    [30.0, 44.0],
    [70.0, 44.0],
    [70.0, 32.0],
    [92.0, 50.0],
    [70.0, 68.0],
    [70.0, 56.0],
    [30.0, 56.0],
    [30.0, 68.0],
];

const RESIZE_NS: &[ShapePoint] = &[
    [50.0, 8.0],
    [68.0, 30.0],
    [56.0, 30.0],
    [56.0, 70.0],
    [68.0, 70.0],
    [50.0, 92.0],
    [32.0, 70.0],
    [44.0, 70.0],
    [44.0, 30.0],
    [32.0, 30.0],
];

const NOT_ALLOWED: &[&[ShapePoint]] = &[&[[24.0, 68.0], [68.0, 24.0], [76.0, 32.0], [32.0, 76.0]]];

fn geometry(cursor_type: CursorType) -> Vec<CursorPolygon> {
    let single = |points: &'static [ShapePoint]| vec![points.to_vec()];
    match cursor_type {
        CursorType::Arrow => single(ARROW),
        CursorType::Text => single(TEXT),
        CursorType::Pointer => single(POINTER),
        CursorType::Crosshair => single(CROSSHAIR),
        CursorType::OpenHand => OPEN_HAND.iter().map(|p| p.to_vec()).collect(),
        CursorType::ClosedHand => CLOSED_HAND.iter().map(|p| p.to_vec()).collect(),
        CursorType::ResizeEw => single(RESIZE_EW),
        CursorType::ResizeNs => single(RESIZE_NS),
        CursorType::NotAllowed => NOT_ALLOWED.iter().map(|p| p.to_vec()).collect(),
    }
}

const TAHOE_HOTSPOTS: [ShapePoint; 9] = [
    [14.0, 6.0],
    [50.0, 44.0],
    [37.5, 25.0],
    [50.0, 50.0],
    [46.875, 50.0],
    [46.875, 50.0],
    [50.0, 50.0],
    [50.0, 49.0],
    [23.0, 0.0],
];

const MACOS_HOTSPOTS: [ShapePoint; 9] = [
    [34.0, 24.0],
    [50.0, 50.0],
    [39.0, 26.0],
    [50.0, 50.0],
    [50.0, 50.0],
    [50.0, 50.0],
    [50.0, 50.0],
    [50.0, 50.0],
    [23.0, 0.0],
];

const WINDOWS_HOTSPOTS: [ShapePoint; 9] = [
    [0.0, 0.0],
    [50.0, 50.0],
    [18.75, 0.0],
    [50.0, 50.0],
    [50.0, 50.0],
    [50.0, 50.0],
    [34.375, 12.5],
    [12.5, 34.375],
    [25.0, 25.0],
];

const CENTER_HOTSPOTS: [ShapePoint; 9] = [
    [12.0, 4.0],
    [50.0, 50.0],
    [36.0, 6.0],
    [50.0, 50.0],
    [50.0, 50.0],
    [50.0, 50.0],
    [50.0, 50.0],
    [50.0, 50.0],
    [50.0, 50.0],
];

/// Index a hotspot table by cursor type (declaration order of `CursorType`).
fn hotspot(table: &[ShapePoint; 9], cursor_type: CursorType) -> ShapePoint {
    table[CursorType::index(cursor_type)]
}

#[derive(Clone, Debug)]
struct StylePaint {
    hotspots: &'static [ShapePoint; 9],
    fill: &'static str,
    stroke: &'static str,
    stroke_width: f64,
    dot_only: bool,
}

fn style_paint(style: &str) -> StylePaint {
    let tahoe = || StylePaint {
        hotspots: &TAHOE_HOTSPOTS,
        fill: "#111111",
        stroke: "#FFFFFF",
        stroke_width: 6.0,
        dot_only: false,
    };
    match style {
        "tahoe-inverted" => StylePaint {
            hotspots: &TAHOE_HOTSPOTS,
            fill: "#FFFFFF",
            stroke: "#111111",
            stroke_width: 6.0,
            dot_only: false,
        },
        "macos" => StylePaint {
            hotspots: &MACOS_HOTSPOTS,
            fill: "#000000",
            stroke: "#FFFFFF",
            stroke_width: 5.0,
            dot_only: false,
        },
        "windows11" => StylePaint {
            hotspots: &WINDOWS_HOTSPOTS,
            fill: "#FFFFFF",
            stroke: "#111111",
            stroke_width: 5.0,
            dot_only: false,
        },
        "figma" => StylePaint {
            hotspots: &CENTER_HOTSPOTS,
            fill: "#0D99FF",
            stroke: "#FFFFFF",
            stroke_width: 5.0,
            dot_only: false,
        },
        "dot" => StylePaint {
            hotspots: &CENTER_HOTSPOTS,
            fill: "#FFFFFF",
            stroke: "#111111",
            stroke_width: 4.0,
            dot_only: true,
        },
        _ => tahoe(),
    }
}

/// `getCursorShape` — geometry + paint for one style/type pair.
pub fn get_cursor_shape(style: &str, cursor_type: CursorType) -> CursorShape {
    let paint = style_paint(style);
    let [hx, hy] = hotspot(paint.hotspots, cursor_type);
    let hotspot = Hotspot {
        x: hx / 100.0,
        y: hy / 100.0,
    };

    if paint.dot_only {
        return CursorShape {
            polygons: Vec::new(),
            circles: vec![CursorCircle {
                cx: 50.0,
                cy: 50.0,
                r: 42.0,
            }],
            hotspot,
            fill: paint.fill.to_string(),
            stroke: paint.stroke.to_string(),
            stroke_width: paint.stroke_width,
            dot_only: true,
        };
    }

    let circles = if cursor_type == CursorType::NotAllowed {
        vec![CursorCircle {
            cx: 50.0,
            cy: 50.0,
            r: 38.0,
        }]
    } else {
        Vec::new()
    };

    CursorShape {
        polygons: geometry(cursor_type),
        circles,
        hotspot,
        fill: paint.fill.to_string(),
        stroke: paint.stroke.to_string(),
        stroke_width: paint.stroke_width,
        dot_only: false,
    }
}

/// Approximate a disc as a closed polygon in the same 0..100 box.
/// Used by renderers whose overlay primitive is a polygon mask.
pub fn circle_polygon(circle: CursorCircle, segments: usize) -> CursorPolygon {
    let segments = segments.clamp(12, 128);
    (0..segments)
        .map(|index| {
            let angle = (index as f64 / segments as f64) * std::f64::consts::TAU;
            [
                circle.cx + circle.r * angle.cos(),
                circle.cy + circle.r * angle.sin(),
            ]
        })
        .collect()
}
