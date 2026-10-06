//! Native stock-media search (GATE 10).
//!
//! Pexels video search through Rust so the packaged Tauri app never depends
//! on a Next `/api/*` route. The response shape mirrors the TS `MediaResult`
//! contract field-for-field, so the store, panels, and agent tools work
//! unchanged. The API key is a transient per-call argument (session BYOK) —
//! never persisted here. Pexels is an OPTIONAL adapter, never core.

use serde::{Deserialize, Serialize};

/// Mirrors TS `MediaResult` (camelCase wire format).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeMediaResult {
    pub id: String,
    pub provider: String,
    pub provider_asset_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    pub preview_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    pub download_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_metadata: Option<serde_json::Value>,
    pub capabilities: NativeCapabilities,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license_info: Option<NativeLicense>,
    pub retrieved_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NativeCapabilities {
    pub preview: bool,
    pub open: bool,
    pub download: bool,
    pub import: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeLicense {
    pub provider_name: String,
    pub license_label: String,
    pub license_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSearchResponse {
    pub results: Vec<NativeMediaResult>,
    pub total_results: usize,
    pub provider: String,
}

pub fn clamp_page_size(requested: u32) -> u32 {
    requested.clamp(1, 30)
}

/// Port of the TS provider's boilerplate stripping (no regex crate —
/// word-window matching, case-insensitive, punctuation-tolerant).
pub fn clean_query(raw: &str) -> String {
    let mut words: Vec<&str> = raw.split_whitespace().collect();
    // Leading retrieval verb (+ optional me/some).
    if let Some(first) = words.first() {
        let lower = first.to_ascii_lowercase();
        if ["find", "search", "get", "show"].contains(&lower.as_str()) {
            words.remove(0);
            for filler in ["me", "some"] {
                if words.first().map(|w| w.eq_ignore_ascii_case(filler)).unwrap_or(false) {
                    words.remove(0);
                }
            }
        }
    }
    // Leading "a video [where|of|about]" / "video [of|where]" / "stock [footage]".
    loop {
        let lower: Vec<String> = words.iter().take(3).map(|w| stripped(w).to_ascii_lowercase()).collect();
        if lower.first().map(|w| w == "a").unwrap_or(false)
            && lower.get(1).map(|w| w == "video").unwrap_or(false)
        {
            words.drain(0..2);
            if let Some(next) = words.first() {
                let n = stripped(next).to_ascii_lowercase();
                if ["where", "of", "about"].contains(&n.as_str()) {
                    words.remove(0);
                }
            }
        } else if lower.first().map(|w| w == "video").unwrap_or(false) {
            words.remove(0);
            if let Some(next) = words.first() {
                let n = stripped(next).to_ascii_lowercase();
                if ["of", "where"].contains(&n.as_str()) {
                    words.remove(0);
                }
            }
        } else if lower.first().map(|w| w == "stock").unwrap_or(false) {
            words.remove(0);
            if words.first().map(|w| stripped(w).eq_ignore_ascii_case("footage")).unwrap_or(false) {
                words.remove(0);
            }
        } else {
            break;
        }
    }
    // Mid-string boilerplate windows: "[completely] free stock footage",
    // "without watermark", "no watermark".
    let mut kept: Vec<&str> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        let norm: Vec<String> = words[i..].iter().take(4).map(|w| stripped(w).to_ascii_lowercase()).collect();
        if norm.len() >= 3
            && norm[norm.len() - 3] == "free"
            && norm[norm.len() - 2] == "stock"
            && norm[norm.len() - 1] == "footage"
            && (norm.len() == 3 || norm[norm.len() - 4] == "completely")
        {
            i += if norm.len() == 4 { 4 } else { 3 };
            continue;
        }
        if norm.len() >= 2
            && ((norm[0] == "without" && norm[1] == "watermark")
                || (norm[0] == "no" && norm[1] == "watermark"))
        {
            i += 2;
            continue;
        }
        kept.push(words[i]);
        i += 1;
    }
    let joined = kept.join(" ");
    // Boilerplate windows can orphan separators ("horses, <dropped>, …"):
    // collapse them, then trim edges like the TS provider's collapse step.
    let dedup = joined.replace(",,", ",");
    let collapsed = dedup.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = collapsed
        .trim()
        .trim_matches(|c: char| c == ',' || c == '.' || c == '!' || c == '?')
        .trim()
        .to_owned();
    if cleaned.chars().count() >= 2 {
        cleaned
    } else {
        raw.trim().to_owned()
    }
}

fn stripped(word: &str) -> &str {
    word.trim_matches(|c: char| c == ',' || c == '.' || c == '!' || c == '?')
}

#[derive(Debug, Clone, Deserialize)]
struct VideoFile {
    link: Option<String>,
    file_type: Option<String>,
    quality: Option<String>,
    width: Option<u64>,
}

fn files_of(video: &serde_json::Value) -> Vec<VideoFile> {
    video
        .get("video_files")
        .and_then(|v| v.as_array())
        .map(|files| {
            files
                .iter()
                .filter_map(|f| serde_json::from_value(f.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Prefer SD mp4 for preview (lightweight), else smallest HD, else first mp4.
fn pick_preview_file(files: &[VideoFile]) -> Option<(&str, Option<&str>)> {
    let mp4s: Vec<&VideoFile> = files
        .iter()
        .filter(|f| f.file_type.as_deref() == Some("video/mp4"))
        .collect();
    if mp4s.is_empty() {
        let first = files.first()?;
        return Some((first.link.as_deref()?, first.file_type.as_deref()));
    }
    if let Some(sd) = mp4s.iter().find(|f| f.quality.as_deref() == Some("sd")) {
        return Some((sd.link.as_deref()?, sd.file_type.as_deref()));
    }
    let mut hds: Vec<&VideoFile> = mp4s
        .iter()
        .filter(|f| f.quality.as_deref() == Some("hd"))
        .copied()
        .collect();
    hds.sort_by_key(|f| f.width.unwrap_or(9999));
    if let Some(best) = hds.first() {
        return Some((best.link.as_deref()?, best.file_type.as_deref()));
    }
    let first = mp4s[0];
    Some((first.link.as_deref()?, first.file_type.as_deref()))
}

/// Prefer HD mp4 for download, else widest mp4, else first file.
fn pick_download_file(files: &[VideoFile]) -> Option<(&str, Option<&str>)> {
    let mp4s: Vec<&VideoFile> = files
        .iter()
        .filter(|f| f.file_type.as_deref() == Some("video/mp4"))
        .collect();
    if mp4s.is_empty() {
        let first = files.first()?;
        return Some((first.link.as_deref()?, first.file_type.as_deref()));
    }
    if let Some(hd) = mp4s.iter().find(|f| f.quality.as_deref() == Some("hd")) {
        return Some((hd.link.as_deref()?, hd.file_type.as_deref()));
    }
    let mut sorted = mp4s;
    sorted.sort_by_key(|f| std::cmp::Reverse(f.width.unwrap_or(0)));
    let best = sorted[0];
    Some((best.link.as_deref()?, best.file_type.as_deref()))
}

/// Normalize one Pexels video object. None when no usable file exists —
/// skipped, never fabricated.
pub fn normalize_pexels_video(
    video: &serde_json::Value,
    cleaned_query: &str,
    retrieved_at: u64,
) -> Option<NativeMediaResult> {
    let id = video.get("id")?;
    let id_num = id.as_u64()?;
    let files = files_of(video);
    let (preview_url, preview_mime) = pick_preview_file(&files)?;
    let (download_url, download_mime) = pick_download_file(&files)?;
    let page_url = video
        .get("url")
        .and_then(|v| v.as_str())
        .map(str::to_owned);
    let title = match &page_url {
        Some(_) => format!("Pexels {id_num} — {cleaned_query}"),
        None => format!("Pexels {id_num}"),
    };
    let duration_ms = video
        .get("duration")
        .and_then(|v| v.as_f64())
        .map(|secs| (secs * 1000.0).round() as u64);
    let author = video
        .get("user")
        .and_then(|u| u.get("name"))
        .and_then(|n| n.as_str())
        .map(str::to_owned);
    let author_url = video
        .get("user")
        .and_then(|u| u.get("url"))
        .and_then(|u| u.as_str())
        .map(str::to_owned);
    Some(NativeMediaResult {
        id: format!("pexels-{id_num}"),
        provider: "pexels".into(),
        provider_asset_id: id_num.to_string(),
        title: Some(title),
        thumbnail_url: video
            .get("image")
            .and_then(|v| v.as_str())
            .map(str::to_owned),
        preview_url: Some(preview_url.to_owned()),
        source_url: page_url
            .clone()
            .or_else(|| Some(format!("https://www.pexels.com/video/{id_num}/"))),
        download_url: Some(download_url.to_owned()),
        duration_ms,
        width: video.get("width").and_then(|v| v.as_u64()),
        height: video.get("height").and_then(|v| v.as_u64()),
        mime_type: Some(
            download_mime
                .or(preview_mime)
                .unwrap_or("video/mp4")
                .to_owned(),
        ),
        provider_metadata: Some(serde_json::json!({
            "fps": video.get("video_files").and_then(|f| f.as_array()).and_then(|a| a.first()).and_then(|f| f.get("fps")).cloned().unwrap_or(serde_json::Value::Null),
            "video_pictures": video.get("video_pictures").cloned().unwrap_or(serde_json::Value::Null),
            "pexelsUrl": page_url,
        })),
        capabilities: NativeCapabilities {
            preview: true,
            open: true,
            download: true,
            import: true,
        },
        license_info: Some(NativeLicense {
            provider_name: "Pexels".into(),
            license_label: "Pexels License — free to use".into(),
            license_url: "https://www.pexels.com/license/".into(),
            author,
            author_url,
        }),
        retrieved_at,
    })
}

fn pexels_url(query: &str, page: u32, page_size: u32) -> String {
    format!(
        "https://api.pexels.com/videos/search?query={}&per_page={page_size}&page={page}",
        percent_encode(query)
    )
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Pexels video search (transient key — never persisted). Mirrors the TS
/// provider: cleaned query first, raw fallback when empty; 401/403 → auth,
/// 429 → rate-limit (Retry-After surfaced), else provider-unavailable.
/// Requires a key. The old keyless browser scraper (`pexels_browser_search`)
/// is retired (Phase 13): it opened persistent tabs outside the research
/// coordinator's tab budget. Keyless media discovery now belongs to
/// browser-first research, not to this provider adapter.
pub async fn pexels_search(
    client: &reqwest::Client,
    api_key: &str,
    raw_query: &str,
    page: u32,
    page_size: u32,
) -> Result<MediaSearchResponse, String> {
    if api_key.trim().is_empty() {
        return Err(
            "AI_MEDIA_KEY_REQUIRED: the Pexels provider needs an API key (add one in Media Sources). Keyless media discovery runs through browser-first research — open the browser and research — not through a second Pexels browser."
                .into(),
        );
    }
    let page = page.max(1);
    let page_size = clamp_page_size(page_size);
    let cleaned = clean_query(raw_query);
    let mut candidates = vec![cleaned.clone()];
    if cleaned != raw_query.trim() && cleaned.chars().count() >= 3 {
        candidates.push(raw_query.trim().to_owned());
    }
    let retrieved_at = now_ms();
    for (attempt, term) in candidates.iter().enumerate() {
        let response = client
            .get(pexels_url(term, page, page_size))
            .header("Authorization", api_key.trim())
            .header("user-agent", "Octavius-MediaSearch/1.0")
            .send()
            .await
            .map_err(|error| {
                format!("AI_MEDIA_PROVIDER_UNAVAILABLE: network error reaching Pexels: {}", crate::ai::security::redact_secrets(&error.to_string()))
            })?;
        let status = response.status().as_u16();
        if status == 401 || status == 403 {
            return Err("AI_MEDIA_PROVIDER_AUTH: Pexels API key rejected — check your key in Media Sources settings.".into());
        }
        if status == 429 {
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            return Err(format!(
                "AI_MEDIA_PROVIDER_RATELIMIT: Pexels rate limit reached{}.",
                if retry_after.is_empty() {
                    String::new()
                } else {
                    format!(" (retry after {retry_after}s)")
                }
            ));
        }
        if status != 200 {
            if attempt + 1 < candidates.len() {
                continue;
            }
            return Err(format!("AI_MEDIA_PROVIDER_UNAVAILABLE: Pexels HTTP {status}"));
        }
        let data: serde_json::Value = response
            .json()
            .await
            .map_err(|_| "AI_MEDIA_PROVIDER_UNAVAILABLE: invalid Pexels response".to_string())?;
        let videos = data
            .get("videos")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if videos.is_empty() && attempt + 1 < candidates.len() {
            continue;
        }
        let results: Vec<NativeMediaResult> = videos
            .iter()
            .filter_map(|video| normalize_pexels_video(video, &cleaned, retrieved_at))
            .take(page_size as usize)
            .collect();
        return Ok(MediaSearchResponse {
            total_results: results.len(),
            results,
            provider: "pexels".into(),
        });
    }
    Ok(MediaSearchResponse {
        results: vec![],
        total_results: 0,
        provider: "pexels".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_video() -> serde_json::Value {
        serde_json::json!({
            "id": 123,
            "url": "https://www.pexels.com/video/123/",
            "image": "https://images.pexels.com/thumb.jpg",
            "duration": 8,
            "width": 1920,
            "height": 1080,
            "user": {"name": "Jane", "url": "https://www.pexels.com/@jane/"},
            "video_files": [
                {"link": "https://videos.pexels.com/hd.mp4", "file_type": "video/mp4", "quality": "hd", "width": 1920, "fps": 25},
                {"link": "https://videos.pexels.com/sd.mp4", "file_type": "video/mp4", "quality": "sd", "width": 640, "fps": 25}
            ],
            "video_pictures": []
        })
    }

    #[test]
    fn query_cleaning_strips_boilerplate_like_the_ts_provider() {
        assert_eq!(clean_query("Find me some horses running"), "horses running");
        assert_eq!(clean_query("a video of sunsets"), "sunsets");
        assert_eq!(clean_query("stock footage of cities"), "of cities");
        assert_eq!(
            clean_query("horses, completely free stock footage, no watermark"),
            "horses"
        );
        assert_eq!(clean_query("rain without watermark"), "rain");
        assert_eq!(clean_query("x"), "x");
    }

    #[test]
    fn preview_prefers_sd_and_download_prefers_hd() {
        let result = normalize_pexels_video(&fixture_video(), "horses", 1700000000000).unwrap();
        assert_eq!(result.id, "pexels-123");
        assert_eq!(result.provider, "pexels");
        assert_eq!(result.provider_asset_id, "123");
        assert_eq!(result.preview_url.as_deref(), Some("https://videos.pexels.com/sd.mp4"));
        assert_eq!(result.download_url.as_deref(), Some("https://videos.pexels.com/hd.mp4"));
        assert_eq!(result.duration_ms, Some(8000));
        assert_eq!(result.thumbnail_url.as_deref(), Some("https://images.pexels.com/thumb.jpg"));
        assert!(result.capabilities.preview && result.capabilities.download && result.capabilities.import);
        assert_eq!(result.license_info.as_ref().unwrap().provider_name, "Pexels");
        assert_eq!(result.license_info.as_ref().unwrap().author.as_deref(), Some("Jane"));
        assert!(result.title.as_deref().unwrap().contains("horses"));
    }

    #[test]
    fn videos_without_files_are_skipped_not_fabricated() {
        let mut video = fixture_video();
        video["video_files"] = serde_json::json!([]);
        assert!(normalize_pexels_video(&video, "horses", 0).is_none());
        let mut no_id = fixture_video();
        no_id.as_object_mut().unwrap().remove("id");
        assert!(normalize_pexels_video(&no_id, "horses", 0).is_none());
    }

    #[test]
    fn page_size_is_clamped() {
        assert_eq!(clamp_page_size(0), 1);
        assert_eq!(clamp_page_size(12), 12);
        assert_eq!(clamp_page_size(99), 30);
    }
}
