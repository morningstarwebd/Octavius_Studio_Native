//! gpu/readback_ring.rs — the bounded readback slot pool.
//!
//! Every frame the GPU executor copies the rendered texture back to the CPU.
//! The retired path allocated a FRESH `wgpu::Buffer` for every readback and
//! dropped it right after unmapping: one allocation and one destruction per
//! frame, per readback — and the executor performs several 4×4 probe
//! readbacks per texture creation on top of the final frame readback.
//!
//! The ring keeps a bounded set of GPU-mappable buffers and hands them back
//! out. Two invariants matter more than the allocation saving:
//!
//!   * **A slot is never reused before the GPU has finished with it.** A slot
//!     is only returned to the free list AFTER its map has resolved and the
//!     bytes have been copied out and the buffer unmapped.
//!   * **The ring is bounded.** The number of live slots is capped, so a
//!     resize storm or a burst of probe readbacks cannot grow the GPU
//!     memory footprint without limit.
//!
//! A slot is sized for one (width, height) pair. A request for a different
//! size does not reuse a slot — it allocates a correctly sized one, and the
//! mismatched slot is returned to the ring.

use std::sync::{Arc, Mutex};

use ner_protocol::resource_pressure::{
    request_memory_admission, register_reclaimer_guard, AdmissionOutcome, AdmissionPriority,
    ReclaimerGuard, ResourcePressureTier, SubsystemAccounting, SubsystemMemory,
};

/// How many readback slots the ring keeps alive at most.
///
/// The executor performs one full-frame readback per rendered frame plus a
/// handful of small probe readbacks while building the graph. Four slots is
/// enough to keep the steady state allocation-free without holding a
/// meaningful amount of GPU memory.
pub const READBACK_RING_CAPACITY: usize = 4;

/// One reusable GPU-mappable buffer.
///
/// The buffer is an `Option` because a slot is a RECORD of a buffer: taking a
/// slot out of the ring removes its buffer from the slot. A slot whose buffer
/// is gone is a spent slot and is skipped by the next acquire.
struct ReadbackSlot {
    buffer: Option<wgpu::Buffer>,
    /// The dimensions the buffer was sized for.
    width: u32,
    height: u32,
    /// The padded row pitch the buffer was sized for.
    padded_row_pitch: u32,
    bytes_per_pixel: u32,
}

/// A bounded pool of GPU-mappable readback buffers.
pub struct ReadbackRing {
    free: Arc<Mutex<Vec<ReadbackSlot>>>,
    capacity: usize,
    accounting: Arc<SubsystemAccounting>,
    _reclaimer: ReclaimerGuard,
}

fn compute_free_bytes(free: &[ReadbackSlot]) -> u64 {
    free.iter()
        .map(|s| (s.padded_row_pitch as u64).saturating_mul(s.height as u64))
        .sum()
}

/// Exact row allocation for the two supported colour formats.
pub fn row_pitch_for_format(width: u32, format: wgpu::TextureFormat) -> Option<u32> {
    let bpp = match format {
        wgpu::TextureFormat::Rgba8UnormSrgb => 4u32,
        wgpu::TextureFormat::Rgba16Float => 8,
        _ => return None,
    };
    let row = width.checked_mul(bpp)?;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    row.checked_add(align - 1).map(|v| v / align * align)
}

impl ReadbackRing {
    /// A ring with the default capacity.
    pub fn new() -> Self {
        Self::with_capacity(READBACK_RING_CAPACITY)
    }

