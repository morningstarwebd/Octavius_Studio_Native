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
///
/// Content-addressed assets are stored under their bare hash, so resolving one
/// means finding which extension it was written with. This probes the whole
/// canonical registry rather than a hand-kept shortlist, which is what lets a
/// content-addressed `.mxf` or `.wma` resolve at all.
fn runtime_extensions() -> &'static [&'static str] {
    use std::sync::OnceLock;
    static CACHE: OnceLock<Vec<&'static str>> = OnceLock::new();
    CACHE
        .get_or_init(ner_decoder::formats::all_extensions)
        .as_slice()
}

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
        for ext in runtime_extensions() {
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

/// True when `resolve_media_source(src, dir)` joins `src` with `assets_dir`
/// (case 2 and case 4 with a relative path): the reference means a DIFFERENT
/// file under a different asset base, so any decoded state opened for it is
/// bound to the base it was opened against. False for base-independent
/// references (asset URLs, `file://` URLs, absolute paths) — those name the
/// same file regardless of the active project scope.
///
/// Outputs the same result as the four arms of [`resolve_media_source`] on
/// use — callers couple this to caching decisions for sources keyed by the
/// raw `src` string.
pub fn src_resolved_against_assets_dir(src: &str) -> bool {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return false;
    }
    if decode_asset_url(trimmed).is_some() {
        return false;
    }
    // runtime:// joins the stored hash onto the assets dir.
    if trimmed.starts_with("runtime://sha256:") {
        return true;
    }
    if trimmed.starts_with("file://") {
        return false;
    }
    !PathBuf::from(trimmed).is_absolute()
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

/// Contain a native asset read inside the project assets dir.
///
/// A waveform/meter reader must open the SAME file the mixer resolves, but it
/// must never become an arbitrary file reader: `native_path` is canonicalized
/// (resolving `..`, symlinks and drive-letter spellings) and must land inside
/// `assets_dir`, and the target must be a file. Every rejection names its
/// cause, so a silent waveform stays diagnosable instead of becoming a 403
/// the UI cannot see.
pub fn contain_native_asset(native_path: &str, assets_dir: &Path) -> Result<PathBuf, String> {
    let trimmed = native_path.trim();
    if trimmed.is_empty() {
        return Err("no nativePath to read".to_string());
    }
    let candidate = PathBuf::from(trimmed);
    // A stored native path is absolute; a relative one is a caller bug, and
    // joining it against the assets dir here would bless path games.
    if !candidate.is_absolute() {
        return Err(format!("nativePath is not absolute: {trimmed}"));
    }
    let base = assets_dir.canonicalize().map_err(|e| {
        format!(
            "project assets dir is unreadable ({}): {e}",
            assets_dir.display()
        )
    })?;
    let resolved = candidate
        .canonicalize()
        .map_err(|_| format!("nativePath does not name a file: {trimmed}"))?;
    if !resolved.starts_with(&base) {
        return Err(format!(
            "nativePath escapes the project assets dir ({}): {trimmed}",
            assets_dir.display()
        ));
    }
    if !resolved.is_file() {
        return Err(format!("nativePath does not name a file: {trimmed}"));
    }
    Ok(resolved)
}

/// The outcome of resolving one clip's media reference natively.
///
/// Carries the failure reason as well as the success, because a native reader
/// that cannot open a file must be able to SAY so. The alternative — returning
/// a bare `Option` — is what made "renders but is silent" possible: a clip whose
/// `src` stayed a browser URL resolved to `None`, the caller carried on, and the
/// mixer produced a zero buffer that was indistinguishable from a real silence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSource {
    /// The `src` (or `nativePath`) the resolution started from, verbatim.
    pub reference: String,
    /// Which input produced the answer: `nativePath` or `src`.
    pub via: &'static str,
    /// The real file, when one was found.
    pub path: Option<PathBuf>,
    /// Why no file was found. `None` whenever `path` is `Some`.
    pub reason: Option<String>,
}

impl ResolvedSource {
    /// True when a real file was located.
    pub fn is_resolved(&self) -> bool {
        self.path.is_some()
    }
}

