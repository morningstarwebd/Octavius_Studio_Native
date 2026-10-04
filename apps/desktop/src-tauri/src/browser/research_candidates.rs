//! Candidate normalization: one media shape for ten different websites.
//!
//! ## Why this layer exists
//!
//! `PageModel.entities[].fields` cannot do this job. Its keys are **AX role
//! strings** (`"button"`, `"link"`, `"slider"`) filled only from nodes that
//! carry an AX `value` — there is no `"duration"`, `"resolution"` or
//! `"poster"` anywhere in the Rust CDP path, so on a real results page it is
//! usually empty. Ten sites therefore arrive as ten unrelated observations,
//! and Agent X ends up quoting browser noise instead of footage.
//!
//! So the metadata is read directly, once per candidate page, by a single
//! read-only DOM probe ([`MEDIA_PROBE`]) and shaped by [`normalize`].
//!
//! ## The rule: absent means absent
//!
//! Every field is `Option`, and nothing is inferred from a filename, a URL
//! fragment or a sibling card. A missing duration is `None`, never `12s`
//! guessed from "city-skyline-12s.mp4". This mirrors `MediaField`: the honest
//! unverified state is the only state this module will produce, because a
//! fabricated duration is the kind of detail that gets quoted back to a user
//! as though it had been checked.
//!
//! The probe is read-only: it reads attributes, `videoWidth`, `naturalWidth`
//! and anchor hrefs. It never clicks, never navigates, never evaluates
//! anything the page did not already expose.

use serde::{Deserialize, Serialize};

/// How obtainable the media is, from evidence on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Downloadability {
    /// A direct media URL (`…/clip.mp4`) is exposed.
    Direct,
    /// A download affordance exists but is not a direct media file (a page, a
    /// form, a JS handler). The agent must click through it visibly.
    Interactive,
    /// No download affordance was found. Not a refusal — the page may simply
    /// be a preview.
    Unknown,
    /// The page is behind auth/CAPTCHA, so nothing can be obtained yet. Set by
    /// the session, never by the probe.
    Blocked,
}

/// One normalized media candidate, identical in shape whatever site it came
/// from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaCandidate {
    /// Registrable domain: the publisher identity used for distinct-domain
    /// accounting. Ten pages of one gallery are one source.
    pub source_domain: String,
    pub title: Option<String>,
    /// Thumbnail/poster for the **human** UI. The model never needs pixels to
    /// know which card is "the second one".
    pub preview_url: Option<String>,
    pub duration_ms: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Reduced `w:h` (e.g. `16:9`), derived only from measured width+height.
    pub aspect_ratio: Option<String>,
    /// Whatever the page actually states about terms. `None` means the page
    /// said nothing — never "free", which is a legal claim, not a reading.
    pub license: Option<String>,
    pub downloadability: Downloadability,
    /// The URL the metadata was read from, after redirects.
    pub provenance_url: String,
    /// The tab it lives in, so "open the second candidate" has a target.
    pub tab_id: Option<String>,
    /// Always `untrusted-web-content` (D5). Present on every candidate so the
    /// tag travels with the value instead of with the response envelope.
    pub trust: String,
}

impl MediaCandidate {
    /// Whether this candidate carries enough to show a user.
    ///
    /// A candidate with no title AND no preview is not a card; it is a page
    /// the probe could not read, and presenting it as footage is the failure
    /// this shape exists to prevent.
    pub fn is_presentable(&self) -> bool {
        self.title.is_some() || self.preview_url.is_some()
    }
}

