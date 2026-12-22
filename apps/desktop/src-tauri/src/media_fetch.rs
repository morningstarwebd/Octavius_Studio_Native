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
/// an SSRF vector into loopback/link-local/RFC-1918/IPv6-local space,
/// nor may authority `@` userinfo or redirect hops bypass host checks.
/// Validates literal IPs and resolves hostnames to verify all returned IPs
/// are public (`D-39`).
pub fn validate_fetch_url(url: &str) -> Result<(), String> {
    let (host, port) = parse_https_host_port(url)?;
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        if is_non_public_ip(ip) {
            return Err("AI_MEDIA_FETCH_BLOCKED: private-network hosts are not fetchable".into());
        }
        return Ok(());
    }
    if !host.contains('.') {
        return Err("AI_MEDIA_FETCH_BLOCKED: unresolvable host".into());
    }
    // D-39: resolve DNS and verify every returned IP is public.
    use std::net::ToSocketAddrs;
    let addrs = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|_| "AI_MEDIA_FETCH_BLOCKED: DNS resolution failed".to_string())?;
    let mut count = 0usize;
    for addr in addrs {
        count += 1;
        if is_non_public_ip(addr.ip()) {
            return Err("AI_MEDIA_FETCH_BLOCKED: resolved IP is non-public".into());
        }
    }
    if count == 0 {
        return Err("AI_MEDIA_FETCH_BLOCKED: DNS returned no addresses".into());
    }
    Ok(())
}

/// Resolve and pin a single validated public SocketAddr for `url` so the
/// HTTP client connects to the exact IP that passed `is_non_public_ip` (D-39).
pub fn resolve_pinned_public_addr(url: &str) -> Result<(String, std::net::SocketAddr), String> {
    let (host, port) = parse_https_host_port(url)?;
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        if is_non_public_ip(ip) {
            return Err("AI_MEDIA_FETCH_BLOCKED: private-network hosts are not fetchable".into());
        }
        return Ok((host, std::net::SocketAddr::new(ip, port)));
    }
    use std::net::ToSocketAddrs;
    let addrs: Vec<std::net::SocketAddr> = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|_| "AI_MEDIA_FETCH_BLOCKED: DNS resolution failed".to_string())?
        .collect();
    if addrs.is_empty() || addrs.iter().any(|a| is_non_public_ip(a.ip())) {
        return Err("AI_MEDIA_FETCH_BLOCKED: resolved IP is non-public".into());
    }
    Ok((host, addrs[0]))
}

fn parse_https_host_port(url: &str) -> Result<(String, u16), String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .ok_or_else(|| "AI_MEDIA_FETCH_BLOCKED: only https URLs may be fetched".to_string())?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return Err("AI_MEDIA_FETCH_BLOCKED: userinfo in URL authority is not allowed".into());
    }
    let (host, port) = if authority.starts_with('[') {
        let end = authority
            .find(']')
            .ok_or_else(|| "AI_MEDIA_FETCH_BLOCKED: malformed IPv6 host".to_string())?;
        let h = &authority[1..end];
        let port_str = authority[end + 1..].strip_prefix(':');
        let p = port_str.and_then(|s| s.parse::<u16>().ok()).unwrap_or(443);
        (h.to_string(), p)
    } else {
        let mut parts = authority.splitn(2, ':');
        let h = parts.next().unwrap_or("").to_string();
        let p = parts.next().and_then(|s| s.parse::<u16>().ok()).unwrap_or(443);
        (h, p)
    };
    if host.is_empty() || host == "localhost" || host == "ip6-localhost" || host.ends_with(".localhost") {
        return Err("AI_MEDIA_FETCH_BLOCKED: private-network hosts are not fetchable".into());
    }
    Ok((host, port))
}

fn is_non_public_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
                || (v4.octets()[0] == 100 && (64..=127).contains(&v4.octets()[1]))
        }
        std::net::IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_non_public_ip(std::net::IpAddr::V4(mapped));
            }
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg0 & 0xfe00) == 0xfc00 // fc00::/7 unique local
                || (seg0 & 0xffc0) == 0xfe80 // fe80::/10 link-local
        }
    }
}

/// Maximum redirect hops followed by [`fetch_to_file`].
pub const MAX_REDIRECTS: usize = 5;

/// Build a client whose DNS for `host` is pinned to the address that passed
/// validation (S-1). TLS still verifies the hostname (SNI + certificate) and
/// the HTTP `Host` header stays the hostname; only the TCP destination is
/// fixed. Automatic redirects are disabled: every hop is validated and
/// re-pinned by [`fetch_to_file`].
fn pinned_client(host: &str, addr: std::net::SocketAddr) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .resolve(host, addr)
        .user_agent("Octavius-MediaFetch/1.0")
        .build()
        .map_err(|e| format!("AI_MEDIA_FETCH_FAILED: {e}"))
}

/// Join a redirect `Location` against the current URL and enforce the SAME
/// https/public-host policy before the next hop is attempted.
fn redirect_target(current: &str, location: &str) -> Result<String, String> {
    let base = reqwest::Url::parse(current)
        .map_err(|_| "AI_MEDIA_FETCH_BLOCKED: invalid redirect base".to_string())?;
    let next = base
        .join(location)
        .map_err(|_| "AI_MEDIA_FETCH_BLOCKED: invalid redirect target".to_string())?
        .to_string();
    validate_fetch_url(&next)?;
    Ok(next)
}

