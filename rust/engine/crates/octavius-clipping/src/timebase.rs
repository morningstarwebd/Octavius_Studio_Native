//! Typed time domains for clipping.
//!
//! A timeline millisecond value, a source-media millisecond value and a
//! rendered-clip millisecond value are NOT interchangeable. ASR runs on the
//! whole source media; candidates are expressed in source-media time; the
//! timeline shows a possibly trimmed window of that source. This module makes
//! those boundaries explicit and fail-closed.

use crate::types::{ClippingError, Result};
use octavius_core::model::TimeRange;

/// Milliseconds on the editor timeline (display time).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineTimeMs(i64);

/// Milliseconds inside the original source media (what ASR and ffmpeg use).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceMediaTimeMs(i64);

/// Milliseconds inside a rendered candidate MP4 (after dropped gaps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderedClipTimeMs(i64);

fn finite_nonnegative(ms: f64, label: &str) -> Result<i64> {
    if !ms.is_finite() || ms < 0.0 {
        return Err(ClippingError::InvalidInput(format!(
            "{label} must be finite and non-negative, got {ms}"
        )));
    }
    Ok(ms.round() as i64)
}

impl TimelineTimeMs {
    pub fn new(ms: f64) -> Result<Self> {
        Ok(Self(finite_nonnegative(ms, "timeline time")?))
    }
    #[must_use]
    pub fn as_ms(self) -> i64 {
        self.0
    }
}

impl SourceMediaTimeMs {
    pub fn new(ms: f64) -> Result<Self> {
        Ok(Self(finite_nonnegative(ms, "source media time")?))
    }
    #[must_use]
    pub fn as_ms(self) -> i64 {
        self.0
    }
    #[must_use]
    pub fn as_seconds(self) -> f64 {
        self.0 as f64 / 1000.0
    }
}

impl RenderedClipTimeMs {
    pub fn new(ms: f64) -> Result<Self> {
        Ok(Self(finite_nonnegative(ms, "rendered clip time")?))
    }
    #[must_use]
    pub fn as_ms(self) -> i64 {
        self.0
    }
}

/// The authoritative mapping between the three time domains for one job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceMapping {
    media_duration: SourceMediaTimeMs,
    visible_from: SourceMediaTimeMs,
    visible_to: SourceMediaTimeMs,
    display_from: TimelineTimeMs,
    display_to: TimelineTimeMs,
}

const MS_TOLERANCE: i64 = 1;

/// True when a source range lies inside an explicit source window.
#[must_use]
pub fn range_inside_window(window_from_ms: i64, window_to_ms: i64, start_ms: i64, end_ms: i64) -> bool {
    end_ms > start_ms
        && start_ms >= window_from_ms - MS_TOLERANCE
        && end_ms <= window_to_ms + MS_TOLERANCE
}

impl SourceMapping {
    /// Build from a real media probe and the timeline clip's display/trim.
    /// Invalid or out-of-range values are rejected, never clamped silently.
    pub fn new(
        media_duration_ms: f64,
        display: TimeRange,
        trim: TimeRange,
    ) -> Result<Self> {
        let media_duration = SourceMediaTimeMs::new(media_duration_ms)?;
        if media_duration.as_ms() <= 0 {
            return Err(ClippingError::InvalidInput(
                "source media has zero duration".to_string(),
            ));
        }
        let visible_from = SourceMediaTimeMs::new(trim.from)?;
        let visible_to = SourceMediaTimeMs::new(trim.to)?;
        if visible_to.as_ms() <= visible_from.as_ms() {
            return Err(ClippingError::InvalidInput(format!(
                "invalid source trim range: {}..{} ms",
                visible_from.as_ms(),
                visible_to.as_ms()
            )));
        }
        if visible_to.as_ms() > media_duration.as_ms() + MS_TOLERANCE {
            return Err(ClippingError::InvalidInput(format!(
                "source trim end {} ms exceeds media duration {} ms",
                visible_to.as_ms(),
                media_duration.as_ms()
            )));
        }
        let display_from = TimelineTimeMs::new(display.from)?;
        let display_to = TimelineTimeMs::new(display.to)?;
        if display_to.as_ms() <= display_from.as_ms() {
            return Err(ClippingError::InvalidInput(
                "clip display range is empty".to_string(),
            ));
        }
        Ok(Self {
            media_duration,
            visible_from,
            visible_to,
            display_from,
            display_to,
        })
    }

