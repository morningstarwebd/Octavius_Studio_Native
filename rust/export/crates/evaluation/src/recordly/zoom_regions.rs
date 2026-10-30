//! Zoom region resolution: strength envelope, dominance and connected zooms.
//!
//! Mirror of `recordly/zoom-regions.ts`. Constants and sampling semantics are
//! the documented behaviour contract; the camera consumes the dominant region
//! and never reads UI state.
//!
//! Note (same as the TS contract): the zoom in/out envelope always resolves
//! with the `recordly` ease-out curve regardless of the stored easing
//! preference. The preference is persisted and editable, but the sampled
//! envelope is fixed.

use super::easing::{clamp, clamp01, ease_out_zoom};
use super::settings::CameraSettings;
use super::types::{ZoomDepth, ZoomFocus, ZoomRegion};

pub const CHAINED_ZOOM_PAN_GAP_MS: f64 = 1350.0;
pub const CONNECTED_ZOOM_PAN_DURATION_MS: f64 = 1000.0;
pub const ZOOM_IN_OVERLAP_MS: f64 = 1000.0;
pub const ZOOM_ANIMATION_DELAY_MS: f64 = 500.0;
pub const TRANSITION_WINDOW_MS: f64 = 1015.05;
pub const ZOOM_IN_TRANSITION_WINDOW_MS: f64 = TRANSITION_WINDOW_MS * 1.5;
pub const ZOOM_OUT_EARLY_START_MS: f64 = 500.0;

/// `getZoomScale` — depth 1..6 maps to the documented scale table.
pub fn get_zoom_scale(depth: ZoomDepth) -> f64 {
    depth.scale()
}

/// `computeRegionStrength` — the in/hold/out envelope for one region.
///
/// `zoom_in_duration_ms` / `zoom_out_duration_ms` are the camera settings;
/// `None` uses the constant windows, matching the optional TS argument.
pub fn compute_region_strength(
    region: &ZoomRegion,
    time_ms: f64,
    zoom_in_duration_ms: Option<f64>,
    zoom_out_duration_ms: Option<f64>,
) -> f64 {
    let zoom_in_duration_ms = zoom_in_duration_ms
        .unwrap_or(ZOOM_IN_TRANSITION_WINDOW_MS)
        .max(1.0);
    let zoom_out_duration_ms = zoom_out_duration_ms
        .unwrap_or(TRANSITION_WINDOW_MS)
        .max(1.0);
    let adjusted_time_ms = time_ms - ZOOM_ANIMATION_DELAY_MS;
    let lead_in_start = region.start_ms + ZOOM_IN_OVERLAP_MS - ZOOM_IN_TRANSITION_WINDOW_MS;
    let mut zoom_out_start = region.end_ms - ZOOM_OUT_EARLY_START_MS;
    let mut zoom_in_end = lead_in_start + zoom_in_duration_ms;

    if zoom_in_end > zoom_out_start {
        let midpoint = (zoom_in_end + zoom_out_start) / 2.0;
        zoom_in_end = midpoint;
        zoom_out_start = midpoint;
    }

    let lead_out_end = zoom_out_start + zoom_out_duration_ms;
    if adjusted_time_ms < lead_in_start || adjusted_time_ms > lead_out_end {
        return 0.0;
    }
    if adjusted_time_ms < zoom_in_end {
        return ease_out_zoom((adjusted_time_ms - lead_in_start) / zoom_in_duration_ms);
    }
    if adjusted_time_ms <= zoom_out_start {
        return 1.0;
    }
    1.0 - ease_out_zoom(clamp01(
        (adjusted_time_ms - zoom_out_start) / zoom_out_duration_ms,
    ))
}

/// `getFocusBoundsForScale` — the visible-window centre limits at a zoom scale.
pub fn get_focus_bounds_for_scale(zoom_scale: f64) -> (f64, f64, f64, f64) {
    let margin = 1.0 / (2.0 * zoom_scale.max(1.0));
    (margin, 1.0 - margin, margin, 1.0 - margin)
}

/// `clampFocusToScale` — keep the focus inside the visible window.
pub fn clamp_focus_to_scale(focus: ZoomFocus, zoom_scale: f64) -> ZoomFocus {
    let (min_x, max_x, min_y, max_y) = get_focus_bounds_for_scale(zoom_scale);
    ZoomFocus {
        cx: clamp(focus.cx, min_x, max_x),
        cy: clamp(focus.cy, min_y, max_y),
    }
}

struct ConnectedPair {
    current_region: ZoomRegion,
    next_region: ZoomRegion,
    transition_start: f64,
    transition_end: f64,
}