/// Stream a validated URL to `dest` with a running cap.
///
/// Every hop (initial request and each redirect) is validated AND pinned: the
/// TCP connection goes to the exact public address that passed
/// `is_non_public_ip`, so a host that rebinds its DNS between validation and
/// connect cannot reach private space. There is no unpinned lookup in this
/// path.
pub async fn fetch_to_file(url: &str, dest: &Path) -> Result<(u64, String), String> {
    use futures_util::StreamExt;
    let mut current = url.trim().to_string();
    let mut final_response = None;
    for _hop in 0..=MAX_REDIRECTS {
        validate_fetch_url(&current)?;
        let (host, addr) = resolve_pinned_public_addr(&current)?;
        let client = pinned_client(&host, addr)?;
        let response = client
            .get(&current)
            .send()
            .await
            .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?;
        // Defence in depth: the effective URL must pass the same policy.
        validate_fetch_url(response.url().as_str())?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| "AI_MEDIA_FETCH_BLOCKED: redirect without Location".to_string())?;
            current = redirect_target(&current, location)?;
            continue;
        }
        final_response = Some(response);
        break;
    }
    let response =
        final_response.ok_or_else(|| "AI_MEDIA_FETCH_BLOCKED: too many redirects".to_string())?;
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
        assert!(validate_fetch_url("https://user@127.0.0.1/f.mp4").is_err());
        assert!(validate_fetch_url("https://[::1]/f.mp4").is_err());
        assert!(validate_fetch_url("https://[::ffff:127.0.0.1]/f.mp4").is_err());
        assert!(validate_fetch_url("https://sub.localhost/f.mp4").is_err());
        assert!(validate_fetch_url("not a url").is_err());
    }

    /// Targeted SSRF regression vectors: cloud metadata services, unspecified,
    /// CGNAT, IPv6 ULA/link-local, multicast and broadcast must all be refused;
    /// userinfo is refused regardless of the host; non-https schemes too.
    #[test]
    fn ssrf_metadata_and_special_range_hosts_are_refused() {
        for blocked in [
            "https://[::ffff:169.254.169.254]/latest/meta-data/", // AWS/GCP metadata via v4-mapped
            "https://169.254.169.254/latest/meta-data/",           // link-local metadata
            "https://0.0.0.0/f.mp4",                               // unspecified
            "https://100.64.0.1/f.mp4",                            // CGNAT / shared address space
            "https://224.0.0.1/f.mp4",                             // multicast
            "https://255.255.255.255/f.mp4",                       // broadcast
            "https://[fd00::1]/f.mp4",                             // IPv6 unique local
            "https://[fe80::1]/f.mp4",                             // IPv6 link-local
            "https://[::]/f.mp4",                                  // IPv6 unspecified
            "https://user@videos.pexels.com/f.mp4",                // userinfo, public host
            "ftp://videos.pexels.com/f.mp4",                       // non-https scheme
        ] {
            assert!(validate_fetch_url(blocked).is_err(), "{blocked} must be refused");
        }
        // A normal public host still passes (no DNS dependency: literal public IP).
        assert!(validate_fetch_url("https://172.32.0.9/f.mp4").is_ok());
    }

    /// S-1: redirects are joined and revalidated with the same policy as the
    /// initial request - no hop may downgrade to http or reach private space.
    #[test]
    fn redirect_targets_are_joined_and_revalidated() {
        let base = "https://172.32.0.9/media/f.mp4";
        assert_eq!(
            redirect_target(base, "/next.mp4").unwrap(),
            "https://172.32.0.9/next.mp4"
        );
        assert_eq!(
            redirect_target(base, "other.mp4").unwrap(),
            "https://172.32.0.9/media/other.mp4"
        );
        assert_eq!(
            redirect_target(base, "https://172.32.0.10/x.mp4").unwrap(),
            "https://172.32.0.10/x.mp4"
        );
        for blocked in [
            "https://127.0.0.1/x.mp4",
            "http://172.32.0.9/x.mp4",          // https downgrade
            "https://[::ffff:169.254.169.254]/", // metadata service
            "https://[fd00::1]/x.mp4",           // IPv6 unique local
            "https://user@172.32.0.9/x.mp4",     // userinfo
        ] {
            assert!(
                redirect_target(base, blocked).is_err(),
                "{blocked} must be refused as a redirect target"
            );
        }
    }

    /// S-1: the address the request is pinned to is the one that passed the
    /// public-IP policy, and the pinning client is built from it (TLS keeps the
    /// hostname; only the TCP destination is fixed).
    #[test]
    fn pinned_addr_is_the_validated_public_address() {
        let (host, addr) = resolve_pinned_public_addr("https://172.32.0.9/f.mp4").unwrap();
        assert_eq!(host, "172.32.0.9");
        assert_eq!(addr.ip().to_string(), "172.32.0.9");
        assert_eq!(addr.port(), 443);
        assert!(resolve_pinned_public_addr("https://127.0.0.1/f.mp4").is_err());
        assert!(resolve_pinned_public_addr("https://[::ffff:169.254.169.254]/").is_err());
        // The client builds offline; the pin is a DNS override, not a redirect policy.
        assert!(pinned_client(&host, addr).is_ok());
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