/// Reduce `width:height` to its simplest integer ratio. Only called with two
/// measured values, so a ratio is never invented from one.
fn aspect_ratio(width: Option<u32>, height: Option<u32>) -> Option<String> {
    let (w, h) = (width?, height?);
    if w == 0 || h == 0 {
        return None;
    }
    let divisor = gcd(w, h);
    // A 1:1 ratio carries no information a user needs; it is almost always a
    // square thumbnail rather than the media's real shape.
    let ratio = format!("{}:{}", w / divisor, h / divisor);
    if ratio == "1:1" {
        return None;
    }
    Some(ratio)
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// Read-only DOM probe returning the media facts as a JSON **string**.
///
/// Returns a string (not an object) so it unwraps through the same
/// `evaluate_string` path every other probe in the browser layer uses.
pub const MEDIA_PROBE: &str = r#"(() => {
  const abs = (u) => { try { return u ? new URL(u, location.href).href : null } catch (e) { return null } };
  const meta = (keys) => {
    for (const k of keys) {
      const el = document.querySelector('meta[property="' + k + '"],meta[name="' + k + '"]');
      if (el && el.content && el.content.trim()) return el.content.trim();
    }
    return null;
  };
  const anchors = Array.from(document.querySelectorAll('a[href]'));
  const text = (el) => (el && el.textContent ? el.textContent.trim() : '');
  const videos = Array.from(document.querySelectorAll('video')).slice(0, 6).map((v) => {
    const source = v.querySelector('source[src]');
    return {
      src: abs(v.currentSrc || v.getAttribute('src') || (source && source.getAttribute('src'))),
      poster: abs(v.getAttribute('poster')),
      duration: (typeof v.duration === 'number' && isFinite(v.duration) && v.duration > 0)
        ? Math.round(v.duration * 1000) : null,
      width: v.videoWidth > 0 ? v.videoWidth : null,
      height: v.videoHeight > 0 ? v.videoHeight : null
    };
  });
  const images = Array.from(document.querySelectorAll('img'))
    .filter((i) => (i.naturalWidth || 0) > 200)
    .slice(0, 6)
    .map((i) => ({
      src: abs(i.currentSrc || i.getAttribute('src')),
      width: i.naturalWidth > 0 ? i.naturalWidth : null,
      height: i.naturalHeight > 0 ? i.naturalHeight : null
    }));
  const media = /\.(mp4|mov|webm|m4v)(\?|#|$)/i;
  const download = anchors.filter((a) => {
    const href = a.getAttribute('href') || '';
    const label = text(a).toLowerCase();
    return media.test(href) || /^(download|free download|download free|download clip)/.test(label);
  })[0] || null;
  const license = anchors.filter((a) => {
    const hay = ((a.getAttribute('href') || '') + ' ' + text(a));
    return /licen[cs]e|creative\s?commons|public\s?domain|\bcc0\b|\bcc-by\b/i.test(hay);
  })[0] || null;
  return JSON.stringify({
    url: location.href,
    title: meta(['og:title', 'twitter:title']) || document.title || null,
    ogImage: abs(meta(['og:image', 'twitter:image'])),
    licenseMeta: meta(['og:license', 'license', 'dc.license']),
    licenseHref: license ? abs(license.getAttribute('href')) : null,
    downloadHref: download ? abs(download.getAttribute('href')) : null,
    downloadLabel: download ? text(download).slice(0, 80) || null : null,
    videos: videos,
    images: images
  });
})()"#;

fn number(value: Option<&serde_json::Value>) -> Option<u64> {
    value.and_then(|value| value.as_u64())
}

