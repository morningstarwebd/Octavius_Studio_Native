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
}

impl LastFrameTap {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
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
        let rgba = if stride == tight_stride {
            frame.rgba.clone()
        } else {
            frame
                .rgba
                .chunks(stride.max(1) as usize)
                .take(height as usize)
                .flat_map(|row| row.iter().take(tight_stride as usize).copied())
                .collect()
        };
        *self.inner.lock() = Some(Arc::new(TappedFrame {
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

