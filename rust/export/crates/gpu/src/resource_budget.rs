//! gpu/resource_budget.rs — the GPU-side memory budgets.
//!
//! The GPU budget is deliberately SEPARATE from the shared preview (CPU)
//! budget:
//!
//!   * the shared preview budget (`octavius_playback::frame_cache::DEFAULT_FRAME_CACHE_BYTE_BUDGET`)
//!     bounds DECODED RGBA FRAMES and their PNG encodings — CPU memory;
//!   * this budget bounds GPU TEXTURES and MAPPED BUFFERS — VRAM.
//!
//! They are different kinds of memory in different memory spaces, with
//! different lifetimes. One shared number would let a CPU-side budget
//! silently starve the GPU side (or the reverse), and would make it
//! impossible to reason about either.
//!
//! The two budgets are deliberately NOT equal, and a test in
//! `octavius-app` (which depends on both crates) pins that they are two
//! distinct, separately-named constants.

/// The GPU-side memory budget for the "last good media" texture cache.
///
/// When a live media fetch fails, the executor HOLDS the last good texture
/// so the preview shows the previous frame instead of a black hole. Those
/// held textures are full-resolution GPU textures — 1920×1080 RGBA is
/// ~8.3 MB each — and the map used to be UNBOUNDED, so a project with many
/// sources grew VRAM without limit and never released it.
pub const GPU_MEDIA_TEXTURE_BUDGET_BYTES: usize = 256 * 1024 * 1024;

/// How many "last good media" textures to keep at most.
///
/// The hold only matters near the playhead, so a small LRU is enough: the
/// textures that are actually needed are the recently used ones.
pub const GPU_LAST_GOOD_MEDIA_MAX_ENTRIES: usize = 8;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gpu_budget_is_named_and_positive() {
        assert!(
            GPU_MEDIA_TEXTURE_BUDGET_BYTES > 0,
            "the GPU budget must be a real bound"
        );
        assert!(GPU_LAST_GOOD_MEDIA_MAX_ENTRIES > 0);
    }
}
