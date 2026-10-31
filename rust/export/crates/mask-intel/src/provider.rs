use std::collections::HashMap;
use std::sync::Arc;

use crate::error::{MaskError, MaskResult};
use crate::matte::MatteFrame;
use crate::time::MediaTime;

/// Resolves a mask asset's matte for a source timestamp. This is the single
/// seam between the renderer and whichever backend produced the mattes
/// (segmentation, tracking, imported sequence, disk cache).
pub trait MatteFrameProvider: Send + Sync {
    fn get_matte(&self, set_id: &str, pts: MediaTime) -> MaskResult<Option<Arc<MatteFrame>>>;

    /// Fail fast when a set this provider claims to own cannot be served.
    /// Export calls this once before rendering; providers that resolve lazily
    /// keep the default (no-op).
    fn validate(&self) -> MaskResult<()> {
        Ok(())
    }
}

/// In-memory provider used by tests, the interactive selection session (before
/// anything is persisted) and small clips. Keyed by quantized microseconds.
#[derive(Default)]
pub struct InMemoryMatteProvider {
    sets: HashMap<String, HashMap<i64, Arc<MatteFrame>>>,
}

impl InMemoryMatteProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, set_id: impl Into<String>, frame: MatteFrame) {
        let key = frame.pts.micros();
        self.sets
            .entry(set_id.into())
            .or_default()
            .insert(key, Arc::new(frame));
    }

    pub fn insert_arc(&mut self, set_id: impl Into<String>, frame: Arc<MatteFrame>) {
        let key = frame.pts.micros();
        self.sets
            .entry(set_id.into())
            .or_default()
            .insert(key, frame);
    }

    /// Number of stored frames for a set.
    pub fn len(&self, set_id: &str) -> usize {
        self.sets.get(set_id).map(|m| m.len()).unwrap_or(0)
    }

    pub fn is_empty(&self, set_id: &str) -> bool {
        self.len(set_id) == 0
    }

    /// Exact lookup with a 1 ms nearest-frame fallback, so rational time bases
    /// that quantize a frame differently still resolve.
    pub fn get_nearest(
        &self,
        set_id: &str,
        pts: MediaTime,
        tolerance_us: i64,
    ) -> Option<Arc<MatteFrame>> {
        let frames = self.sets.get(set_id)?;
        let target = pts.micros();
        if let Some(exact) = frames.get(&target) {
            return Some(Arc::clone(exact));
        }
        frames
            .iter()
            .filter(|(k, _)| (**k - target).abs() <= tolerance_us)
            .min_by_key(|(k, _)| (**k - target).abs())
            .map(|(_, v)| Arc::clone(v))
    }
}

impl MatteFrameProvider for InMemoryMatteProvider {
    fn get_matte(&self, set_id: &str, pts: MediaTime) -> MaskResult<Option<Arc<MatteFrame>>> {
        if !self.sets.contains_key(set_id) {
            return Err(MaskError::UnknownMatteSet(set_id.to_string()));
        }
        Ok(self.get_nearest(set_id, pts, 1_000))
    }
}
