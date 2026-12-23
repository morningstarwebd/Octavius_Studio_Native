//! Dedicated canonical (16-bit RGBA) streaming session.
//!
//! One private FFmpeg child per provider serves every high-bit-depth canonical
//! request. It is deliberately NOT part of the live window pool: a canonical
//! request can never reuse, reposition or drain an 8-bit live window, and the
//! live path never observes this child. The buffer is byte-bounded
//! ([`canonical_stream_capacity`]) and frames are integer 16-bit RGBA
//! (`rgba64le`, straight alpha) at the SOURCE geometry, matching the former
//! one-shot high-precision decode's output exactly while paying process
//! startup once instead of once per frame.
//!
//! The reader assigns synthetic PTS anchored at the seek target (the same
//! contract as every streaming child), so frames are consumed in FIFO order
//! and a target is served only from a window that covers it.

use anyhow::{anyhow, Result};

use crate::VideoFrame;

use super::types::*;

impl StreamingVideoProvider {
    /// A canonical frame at `target_ms` from the dedicated 16-bit stream.
    ///
    /// Reuses the child while it covers the target, repositions (kill +
    /// respawn at the target) otherwise, discards stale fronts, and never
    /// blocks another consumer: the live window pool is untouched.
    pub(crate) fn canonical_stream_frame(&self, target_ms: f64) -> Result<VideoFrame> {
        let mut slot = self.canonical_stream.lock().unwrap();
        let fd = self.frame_duration_ms();
        // Reuse only a live child that covers the target. A momentarily EMPTY
        // buffer is not a reason to replace: the reader is producing into it.
        let mut replace = true;
        if let Some(stream) = slot.as_ref() {
            let dead = *stream.shared.dead.lock().unwrap();
            if !dead && Self::shared_covers(&stream.shared, target_ms, fd) {
                replace = false;
            }
        }
        if replace {
            if let Some(mut old) = slot.take() {
                Self::kill_stream(&mut old);
            }
            if self.cancel_requested() {
                return Err(crate::preview_cancel_error());
            }
            *slot = Some(self.spawn_canonical_stream(target_ms)?);
        }
        let shared = std::sync::Arc::clone(&slot.as_ref().expect("stream present").shared);

        let deadline = std::time::Instant::now() + STREAM_READ_TIMEOUT;
        Self::await_canonical_frame(
            &shared,
            target_ms,
            fd,
            deadline,
            &|| self.cancel_requested(),
            &|| {},
        )
    }

    /// Wait loop for one canonical frame: take a due frame, else park.
    ///
    /// Extracted verbatim from [`Self::canonical_stream_frame`] so the
    /// waiting behaviour is testable against a hand-built `Shared`
    /// without spawning the FFmpeg child. `cancelled` is the provider's
    /// own cancel predicate in production; `on_park` is a no-op in
    /// production and a park counter/signal in tests. Neither changes
    /// the take/park/deadline semantics.
    pub(crate) fn await_canonical_frame(
        shared: &std::sync::Arc<Shared>,
        target_ms: f64,
        fd: f64,
        deadline: std::time::Instant,
        cancelled: &dyn Fn() -> bool,
        on_park: &dyn Fn(),
    ) -> Result<VideoFrame> {
        loop {
            if cancelled() {
                return Err(crate::preview_cancel_error());
            }
            if *shared.dead.lock().unwrap() {
                return Err(anyhow!("canonical stream child died before the target frame"));
            }
            if let Some(frame) = Self::take_canonical_frame(shared, target_ms, fd) {
                return Ok(frame);
            }
            if std::time::Instant::now() >= deadline {
                return Err(anyhow!("canonical stream read timed out"));
            }
            // Park whenever no due frame was taken — including when the
            // buffer holds only a FUTURE frame (front PTS beyond
            // target + fd): re-checking immediately would spin on the
            // lock until the deadline. The reader notify_all()s on every
            // push (process.rs), so a due frame wakes us promptly; the
            // 10 ms slice bounds the cancel/dead/deadline re-checks at
            // loop top. Same park-in-slices pattern as provider.rs.
            on_park();
            let buf = shared.buf.lock().unwrap();
            let _ = shared
                .cvar
                .wait_timeout(buf, std::time::Duration::from_millis(10));
        }
    }

    /// Pop the frame due for `target_ms`, discarding stale fronts.
    ///
    /// Due = front PTS inside `[target − 1.5·fd, target + fd]`. The upper bound
    /// keeps a future frame from being served for an earlier target; the lower
    /// discards frames the request has already passed.
    fn take_canonical_frame(
        shared: &std::sync::Arc<Shared>,
        target_ms: f64,
        fd: f64,
    ) -> Option<VideoFrame> {
        let mut freed = false;
        let mut buf = shared.buf.lock().unwrap();
        while buf.front().is_some_and(|f| f.pts_ms < target_ms - fd * 1.5) {
            if let Some(old) = buf.pop_front() {
                let mut pool = shared.free_buffers.lock().unwrap();
                if pool.len() < PREFETCH_CAP {
                    pool.push(old.data);
                }
                freed = true;
            }
        }
        let due = buf
            .front()
            .is_some_and(|f| f.pts_ms >= target_ms - fd * 1.5 && f.pts_ms <= target_ms + fd);
        let frame = if due {
            let frame = buf.pop_front();
            freed = true;
            if let Some(f) = &frame {
                *shared.last_served_ms.lock().unwrap() = f.pts_ms;
                *shared.served_count.lock().unwrap() += 1;
            }
            frame
        } else {
            None
        };
        drop(buf);
        if freed {
            // Wake a reader blocked on queue space: without this the child
            // fills the queue once and never produces again.
            shared.cvar.notify_all();
        }
        frame
    }

    /// Byte-bounded queue depth of the dedicated canonical stream.
    pub fn canonical_stream_capacity_bytes(&self) -> usize {
        let frame_bytes = self.width as usize
            * self.height as usize
            * StreamPixelFormat::Rgba16.bytes_per_pixel();
        canonical_stream_capacity(frame_bytes)
    }
}