fn text(value: Option<&serde_json::Value>) -> Option<String> {
    value
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// Whether an href is a direct media file.
fn is_direct_media(href: Option<&str>) -> bool {
    match href {
        Some(href) => {
            let lower = href.to_ascii_lowercase();
            [".mp4", ".mov", ".webm", ".m4v"]
                .iter()
                .any(|ext| lower.split(['?', '#']).next().unwrap_or("").ends_with(ext))
        }
        None => false,
    }
}

/// Shape one probe payload into a candidate.
///
/// Pure, so every honesty rule is unit-tested without a browser: a payload
/// missing everything yields a candidate with no title, no preview and
/// `Unknown` downloadability — never a fabricated one.
/// Title fragments that identify a bot-protection interstitial.
///
/// Matched against the **title only**, never the page body: a stock site that
/// merely mentions Cloudflare in its footer is perfectly readable, and blocking
/// it because a word appeared in prose would be worse than the bug this fixes.
///
/// Each fragment is a phrase a challenge page actually uses as its whole
/// heading, which is why they are multi-word.
const WALL_TITLES: &[&str] = &[
    "just a moment",
    "attention required",
    "checking your browser",
    "verify you are human",
    "verifying you are human",
    "are you a robot",
    "please enable js",
    "ddos protection by",
    "pardon our interruption",
    "one more step",
    "security check",
    "bot verification",
    "access denied",
    "too many requests",
];

/// Title fragments of an objective page-state failure: the server or the app
/// itself says the page is not there. Matched against the **title only**,
/// never the body, for the same reason as [`wall_title`]: body text would
/// turn prose about missing things into a verdict about the page.
///
/// Deliberately narrow: HTTP 404/410 and obvious missing-page
/// interstitials. NOT a quality judgment — "Video unavailable", "private
/// video", "removed for terms of service" are all real states of real pages,
/// and deciding those takes context this layer does not have. A title this
/// matches is a page that never loaded, and admitting it as a candidate is
/// how a 404 ends up ranked as footage.
const NOT_FOUND_TITLES: &[&str] = &[
    "page not found",
    "error 404",
    "404 error",
    "404 not found",
    "page cannot be found",
    "page could not be found",
    "page doesn't exist",
    "page does not exist",
    "content not found",
    "video not found",
    "file not found",
];

/// Is this page a missing-page interstitial rather than content?
pub fn not_found_title(title: &str) -> bool {
    let needle: String = title
        .to_ascii_lowercase()
        .chars()
        .filter(|c| !c.is_ascii_whitespace() && *c != '.' && *c != '!' && *c != '?')
        .collect();
    NOT_FOUND_TITLES.iter().any(|fragment| {
        let folded: String = fragment
            .to_ascii_lowercase()
            .chars()
            .filter(|c| !c.is_ascii_whitespace() && *c != '.' && *c != '!' && *c != '?')
            .collect();
        !folded.is_empty() && needle.contains(&folded)
    })
}
///
/// Is this page an anti-bot interstitial rather than content?
///
/// A Cloudflare challenge rendered as `title: "Just a moment…"` was normalized
/// into a presentable media candidate: the run reported a candidate from a page
/// whose content it had never seen, and counted a domain toward coverage on the
/// strength of a wall. Wall detection has to happen *before* normalization,
/// because after normalization the evidence is already lost.
///
/// `PageType::Error` alone is not enough — plenty of real pages render an error
/// view — so it is only paired with the login/auth check that already exists.
pub fn wall_title(title: &str) -> bool {
    let needle: String = title
        .to_ascii_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.' && *c != '…' && *c != '!')
        .collect();
    WALL_TITLES.iter().any(|fragment| {
        let folded: String = fragment
            .to_ascii_lowercase()
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '.' && *c != '…' && *c != '!')
            .collect();
        !folded.is_empty() && needle.contains(&folded)
    })
}

#[cfg(test)]
mod wall_tests {
    use super::{not_found_title, wall_title};

    #[test]
    fn a_cloudflare_challenge_is_a_wall() {
        // The exact page that was normalized into a candidate titled
        // "Just a moment...": a wall reported as footage.
        assert!(wall_title("Just a moment..."));
        assert!(wall_title("Attention Required! | Cloudflare"));
        assert!(wall_title("Checking your browser before accessing example.com"));
        assert!(wall_title("Verify you are human"));
        assert!(wall_title("Please enable JS and disable any ad blocker"));
        assert!(wall_title("Pardon Our Interruption"));
    }

    #[test]
    fn ordinary_pages_are_not_walls() {
        // The failure mode this rule exists to avoid: a perfectly readable
        // stock page that merely mentions a security vendor must not be blocked.
        assert!(!wall_title("City Skyline Stock Video Footage"));
        assert!(!wall_title("Cloudflare CDN status: all systems operational"));
        assert!(!wall_title("Login - Example Account"));
        assert!(!wall_title(""));
    }

    #[test]
    fn a_missing_page_is_not_found_not_footage() {
        // The exact live case: alamy admitted "Alamy | Page not found" as a
        // presentable candidate, and scoring could only rank it last.
        assert!(not_found_title("Alamy | Page not found"));
        assert!(not_found_title("404 Not Found"));
        assert!(not_found_title("Error 404 - Page cannot be found"));
        assert!(not_found_title("This page doesn't exist"));
        assert!(not_found_title("Video not found"));
    }

    #[test]
    fn missing_page_detection_stays_narrow() {
        // The failure mode this rule must avoid: prose ABOUT missing things,
        // creative titles, and error-adjacent pages must not match. "Video
        // unavailable" and "private video" are real states of real pages and
        // are deliberately NOT matched — deciding those takes context this
        // layer does not have.
        assert!(!not_found_title("City Skyline Stock Video Footage"));
        assert!(!not_found_title("Not Found (Official Music Video)"));
        assert!(!not_found_title("Video unavailable"));
        assert!(!not_found_title("This video is private"));
        assert!(!not_found_title("Finding Nemo - 404 deleted scenes"));
        assert!(!not_found_title(""));
    }
}

