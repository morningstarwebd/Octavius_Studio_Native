//! OS capture adapters.
//!
//! The state machine in [`super::session`] never touches an OS API: it asks
//! this module for capabilities, source lists, a resolved rectangle, cursor
//! position and button state. Windows has a real adapter; every other platform
//! answers "unsupported" with a reason instead of pretending.

use super::types::{CaptureRect, RecordingCapabilities, RecordingError, RecordingSource};

#[cfg(windows)]
mod windows;
#[cfg(not(windows))]
mod fallback;

#[cfg(windows)]
pub use windows::{
    audio_devices, capabilities, cursor_sample, list_sources, poll_buttons,
};
#[cfg(not(windows))]
pub use fallback::{
    audio_devices, capabilities, cursor_sample, list_sources, poll_buttons,
};

/// The id the source picker sends for a user-drawn region.
pub const AREA_SOURCE_ID: &str = "area";

/// A source after validation, with the rectangle the capture will read.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedSource {
    pub id: String,
    /// "display" | "window" | "area".
    pub kind: String,
    pub rect: CaptureRect,
}

/// Mouse buttons at one sampling instant. The sampler diffs successive states
/// to synthesize click interactions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Buttons {
    pub left: bool,
    pub right: bool,
    pub middle: bool,
}

/// Re-validate a source id from the picker at start time.
///
/// A display can be unplugged and a window can close between the picker and
/// the Start button; resolving again here turns that into a typed
/// `source-unavailable` before any process is spawned.
pub fn resolve_source(
    source_id: &str,
    area: Option<CaptureRect>,
    aspect: Option<&str>,
) -> Result<ResolvedSource, RecordingError> {
    if source_id == AREA_SOURCE_ID {
        let rect = area.ok_or_else(|| {
            RecordingError::invalid_input("an area recording needs the drawn rectangle")
        })?;
        let rect = rect.with_aspect(aspect).validate()?;
        return Ok(ResolvedSource {
            id: AREA_SOURCE_ID.to_string(),
            kind: "area".to_string(),
            rect,
        });
    }
    let sources = list_sources()?;
    let source = sources
        .into_iter()
        .find(|candidate| candidate.id == source_id)
        .ok_or_else(|| {
            RecordingError::source_unavailable(format!(
                "source {source_id} is no longer available (it closed or was unplugged)"
            ))
        })?;
    let rect = CaptureRect {
        x: source.x,
        y: source.y,
        width: source.width,
        height: source.height,
    }
    .with_aspect(aspect)
    .validate()?;
    Ok(ResolvedSource {
        id: source.id,
        kind: source.kind,
        rect,
    })
}

/// Build the capability answer for a platform with no capture adapter.
/// Only the non-Windows fallback calls it, so it is dead code on Windows.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn unsupported_capabilities(reason: &str) -> RecordingCapabilities {
    RecordingCapabilities::unsupported(std::env::consts::OS, reason)
}

/// Convenience for adapters that expose no sources at all.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn no_sources() -> Result<Vec<RecordingSource>, RecordingError> {
    Err(RecordingError::unsupported(
        "native screen capture has no adapter on this platform in this build",
    ))
}
