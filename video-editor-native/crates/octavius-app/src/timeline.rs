//! Timeline metrics — the `ms_to_screen_x` authority (plan §4).
//!
//! TS sources:
//! - `timeline/timeline.tsx` (2600 lines; px-per-ms math, zoom slider/log + fit)
//! - `hooks/use-zoom.tsx`
//! - `timeline/scroll-sync.ts` (ruler/lanes/headers/playhead share scrollLeft)
//!
//! Zoom semantics: `px_per_ms = base * zoom` where base maps 1s → 100px at
//! zoom 1 (matches TS default ruler density; exact constant verified in N4
//! against `timeline.tsx` ruler canvas redraw).

/// Pixels per millisecond at zoom 1. Calibrated in N4 against TS ruler.
pub const BASE_PX_PER_MS: f64 = 0.1;

/// Timeline view metrics (single authority; Slint + ruler share this).
#[derive(Debug, Clone, Copy)]
pub struct TimelineMetrics {
    pub zoom: f64,
    pub scroll_x: f64,
}

impl TimelineMetrics {
    pub fn new(zoom: f64, scroll_x: f64) -> Self {
        Self {
            zoom: zoom.clamp(0.1, 32.0),
            scroll_x: scroll_x.max(0.0),
        }
    }
    pub fn px_per_ms(&self) -> f64 {
        BASE_PX_PER_MS * self.zoom
    }
    /// TS ruler math: `x = time_ms * px_per_ms - scrollLeft`.
    pub fn ms_to_screen_x(&self, time_ms: f64) -> f64 {
        time_ms * self.px_per_ms() - self.scroll_x
    }
    /// Inverse for pointer→time (TS `use-pointer-drag` + scroll-sync).
    pub fn screen_x_to_ms(&self, x: f64) -> f64 {
        (x + self.scroll_x) / self.px_per_ms()
    }
}

/// Timecode `MM:SS:mmm` (TS timeline ruler label; `|F:N` frame suffix in N4).
pub fn format_timecode(ms: f64, fps: f64) -> String {
    let ms = ms.max(0.0);
    let minutes = (ms / 60_000.0).floor() as u64;
    let seconds = ((ms % 60_000.0) / 1000.0).floor() as u64;
    let millis = (ms % 1000.0).floor() as u64;
    let frame = ((ms % 1000.0) / 1000.0 * fps).floor() as u64;
    format!("{minutes:02}:{seconds:02}:{millis:03}|F:{frame}")
}

#[cfg(test)]
mod tests {
    use super::*;
    /// N4 acceptance seed: coordinate sharing ruler↔lanes↔playhead.
    #[test]
    fn ms_to_screen_x_round_trip() {
        let m = TimelineMetrics::new(1.0, 0.0);
        assert!((m.ms_to_screen_x(1000.0) - 100.0).abs() < 1e-9);
        assert!((m.screen_x_to_ms(100.0) - 1000.0).abs() < 1e-9);
    }
    #[test]
    fn timecode_format_matches_ts_ruler() {
        assert_eq!(format_timecode(61_500.0, 30.0), "01:01:500|F:15");
    }
}
