//! Sequence rate authority for timeline edits.

use crate::model::Sequence;
use crate::time::FrameRate;
use crate::timebase::TimebaseError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeContext {
    rate: FrameRate,
}

impl TimeContext {
    /// Persisted rational timebase wins; legacy FPS uses the existing preset
    /// derivation and reports ambiguous rates instead of guessing.
    pub fn for_sequence(sequence: &Sequence) -> Result<Self, TimebaseError> {
        Ok(Self { rate: sequence.timebase()? })
    }

    pub fn rate(self) -> FrameRate { self.rate }

    /// Milliseconds are returned only for the existing f64 timeline boundary.
    pub fn frame_ms(self) -> f64 {
        1000.0 * self.rate.den as f64 / self.rate.num as f64
    }
}