/// Resolve a clip's media file the way a NATIVE reader must.
///
/// [`resolve_media_source`] is the shared interpretation, but a clip carries
/// more than `src`, and the extra fields are exactly what a native reader
/// should prefer:
///
/// 1. **`nativePath`** — the shell's own record of the file it stored. This is
///    the canonical native identity and needs no URL decoding at all, so it is
///    tried first.
/// 2. **`src`** through [`resolve_media_source`] — the normal case, including
///    the Tauri asset-protocol round trip.
/// 3. **the reference's file name inside the assets dir** — the last resort for
///    a stored asset whose URL lost its path (a scope or token failure upstream
///    can leave only a name), and the shape native ingest writes.
///
/// Every step records why it was skipped, so a caller can report the real
/// cause instead of a generic failure.
pub fn resolve_clip_media(details: &serde_json::Value, assets_dir: &Path) -> ResolvedSource {
    let native_path = details
        .get("nativePath")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(candidate) = native_path {
        let path = PathBuf::from(candidate);
        let exists = path.is_file();
        return ResolvedSource {
            reference: candidate.to_string(),
            via: "nativePath",
            path: exists.then_some(path),
            reason: (!exists).then(|| "nativePath does not name a file".to_string()),
        };
    }

    let src = details
        .get("src")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or_default();
    if src.is_empty() {
        return ResolvedSource {
            reference: String::new(),
            via: "src",
            path: None,
            reason: Some("clip carries no src and no nativePath".to_string()),
        };
    }
    if let Some(path) = resolve_media_source(src, assets_dir) {
        return ResolvedSource {
            reference: src.to_string(),
            via: "src",
            path: Some(path),
            reason: None,
        };
    }

    // Last resort: the bare file name inside the assets dir. Strips any query
    // string or fragment an asset URL may carry, and percent-decodes so a
    // name-encoded URL still matches the stored file.
    if let Some(name) = reference_file_name(src) {
        let candidate = assets_dir.join(&name);
        if candidate.is_file() {
            return ResolvedSource {
                reference: src.to_string(),
                via: "assets-dir-name",
                path: Some(candidate),
                reason: None,
            };
        }
    }

    ResolvedSource {
        reference: src.to_string(),
        via: "src",
        path: None,
        reason: Some(if src.starts_with("blob:") {
            "src is a webview blob: URL — no native reader can open it".to_string()
        } else if is_asset_url(src) {
            format!(
                "src is an asset-protocol URL the native resolver could not open, and \
                 no matching file exists in the project assets dir \
                 ({})",
                assets_dir.display()
            )
        } else {
            format!(
                "src does not name a readable file, directly or in {}",
                assets_dir.display()
            )
        }),
    }
}

/// Whether `src` is one of the Tauri asset-protocol forms.
fn is_asset_url(src: &str) -> bool {
    const PREFIXES: [&str; 3] = [
        "http://asset.localhost/",
        "https://asset.localhost/",
        "asset://localhost/",
    ];
    PREFIXES.iter().any(|p| src.starts_with(p))
}