    /// A ring with an explicit capacity. A capacity of 0 disables reuse
    /// (every readback allocates and drops its own buffer).
    pub fn with_capacity(capacity: usize) -> Self {
        let free = Arc::new(Mutex::new(Vec::<ReadbackSlot>::new()));
        let accounting = Arc::new(SubsystemAccounting::new(SubsystemMemory::ReadbackRing));
        let free_weak = Arc::downgrade(&free);
        let acct_weak = Arc::downgrade(&accounting);
        let reclaimer = register_reclaimer_guard("readback_ring", move |tier| {
            let Some(free_arc) = free_weak.upgrade() else {
                return 0;
            };
            let Some(acct_arc) = acct_weak.upgrade() else {
                return 0;
            };
            let mut free = free_arc.lock().unwrap_or_else(|e| e.into_inner());
            let target_len = match tier {
                ResourcePressureTier::Normal => free.len(),
                ResourcePressureTier::Elevated => free.len() / 2,
                ResourcePressureTier::Critical => 0,
            };
            let mut freed = 0u64;
            while free.len() > target_len {
                if let Some(slot) = free.pop() {
                    freed = freed.saturating_add(
                        (slot.padded_row_pitch as u64).saturating_mul(slot.height as u64),
                    );
                }
            }
            acct_arc.set(compute_free_bytes(&free));
            freed
        });
        Self {
            free,
            capacity,
            accounting,
            _reclaimer: reclaimer,
        }
    }

    /// Take a free slot for exactly `width` × `height`, or allocate one.
    ///
    /// The returned slot's `padded_row_pitch` is what the copy must use.
    pub fn acquire(&self, device: &wgpu::Device, width: u32, height: u32) -> (wgpu::Buffer, u32) {
        self.acquire_for_format(device, width, height, wgpu::TextureFormat::Rgba8UnormSrgb)
    }

    /// Acquire a buffer with a row pitch appropriate for the texture format.
    pub fn acquire_for_format(&self, device: &wgpu::Device, width: u32, height: u32, format: wgpu::TextureFormat) -> (wgpu::Buffer, u32) {
        let bytes_per_pixel = match format {
            wgpu::TextureFormat::Rgba8UnormSrgb => 4,
            wgpu::TextureFormat::Rgba16Float => 8,
            _ => panic!("unsupported readback texture format: {format:?}"),
        };
        let padded_row_pitch = row_pitch_for_format(width, format).expect("readback row pitch overflow");
        let buffer_size = u64::from(padded_row_pitch) * u64::from(height);

        if self.capacity > 0 {
            let mut free = self.free.lock().unwrap_or_else(|e| e.into_inner());
            // An EXACT size match only: a slot sized for another geometry has
            // a different row pitch and a different buffer size.
            if let Some(idx) = free
                .iter()
                .position(|s| s.buffer.is_some() && s.width == width && s.height == height && s.bytes_per_pixel == bytes_per_pixel)
            {
                let mut slot = free.swap_remove(idx);
                if let Some(buffer) = slot.buffer.take() {
                    self.accounting.set(compute_free_bytes(&free));
                    return (buffer, slot.padded_row_pitch);
                }
            }
        }

        // A readback is required to complete the in-flight analysis request:
        // ask for admission as Essential (reclaim first, never reject), then
        // let the lower-cost `park` path reject retention when over budget.
        let _ = request_memory_admission(
            "readback_ring_acquire",
            buffer_size,
            AdmissionPriority::Essential,
        );
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        (buffer, padded_row_pitch)
    }

    /// Return a slot to the ring.
    ///
    /// The caller MUST have unmapped the buffer and copied the bytes out
    /// before calling this — a mapped buffer cannot be re-used, and one whose
    /// map has not resolved still belongs to the GPU.
    pub fn release(&self, buffer: wgpu::Buffer, width: u32, height: u32, padded_row_pitch: u32) {
        self.release_for_format(buffer, width, height, padded_row_pitch, wgpu::TextureFormat::Rgba8UnormSrgb)
    }

    pub fn release_for_format(&self, buffer: wgpu::Buffer, width: u32, height: u32, padded_row_pitch: u32, format: wgpu::TextureFormat) {
        let bytes_per_pixel = match format {
            wgpu::TextureFormat::Rgba8UnormSrgb => 4,
            wgpu::TextureFormat::Rgba16Float => 8,
            _ => return,
        };
        if row_pitch_for_format(width, format) != Some(padded_row_pitch)
            || buffer.size() < u64::from(padded_row_pitch) * u64::from(height)
        {
            return;
        }
        self.push_slot(ReadbackSlot {
            buffer: Some(buffer),
            width,
            height,
            padded_row_pitch,
            bytes_per_pixel,
        });
    }