/// `getConnectedRegionPairs` — adjacent regions close enough to pan between.
fn get_connected_region_pairs(regions: &[ZoomRegion]) -> Vec<ConnectedPair> {
    let mut sorted: Vec<ZoomRegion> = regions.to_vec();
    // JS `sort` on numbers is ascending by start; ties keep insertion order in
    // both engines (stable sorts), and `to_vec` preserves it.
    sorted.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
    let mut pairs = Vec::new();
    for window in sorted.windows(2) {
        let current_region = &window[0];
        let next_region = &window[1];
        if next_region.start_ms - current_region.end_ms > CHAINED_ZOOM_PAN_GAP_MS {
            continue;
        }
        pairs.push(ConnectedPair {
            current_region: current_region.clone(),
            next_region: next_region.clone(),
            transition_start: current_region.end_ms + ZOOM_ANIMATION_DELAY_MS,
            transition_end: current_region.end_ms
                + ZOOM_ANIMATION_DELAY_MS
                + CONNECTED_ZOOM_PAN_DURATION_MS,
        });
    }
    pairs
}

/// `DominantRegion` — the winning region plus its eased strength.
#[derive(Clone, Debug)]
pub struct DominantRegion {
    pub region: Option<ZoomRegion>,
    pub strength: f64,
}

impl DominantRegion {
    fn empty() -> Self {
        Self {
            region: None,
            strength: 0.0,
        }
    }
    fn resolved(region: &ZoomRegion, strength: f64) -> Self {
        let scale = get_zoom_scale(region.depth);
        Self {
            region: Some(ZoomRegion {
                focus: clamp_focus_to_scale(region.focus, scale),
                ..region.clone()
            }),
            strength,
        }
    }
}

/// `getActiveRegion` — per-region strength (with connected-pair overrides),
/// then the dominance rule: strongest wins, later start breaks a tie.
fn get_active_region(
    regions: &[ZoomRegion],
    time_ms: f64,
    pairs: &[ConnectedPair],
    zoom_in_duration_ms: f64,
    zoom_out_duration_ms: f64,
) -> DominantRegion {
    let in_ms = Some(zoom_in_duration_ms);
    let out_ms = Some(zoom_out_duration_ms);
    let mut active: Vec<(f64, ZoomRegion)> = regions
        .iter()
        .map(|region| {
            let outgoing = pairs.iter().find(|p| p.current_region.id == region.id);
            if let Some(outgoing) = outgoing {
                if time_ms >= outgoing.transition_start {
                    return (0.0, region.clone());
                }
                let zoom_out_start = outgoing.current_region.end_ms - ZOOM_OUT_EARLY_START_MS
                    + ZOOM_ANIMATION_DELAY_MS;
                if time_ms >= zoom_out_start {
                    return (1.0, region.clone());
                }
            }

            let incoming = pairs.iter().find(|p| p.next_region.id == region.id);
            if let Some(incoming) = incoming {
                if time_ms < incoming.transition_start {
                    return (0.0, region.clone());
                }
                let next_zoom_out_start =
                    incoming.next_region.end_ms - ZOOM_OUT_EARLY_START_MS + ZOOM_ANIMATION_DELAY_MS;
                if time_ms < next_zoom_out_start {
                    return (1.0, region.clone());
                }
            }

            (
                compute_region_strength(region, time_ms, in_ms, out_ms),
                region.clone(),
            )
        })
        .filter(|(strength, _)| *strength > 0.0)
        .collect();

    active.sort_by(|left, right| {
        right
            .0
            .total_cmp(&left.0)
            .then(right.1.start_ms.total_cmp(&left.1.start_ms))
    });

    match active.first() {
        None => DominantRegion::empty(),
        Some((strength, region)) => DominantRegion::resolved(region, *strength),
    }
}

/// `getConnectedRegionHold` — park on the next region while the gap plays.
fn get_connected_region_hold(time_ms: f64, pairs: &[ConnectedPair]) -> Option<DominantRegion> {
    for pair in pairs {
        if time_ms >= pair.transition_end && time_ms < pair.next_region.start_ms {
            return Some(DominantRegion::resolved(&pair.next_region, 1.0));
        }
    }
    None
}

/// `findDominantRegion` — the region the camera should be showing right now.
pub fn find_dominant_region(
    regions: &[ZoomRegion],
    time_ms: f64,
    camera: &CameraSettings,
) -> DominantRegion {
    let pairs = if camera.connect_zooms {
        get_connected_region_pairs(regions)
    } else {
        Vec::new()
    };
    if camera.connect_zooms {
        if let Some(hold) = get_connected_region_hold(time_ms, &pairs) {
            return hold;
        }
    }
    get_active_region(
        regions,
        time_ms,
        &pairs,
        camera.zoom_in_duration_ms,
        camera.zoom_out_duration_ms,
    )
}
