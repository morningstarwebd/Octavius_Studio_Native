use super::*;

// ---------------------------------------------------------------------------
// Frame scheduler
// ---------------------------------------------------------------------------

/// Lock-free newest-frame-wins target.
///
/// Both the playback clock and the render loop touch this. The render worker
/// samples the latest index before each render pass and delivers the newest
/// completed frame; superseded frames are coalesced by the newest-wins
/// preview ring (which only drops a frame a newer one replaces), never by
/// dropping a just-rendered frame into a vacuum — that starved delivery
/// whenever a render outlived its frame window.
#[derive(Default)]
pub struct FrameScheduler {
    desired: AtomicU64,
}

const EMPTY_KEY: u64 = u64::MAX;

impl FrameScheduler {
    pub fn new() -> Self {
        Self {
            desired: AtomicU64::new(EMPTY_KEY),
        }
    }

    /// Publish the newest desired frame. Called by the playback clock and by
    /// direct scrub/seek commands so the renderer always targets the right key.
    ///
    /// Only the `frame_index` is the scheduler identity ("is this still the
    /// desired frame?"); width/height travel alongside in `PreviewFrameKey`
    /// but do not participate in the atomic comparison.
    pub fn publish(&self, key: PreviewFrameKey) {
        self.desired.store(key.frame_index, Ordering::Release);
    }

    /// Read the current desired frame index (atomic load).
    pub fn desired_index(&self) -> Option<u64> {
        let v = self.desired.load(Ordering::Acquire);
        if v == EMPTY_KEY {
            None
        } else {
            Some(v)
        }
    }

    /// True when the rendered `key` still matches the current desired frame.
    pub fn is_current(&self, key: PreviewFrameKey) -> bool {
        self.desired.load(Ordering::Acquire) == key.frame_index
    }
}

