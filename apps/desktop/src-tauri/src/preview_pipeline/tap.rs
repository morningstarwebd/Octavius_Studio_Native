use super::*;

// ---------------------------------------------------------------------------
// Delivered-frame tap (Phase 1: pixel readback for analysis consumers)
// ---------------------------------------------------------------------------

/// One delivered preview frame, copied out for analysis.
///
/// Always tightly packed (`stride == width * 4`): the copy that builds this
/// compacts padded rows, so every consumer (scopes, AI vision, eyedropper)
/// reads the identical layout without reimplementing stride math. The frame
/// identity (`sequence`, `timestamp_us`, `generation`, `revision`) is the
/// same identity the monitor presents, which is what makes "the scopes show
/// what the monitor shows" provable instead of plausible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TappedFrame {
    pub sequence: u64,
    pub frame_index: u64,
    pub timestamp_us: i64,
    pub generation: u64,
    pub revision: u64,
    /// ORPV v2 context identity, so analysis can reject cross-context frames.
    pub context_id: u64,
    pub context_kind: u32,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub rgba: Vec<u8>,
    pub complete: bool,
}

/// Non-destructive tap on the newest DELIVERED preview frame.
///
/// The ring is single-consumer by contract (`publish → READY → take_latest* →
/// CONSUMED → release → FREE`): analysis consumers must never contend for a
/// slot. Instead the delivery worker records a copy here after `take_latest*`
/// and before `release`, and `octavius_preview_readback` serves clones of
/// that copy. Never renders, never blocks on the worker — a lock-only read.
///
/// A tap that was never written (preview never delivered) reads as `None`,
/// never as a fabricated frame.
#[derive(Debug, Default)]
pub struct LastFrameTap {
    /// Shared snapshot: `tap()` copies the delivered frame once, and every
    /// analysis consumer takes an O(1) `Arc` clone instead of re-copying the
    /// whole RGBA payload on each readback (scopes poll this at frame rate).
    inner: Mutex<Option<Arc<TappedFrame>>>,
    /// One recycled pixel buffer from a replaced tap whose `Arc` had no
    /// remaining holders. Reuse avoids a fresh multi-MB allocation (and its
    /// page faults) per delivered frame: measured tap copy fell from
    /// 5.8 ms fresh-allocated to 0.23 ms with the pooled reader buffer.
    spare: Mutex<Vec<u8>>,
}

impl LastFrameTap {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
            spare: Mutex::new(Vec::new()),
        }
    }

    /// Record a copy of a frame the delivery worker just took. The copy is
    /// compacted to tight packing in the same pass, so this costs one memcpy
    /// per delivered frame — the same price the legacy raster cache already
    /// pays one step earlier in the worker.
    pub fn tap(&self, frame: &RenderedFrame, descriptor: &FrameDescriptor) {
        self.tap_with_context(frame, descriptor, 0, 0);
    }

    /// Tap with the ORPV v2 context identity of the frame about to be presented.
    pub fn tap_with_context(
        &self,
        frame: &RenderedFrame,
        descriptor: &FrameDescriptor,
        context_id: u64,
        context_kind: u32,
    ) {
        let width = descriptor.width();
        let height = descriptor.height();
        let stride = descriptor.stride();
        let tight_stride = width.saturating_mul(4);
        // Allocation failure must DROP the tap update, never abort the
        // process: a panicking clone/collect here killed playback under
        // commit-memory exhaustion (observed 2026-12-09: 1189372-byte
        // abort at 727x409). The previous tap stays published; consumers
        // keep the last good frame. No partial state: the copy is built
        // fully before the lock below is taken.
        let reserve = if stride == tight_stride {
            frame.rgba.len()
        } else {
            (tight_stride as usize).saturating_mul(height as usize)
        };
        // Reuse the recycled buffer when one is spare: its capacity
        // already covers the reserve, so the fallible grow is a no-op.
        let mut rgba = std::mem::take(&mut *self.spare.lock());
        rgba.clear();
        if rgba.capacity() < reserve {
            if let Err(err) = rgba.try_reserve_exact(reserve) {
                ner_protocol::resource_pressure::record_allocation_pressure(
                    ner_protocol::resource_pressure::AllocationPressure {
                        tag: "preview_tap",
                        requested_bytes: reserve,
                    },
                );
                tracing::error!(
                    target: "native_preview",
                    subsystem = "preview_tap",
                    requested_bytes = reserve,
                    width,
                    height,
                    error = %err,
                    "memory allocation failed; dropping tap update"
                );
                *self.spare.lock() = rgba;
                return;
            }
        }
        if stride == tight_stride {
            rgba.extend_from_slice(&frame.rgba);
        } else {
            for row in frame.rgba.chunks(stride.max(1) as usize).take(height as usize) {
                let take = tight_stride.min(row.len() as u32) as usize;
                rgba.extend_from_slice(&row[..take]);
            }
        }
        let mut guard = self.inner.lock();
        let replaced = guard.replace(Arc::new(TappedFrame {
            sequence: descriptor.sequence(),
            frame_index: descriptor.frame_index(),
            timestamp_us: descriptor.timestamp_us(),
            generation: descriptor.generation(),
            revision: descriptor.revision(),
            context_id,
            context_kind,
            width,
            height,
            stride: tight_stride,
            rgba,
            complete: frame.skipped_sources.is_empty(),
        }));
        drop(guard);
        // Recycle the replaced frame's buffer only when no consumer
        // still holds its Arc; a held snapshot must never be mutated.
        if let Some(old) = replaced {
            if let Ok(old_frame) = Arc::try_unwrap(old) {
                *self.spare.lock() = old_frame.rgba;
            }
        }
    }

    /// Cheapest consistent snapshot: one `Arc` clone under one lock hold.
    pub fn snapshot(&self) -> Option<Arc<TappedFrame>> {
        self.inner.lock().clone()
    }

    /// Reuse the already-delivered image when Pause lands on its frame.
    /// The transport and the still request each advance the generation once.
    pub fn frame_for_pause(
        &self,
        still: &crate::preview_identity::FramePublishIdentity,
        width: u32,
        height: u32,
    ) -> Option<Arc<TappedFrame>> {
        self.snapshot().filter(|frame| {
            frame.context_kind == crate::preview_identity::PreviewContextKind::Live.as_u32()
                && frame.context_id == still.context_id
                && frame.generation.checked_add(2) == Some(still.generation)
                && frame.revision == still.revision
                && frame.frame_index == still.frame_index
                && frame.width == width
                && frame.height == height
                && frame.complete
                && frame.rgba.len() == (width as usize) * (height as usize) * 4
        })
    }
}