    /// Put a slot back, respecting the bound.
    fn push_slot(&self, slot: ReadbackSlot) {
        if self.capacity == 0 {
            return;
        }
        let slot_bytes = (slot.padded_row_pitch as u64).saturating_mul(slot.height as u64);
        if matches!(
            request_memory_admission("readback_ring_park", slot_bytes, AdmissionPriority::NonEssential),
            AdmissionOutcome::RejectedHardCeiling { .. }
        ) {
            // Hard ceiling exceeded: drop the buffer instead of parking it.
            return;
        }
        let mut free = self.free.lock().unwrap_or_else(|e| e.into_inner());
        if free.len() >= self.capacity {
            // Bounded: the excess slot is DROPPED here, which releases its
            // GPU memory.
            return;
        }
        free.push(slot);
        self.accounting.set(compute_free_bytes(&free));
    }

    /// How many slots are currently parked in the ring.
    pub fn free_slots(&self) -> usize {
        self.free.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Total GPU buffer bytes currently parked in the ring.
    pub fn free_bytes(&self) -> usize {
        let free = self.free.lock().unwrap_or_else(|e| e.into_inner());
        compute_free_bytes(&free) as usize
    }

    /// Drop every parked slot, releasing its GPU memory.
    ///
    /// Called on device loss / shutdown so no slot outlives the device.
    pub fn clear(&self) {
        let mut free = self.free.lock().unwrap_or_else(|e| e.into_inner());
        free.clear();
        self.accounting.set(0);
    }
}

impl Default for ReadbackRing {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A spent slot: no buffer, but it still counts against the bound.
    fn placeholder(width: u32, height: u32) -> ReadbackSlot {
        ReadbackSlot {
            buffer: None,
            width,
            height,
            padded_row_pitch: wgpu::COPY_BYTES_PER_ROW_ALIGNMENT,
            bytes_per_pixel: 4,
        }
    }

    #[test]
    fn the_capacity_is_bounded() {
        let ring = ReadbackRing::with_capacity(2);
        for _ in 0..5 {
            ring.push_slot(placeholder(4, 4));
        }
        assert!(
            ring.free_slots() <= 2,
            "the ring must never hold more than its capacity, held {}",
            ring.free_slots()
        );
        assert_eq!(
            ring.free_slots(),
            2,
            "the ring fills exactly to its capacity"
        );
    }

    #[test]
    fn a_zero_capacity_ring_reuses_nothing() {
        let ring = ReadbackRing::with_capacity(0);
        ring.push_slot(placeholder(4, 4));
        assert_eq!(ring.free_slots(), 0);
    }

    #[test]
    fn clearing_releases_every_slot() {
        let ring = ReadbackRing::with_capacity(4);
        ring.push_slot(placeholder(4, 4));
        assert_eq!(ring.free_slots(), 1);
        ring.clear();
        assert_eq!(ring.free_slots(), 0);
    }

    #[test]
    fn the_default_capacity_is_bounded() {
        let ring = ReadbackRing::new();
        for _ in 0..READBACK_RING_CAPACITY + 10 {
            ring.push_slot(placeholder(4, 4));
        }
        assert!(ring.free_slots() <= READBACK_RING_CAPACITY);
    }

    #[test]
    fn row_pitch_respects_format_and_alignment() {
        assert_eq!(row_pitch_for_format(40, wgpu::TextureFormat::Rgba8UnormSrgb), Some(256));
        assert_eq!(row_pitch_for_format(40, wgpu::TextureFormat::Rgba16Float), Some(512));
        assert_eq!(row_pitch_for_format(u32::MAX, wgpu::TextureFormat::Rgba16Float), None);
    }
}
