//! Canonical media-source resolution: one `details.src` string -> one real
//! file on disk.
//!
//! WHY THIS IS SHARED
//! ------------------
//! A clip's `details.src` is written once (at import/drop) and then read by
//! several independent native consumers:
//!
//! * the preview frame providers (`ner_decoder`), keyed by `media.src`;
//! * the audio mixer (`ner_audio`), which joins `src` against an assets dir;
//! * the thumbnail extractor, which looks up the asset's `native_path`.
//!
//! If each of them interpreted `src` its own way they would disagree about the
//! same project — which is exactly how a clip can render but stay silent, or
//! play but render black. This module is the single interpretation.
//!
//! WHAT A `src` MAY BE
//! -------------------
//! The UI is a webview, so it can only put something loadable in a `<video>`
//! into `src` — historically a `blob:` object URL, and in native mode a Tauri
//! **asset-protocol URL** produced by `convertFileSrc`. Rust, on the other
//! hand, needs a path. Rather than maintain two parallel fields that can drift,
//! `src` holds the asset URL in the shell and this function decodes it back to
//! the file it points at. Every supported form:
//!
//! | form | meaning |
//! |---|---|
//! | `http(s)://asset.localhost/<enc>` | Tauri asset protocol (Windows) |
//! | `asset://localhost/<enc>` | Tauri asset protocol (macOS/Linux) |
//! | `file:///C:/x/y.mp4` | plain file URL |
//! | `runtime://sha256:<hash>` | export-runtime content-addressed asset |
//! | `C:\x\y.mp4`, `/x/y.mp4` | already a path |
//! | `clip.mp4` | relative to the assets dir |
//!
//! Anything else — notably `blob:` — is honestly unresolvable and returns
//! `None`, so the caller degrades loudly instead of rendering a fake frame.

use std::path::{Path, PathBuf};

/// Extensions probed when a `runtime://sha256:` reference has no extension.
const RUNTIME_EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "mp4", "mov", "avi", "mkv", "webm"];

/// Percent-decode a URL path segment (`%5C` -> `\`, `%20` -> ` `).
///
/// Deliberately total: a malformed escape is passed through verbatim rather
/// than producing an error, because the caller's contract is "give me the best
/// path you can" and a mangled-but-close path still resolves for a real file
/// in the common case.
fn percent_decode(input: &str) -> String {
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

/// Strip an asset-protocol wrapper (`scheme://host/`) from `src`, if present.
///
/// Returns the decoded path when `src` IS an asset URL, else `None` so the
/// caller can keep looking. Matching is on the host, not just the scheme: a
/// bare `http://example.com/x.mp4` is a remote URL, not a local asset, and
/// must not be turned into a path.
fn decode_asset_url(src: &str) -> Option<String> {
    for prefix in [
        "http://asset.localhost/",
        "https://asset.localhost/",
        "asset://localhost/",
    ] {
        if let Some(rest) = src.strip_prefix(prefix) {
            return Some(percent_decode(rest));
        }
    }
    None
}

/// Resolve one `details.src` value to a real file.
///
/// `assets_dir` is the fallback base for relative references (the shell's
/// working directory by default). Absolute references ignore it, exactly like
/// `Path::join` does.
///
/// Returns `None` when the reference cannot name a file that exists — never a
/// synthetic path. A caller that gets `None` must degrade explicitly (Lock 7),
/// not paint a placeholder.
pub fn resolve_media_source(src: &str, assets_dir: &Path) -> Option<PathBuf> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 1. Tauri asset protocol (what the shell writes into `src`).
    if let Some(decoded) = decode_asset_url(trimmed) {
        let candidate = normalize_path(&decoded);
        if candidate.is_file() {
            return Some(candidate);
        }
        return None;
    }

    // 2. Content-addressed export-runtime assets.
    if let Some(hash) = trimmed.strip_prefix("runtime://sha256:") {
        let bare = assets_dir.join(hash);
        if bare.is_file() {
            return Some(bare);
        }
        for ext in RUNTIME_EXTENSIONS {
            let with_ext = assets_dir.join(format!("{hash}.{ext}"));
            if with_ext.is_file() {
                return Some(with_ext);
            }
        }
        return None;
    }

    // 3. Plain file URL.
    if let Some(rest) = trimmed.strip_prefix("file://") {
        let decoded = percent_decode(rest);
        let candidate = normalize_path(&decoded);
        return candidate.is_file().then_some(candidate);
    }

    // 4. A path already (absolute or relative to the assets dir).
    //
    // `blob:` and other webview-only schemes land here and correctly fail: they
    // name an in-memory object in the webview, which no native reader can open.
    let as_path = PathBuf::from(trimmed);
    let candidate = if as_path.is_absolute() {
        as_path
    } else {
        assets_dir.join(as_path)
    };
    candidate.is_file().then_some(candidate)
}

