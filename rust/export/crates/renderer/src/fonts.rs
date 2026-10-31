//! Shared font-store builder.
//!
//! Single implementation of font resolution used by BOTH the export pipeline
//! (`crates/runtime/src/job.rs`, `bake_job.rs`) and the native application's
//! interactive preview player (`octavius-playback`). Preview and export must
//! load the same fonts with the same weight/style inference, or frame parity
//! is impossible (Rule A / Phase 9 of the native program).
//!
//! Extracted verbatim from `crates/runtime/src/job.rs` — behavior unchanged:
//! canonical family matching, weight/style inference from PostScript names,
//! ETag/Last-Modified revalidating disk cache, and per-font warnings.

use std::collections::HashSet;
use std::path::Path;
use std::time::Instant;

use ner_protocol::snapshot::Font;

use crate::FontStore;

/// Typed failure for a deadline-bounded font-store build.
///
/// The build never blocks past `deadline`; the first font reached after
/// expiry aborts the whole build with the family name attached, so the caller
/// (native preview snapshot) can fall back to its cached store instead of
/// hanging Native activation on a network fetch.
#[derive(thiserror::Error, Debug)]
pub enum FontStoreTimeout {
    #[error("font store build exceeded deadline while resolving family '{family}'")]
    DeadlineExceeded { family: String },
}

/// Infer a font weight from its PostScript name (or family name) when the
/// snapshot does not carry explicit weight metadata. Fonts that follow the
/// common naming convention ("Kalam-Bold", "Inter-Light") map 1:1; anything
/// unidentifiable falls back to regular (400).
pub fn infer_font_weight(post_script_name: &str, name: &str) -> u16 {
    // Normalize first: drop spaces/hyphens so multi-word weight names
    // ("Extra Bold", "Semi-Bold") collapse to their canonical tokens
    // ("extrabold", "semibold"). Matching on the raw lowercased string let
    // unrelated substrings collide (e.g. "thin" inside "thing", or "bold"
    // inside "extrabold" resolving to the wrong weight), so we compare
    // compact tokens and order the checks most-specific first.
    let combined: String = format!("{} {}", post_script_name, name)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    if combined.contains("extrabold") || combined.contains("ultrabold") {
        800
    } else if combined.contains("black") || combined.contains("heavy") {
        900
    } else if combined.contains("semibold") || combined.contains("demibold") {
        600
    } else if combined.contains("medium") {
        500
    } else if combined.contains("extralight") || combined.contains("ultralight") {
        200
    } else if combined.contains("thin") {
        100
    } else if combined.contains("bold") {
        700
    } else if combined.contains("light") {
        300
    } else {
        400
    }
}

/// Infer the italic/oblique style from a PostScript name or family name. The
/// editor ships distinct faces ("Pacifico-BoldItalic", "Inter-Italic"); the
/// snapshot's `style` field is frequently empty, so we recover the style from
/// the asset name. Without this, every face is loaded as "regular" and the
/// rasterizer can never satisfy an italic request with a real italic file.
pub fn infer_font_style(post_script_name: &str, name: &str) -> String {
    let combined = format!("{} {}", post_script_name, name).to_lowercase();
    if combined.contains("italic") || combined.contains("oblique") {
        "italic".to_string()
    } else {
        "regular".to_string()
    }
}

