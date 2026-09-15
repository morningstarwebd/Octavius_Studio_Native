//! Frame cache tiers — port of `preview-cache/*` invalidation rules.
//!
//! TS colors (N4): green baked / yellow cached / red uncached. Tiers stay the
//! same; storage moves from OPFS/IDB to native FS (N12/N13).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheTier {
    Baked,
    Cached,
    Uncached,
}

#[derive(Debug, Default)]
pub struct FrameCache {
    baked_up_to_ms: f64,
    cached_ranges: Vec<(f64, f64)>,
}

impl FrameCache {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn tier_at(&self, t_ms: f64) -> CacheTier {
        if t_ms <= self.baked_up_to_ms {
            CacheTier::Baked
        } else if self
            .cached_ranges
            .iter()
            .any(|(a, b)| t_ms >= *a && t_ms < *b)
        {
            CacheTier::Cached
        } else {
            CacheTier::Uncached
        }
    }
    /// TS invalidation: any clip edit drops baked/cached coverage at/after t.
    pub fn invalidate_from(&mut self, t_ms: f64) {
        self.baked_up_to_ms = self.baked_up_to_ms.min(t_ms);
        self.cached_ranges.retain(|(_, b)| *b <= t_ms);
    }
}