pub fn normalize(
    probe: &serde_json::Value,
    provenance_url: &str,
    tab_id: Option<&str>,
) -> MediaCandidate {
    let videos = probe.get("videos").and_then(|value| value.as_array());
    let images = probe.get("images").and_then(|value| value.as_array());

// Dimensions prefer the media itself; a thumbnail's size says nothing
    // about the clip.
    let measured = videos
        .and_then(|list| {
            list.iter().find_map(|video| {
                let w = number(video.get("width"))? as u32;
                let h = number(video.get("height"))? as u32;
                Some((w, h))
            })
        })
        .or_else(|| {
            images.and_then(|list| {
                list.iter().find_map(|image| {
                    let w = number(image.get("width"))? as u32;
                    let h = number(image.get("height"))? as u32;
                    Some((w, h))
                })
            })
        });
    let (width, height) = match measured {
        Some((w, h)) => (Some(w), Some(h)),
        None => (None, None),
    };

    // A zero duration is ABSENT, not "0ms". `video.duration` is `NaN` for a
        // live stream and `0` before metadata loads; both serialize as a
        // number here, and reporting "0ms" would be a fabricated duration.
    let duration_ms = videos.and_then(|list| {
        list.iter().find_map(|video| {
            let ms = number(video.get("duration"))?;
            (ms > 0).then_some(ms)
        })
    });
    let preview_url = text(probe.get("ogImage"))
        .or_else(|| {
            videos.and_then(|list| {
                list.iter().find_map(|video| text(video.get("poster")))
            })
        })
        .or_else(|| {
            images.and_then(|list| {
                list.iter().find_map(|image| text(image.get("src")))
            })
        });

    let license = text(probe.get("licenseMeta")).or_else(|| {
        // A license LINK is evidence that terms exist, not what they are. Say
        // where to read them; never summarize them into "free".
        text(probe.get("licenseHref")).map(|href| format!("terms stated at {href}"))
    });

    let download_href = text(probe.get("downloadHref"));
    let downloadability = match download_href.as_deref() {
        Some(href) if is_direct_media(Some(href)) => Downloadability::Direct,
        Some(_) => Downloadability::Interactive,
        None => {
            if text(probe.get("downloadLabel")).is_some() {
                Downloadability::Interactive
            } else {
                Downloadability::Unknown
            }
        }
    };

    let url = text(probe.get("url")).unwrap_or_else(|| provenance_url.to_string());
    MediaCandidate {
        source_domain: crate::browser::research_budget::registrable_domain(&url)
            .unwrap_or_else(|| "unknown".to_string()),
        title: text(probe.get("title")),
        preview_url,
        duration_ms,
        width,
        height,
        aspect_ratio: aspect_ratio(width, height),
        license,
        downloadability,
        provenance_url: url,
        tab_id: tab_id.map(str::to_string),
        trust: crate::browser::perception::model::Trust::tag().as_str().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn payload() -> serde_json::Value {
        json!({
            "url": "https://www.pexels.com/video/city-skyline-12345/",
            "title": "City Skyline at Sunset",
            "ogImage": "https://images.pexels.com/photos/1.jpg",
            "licenseMeta": null,
            "licenseHref": "https://www.pexels.com/license/",
            "downloadHref": null,
            "downloadLabel": "Free download",
            "videos": [{
                "src": "https://videos.pexels.com/a.mp4",
                "poster": "https://images.pexels.com/poster.jpg",
                "duration": 18_000u64,
                "width": 3840u64,
                "height": 2160u64
            }],
            "images": []
        })
    }

    #[test]
    fn a_full_probe_normalizes_every_field() {
        let candidate = normalize(&payload(), "https://fallback.example", Some("tab-2"));
        assert_eq!(candidate.source_domain, "pexels.com");
        assert_eq!(candidate.title.as_deref(), Some("City Skyline at Sunset"));
        assert_eq!(candidate.duration_ms, Some(18_000));
        assert_eq!(candidate.width, Some(3840));
        assert_eq!(candidate.height, Some(2160));
        assert_eq!(candidate.aspect_ratio.as_deref(), Some("16:9"));
        assert_eq!(candidate.tab_id.as_deref(), Some("tab-2"));
        assert_eq!(candidate.trust, "untrusted-web-content");
        assert_eq!(candidate.downloadability, Downloadability::Interactive);
        assert_eq!(candidate.provenance_url, "https://www.pexels.com/video/city-skyline-12345/");
    }

    #[test]
    fn an_empty_probe_fabricates_nothing() {
        // The core honesty rule: no title, no preview, no duration, no ratio,
        // and NOT "free". A candidate this empty is not presentable.
        let candidate = normalize(&json!({}), "https://a.example/x", None);
        assert_eq!(candidate.title, None);
        assert_eq!(candidate.preview_url, None);
        assert_eq!(candidate.duration_ms, None);
        assert_eq!(candidate.width, None);
        assert_eq!(candidate.height, None);
        assert_eq!(candidate.aspect_ratio, None);
        assert_eq!(candidate.license, None);
        assert_eq!(candidate.downloadability, Downloadability::Unknown);
        assert!(!candidate.is_presentable(), "an empty candidate must not be shown");
        // Provenance still names where we looked: that is the one field that
        // is always known, because we just read that page.
        assert_eq!(candidate.provenance_url, "https://a.example/x");
        // The domain is whatever `registrable_domain` says — the same function
        // the ledger counts with, so a card and its admission agree.
        assert_eq!(
            candidate.source_domain,
            super::super::research_budget::registrable_domain("https://a.example/x").unwrap()
        );
    }

    #[test]
    fn a_license_link_is_reported_where_it_lives_not_summarized() {
        let candidate = normalize(&payload(), "https://a.example", None);
        let license = candidate.license.expect("a license link must be reported");
        assert!(license.contains("pexels.com/license"), "{license}");
        assert!(
            !license.to_lowercase().contains("free"),
            "terms must never be summarized into a licence claim: {license}"
        );
    }

    #[test]
    fn a_direct_media_href_is_direct_downloadability() {
        let mut probe = payload();
        probe["downloadHref"] = json!("https://cdn.example/clip.mp4?token=1");
        assert_eq!(
            normalize(&probe, "https://a.example", None).downloadability,
            Downloadability::Direct
        );
        probe["downloadHref"] = json!("https://cdn.example/get?clip=1");
        assert_eq!(
            normalize(&probe, "https://a.example", None).downloadability,
            Downloadability::Interactive
        );
    }

    #[test]
    fn a_zero_or_missing_duration_is_absent_never_zero() {
        let mut probe = payload();
        probe["videos"] = json!([{ "duration": null, "width": null, "height": null }]);
        assert_eq!(normalize(&probe, "https://a.example", None).duration_ms, None);
        probe["videos"] = json!([{ "duration": 0, "width": 0, "height": 0 }]);
        let candidate = normalize(&probe, "https://a.example", None);
        assert_eq!(candidate.duration_ms, None);
        assert_eq!(candidate.aspect_ratio, None, "0x0 must not become a ratio");
    }

    #[test]
    fn a_square_thumbnail_is_not_reported_as_the_media_aspect_ratio() {
        // 1:1 is almost always the poster, not the clip. Reporting it would
        // tell the user a 4K landscape is square.
        assert_eq!(aspect_ratio(Some(600), Some(600)), None);
        assert_eq!(aspect_ratio(Some(1920), Some(1080)).as_deref(), Some("16:9"));
        assert_eq!(aspect_ratio(Some(1080), Some(1920)).as_deref(), Some("9:16"));
        assert_eq!(aspect_ratio(None, Some(1080)), None);
    }

    #[test]
    fn dimensions_come_from_the_video_before_any_thumbnail() {
        let mut probe = payload();
        probe["images"] = json!([{ "src": "https://i.example/t.jpg", "width": 300u64, "height": 300u64 }]);
        probe["videos"] = json!([{ "duration": 5_000u64, "width": 1280u64, "height": 720u64 }]);
        let candidate = normalize(&probe, "https://a.example", None);
        assert_eq!((candidate.width, candidate.height), (Some(1280), Some(720)));
        assert_eq!(candidate.aspect_ratio.as_deref(), Some("16:9"));
    }

    #[test]
    fn a_candidate_with_only_a_thumbnail_is_still_presentable() {
        let probe = json!({ "title": null, "images": [{ "src": "https://i.example/a.jpg", "width": 640u64, "height": 360u64 }] });
        let candidate = normalize(&probe, "https://a.example", None);
        assert!(candidate.is_presentable());
        assert_eq!(candidate.preview_url.as_deref(), Some("https://i.example/a.jpg"));
    }

    #[test]
    fn the_probe_is_read_only() {
        // A candidate normalizer that clicks, navigates or assigns is an
        // actuator wearing a read-only name. The probe may only read.
        for forbidden in [
            "click()",
            ".submit(",
            "location.href =",
            "fetch(",
            "XMLHttpRequest",
            "eval(",
            "window.open",
        ] {
            assert!(
                !MEDIA_PROBE.contains(forbidden),
                "the media probe must stay read-only; it contains `{forbidden}`"
            );
        }
    }
}