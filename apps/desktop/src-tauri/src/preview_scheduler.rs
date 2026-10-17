//! PR2 Stage C — bounded priority scheduling for the native render worker.
//!
//! WHAT THIS IS (and what it is deliberately NOT)
//! -----------------------------------------------
//! The clock's desired-frame publication stays the ONLY source of playback
//! intent. Nothing in this module decides which frame the user asked for: every
//! input here is either a frame identity the worker already resolved or a
//! measurement of what the worker already achieved. This is a *priority*
//! decision — "after the current frame is delivered, is there spare budget in
//! this iteration to prime one more frame, and which one is worth the most?"
//!
//! It cannot become a competing source of truth because it never writes to
//! [`super::preview_pipeline::FrameScheduler`] and never publishes to the
//! delivery ring: priming is CACHE-INSERT ONLY. A primed frame becomes visible
//! only when a later iteration legitimately asks for that exact frame, which
//! means an approximate frame can never be presented under a requested
//! timestamp, and a superseded prime is dropped by the era guard rather than
//! shown.
//!
//! THE THREE PRIORITIES
//! ---------------------
//!
//! 1. **Current** — the led target the clock asked for. Always first, never
//!    negotiated: no budget rule may trade the live frame away.
//! 2. **Warm transition** — the frame just past a clip boundary/transition.
//!    These are the most expensive frames to produce (blend + decode on both
//!    sides of the cut) and the most visible when they are late, so they outrank
//!    a plain look-ahead.
//! 3. **Look-ahead** — the frame after the target, so the decoder is already
//!    there when the clock asks for it. This is what turns a first-underrun
//!    freeze into a single held frame.
//!
//! BOUNDS (the whole point of Stage C)
//! -----------------------------------
//! At most ONE primed frame per iteration, only when the current frame
//! finished inside half its own window (otherwise the machine is already
//! behind and prefetching makes it worse), and never while the pipeline is
//! starved. So the worker's worst case stays "one extra render it had time
//! for", not a growing queue of speculative work.

/// Frames primed per iteration. One is deliberate: each extra render is a real
/// render, and the budget rule (below) is what keeps the lookahead from
/// compounding into a backlog.
pub const MAX_PRIMED_FRAMES: u64 = 1;

/// How far ahead a transition boundary may sit and still be worth priming.
/// Wider would prime frames whose decode state has already moved on; narrower
/// misses the boundary after the clock has passed it.
pub const WARM_TRANSITION_WINDOW_FRAMES: u64 = 4;

/// The worker's decision for one iteration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewWork {
    /// Render the current target only.
    Current,
    /// Render the current target, then prime a transition-boundary frame.
    WarmTransition { frame_index: u64 },
    /// Render the current target, then prime the next frame.
    LookAhead { frame_index: u64 },
}

impl PreviewWork {
    /// The frame to prime after the current render, if any.
    pub fn primed_frame(self) -> Option<u64> {
        match self {
            PreviewWork::Current => None,
            PreviewWork::WarmTransition { frame_index } | PreviewWork::LookAhead { frame_index } => {
                Some(frame_index)
            }
        }
    }
}

/// Everything the decision is allowed to look at.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkRequest {
    /// The frame the worker is rendering now (already lead-adjusted).
    pub target_index: u64,
    pub fps: f64,
    pub duration_ms: f64,
    /// Wall time the CURRENT render of this iteration consumed.
    pub elapsed_us: u64,
    /// This iteration's frame budget.
    pub budget_us: u64,
    /// The next frame's pixels are already in the raster cache.
    pub ahead_cached: bool,
    /// The nearest transition-boundary frame after the target, if any.
    pub warm_frame_index: Option<u64>,
    /// Its pixels are already in the raster cache.
    pub warm_cached: bool,
    /// The pipeline could not serve the last requested frame.
    pub starved: bool,
}

fn frame_time_ms(index: u64, fps: f64) -> f64 {
    index as f64 * 1000.0 / fps.max(1e-6)
}

