//! Two-key diff harness for cache identity drift.
//!
//! `log_projection_digest` writes, per chunk, a field-by-field digest of
//! the projection the key is computed from: geometry, counts, per-clip
//! canonical hashes, font list hash, asset fingerprint summary. The bake
//! path and the rebuild path both call [`projection_for`], so their logs
//! are directly comparable: identical digests mean identical keys.
//!
//! Gated on `OCTAVIUS_CACHE_KEYDIFF=1` — production runs pay one env
//! check per projection (rebuilds are rare; bakes are per-chunk).

use octavius_preview_cache::canonical::{sha256_hex, CanonicalWriter};
use octavius_preview_cache::deps::ChunkProjection;
use octavius_preview_cache::time::FrameRange;

fn enabled() -> bool {
    static ONCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| {
        std::env::var("OCTAVIUS_CACHE_KEYDIFF").as_deref() == Ok("1")
    })
}

fn hash_of<F: FnOnce(&mut CanonicalWriter) -> Result<(), octavius_preview_cache::error::PreviewError>>(
    f: F,
) -> String {
    let mut w = CanonicalWriter::with_capacity(4096);
    match f(&mut w) {
        Ok(()) => sha256_hex(w.as_slice()),
        Err(_) => "sha-error".to_string(),
    }
}

/// Log the digest fields for one projection. `site` distinguishes the
/// caller ("enqueue", "bake", "rebuild", "commit-check").
pub fn log_projection_digest(site: &str, p: &ChunkProjection, frames: FrameRange) {
    if !enabled() {
        return;
    }
    let full = hash_of(|w| p.write_canonical(w));
    let fonts = hash_of(|w| {
        w.u64(p.fonts.len() as u64);
        for f in &p.fonts {
            w.str(&f.name);
            w.str(&f.post_script_name);
            w.opt_str(f.url.as_deref());
        }
        Ok(())
    });
    let mut asset_rows: Vec<String> = Vec::new();
    let mut clip_srcs: Vec<String> = Vec::new();
    for c in &p.clips {
        if let Some(src) = &c.source_path {
            clip_srcs.push(src.clone());
            if let Some(fp) = p.assets.get(src) {
                asset_rows.push(format!(
                    "{src}|{:?}|{}|{}",
                    fp.import_sha256, fp.size_bytes, fp.mtime_unix_ms
                ));
            } else {
                asset_rows.push(format!("{src}|NO-FINGERPRINT"));
            }
        }
    }
    asset_rows.sort();
    let assets_hash = hash_of(|w| {
        w.u64(asset_rows.len() as u64);
        for r in &asset_rows {
            w.str(r);
        }
        Ok(())
    });
    tracing::info!(
        target: "preview_render::keydiff",
        site = %site,
        start = frames.start_inclusive,
        end = frames.end_exclusive,
        full_hash = %full[..full.len().min(16)],
        w = p.width,
        h = p.height,
        fps_bits = p.fps.to_bits(),
        window_ms = format!("{:?}", p.time_window_ms),
        clips = p.clips.len(),
        tracks = p.tracks.len(),
        transitions = p.transitions.len(),
        fonts_len = p.fonts.len(),
        fonts_hash = %fonts[..fonts.len().min(16)],
        assets_hash = %assets_hash[..assets_hash.len().min(16)],
        asset_rows = asset_rows.len(),
        first_asset = %asset_rows.first().cloned().unwrap_or_default(),
        first_src = %clip_srcs.first().cloned().unwrap_or_default(),
        "keydiff projection digest",
    );
    // Per-clip detail hashes for the first few clips (sorted list order).
    for c in p.clips.iter().take(4) {
        let dh = hash_of(|w| w.json_map(&c.details));
        let eh = hash_of(|w| {
            w.u64(c.effects.len() as u64);
            for e in &c.effects {
                w.str(&e.id);
                w.str(&e.kind);
                w.bool(e.enabled);
                w.json_map(&e.params)?;
            }
            Ok(())
        });
        tracing::info!(
            target: "preview_render::keydiff",
            site = %site,
            start = frames.start_inclusive,
            clip = %c.id,
            details_hash = %dh[..dh.len().min(16)],
            effects_hash = %eh[..eh.len().min(16)],
            display = format!("{}..{}", c.display_from, c.display_to),
            trim = format!("{}..{}", c.trim_from, c.trim_to),
            src = %c.source_path.as_deref().unwrap_or("<none>"),
            "keydiff clip digest",
        );
    }
}
