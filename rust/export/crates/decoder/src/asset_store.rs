use super::*;
use anyhow::Result;
use ner_protocol::snapshot::ExportSnapshot;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

// ─── Canonical media-source resolution ───────────────────────────────────────
//
// One `details.src` string (+ optional `details.nativePath`) → one real file.
// This is the export runtime's equivalent of the preview's
// `octavius_media::resolve_clip_media`: every native consumer (video
// providers, audio mixer, thumbnail reads) must agree about the same
// project, or a clip can render but stay silent — or play but render black.
//
// Resolution order:
// 1. `nativePath` — the shell's own record of the stored file. Absolute,
//    needs no URL decoding, tried first.
// 2. Tauri asset-protocol URLs (`http(s)://asset.localhost/…`,
//    `asset://localhost/…`) — what native import writes into `details.src`.
// 3. `runtime://sha256:` content-addressed assets, with extension probing.
// 4. Plain `file://` URLs.
// 5. Paths: absolute as-is, relative against `assets_dir` (the export
//    equivalent of the preview's relative-`src` base).
// 6. The reference's bare file name inside `assets_dir` — the last resort
//    for a stored asset whose URL lost its path upstream.
//
// Anything else (notably `blob:`) is honestly unresolvable: `None`, never a
// fabricated path.

/// Decode a Tauri asset-protocol URL back to the file it points at.
pub(crate) fn decode_asset_url(src: &str) -> Option<PathBuf> {
    for prefix in [
        "http://asset.localhost/",
        "https://asset.localhost/",
        "asset://localhost/",
    ] {
        if let Some(rest) = src.strip_prefix(prefix) {
            // The query/fragment is protocol scope, never part of the path.
            let without_query = rest.split(['?', '#']).next().unwrap_or(rest);
            let decoded = percent_decode(without_query);
            return Some(normalize_decoded_path(&decoded));
        }
    }
    None
}

/// Percent-decode a URL path segment (`%5C` → `\`, `%20` → ` `).
/// Total: a malformed escape passes through verbatim — the caller's contract
/// is "the best path you can", and existence is checked by the caller.
pub(crate) fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Tidy a decoded URL path: on Windows an asset URL decodes to `/C:/x/y`
/// when the encoder kept a leading slash, which must be dropped before a
/// drive letter for the path to be usable.
pub(crate) fn normalize_decoded_path(decoded: &str) -> PathBuf {
    let trimmed = decoded.trim_start_matches(['/', '\\']);
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        return PathBuf::from(trimmed);
    }
    if decoded.starts_with('/') && !trimmed.is_empty() {
        return PathBuf::from(format!("/{trimmed}"));
    }
    PathBuf::from(trimmed)
}