/// Decide this iteration's work. Pure: same inputs, same decision, no locks,
/// no I/O — which is why the priority order and every bound are unit-testable
/// without a render loop.
pub fn plan_preview_work(request: &WorkRequest) -> PreviewWork {
    // A starved pipeline is exactly the case prefetching must not touch: the
    // frames it would prime are the frames the decoder has not produced yet,
    // and spending the remaining budget on them makes the CURRENT frame late
    // too.
    if request.starved {
        return PreviewWork::Current;
    }
    // The current render already used the window. No spare budget, no prime.
    // Half-window is the stricter of the two natural bounds: "finished at all"
    // is not evidence that there is time for a second render.
    let remaining = request.budget_us.saturating_sub(request.elapsed_us);
    if remaining * 2 < request.budget_us {
        return PreviewWork::Current;
    }

    let ahead_index = request.target_index.saturating_add(MAX_PRIMED_FRAMES);
    // Never prime a frame that does not exist: a target at/after the tail has
    // no successor on this timeline.
    if frame_time_ms(ahead_index, request.fps) >= request.duration_ms {
        return PreviewWork::Current;
    }

    // Warm outranks look-ahead: a transition boundary is the expensive, highly
    // visible frame, and it is time-critical exactly when playback is racing
    // toward it.
    if let Some(warm) = request.warm_frame_index {
        let distance = warm.saturating_sub(request.target_index);
        let within_window = distance >= 1 && distance <= WARM_TRANSITION_WINDOW_FRAMES;
        let past_tail = frame_time_ms(warm, request.fps) >= request.duration_ms;
        if within_window && !past_tail && !request.warm_cached {
            return PreviewWork::WarmTransition { frame_index: warm };
        }
    }

    if !request.ahead_cached {
        return PreviewWork::LookAhead {
            frame_index: ahead_index,
        };
    }
    PreviewWork::Current
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> WorkRequest {
        WorkRequest {
            target_index: 30,
            fps: 30.0,
            duration_ms: 5000.0,
            elapsed_us: 4_000,
            budget_us: 33_333,
            ahead_cached: false,
            warm_frame_index: None,
            warm_cached: false,
            starved: false,
        }
    }

    /// A healthy iteration with nothing cached primes the next frame: this is
    /// the whole reason the first-underrun freeze becomes a single held frame.
    #[test]
    fn a_healthy_iteration_primes_the_next_frame() {
        assert_eq!(
            PreviewWork::LookAhead { frame_index: 31 },
            plan_preview_work(&request())
        );
    }

    /// The current frame is never traded away: a starved pipeline, an exhausted
    /// budget, or a next frame that is already cached all plan Current.
    #[test]
    fn the_current_frame_is_never_traded_away() {
        let mut starved = request();
        starved.starved = true;
        assert_eq!(PreviewWork::Current, plan_preview_work(&starved));

        let mut slow = request();
        slow.elapsed_us = 30_000; // 3 ms of a 33 ms window left
        assert_eq!(PreviewWork::Current, plan_preview_work(&slow));

        let mut cached = request();
        cached.ahead_cached = true;
        assert_eq!(PreviewWork::Current, plan_preview_work(&cached));
    }

    /// Priming is bounded by the remaining budget: finishing exactly half the
    /// window is the last iteration that may prime.
    #[test]
    fn priming_requires_half_the_window_to_be_left() {
        let mut at_half = request();
        at_half.elapsed_us = 16_666;
        at_half.budget_us = 33_333;
        assert_eq!(
            PreviewWork::LookAhead { frame_index: 31 },
            plan_preview_work(&at_half),
            "half the window left is enough for one bounded prime"
        );

        let mut just_under = at_half.clone();
        just_under.elapsed_us = 16_667;
        assert_eq!(PreviewWork::Current, plan_preview_work(&just_under));
    }

    /// A transition boundary outranks the plain look-ahead, but only inside the
    /// warm window: further out, its decode state has moved on and priming it
    /// is waste that would delay the frame we are actually behind on.
    #[test]
    fn a_near_transition_outranks_lookahead_but_only_when_near() {
        let mut near = request();
        near.warm_frame_index = Some(33);
        assert_eq!(
            PreviewWork::WarmTransition { frame_index: 33 },
            plan_preview_work(&near)
        );

        let mut far = request();
        far.warm_frame_index = Some(30 + WARM_TRANSITION_WINDOW_FRAMES + 1);
        assert_eq!(
            PreviewWork::LookAhead { frame_index: 31 },
            plan_preview_work(&far),
            "a boundary beyond the window is not worth the budget"
        );

        let mut already = request();
        already.warm_frame_index = Some(31);
        already.warm_cached = true;
        assert_eq!(PreviewWork::LookAhead { frame_index: 31 }, plan_preview_work(&already));
    }

    /// Never prime past the timeline tail — at 5000 ms / 30 fps the last frame
    /// index is 149, and priming 150/151 would render outside the project.
    #[test]
    fn the_tail_is_never_primed_past() {
        let mut tail = request();
        tail.target_index = 149;
        assert_eq!(PreviewWork::Current, plan_preview_work(&tail));

        let mut before_tail = request();
        before_tail.target_index = 148;
        assert_eq!(
            PreviewWork::LookAhead { frame_index: 149 },
            plan_preview_work(&before_tail),
            "the final frame itself may still be primed"
        );
    }

    /// `primed_frame` is what the worker actually branches on: Current primes
    /// nothing, both priority frames prime exactly one index.
    #[test]
    fn primed_frame_exposes_only_the_bounded_work() {
        assert_eq!(None, PreviewWork::Current.primed_frame());
        assert_eq!(
            Some(31),
            PreviewWork::LookAhead { frame_index: 31 }.primed_frame()
        );
        assert_eq!(
            Some(31),
            PreviewWork::WarmTransition { frame_index: 31 }.primed_frame()
        );
    }
}