/// The trailing file name of a media reference, query/fragment stripped and
/// percent-decoded.
fn reference_file_name(src: &str) -> Option<String> {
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

    // ── Native clip resolution (the audio 403) ────────────────────────────

    fn details(pairs: &[(&str, &str)]) -> serde_json::Value {
        let mut map = serde_json::Map::new();
        for (key, value) in pairs {
            map.insert(
                (*key).to_string(),
                serde_json::Value::String((*value).to_string()),
            );
        }
        serde_json::Value::Object(map)
    }

    fn asset_url_for(path: &Path) -> String {
        let encoded: String = path
            .to_string_lossy()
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
        format!("http://asset.localhost/{encoded}")
    }

    /// The round trip the native audio mixer depends on: a stored file named by
    /// an asset URL resolves to that file, with no HTTP involved.
    #[test]
    fn an_asset_url_resolves_to_its_stored_file_for_a_native_reader() {
        let dir = tmp_dir("octavius-src-audio-asset-url");
        let wav = dir.join("clip-d99b82c16bf2b468.wav");
        touch(&wav);
        let url = asset_url_for(&wav);

        let resolved = resolve_clip_media(&details(&[("src", &url)]), &dir);
        assert!(
            resolved.is_resolved(),
            "must resolve: {:?}",
            resolved.reason
        );
        assert_eq!(resolved.via, "src");
        assert_eq!(
            resolved.path.expect("path").canonicalize().unwrap(),
            wav.canonicalize().unwrap()
        );
    }

    /// `nativePath` is the shell's own record and wins outright: a native reader
    /// should never need URL decoding when it already holds a real path.
    #[test]
    fn native_path_wins_over_a_browser_url() {
        let dir = tmp_dir("octavius-src-audio-native-path");
        let wav = dir.join("stored.wav");
        touch(&wav);
        let broken_url = "http://asset.localhost/does-not-exist.wav";

        let resolved = resolve_clip_media(
            &details(&[("src", broken_url), ("nativePath", &wav.to_string_lossy())]),
            Path::new("Z:/not-the-assets-dir"),
        );
        assert!(resolved.is_resolved());
        assert_eq!(resolved.via, "nativePath");
        assert_eq!(
            resolved.path.expect("path").canonicalize().unwrap(),
            wav.canonicalize().unwrap()
        );
    }

    /// A `nativePath` that no longer exists must be reported as such, NOT
    /// silently downgraded to a src lookup: the file was moved or deleted, and
    /// that is a different problem from a bad URL.
    #[test]
    fn a_dead_native_path_is_named_rather_than_silently_replaced() {
        let resolved = resolve_clip_media(
            &details(&[("nativePath", "Z:/gone/missing.wav"), ("src", "other.wav")]),
            Path::new("Z:/assets"),
        );
        assert!(!resolved.is_resolved());
        assert_eq!(resolved.via, "nativePath");
        let reason = resolved.reason.clone().unwrap_or_default();
        assert!(
            reason.contains("nativePath"),
            "the reason must name the field that failed: {reason}"
        );
    }

    /// When only a URL is available and it cannot be opened, a file of the same
    /// NAME in the project assets dir is the honest fallback — that is the shape
    /// native ingest stores, and it is how a native reader stops depending on
    /// the browser's asset protocol at all.
    #[test]
    fn an_unopenable_url_falls_back_to_the_stored_file_name() {
        let dir = tmp_dir("octavius-src-audio-name-fallback");
        touch(&dir.join("d99b82c16bf2b468.wav"));

        let resolved = resolve_clip_media(
            &details(&[(
                "src",
                "http://asset.localhost/some/other/prefix/d99b82c16bf2b468.wav?token=abc",
            )]),
            &dir,
        );
        assert!(
            resolved.is_resolved(),
            "must resolve: {:?}",
            resolved.reason
        );
        assert_eq!(resolved.via, "assets-dir-name");
        assert!(resolved
            .path
            .expect("path")
            .to_string_lossy()
            .ends_with("d99b82c16bf2b468.wav"));
    }

    /// Every unresolvable reference must NAME its cause. This is the property
    /// that turns "no sound" into an actionable report.
    #[test]
    fn an_unresolvable_reference_always_names_a_cause() {
        let dir = tmp_dir("octavius-src-audio-unresolvable");
        let cases: [(&[(&str, &str)], &str); 3] = [
            (&[], "no src and no nativePath"),
            (&[("src", "")], "no src and no nativePath"),
            (&[("src", "blob:http://localhost/abc")], "blob: URL"),
        ];
        for (pairs, expected) in cases {
            let resolved = resolve_clip_media(&details(pairs), &dir);
            assert!(!resolved.is_resolved());
            let reason = resolved.reason.unwrap_or_default();
            assert!(
                reason.contains(expected),
                "expected {expected:?} in {reason:?}"
            );
        }
    }

    /// An asset URL that resolves to nothing AND has no stored namesake must say
    /// so specifically, because that is the exact shape of a scope/token failure
    /// in the shell.
    #[test]
    fn an_unopenable_asset_url_names_the_assets_dir_it_looked_in() {
        let dir = tmp_dir("octavius-src-audio-403");
        let resolved = resolve_clip_media(
            &details(&[("src", "http://asset.localhost/nope.wav")]),
            &dir,
        );
        assert!(!resolved.is_resolved());
        let reason = resolved.reason.expect("reason");
        assert!(reason.contains("asset-protocol URL"), "{reason}");
        assert!(
            reason.contains(&dir.display().to_string()),
            "the reason must name the directory it searched: {reason}"
        );
    }

    // ── Native asset containment (the waveform read path) ────────────────

    /// A stored file inside the assets dir opens: the waveform reader's
    /// normal case.
    #[test]
    fn an_in_dir_native_path_is_contained() {
        let dir = tmp_dir("octavius-src-contain-ok");
        let wav = dir.join("stored.wav");
        touch(&wav);

        let contained = contain_native_asset(&wav.to_string_lossy(), &dir)
            .expect("in-dir file must be contained");
        assert_eq!(
            contained.canonicalize().unwrap(),
            wav.canonicalize().unwrap()
        );
    }

    /// `..` escapes, absolute outsiders, relatives, empties and missing files
    /// are all rejected loudly — the read path must never become an arbitrary
    /// file reader, and every rejection must name its cause.
    #[test]
    fn escapes_and_non_files_are_rejected_loudly() {
        let dir = tmp_dir("octavius-src-contain-no");
        let outside = tmp_dir("octavius-src-contain-outside");
        let outside_file = outside.join("secret.wav");
        touch(&outside_file);

        let escape = dir.join("..").join(
            outside
                .file_name()
                .expect("fixture dir has a name")
                .to_string_lossy()
                .as_ref(),
        );
        let escape = escape.join(
            outside_file
                .file_name()
                .expect("fixture has a name")
                .to_string_lossy()
                .as_ref(),
        );
        // `..` that resolves outside the dir.
        let err = contain_native_asset(&escape.to_string_lossy(), &dir).unwrap_err();
        assert!(err.contains("escapes"), "{err}");

        // Absolute path to a real file outside the dir.
        let err = contain_native_asset(&outside_file.to_string_lossy(), &dir).unwrap_err();
        assert!(err.contains("escapes"), "{err}");

        // Relative paths are a caller bug, never resolved against the dir.
        let err = contain_native_asset("stored.wav", &dir).unwrap_err();
        assert!(err.contains("not absolute"), "{err}");

        // Empty reference.
        let err = contain_native_asset("   ", &dir).unwrap_err();
        assert!(err.contains("no nativePath"), "{err}");

        // Missing file inside the dir.
        let err = contain_native_asset(&dir.join("gone.wav").to_string_lossy(), &dir).unwrap_err();
        assert!(err.contains("does not name a file"), "{err}");
    }
}