/// Tidy a decoded URL path into a filesystem path.
///
/// On Windows an asset URL decodes to `/C:/x/y.mp4` when the encoder kept a
/// leading slash, which `PathBuf` would treat as a rooted path with a bogus
/// first component. Dropping the slash before a drive letter is what makes the
/// decoded string usable.
fn normalize_path(decoded: &str) -> PathBuf {
    let trimmed = decoded.trim_start_matches(['/', '\\']);
    let bytes = trimmed.as_bytes();
    let has_drive_prefix = bytes.len() >= 2 && bytes[1] == b':';
    if has_drive_prefix && !PathBuf::from(trimmed).is_absolute() {
        // Windows `Path::is_absolute` requires a prefix; `C:/x` has one, so
        // this branch is only the odd `c:x` shape. Keep it explicit anyway.
        return PathBuf::from(trimmed);
    }
    if has_drive_prefix {
        return PathBuf::from(trimmed);
    }
    // Non-drive input: restore the leading separator the trim removed, unless
    // the result is a bare relative name.
    if decoded.starts_with('/') && !trimmed.is_empty() {
        return PathBuf::from(format!("/{trimmed}"));
    }
    PathBuf::from(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path) {
        std::fs::write(path, b"x").unwrap();
    }

    /// The shell writes an asset-protocol URL into `details.src` so the webview
    /// can load it; Rust must decode that back to the very same file. This is
    /// the round trip the whole native preview depends on.
    #[test]
    fn asset_protocol_url_round_trips_to_its_file() {
        let dir = tmp_dir("octavius-src-asset-url");
        let file = dir.join("clip.mp4");
        touch(&file);

        let path_str = file.to_string_lossy().to_string();
        // Exactly what Tauri's convertFileSrc produces: the path is
        // percent-encoded wholesale (so `\` -> %5C and `:` -> %3A on Windows).
        let encoded: String = path_str
            .bytes()
            .map(|b| {
                let c = b as char;
                if c.is_ascii_alphanumeric() || "-_.!~*'()".contains(c) {
                    c.to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect();

        for url in [
            format!("http://asset.localhost/{encoded}"),
            format!("https://asset.localhost/{encoded}"),
            format!("asset://localhost/{encoded}"),
        ] {
            let resolved = resolve_media_source(&url, Path::new("."))
                .unwrap_or_else(|| panic!("must resolve {url}"));
            assert_eq!(
                resolved.canonicalize().unwrap(),
                file.canonicalize().unwrap(),
                "asset URL must decode to the exact file"
            );
        }
    }

    /// An absolute path is the canonical native identity and must resolve
    /// without any assets dir involvement.
    #[test]
    fn absolute_path_resolves_directly() {
        let dir = tmp_dir("octavius-src-absolute");
        let file = dir.join("plain.mp4");
        touch(&file);

        let resolved = resolve_media_source(&file.to_string_lossy(), Path::new("Z:/nope"))
            .expect("absolute path must resolve");
        assert_eq!(
            resolved.canonicalize().unwrap(),
            file.canonicalize().unwrap()
        );
    }

    /// A relative reference resolves against the assets dir — the audio
    /// mixer's contract.
    #[test]
    fn relative_path_resolves_against_the_assets_dir() {
        let dir = tmp_dir("octavius-src-relative");
        touch(&dir.join("rel.mp4"));

        let resolved =
            resolve_media_source("rel.mp4", &dir).expect("relative reference must resolve");
        assert_eq!(
            resolved.canonicalize().unwrap(),
            dir.join("rel.mp4").canonicalize().unwrap()
        );
    }

    #[test]
    fn runtime_sha256_resolves_with_extension_probing() {
        let dir = tmp_dir("octavius-src-runtime");
        let hash = "abc123";
        touch(&dir.join(format!("{hash}.png")));

        let resolved = resolve_media_source(&format!("runtime://sha256:{hash}"), &dir)
            .expect("content-addressed asset must resolve");
        assert!(resolved.to_string_lossy().ends_with("abc123.png"));
    }

    /// `blob:` cannot be opened by any native reader. Returning `None` is the
    /// honest answer — a fabricated path here is how a black frame becomes
    /// indistinguishable from a real one.
    #[test]
    fn webview_only_schemes_are_unresolvable_not_guessed() {
        assert!(resolve_media_source("blob:http://localhost/abc-def", Path::new(".")).is_none());
        assert!(resolve_media_source("https://example.com/remote.mp4", Path::new(".")).is_none());
        assert!(resolve_media_source("", Path::new(".")).is_none());
        assert!(resolve_media_source("   ", Path::new(".")).is_none());
    }

    #[test]
    fn missing_file_is_unresolvable() {
        assert!(resolve_media_source("definitely/not/here.mp4", Path::new(".")).is_none());
        assert!(resolve_media_source(
            "http://asset.localhost/D%3A%5Cnope%5Cgone.mp4",
            Path::new(".")
        )
        .is_none());
    }
}