/// Derive a font family from its PostScript name when the snapshot carries an
/// empty `name`. PostScript names follow the "Family-Style" convention
/// ("Pacifico-Regular", "Inter-Light"); the style suffix is stripped to
/// recover the family. Returns `None` when nothing meaningful can be derived.
pub fn infer_font_family(post_script_name: &str) -> Option<String> {
    const STYLE_SUFFIXES: &[&str] = &[
        // Combined italic/weight variants first (longest match).
        "extrabolditalic",
        "extralightitalic",
        "ultrabolditalic",
        "ultralightitalic",
        "semibolditalic",
        "semi-bolditalic",
        "demibolditalic",
        "demi-bolditalic",
        "mediumitalic",
        "lightitalic",
        "bolditalic",
        "regularitalic",
        "thinitalic",
        "blackitalic",
        "heavyitalic",
        // Plain weights.
        "extrabold",
        "extralight",
        "ultrabold",
        "ultralight",
        "semibold",
        "semi-bold",
        "demi-bold",
        "demibold",
        "medium",
        "regular",
        "bold",
        "light",
        "thin",
        "black",
        "heavy",
        "book",
        // Style.
        "italic",
        "oblique",
    ];

    let mut out = post_script_name.trim().to_string();
    loop {
        let lower = out.to_lowercase();
        let mut matched = false;
        for suffix in STYLE_SUFFIXES {
            if lower.ends_with(suffix) {
                out.truncate(out.len() - suffix.len());
                matched = true;
                break;
            }
        }
        if !matched {
            break;
        }
        while out.ends_with(['-', '_', ' ']) {
            out.pop();
        }
        if out.is_empty() {
            return None;
        }
    }
    if out.chars().any(|c| c.is_alphabetic()) {
        Some(out)
    } else {
        None
    }
}