/// The trailing file name of a media reference, query/fragment stripped.
pub(crate) fn reference_file_name(src: &str) -> Option<String> {
    let without_query = src.split(['?', '#']).next().unwrap_or(src);
    let decoded = percent_decode(without_query);
    let name = decoded
        .rsplit(['/', '\\'])
        .find(|segment| !segment.is_empty())?;
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

pub(crate) fn probe_runtime_path(assets_dir: &Path, hash: &str) -> Option<PathBuf> {
    let bare = assets_dir.join(hash);
    if bare.is_file() {
        return Some(bare);
    }
    for ext in formats::all_extensions() {
        let with_ext = assets_dir.join(format!("{hash}.{ext}"));
        if with_ext.is_file() {
            return Some(with_ext);
        }
    }
    None
}

/// Resolve one media reference to a real file on disk.
///
/// `native_path` is the clip's `details.nativePath` when present; `src` is
/// `details.src`; `assets_dir` is the fallback base for relative references.
/// Returns `None` when nothing names an existing file — the caller must fail
/// loudly (export) or degrade explicitly (preview), never invent pixels.
pub fn resolve_media_path(
    src: &str,
    native_path: Option<&str>,
    assets_dir: &Path,
) -> Option<PathBuf> {
    // 1. The shell's own record wins outright.
    if let Some(candidate) = native_path.map(str::trim).filter(|s| !s.is_empty()) {
        let path = PathBuf::from(candidate);
        if path.is_file() {
            return Some(path);
        }
        // A dead nativePath names a moved/deleted file — that is a different
        // problem from a bad URL, so do NOT silently downgrade to `src`.
        return None;
    }

    let trimmed = src.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 2. Tauri asset protocol (what native import writes into `src`).
    if let Some(candidate) = decode_asset_url(trimmed) {
        if candidate.is_file() {
            return Some(candidate);
        }
        // Fall through to the basename rescue before giving up: a scope or
        // token failure upstream can mangle the URL path while the stored
        // file itself is intact.
    }

    // 3. Content-addressed export-runtime assets.
    if let Some(hash) = trimmed.strip_prefix("runtime://sha256:") {
        return probe_runtime_path(assets_dir, hash);
    }

    // 4. Plain file URL.
    if let Some(rest) = trimmed.strip_prefix("file://") {
        let candidate = normalize_decoded_path(&percent_decode(rest));
        if candidate.is_file() {
            return Some(candidate);
        }
        return None;
    }

    // 5. A path already: absolute as-is, relative against the assets dir.
    // `blob:` and other webview-only schemes land here and correctly fail.
    let as_path = PathBuf::from(trimmed);
    let candidate = if as_path.is_absolute() {
        as_path
    } else {
        assets_dir.join(&as_path)
    };
    if candidate.is_file() {
        return Some(candidate);
    }

    // 6. Last resort: the bare file name inside the assets dir.
    if let Some(name) = reference_file_name(trimmed) {
        let candidate = assets_dir.join(&name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

// ─── AssetStore ──────────────────────────────────────────────────────────────

pub struct AssetStore {
    assets_dir: PathBuf,
    resolved_paths: HashMap<String, PathBuf>,
    providers: HashMap<String, Arc<dyn FrameProvider>>,
}

impl AssetStore {
    pub fn new(assets_dir: PathBuf) -> Self {
        Self {
            assets_dir,
            resolved_paths: HashMap::new(),
            providers: HashMap::new(),
        }
    }

    pub fn resolve_path(&self, src: &str) -> Option<PathBuf> {
        if let Some(p) = self.resolved_paths.get(src) {
            return Some(p.clone());
        }
        // One interpretation shared by video providers, audio reads and the
        // preloader below — see `resolve_media_path`. In particular this now
        // understands the Tauri asset-protocol URLs native import writes into
        // `details.src`, which previously resolved to `None` here and rendered
        // every natively-imported clip as transparent export footage.
        resolve_media_path(src, None, &self.assets_dir)
    }

    pub async fn get_provider(&mut self, src: &str) -> Result<Arc<dyn FrameProvider>> {
        if let Some(p) = self.providers.get(src) {
            tracing::info!("[ASSET_PROVIDER] uri={} lookup=true cached=true", src);
            return Ok(p.clone());
        }
        let provider = self.open_provider(src).await?;
        self.providers.insert(src.to_string(), provider.clone());
        Ok(provider)
    }

    /// Open a NEW provider instance for `src`, bypassing the per-source cache.
    ///
    /// The cache holds ONE provider per source. Two clips of the same file
    /// that CONFLICT — they can be live at the same instant and need
    /// different source positions — must not share a decoder cursor, so the
    /// second cursor needs its OWN instance. Sharing one is the failure mode
    /// where each clip's fetch moves the other's cursor and a frame is
    /// published from the wrong source timestamp.
    ///
    /// The allocation itself lives in `ner_evaluation::cursor_slots`, so the
    /// desktop preview and the export cannot disagree about which clips
    /// conflict.
    pub async fn open_provider(&mut self, src: &str) -> Result<Arc<dyn FrameProvider>> {
        let resolved = self.resolve_path(src);
        match &resolved {
            Some(path) => {
                let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
                tracing::info!(
                    "[ASSET_PROVIDER] uri={} lookup=true resolved={:?} exists=true size={}",
                    src,
                    path,
                    size
                );
            }
            None => {
                tracing::warn!(
                    "[ASSET_PROVIDER] uri={} lookup=true resolved=None exists=false",
                    src
                );
            }
        }
        let path = resolved.ok_or_else(|| anyhow::anyhow!("Asset not found: {}", src))?;
        let (class, detected_by) = formats::class_for_path_or_content(&path);
        // An extension decides only WHICH decoder to try first. Anything that is
        // not a still picture goes to the video stack, which is ffmpeg and
        // therefore decodes every container in the registry — `ts`, `mxf`,
        // `flv`, `wmv`, `asf`, `vob`, `ogv`, `dv`, `3gp`, `y4m` and anything a
        // future ffmpeg adds. There is deliberately no rejection arm left: an
        // unrecognised file is one ffmpeg error message instead of a hardcoded
        // list that would have to be edited every time a format is added.
        // Video goes through the persistent streaming decoder — the SAME
        // provider the preview renders with. The one-shot `VideoProvider`
        // spawns ffmpeg per requested frame, and with a multi-second GOP each
        // spawn re-decodes up to the whole GOP before the target frame: that
        // is what made a few hundred export frames take minutes. The
        // streaming provider keeps one child, reads forward, and seeks by
        // restart, so sequential export requests cost a frame read each.
        //
        // `open_blocking_with_timeout` only probes (ffprobe); the decode
        // child starts lazily on the first `get_frame`.
        let provider: Arc<dyn FrameProvider> = match class {
            MediaClass::Image => Arc::new(ImageProvider::open(&path)?),
            _ => {
                let probe = tokio::task::spawn_blocking({
                    let path = path.clone();
                    move || {
                        StreamingVideoProvider::open_blocking_with_timeout(
                            &path,
                            crate::FFMPEG_PROBE_TIMEOUT,
                        )
                    }
                })
                .await
                .map_err(|e| anyhow::anyhow!("video probe task failed: {e}"))??;
                Arc::new(probe)
            }
        };
        tracing::info!(
            "[ASSET_PROVIDER] uri={} provider_created=true class={} detected_by={}",
            src,
            class.as_str(),
            detected_by.as_str()
        );
        Ok(provider)
    }

    pub fn get_audio_provider(&self, src: &str) -> Result<AudioProvider> {
        let path = self
            .resolve_path(src)
            .ok_or_else(|| anyhow::anyhow!("Audio asset not found: {}", src))?;
        AudioProvider::open(&path)
    }

    pub fn has_asset(&self, src: &str) -> bool {
        self.resolve_path(src).is_some()
    }

    pub fn preload_paths(&mut self, snapshot: &ExportSnapshot) {
        for clip in &snapshot.clips {
            let Some(src) = clip.details.get("src").and_then(|s| s.as_str()) else {
                continue;
            };
            // `nativePath` is the shell's canonical record and wins outright:
            // the resolver must never need URL decoding when it already holds
            // a real path (and must not downgrade a dead one to `src`).
            let native = clip
                .details
                .get("nativePath")
                .or_else(|| clip.details.get("native_path"))
                .and_then(|v| v.as_str());
            if let Some(p) = resolve_media_path(src, native, &self.assets_dir) {
                self.resolved_paths.insert(src.to_string(), p);
            }
        }
    }
}

impl Default for AssetStore {
    fn default() -> Self {
        Self::new(PathBuf::from("."))
    }
}
