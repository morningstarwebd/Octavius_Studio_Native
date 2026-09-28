//! Native media fetch + import staging (GATE 10).
//!
//! Downloads a stock-media file URL server-side (https-only, public hosts,
//! content-type allowlist, 200 MiB cap mirroring `/api/research/download`)
//! into the browser download root, then hands the staged file to the SAME
//! import tail the browser-download path uses. The packaged app never needs
//! the Next download proxy.

use std::path::{Path, PathBuf};

/// Mirrors the `/api/research/download` 200 MiB bound.
pub const MAX_FETCH_BYTES: u64 = 200 * 1024 * 1024;

/// Fetch targets must be public https: the download proxy must never become
/// an SSRF vector into loopback/link-local/RFC-1918 space.
pub fn validate_fetch_url(url: &str) -> Result<(), String> {
    let lower = url.trim().to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .ok_or_else(|| "AI_MEDIA_FETCH_BLOCKED: only https URLs may be fetched".to_string())?;
    let host = rest
        .split(['/', '?', '#', ':'])
        .next()
        .unwrap_or("");
    if host.is_empty() || !host.contains('.') {
        return Err("AI_MEDIA_FETCH_BLOCKED: unresolvable host".into());
    }
    for blocked in [
        "localhost",
        "ip6-localhost",
        "0.0.0.0",
        "::1",
        "127.",
        "10.",
        "192.168.",
        "169.254.",
    ] {
        if host == blocked.trim_end_matches('.') || host.starts_with(blocked) {
            return Err("AI_MEDIA_FETCH_BLOCKED: private-network hosts are not fetchable".into());
        }
    }
    if host.starts_with("172.") {
        let second: Option<u8> = host.split('.').nth(1).and_then(|s| s.parse().ok());
        if second.map(|n| (16..=31).contains(&n)).unwrap_or(false) {
            return Err("AI_MEDIA_FETCH_BLOCKED: private-network hosts are not fetchable".into());
        }
    }
    Ok(())
}

/// Mirror of the route's content policy: media types (plus opaque
/// octet-stream, which CDNs use for binaries) pass; documents fail closed.
pub fn check_content_type(content_type: Option<&str>) -> Result<String, String> {
    let mime = content_type
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if mime.starts_with("video/")
        || mime.starts_with("image/")
        || mime.starts_with("audio/")
        || mime == "application/octet-stream"
    {
        Ok(mime)
    } else {
        Err(format!("AI_MEDIA_FETCH_BLOCKED: content type '{mime}' is not importable media"))
    }
}

/// Reject an over-limit `Content-Length` BEFORE any bytes flow.
pub fn check_content_length(len: Option<u64>) -> Result<(), String> {
    if let Some(len) = len {
        if len > MAX_FETCH_BYTES {
            return Err(format!(
                "AI_MEDIA_TOO_LARGE: {len} bytes exceeds {MAX_FETCH_BYTES}"
            ));
        }
    }
    Ok(())
}

/// Strip directories and Windows-hostile punctuation (removed outright so
/// extensions survive: `"part?.mp4"` → `"part.mp4"`). Caps at 120 chars;
/// never returns empty.
pub fn sanitize_filename(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let mut cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    cleaned.truncate(120);
    let cleaned = cleaned.trim().to_owned();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return "download".into();
    }
    cleaned
}

/// Stream a validated URL to `dest` with a running cap. Returns (bytes, mime).
pub async fn fetch_to_file(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
) -> Result<(u64, String), String> {
    use futures_util::StreamExt;
    validate_fetch_url(url)?;
    let response = client
        .get(url)
        .header("user-agent", "Octavius-MediaFetch/1.0")
        .send()
        .await
        .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?;
    if !response.status().is_success() {
        return Err(format!(
            "AI_MEDIA_FETCH_FAILED: HTTP {}",
            response.status().as_u16()
        ));
    }
    check_content_length(response.content_length())?;
    let mime = check_content_type(
        response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok()),
    )?;
    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|error| format!("AI_MEDIA_FETCH_FAILED: cannot stage file: {error}"))?;
    let mut seen: u64 = 0;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?;
        seen += chunk.len() as u64;
        if seen > MAX_FETCH_BYTES {
            let _ = tokio::fs::remove_file(dest).await;
            return Err(format!(
                "AI_MEDIA_TOO_LARGE: stream exceeds {MAX_FETCH_BYTES} bytes"
            ));
        }
        tokio::io::AsyncWriteExt::write_all(&mut file, &chunk)
            .await
            .map_err(|error| format!("AI_MEDIA_FETCH_FAILED: cannot stage file: {error}"))?;
    }
    Ok((seen, mime))
}

/// Unique staging path inside the download root (never collides with
/// in-flight browser downloads or earlier fetches).
pub fn staging_path(download_root: &Path, file_name: &str) -> PathBuf {
    let safe = sanitize_filename(file_name);
    let stem = Path::new(&safe)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = Path::new(&safe)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("bin");
    let direct = download_root.join(format!("{stem}.{ext}"));
    if !direct.exists() {
        return direct;
    }
    for n in 2..1000u32 {
        let candidate = download_root.join(format!("{stem}-{n}.{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    download_root.join(format!(
        "media-fetch-{}.{ext}",
        uuid::Uuid::new_v4().as_simple()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_urls_must_be_public_https() {
        assert!(validate_fetch_url("https://videos.pexels.com/f.mp4").is_ok());
        assert!(validate_fetch_url("http://videos.pexels.com/f.mp4").is_err());
        assert!(validate_fetch_url("https://localhost/f.mp4").is_err());
        assert!(validate_fetch_url("https://127.0.0.1/f.mp4").is_err());
        assert!(validate_fetch_url("https://10.0.0.5/f.mp4").is_err());
        assert!(validate_fetch_url("https://192.168.1.2/f.mp4").is_err());
        assert!(validate_fetch_url("https://172.16.0.9/f.mp4").is_err());
        assert!(validate_fetch_url("https://172.32.0.9/f.mp4").is_ok());
        assert!(validate_fetch_url("https://169.254.0.1/f.mp4").is_err());
        assert!(validate_fetch_url("not a url").is_err());
    }

    #[test]
    fn content_types_allow_media_only() {
        assert_eq!(check_content_type(Some("video/mp4")).unwrap(), "video/mp4");
        assert_eq!(check_content_type(Some("image/jpeg")).unwrap(), "image/jpeg");
        assert_eq!(check_content_type(Some("audio/mpeg")).unwrap(), "audio/mpeg");
        assert_eq!(
            check_content_type(Some("application/octet-stream")).unwrap(),
            "application/octet-stream"
        );
        assert!(check_content_type(Some("text/html")).is_err());
        assert!(check_content_type(Some("application/json")).is_err());
        assert!(check_content_type(None).is_err());
    }

    #[test]
    fn filenames_are_sanitized() {
        assert_eq!(sanitize_filename("../../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("my video: part?.mp4"), "my video part.mp4");
        assert_eq!(sanitize_filename(""), "download");
        assert_eq!(sanitize_filename("a".repeat(300).as_str()).len(), 120);
    }

    #[test]
    fn oversized_content_length_is_rejected_before_bytes_flow() {
        assert!(check_content_length(Some(MAX_FETCH_BYTES + 1)).is_err());
        assert!(check_content_length(Some(MAX_FETCH_BYTES)).is_ok());
        assert!(check_content_length(None).is_ok());
    }
}