    /// Full media duration in seconds — the timebase ASR actually sees.
    #[must_use]
    pub fn audio_duration_seconds(self) -> f64 {
        self.media_duration.as_seconds()
    }

    #[must_use]
    pub fn visible_from_ms(self) -> i64 {
        self.visible_from.as_ms()
    }

    #[must_use]
    pub fn visible_to_ms(self) -> i64 {
        self.visible_to.as_ms()
    }

    /// Duration of the VISIBLE SOURCE WINDOW, not of the full media and not
    /// of the timeline clip. Explicit so callers cannot conflate the domains.
    #[must_use]
    pub fn visible_duration_ms(self) -> i64 {
        self.visible_to.as_ms() - self.visible_from.as_ms()
    }

    #[must_use]
    pub fn display_from_ms(self) -> i64 {
        self.display_from.as_ms()
    }

    #[must_use]
    pub fn display_to_ms(self) -> i64 {
        self.display_to.as_ms()
    }

    /// A candidate is legal only when its whole source span lies inside the
    /// visible source window of the timeline clip.
    #[must_use]
    pub fn candidate_is_visible(self, source_start_s: f64, source_end_s: f64) -> bool {
        if !source_start_s.is_finite() || !source_end_s.is_finite() || source_end_s <= source_start_s {
            return false;
        }
        let start = (source_start_s * 1000.0).round() as i64;
        let end = (source_end_s * 1000.0).round() as i64;
        start >= self.visible_from.as_ms() - MS_TOLERANCE
            && end <= self.visible_to.as_ms() + MS_TOLERANCE
    }

    /// Source time of a rendered range must also stay inside the window.
    pub fn validate_render_range(self, source_in_ms: i64, source_out_ms: i64) -> Result<()> {
        if !range_inside_window(
            self.visible_from.as_ms(),
            self.visible_to.as_ms(),
            source_in_ms,
            source_out_ms,
        ) {
            return Err(ClippingError::InvalidInput(format!(
                "rendered range {source_in_ms}..{source_out_ms} ms is outside visible source {}..{} ms",
                self.visible_from.as_ms(),
                self.visible_to.as_ms()
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapping() -> SourceMapping {
        SourceMapping::new(
            60_000.0,
            TimeRange { from: 100.0, to: 200.0 },
            TimeRange { from: 10_000.0, to: 40_000.0 },
        )
        .unwrap()
    }

    #[test]
    fn audio_timebase_is_full_media_not_display_length() {
        let m = mapping();
        assert_eq!(m.audio_duration_seconds(), 60.0);
        assert_eq!(m.visible_from_ms(), 10_000);
        assert_eq!(m.visible_to_ms(), 40_000);
        assert_eq!(m.display_to_ms() - m.display_from_ms(), 100);
    }

    #[test]
    fn candidates_outside_visible_window_are_rejected() {
        let m = mapping();
        assert!(m.candidate_is_visible(10.0, 39.0));
        assert!(!m.candidate_is_visible(0.0, 20.0));
        assert!(!m.candidate_is_visible(20.0, 50.0));
        assert!(!m.candidate_is_visible(5.0, 4.0));
    }

    #[test]
    fn render_ranges_are_validated() {
        let m = mapping();
        assert!(m.validate_render_range(10_000, 40_000).is_ok());
        assert!(m.validate_render_range(9_000, 20_000).is_err());
        assert!(m.validate_render_range(20_000, 41_000).is_err());
    }

    #[test]
    fn invalid_ranges_fail_closed() {
        assert!(SourceMapping::new(
            60_000.0,
            TimeRange { from: 0.0, to: 10.0 },
            TimeRange { from: 30.0, to: 20.0 },
        )
        .is_err());
        assert!(SourceMapping::new(
            10_000.0,
            TimeRange { from: 0.0, to: 10.0 },
            TimeRange { from: 0.0, to: 20_000.0 },
        )
        .is_err());
        assert!(SourceMapping::new(
            -1.0,
            TimeRange { from: 0.0, to: 10.0 },
            TimeRange { from: 0.0, to: 10.0 },
        )
        .is_err());
    }
}