/// Canonical family key — matching-only (see evaluation::text_renderer::canonical_family_key).
/// Shared contract: lowercase → strip style/weight suffixes (hyphen/space/underscore tolerant) → alphanumerics only.
pub fn canonical_family_key(name: &str) -> String {
    let mut out = name.trim().to_lowercase();
    const STYLE_SUFFIXES: &[&str] = &[
        "extrabolditalic",
        "extralightitalic",
        "ultrabolditalic",
        "ultralightitalic",
        "semibolditalic",
        "semi-bolditalic",
        "demibolditalic",
        "demi-bolditalic",
        "mediumitalic",
        "lightitalic",
        "bolditalic",
        "regularitalic",
        "thinitalic",
        "blackitalic",
        "heavyitalic",
        "extrabold",
        "extralight",
        "ultrabold",
        "ultralight",
        "semibold",
        "semi-bold",
        "demi-bold",
        "demibold",
        "medium",
        "regular",
        "bold",
        "light",
        "thin",
        "black",
        "heavy",
        "book",
        "italic",
        "oblique",
    ];
    loop {
        let mut matched = false;
        for suffix in STYLE_SUFFIXES {
            if out.ends_with(suffix) {
                let cut = out.len() - suffix.len();
                if cut == 0 {
                    continue;
                }
                out.truncate(cut);
                while out.ends_with(['-', '_', ' ']) {
                    out.pop();
                }
                out = out.trim().to_string();
                if out.is_empty() {
                    break;
                }
                matched = true;
                break;
            }
        }
        if !matched {
            break;
        }
    }
    out.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Stable 16-hex hash of a font URL, used as the on-disk cache key.
pub fn url_hash(url: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Load a font from the disk cache. When the cached entry carries
/// ETag/Last-Modified metadata, revalidate with a conditional GET so a CDN
/// update under the same URL invalidates the stale copy. Falls back to
/// URL-hash-only caching when no validation metadata is available.
pub fn load_cached_font(
    client: &reqwest::blocking::Client,
    url: &str,
    cache_path: &Path,
    meta_path: &Path,
) -> Option<Vec<u8>> {
    let cached = std::fs::read(cache_path).ok()?;

    let meta = std::fs::read_to_string(meta_path).unwrap_or_default();
    let mut lines = meta.lines();
    let etag = lines.next().unwrap_or("").trim().to_string();
    let last_modified = lines.next().unwrap_or("").trim().to_string();

    // No validation metadata — URL hash is the cache key.
    if etag.is_empty() && last_modified.is_empty() {
        return Some(cached);
    }

    // Conditional GET: revalidate without downloading the body when fresh.
    let mut req = client.get(url);
    if !etag.is_empty() {
        req = req.header("If-None-Match", etag);
    } else if !last_modified.is_empty() {
        req = req.header("If-Modified-Since", last_modified);
    }

    match req.send() {
        Ok(resp) => {
            if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
                Some(cached)
            } else if resp.status().is_success() {
                // Capture validation headers BEFORE consuming the response body.
                let new_etag = resp
                    .headers()
                    .get("etag")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                let new_lm = resp
                    .headers()
                    .get("last-modified")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                // Server returned an updated font — refresh the cache.
                if let Ok(bytes) = resp.bytes() {
                    let _ = std::fs::write(cache_path, &bytes);
                    let _ = std::fs::write(meta_path, format!("{}\n{}", new_etag, new_lm));
                    Some(bytes.to_vec())
                } else {
                    Some(cached)
                }
            } else {
                // Server error — fall back to the cached copy rather than failing.
                Some(cached)
            }
        }
        // Network error — fall back to the cached copy.
        Err(_) => Some(cached),
    }
}

/// Collect the canonical family keys used by text/caption clips in a
/// project state (family + per-word overrides). Shared by export, bake, and
/// preview so all three request the identical font set.
pub fn used_families_for(clips: &[ner_snapshot::Clip]) -> HashSet<String> {
    let mut used: HashSet<String> = HashSet::new();
    for clip in clips {
        if matches!(
            clip.clip_type,
            ner_snapshot::ClipType::Text | ner_snapshot::ClipType::Caption
        ) {
            if let Some(family) = clip.details.get("fontFamily").and_then(|v| v.as_str()) {
                used.insert(canonical_family_key(family));
            }
            // Per-word font family override maps: { "0": "Kalam", ... }
            if let Some(map) = clip
                .details
                .get("wordFontFamilies")
                .and_then(|v| v.as_object())
            {
                for (_, v) in map {
                    if let Some(family) = v.as_str() {
                        used.insert(canonical_family_key(family));
                    }
                }
            }
        }
    }
    used
}

/// Build a [`FontStore`] from the snapshot's font list, downloading and
/// caching ONLY the fonts referenced by text/caption clips. Blocking — call
/// from `spawn_blocking` / a worker thread, never on an async task directly.
///
/// `cache_dir` is the caller-owned font cache directory (the runtime uses
/// `temp/native-export/font-cache`; the native application uses
/// `%LOCALAPPDATA%\OctaviusStudio\cache\fonts`).
///
/// Infallible by construction: network/parse failures are warned and skipped
/// per font (a missing webfont must never fail a render). Callers with a
/// wall-clock budget must use [`build_font_store_with_deadline`] instead.
pub fn build_font_store(
    fonts: &[Font],
    used_families: &HashSet<String>,
    cache_dir: &Path,
) -> FontStore {
    build_font_store_with_deadline(
        fonts,
        used_families,
        cache_dir,
        Instant::now() + std::time::Duration::from_secs(300),
    )
    .unwrap_or_else(|e| {
        tracing::warn!(target: "native_preview", error = %e, "font store build failed");
        FontStore::new()
    })
}

/// Deadline-bounded font-store build for the interactive preview path.
///
/// The HTTP client timeout is clamped to the remaining budget and the
/// deadline is re-checked before every font that needs network or disk-cache
/// work, so this call returns at most ~one request past `deadline` instead of
/// blocking Native activation on a slow CDN. Pure metadata fonts (no URL)
/// never touch the network and cannot stall.
///
/// # Errors
///
/// Returns [`FontStoreTimeout::DeadlineExceeded`] naming the family being
/// resolved when the deadline expires first. The caller is expected to fall
/// back to its cached store (or an empty one) and keep rendering.
pub fn build_font_store_with_deadline(
    fonts: &[Font],
    used_families: &HashSet<String>,
    cache_dir: &Path,
    deadline: Instant,
) -> Result<FontStore, FontStoreTimeout> {
    tracing::debug!(
        target: "native_preview",
        font_count = fonts.len(),
        remaining_ms = deadline.saturating_duration_since(Instant::now()).as_millis() as u64,
        "font_store.start",
    );
    let mut store = FontStore::new();
    let remaining = deadline.saturating_duration_since(Instant::now());
    let http_client = reqwest::blocking::Client::builder()
        .timeout(remaining.min(std::time::Duration::from_secs(10)))
        .build()
        .unwrap_or_default();

    let _ = std::fs::create_dir_all(cache_dir);

    // Families resolved from compiled-in bytes; tracked so a snapshot that
    // lists several faces of one family loads its bytes once.
    let mut bundled_loaded: HashSet<String> = HashSet::new();

    for font in fonts {
        // Family comes from the snapshot `name`; when it is empty, recover
        // it from the PostScript name ("Pacifico-Regular" → "Pacifico").
        // Warn only when the family still cannot be resolved.
        let family = if font.name.is_empty() {
            match infer_font_family(&font.post_script_name) {
                Some(f) => f,
                None => {
                    tracing::warn!(
                        "[FONT] font has empty name and no family derivable from postScriptName '{}'",
                        font.post_script_name
                    );
                    String::new()
                }
            }
        } else {
            font.name.clone()
        };
        if family.is_empty() {
            continue;
        }

        // Skip fonts not referenced by any text/caption clip.
        // Matching uses canonical keys only — preserves original family metadata
        // for diagnostics while ensuring "AnonymousPro-Italic" matches
        // "Anonymous Pro" variants.
        let font_canon = canonical_family_key(&family);
        let is_used = used_families.iter().any(|f| font_canon == *f);
        if !is_used {
            continue;
        }

        // Bundled families render from compiled-in bytes: loading every face
        // keeps any weight/style request satisfiable regardless of which face
        // the snapshot listed, and never touches the network or disk cache.
        if let Some(faces) = ner_evaluation::text_renderer::bundled_font_faces(&family) {
            if bundled_loaded.insert(font_canon) {
                for face in faces {
                    store.load_font(&family, face.weight, face.style, face.bytes.to_vec());
                }
            }
            continue;
        }

        if let Some(ref url) = font.url {
            if !url.is_empty() {
                if Instant::now() >= deadline {
                    tracing::warn!(
                        target: "native_preview",
                        family = family.as_str(),
                        "font_store.timeout",
                    );
                    return Err(FontStoreTimeout::DeadlineExceeded { family });
                }
                // Prefer snapshot metadata (postScriptName encodes weight, e.g.
                // "Kalam-Bold"); fall back to name-based inference when the
                // metadata yields no explicit weight hint.
                let weight = infer_font_weight(&font.post_script_name, &family);
                let style = infer_font_style(&font.post_script_name, &family);

                // Check disk cache first (with ETag/Last-Modified revalidation
                // when available).
                let cache_key = url_hash(url);
                let cache_path = cache_dir.join(&cache_key);
                let meta_path = cache_dir.join(format!("{}.meta", cache_key));

                if let Some(cached_bytes) =
                    load_cached_font(&http_client, url, &cache_path, &meta_path)
                {
                    store.load_font(&family, weight, &style, cached_bytes);
                    continue;
                }

                // Cache miss — download and persist.
                match http_client.get(url).send() {
                    Ok(response) => {
                        if response.status().is_success() {
                            let etag = response
                                .headers()
                                .get("etag")
                                .and_then(|v| v.to_str().ok())
                                .unwrap_or("")
                                .to_string();
                            let last_modified = response
                                .headers()
                                .get("last-modified")
                                .and_then(|v| v.to_str().ok())
                                .unwrap_or("")
                                .to_string();
                            match response.bytes() {
                                Ok(bytes) => {
                                    store.load_font(&family, weight, &style, bytes.to_vec());
                                    let _ = std::fs::write(&cache_path, &bytes);
                                    let _ = std::fs::write(
                                        &meta_path,
                                        format!("{}\n{}", etag, last_modified),
                                    );
                                }
                                Err(e) => {
                                    tracing::warn!(
                                        "[FONT] Failed to download font bytes: {} error={}",
                                        family,
                                        e
                                    );
                                }
                            }
                        } else {
                            tracing::warn!(
                                "[FONT] Failed to download font: {} status={}",
                                family,
                                response.status()
                            );
                        }
                    }
                    Err(e) => {
                        tracing::warn!("[FONT] Failed to download font: {} error={}", family, e);
                    }
                }
            }
        }
    }
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infer_font_family_strips_weight_style_suffixes() {
        assert_eq!(
            infer_font_family("Pacifico-Regular").as_deref(),
            Some("Pacifico")
        );
        assert_eq!(infer_font_family("Roboto-Bold").as_deref(), Some("Roboto"));
        assert_eq!(infer_font_family("Inter-Light").as_deref(), Some("Inter"));
        assert_eq!(infer_font_family("Kalam-Bold").as_deref(), Some("Kalam"));
        assert_eq!(
            infer_font_family("AguafinaScript-Regular").as_deref(),
            Some("AguafinaScript")
        );
        assert_eq!(
            infer_font_family("SourceSerifPro-SemiBold").as_deref(),
            Some("SourceSerifPro")
        );
        assert_eq!(
            infer_font_family("OpenSans-ExtraBoldItalic").as_deref(),
            Some("OpenSans")
        );
        assert_eq!(infer_font_family("MyFont-Book").as_deref(), Some("MyFont"));
        // No separator and no style suffix — the name IS the family.
        assert_eq!(infer_font_family("Arial").as_deref(), Some("Arial"));
    }

    /// A deadline already past aborts before any network I/O and names the
    /// family being resolved, so the preview snapshot can fall back instead
    /// of hanging Native activation on a CDN fetch.
    #[test]
    fn font_store_with_expired_deadline_fails_fast_naming_the_family() {
        let fonts = vec![Font {
            name: "TestFamily".to_string(),
            post_script_name: "TestFamily-Regular".to_string(),
            url: Some("https://example.invalid/test-family.ttf".to_string()),
        }];
        let mut used = HashSet::new();
        used.insert(canonical_family_key("TestFamily"));
        let dir = std::env::temp_dir().join("octavius-font-deadline");
        // `FontStore` is not `Debug`, so match instead of `expect_err`.
        let err = match build_font_store_with_deadline(&fonts, &used, &dir, Instant::now()) {
            Ok(_) => panic!("an expired deadline must abort the build"),
            Err(e) => e,
        };
        assert!(
            matches!(err, FontStoreTimeout::DeadlineExceeded { .. }),
            "must be the typed timeout, got: {err:?}"
        );
        assert!(
            format!("{err}").contains("TestFamily"),
            "the error must name the family, got: {err}"
        );
    }

    #[test]
    fn infer_font_family_returns_none_when_unresolvable() {
        assert_eq!(infer_font_family(""), None);
        assert_eq!(infer_font_family("   "), None);
        assert_eq!(infer_font_family("---"), None);
    }

    #[test]
    fn weight_inference_matches_names() {
        assert_eq!(infer_font_weight("Kalam-Bold", "Kalam"), 700);
        assert_eq!(infer_font_weight("Inter-Light", "Inter"), 300);
        assert_eq!(infer_font_weight("Roboto-Regular", "Roboto"), 400);
        assert_eq!(infer_font_weight("X", "Extra Bold Thing"), 800);
    }

    #[test]
    fn style_inference_matches_names() {
        assert_eq!(infer_font_style("Inter-Italic", "Inter"), "italic");
        assert_eq!(infer_font_style("Inter", "Inter"), "regular");
    }

    #[test]
    fn canonical_key_strips_style_and_punctuates() {
        assert_eq!(canonical_family_key("Anonymous Pro"), "anonymouspro");
        assert_eq!(canonical_family_key("AnonymousPro-Italic"), "anonymouspro");
    }
}
