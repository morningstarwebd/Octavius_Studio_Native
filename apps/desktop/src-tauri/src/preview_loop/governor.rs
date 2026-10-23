use crate::*;
use std::sync::atomic::{AtomicU64, Ordering};
use super::types::*;

/// Consecutive over-budget renders before the governor steps raster down.
pub(crate) const GOVERNOR_DOWN_STEPS: u32 = 3;
/// Consecutive renders with < 70% budget utilization before it steps up.
/// Long on purpose: the hysteresis that prevents oscillation.
pub(crate) const GOVERNOR_UP_STEPS: u32 = 45;
/// Quality ladder, sharpest first. One rung per step.
pub(crate) const GOVERNOR_LADDER: [f64; 4] = [1.0, 0.75, 0.55, 0.4];

/// Monotonic timestamp of the last `[RENDER] live overrun` info line.
///
/// The overrun line carries a full stage breakdown, and the worker was
/// overrunning on essentially EVERY frame. A per-frame line buried the
/// terminal and spent worker time the frame did not have. One line per second
/// keeps the signal without the flood; the per-frame `tracing::debug!` above
/// it still carries every occurrence for a debug build.
pub(crate) static LAST_OVERRUN_LINE_MS: AtomicU64 = AtomicU64::new(0);

/// The quality governor's decision for one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GovernorDecision {
    /// The pixel work is the bottleneck: step the raster down one rung.
    StepDown,
    /// The pixel work is comfortably inside budget: step the raster back up.
    StepUp,
    /// Inconclusive, or the hysteresis streak has not been met: hold.
    Hold,
}

/// Decide the quality governor's move from the cost model.
///
/// THE MODEL
/// ---------
/// `resolution_sensitive_us` is the part of the frame that a smaller raster
/// would actually make cheaper (per-pixel work — see
/// [`preview_pipeline::PreviewTiming::resolution_sensitive_us`]). FIXED
/// overhead is deliberately excluded: graph construction, per-node dispatch,
/// and the source-rate decode do not get cheaper when the preview shrinks.
///
/// A frame that overruns purely on fixed overhead therefore CANNOT be helped
/// by a resolution change, and must not trigger one.
///
/// THE SAME MODEL DRIVES BOTH DIRECTIONS
/// -------------------------------------
///   - step DOWN when the sensitive cost is persistently ABOVE its threshold
///     (the pixel work is what is overrunning);
///   - step UP   when the sensitive cost is persistently BELOW its threshold
///     (there is room to give back);
///   - hold      when the measurement is inconclusive.
///
/// Using total elapsed time for the recovery direction — as the previous
/// implementation did — made recovery unreachable whenever fixed overhead
/// alone consumed most of the budget: the governor could never give the
/// resolution back, because the total never fell below 70% of budget even
/// when every pixel-cost stage was nearly free.
pub(crate) fn governor_decision(
    resolution_sensitive_us: u64,
    budget_us: u64,
    over_streak: u32,
    under_streak: u32,
    can_step_up: bool,
) -> GovernorDecision {
    // Sensitive cost above 80% of budget: the pixel work is the problem.
    let over_threshold = budget_us.saturating_mul(8) / 10;
    // Sensitive cost below 50% of budget: there is room to give back.
    let under_threshold = budget_us.saturating_mul(5) / 10;
    if resolution_sensitive_us > over_threshold && over_streak >= GOVERNOR_DOWN_STEPS {
        GovernorDecision::StepDown
    } else if resolution_sensitive_us < under_threshold
        && under_streak >= GOVERNOR_UP_STEPS
        && can_step_up
    {
        GovernorDecision::StepUp
    } else {
        GovernorDecision::Hold
    }
}

/// Next rung DOWN from `current`, or `None` at [`MIN_RASTER_SCALE`].
pub(crate) fn governor_step_down(current: f64) -> Option<f64> {
    GOVERNOR_LADDER
        .iter()
        .copied()
        .find(|rung| *rung < current - f64::EPSILON)
}

/// Next rung UP from `current` (full scale when already at the top).
pub(crate) fn governor_step_up(current: f64) -> f64 {
    GOVERNOR_LADDER
        .iter()
        .rev()
        .copied()
        .find(|rung| *rung > current + f64::EPSILON)
        .unwrap_or(1.0)
}

/// Warn throttle for the render worker's consecutive-issue streak (render
/// errors, snapshot misses, hard fetch failures, black coverage): the 1st
/// and every 60th issue log, so a persistent stall is visible at info level
/// without spamming per frame. Pure so the cadence is unit-testable.
pub(crate) fn warn_on_issue_streak(issues: u64) -> bool {
    issues == 1 || issues % 60 == 0
}

/// Info throttle for the fast-hold streak (decoder stalled, monitor parked
/// on its last frame): silent under ~1 s of holding, then every ~5 s. Pure
/// so the cadence is unit-testable.
pub(crate) fn info_on_hold_streak(holds: u64) -> bool {
    holds == 30 || (holds > 30 && holds % 150 == 0)
}

