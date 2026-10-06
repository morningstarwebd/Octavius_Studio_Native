//! **Human-vs-agent input attribution.** (Phase 7.)
//!
//! The ownership *gate* already refuses agent commands on a user-held tab. What
//! was missing was the transition *into* `Owner::User`: the legacy Node runtime
//! detected real human input, and the WebView2 migration lost it, which is the
//! dangerous direction — the panel could under-report the human while the agent
//! kept acting on a tab a person was using.
//!
//! ## Why this is a pure state machine
//!
//! The signal arrives from native input messages (see [`super::host`]), which
//! cannot be exercised without a window. So the *decision* is separated from the
//! *feed*: this module answers "is this signal a human's?" and is unit-tested for
//! both directions the plan demands:
//!
//! ```text
//!   real human action          → promote
//!   agent CDP action           → NOT promoted
//!   a lone scroll              → NOT promoted
//! ```
//!
//! ## The two rules that make it safe
//!
//! 1. **Agent suppression.** An agent command opens a short window; any signal
//!    observed inside it is attributed to the agent. The agent's own synthetic
//!    input (whether it arrives through CDP or the OS input queue) cannot be
//!    mistaken for a person.
//! 2. **Deliberateness.** Scrolls, hovers and pointer motion are *incidental*.
//!    They never take a tab on their own, so a trackpad graze beside the cursor
//!    cannot steal the browser mid-research.

use std::time::{Duration, Instant};

/// How long after an agent action its own input is assumed to be the source.
///
/// Long enough to cover the round trip from an `input.*` command to the
/// synthetic event landing (dispatch, actuator settle, paint), short enough that
/// a person who starts interacting right after the agent stops is still
/// recognised.
pub const AGENT_WINDOW: Duration = Duration::from_millis(750);

/// Minimum spacing between promotions. A held key or a double click is one human
/// gesture, not several; re-promoting is idempotent but noisy.
pub const PROMOTION_DEBOUNCE: Duration = Duration::from_millis(1_000);

/// One input signal, classified by how deliberate it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputSignal {
    /// A click, key press or paste. A person meant to do that.
    Deliberate,
    /// Scroll, pointer motion, hover. Could be incidental; never enough alone.
    Incidental,
}

/// Why a takeover was or was not promoted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribution {
    /// A real human action, outside any agent window: promote ownership.
    Human,
    /// A deliberate human signal, but one we already promoted recently.
    AlreadyHuman,
    /// Suppressed: it arrived inside the window opened by an agent action.
    AgentSuppressed,
    /// An incidental signal alone never takes the tab.
    NeedsDeliberate,
}

/// The monitor. One per browser host; `monotonic` time is injected so tests need
/// no clock.
#[derive(Debug, Clone, Copy)]
pub struct InteractionMonitor {
    agent_window_until: Option<Instant>,
    last_promotion: Option<Instant>,
}

impl Default for InteractionMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl InteractionMonitor {
    pub fn new() -> Self {
        Self {
            agent_window_until: None,
            last_promotion: None,
        }
    }

    /// An agent command is starting. Every signal until the window closes is the
    /// agent's.
    pub fn note_agent_action(&mut self, now: Instant) {
        let until = now + AGENT_WINDOW;
        if self.agent_window_until.map_or(true, |current| until > current) {
            self.agent_window_until = Some(until);
        }
    }

    /// Classify one signal observed at `now`.
    pub fn observe(&mut self, signal: InputSignal, now: Instant) -> Attribution {
        // Suppression is checked first and unconditionally: an incidental signal
        // inside the agent window is still the agent's, never the human's.
        if self
            .agent_window_until
            .is_some_and(|until| now < until)
        {
            return Attribution::AgentSuppressed;
        }
        if signal != InputSignal::Deliberate {
            return Attribution::NeedsDeliberate;
        }
        if self
            .last_promotion
            .is_some_and(|last| now.duration_since(last) < PROMOTION_DEBOUNCE)
        {
            return Attribution::AlreadyHuman;
        }
        self.last_promotion = Some(now);
        Attribution::Human
    }

    /// Whether a human currently holds the tab, from this monitor's own view.
    pub fn last_promotion(&self) -> Option<Instant> {
        self.last_promotion
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_real_human_click_promotes() {
        let mut monitor = InteractionMonitor::new();
        let now = Instant::now();
        assert_eq!(
            monitor.observe(InputSignal::Deliberate, now),
            Attribution::Human
        );
    }

    #[test]
    fn an_agent_action_does_not_take_the_tab_from_itself() {
        // The direction that matters: the agent's own synthetic input, echoing
        // back as an input message, must never be read as a takeover.
        let mut monitor = InteractionMonitor::new();
        let now = Instant::now();
        monitor.note_agent_action(now);
        assert_eq!(
            monitor.observe(InputSignal::Deliberate, now + Duration::from_millis(10)),
            Attribution::AgentSuppressed
        );
        // Even at the far edge of the window.
        assert_eq!(
            monitor.observe(InputSignal::Deliberate, now + AGENT_WINDOW - Duration::from_millis(1)),
            Attribution::AgentSuppressed
        );
    }

    #[test]
    fn the_window_is_bounded_so_a_human_after_the_agent_is_recognised() {
        let mut monitor = InteractionMonitor::new();
        let now = Instant::now();
        monitor.note_agent_action(now);
        assert_eq!(
            monitor.observe(InputSignal::Deliberate, now + AGENT_WINDOW + Duration::from_millis(1)),
            Attribution::Human
        );
    }

    #[test]
    fn a_lone_scroll_never_steals_the_tab() {
        let mut monitor = InteractionMonitor::new();
        let now = Instant::now();
        for step in 0..50 {
            assert_eq!(
                monitor.observe(InputSignal::Incidental, now + Duration::from_millis(step * 20)),
                Attribution::NeedsDeliberate,
                "incidental motion must never promote on its own"
            );
        }
    }

    #[test]
    fn promotion_is_debounced() {
        let mut monitor = InteractionMonitor::new();
        let now = Instant::now();
        assert_eq!(monitor.observe(InputSignal::Deliberate, now), Attribution::Human);
        assert_eq!(
            monitor.observe(InputSignal::Deliberate, now + Duration::from_millis(100)),
            Attribution::AlreadyHuman
        );
        assert_eq!(
            monitor.observe(
                InputSignal::Deliberate,
                now + PROMOTION_DEBOUNCE + Duration::from_millis(1)
            ),
            Attribution::Human
        );
    }
}
