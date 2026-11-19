//! Cancellation lifecycle timestamps for private one-shot still decoding.
//!
//! Additive and opt-in: `run_ffmpeg_bounded` / `kill_child_tree` write into the
//! thread-local slot only while a still-acquisition decode is in flight. All
//! other ffmpeg users see an empty slot and pay one `RefCell` borrow.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0)
}

/// Lifecycle timestamps of one cancelled/killed ffmpeg child. Zero means "not
/// observed" (e.g. a decode that completed normally without cancellation).
#[derive(Debug, Default)]
pub struct DecodeTimeline {
    pub cancel_observed_us: AtomicU64,
    pub child_terminated_us: AtomicU64,
    pub child_reaped_us: AtomicU64,
}

impl DecodeTimeline {
    pub fn cancel_observed_us(&self) -> u64 {
        self.cancel_observed_us.load(Ordering::Relaxed)
    }
    pub fn child_terminated_us(&self) -> u64 {
        self.child_terminated_us.load(Ordering::Relaxed)
    }
    pub fn child_reaped_us(&self) -> u64 {
        self.child_reaped_us.load(Ordering::Relaxed)
    }
}

thread_local! {
    static CURRENT_TIMELINE: RefCell<Option<Arc<DecodeTimeline>>> = const { RefCell::new(None) };
}

/// RAII scope: installs `timeline` for the current thread for the duration of
/// the decode and ALWAYS clears it, including on panic/unwind.
pub struct TimelineScope {
    _private: (),
}

impl Drop for TimelineScope {
    fn drop(&mut self) {
        CURRENT_TIMELINE.with(|slot| {
            slot.borrow_mut().take();
        });
    }
}

/// Install a timeline for the current thread. The returned guard must be kept
/// alive for the whole decode; nested scopes are not supported (asserted).
pub fn install_timeline(timeline: Arc<DecodeTimeline>) -> TimelineScope {
    CURRENT_TIMELINE.with(|slot| {
        assert!(
            slot.borrow().is_none(),
            "nested still decode timelines are not supported"
        );
        *slot.borrow_mut() = Some(timeline);
    });
    TimelineScope { _private: () }
}

/// Record the instant the cancel flag was observed by the ffmpeg poll loop.
pub(crate) fn note_cancel_observed() {
    CURRENT_TIMELINE.with(|slot| {
        if let Some(t) = slot.borrow().as_ref() {
            t.cancel_observed_us.store(now_us(), Ordering::Relaxed);
        }
    });
}

/// Record child termination (kill issued) and reaping (`wait` completed).
pub(crate) fn note_child_killed_and_reaped() {
    let t = now_us();
    CURRENT_TIMELINE.with(|slot| {
        if let Some(tl) = slot.borrow().as_ref() {
            tl.child_terminated_us.store(t, Ordering::Relaxed);
            tl.child_reaped_us.store(t, Ordering::Relaxed);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_scope_records_cancel_and_reap_without_leaking() {
        let tl = Arc::new(DecodeTimeline::default());
        {
            let _scope = install_timeline(Arc::clone(&tl));
            note_cancel_observed();
            note_child_killed_and_reaped();
            assert!(tl.cancel_observed_us() > 0);
            assert!(tl.child_terminated_us() > 0);
            assert!(tl.child_reaped_us() > 0);
        }
        // Scope dropped: a later event must not write the retired timeline.
        let before = tl.child_reaped_us();
        note_child_killed_and_reaped();
        assert_eq!(tl.child_reaped_us(), before, "thread-local must be cleared");
    }
}
