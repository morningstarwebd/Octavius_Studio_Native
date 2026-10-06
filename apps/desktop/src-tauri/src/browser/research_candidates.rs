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
    /// Direct-media evidence observed on the page this candidate was read
    /// from, most-authoritative first. `Some` in the first entry means the
    /// URL was seen by the browser, never inferred. See
    /// [`observed_media`] for what does and does not qualify.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_media_url: Option<String>,
    /// The full observed set, kept so acquisition can choose against the
    /// evidence (kind, dimensions) instead of trusting one arbitrary URL.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observed_media: Vec<ObservedMedia>,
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
    /// How this candidate's metadata (and any direct-media URL) was obtained.
    /// The whole research/media stack shares ONE `MediaCandidate`; this field
    /// is what lets a browser-observed card be told apart from a provider-API
    /// card without inventing a second schema. See [`RetrievalMethod`].
    pub retrieval_method: RetrievalMethod,
    /// Why `direct_media_url`, if present, is trusted — one compact statement
    /// naming the page observation behind it. `None` exactly when there is no
    /// direct URL, so the audit line can never outlive the evidence it
    /// describes (metadata is never download evidence).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
}

/// How a [`MediaCandidate`]'s facts (and any direct-media URL) were
/// retrieved. Kept deliberately small: it names the *source of truth*, not a
/// provider list, so it never grows into a second taxonomy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetrievalMethod {
    /// Read from a live browser tab by the read-only `MEDIA_PROBE`. The ONLY
    /// value this crate produces today, and the only one entitled to claim a
    /// browser-observed `direct_media_url`.
    BrowserProbe,
    /// From a keyed provider API (e.g. the BYOK Pexels API). Carries metadata
    /// but never a browser-observed direct-media URL — there was no page to
    /// observe.
    ProviderApi,
}

/// The single human-readable statement of *why* a direct-media URL is
/// trusted, derived from the same `ObservedMediaEvidence` that produced it.
/// One place, so a card and its report can never disagree about the reason.
pub fn evidence_statement(media: &ObservedMedia) -> String {
    let source = match media.evidence {
        ObservedMediaEvidence::VideoElement => "a <video> element's resolved source",
        ObservedMediaEvidence::DownloadHref => "an exposed download href that is a media file",
        ObservedMediaEvidence::ImageElement => "an <img> element's resolved source",
    };
    format!("observed on page via {}: {}", source, media.url)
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
      // Full source ladder (quality/format variants) — METADATA ONLY; the
      // evidence reader never consumes this, so a <source> here can never
      // be promoted to direct_media_url on its own.
      sources: Array.from(v.querySelectorAll('source[src]')).map((s) => abs(s.getAttribute('src'))),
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
  // Author + publish date as METADATA (og/meta tags and JSON-LD), never as
  // acquisition evidence.
  const authorMeta = meta(['author', 'article:author', 'og:article:author', 'dc.creator', 'twitter:site']);
  const dateMeta = meta(['article:published_time', 'og:article:published_time', 'date', 'dc.date', 'datePublished', 'uploadDate']);
  // JSON-LD VideoObject — METADATA ONLY. `contentUrl` recorded here is the
  // page's own claim about its video; it is NEVER treated as observed
  // download evidence (the evidence reader ignores this object entirely).
  let jsonLd = null;
  try {
    const blocks = Array.from(document.querySelectorAll('script[type="application/ld+json"]'));
    for (const block of blocks) {
      let data = null;
      try { data = JSON.parse(block.textContent || 'null'); } catch (e) { continue; }
      const stack = (Array.isArray(data) ? data : [data]).slice();
      while (stack.length) {
        const node = stack.shift();
        if (!node || typeof node !== 'object') continue;
        const t = node['@type'];
        const isVideo = t === 'VideoObject' || (Array.isArray(t) && t.indexOf('VideoObject') >= 0);
        if (isVideo) {
          const author = node.author && (typeof node.author === 'string' ? node.author : node.author.name) || null;
          jsonLd = {
            // Metadata claims — NOT download evidence.
            contentUrl: abs(node.contentUrl || null),
            name: node.name || null,
            description: node.description || null,
            uploadDate: node.uploadDate || null,
            duration: typeof node.duration === 'string' ? node.duration : null,
            width: (node.width === undefined || node.width === null) ? null : node.width,
            height: (node.height === undefined || node.height === null) ? null : node.height,
            author: author,
            genre: node.genre || null,
            thumbnailUrl: abs(node.thumbnailUrl || null)
          };
          stack.length = 0;
          break;
        }
        if (node['@graph']) {
          const g = node['@graph'];
          (Array.isArray(g) ? g : [g]).forEach((x) => stack.push(x));
        }
      }
      if (jsonLd) break;
    }
  } catch (e) { jsonLd = null; }
  // Audio metadata — METADATA ONLY (this validator has no audio kind to
  // acquire against; the source is recorded so a human can read it).
  const audio = Array.from(document.querySelectorAll('audio')).slice(0, 3).map((a) => ({
    src: abs(a.currentSrc || a.getAttribute('src')),
    duration: (typeof a.duration === 'number' && isFinite(a.duration) && a.duration > 0)
      ? Math.round(a.duration * 1000) : null
  }));
  return JSON.stringify({
    url: location.href,
    title: meta(['og:title', 'twitter:title']) || document.title || null,
    ogImage: abs(meta(['og:image', 'twitter:image'])),
    licenseMeta: meta(['og:license', 'license', 'dc.license']),
    licenseHref: license ? abs(license.getAttribute('href')) : null,
    downloadHref: download ? abs(download.getAttribute('href')) : null,
    downloadLabel: download ? text(download).slice(0, 80) || null : null,
    author: authorMeta,
    uploadDate: dateMeta,
    jsonLd: jsonLd,
    audio: audio,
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

/// Direct-media evidence observed on the source page.
///
/// `Some` means: the browser actually saw this URL as a media resource while
/// reading the candidate's page. That is the whole invariant, and it is what
/// makes the URL safe to hand to acquisition later — the tab is recycled
/// long before acquisition runs, so this captured evidence is the only
/// legitimate bridge between research and download.
///
/// What is deliberately NOT evidence, ever:
///
/// - the page URL itself (`…/video/123` is not `…/video/123.mp4`),
/// - a preview/poster/og:image URL unless the page ALSO exposed that exact
///   URL as a media resource,
/// - a guessed or assembled URL of any kind.
///
/// Only three page-observed sources qualify, in this fixed order, so the
/// selection is deterministic rather than "whichever came first":
///
/// 1. a `<video>`/`<source>` element's resolved `src` (a real media element),
/// 2. an exposed download href that IS a media file (the page points at it),
/// 3. an `<img>` element's resolved `src` when nothing above qualifies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ObservedMedia {
    pub url: String,
    pub kind: ObservedMediaKind,
    /// Which page structure produced this URL — the audit trail for why we
    /// believe it. Never omitted.
    pub evidence: ObservedMediaEvidence,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservedMediaKind {
    Video,
    Image,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservedMediaEvidence {
    /// A `<video>` or `<source>` element's resolved source.
    VideoElement,
    /// An anchor the page exposes whose href is a media file.
    DownloadHref,
    /// An `<img>` element's resolved source.
    ImageElement,
}

/// Every media URL this probe actually observed, most-authoritative first.
/// Pure, so all of it is unit-tested without a browser.
pub fn observed_media(probe: &serde_json::Value, page_url: &str) -> Vec<ObservedMedia> {
    let mut out: Vec<ObservedMedia> = Vec::new();
    let mut push = |url: Option<String>,
                    kind: ObservedMediaKind,
                    evidence: ObservedMediaEvidence,
                    width: Option<u32>,
                    height: Option<u32>,
                    duration_ms: Option<u64>| {
        let Some(url) = url else { return };
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return;
        }
        // The page's own URL is never its media file.
        if page_url.eq_ignore_ascii_case(&url) {
            return;
        }
        if out.iter().any(|seen| seen.url == url) {
            return;
        }
        out.push(ObservedMedia {
            url,
            kind,
            evidence,
            width,
            height,
            duration_ms,
        });
    };

    if let Some(list) = probe.get("videos").and_then(|value| value.as_array()) {
        for video in list {
            push(
                text(video.get("src")),
                ObservedMediaKind::Video,
                ObservedMediaEvidence::VideoElement,
                number(video.get("width")).map(|value| value as u32),
                number(video.get("height")).map(|value| value as u32),
                number(video.get("duration")).filter(|value| *value > 0),
            );
        }
    }
    if let Some(href) = text(probe.get("downloadHref")) {
        if is_direct_media(Some(&href)) {
            push(
                Some(href),
                ObservedMediaKind::Video,
                ObservedMediaEvidence::DownloadHref,
                None,
                None,
                None,
            );
        }
    }
    if let Some(list) = probe.get("images").and_then(|value| value.as_array()) {
        for image in list {
            push(
                text(image.get("src")),
                ObservedMediaKind::Image,
                ObservedMediaEvidence::ImageElement,
                number(image.get("width")).map(|value| value as u32),
                number(image.get("height")).map(|value| value as u32),
                None,
            );
        }
    }
    out
}

/// Pick the observed URL to acquire for a requested kind.
///
/// Selection is evidence-driven and explicit, never "whatever came first":
/// the first entry whose observed kind matches the request. A page that
/// exposed only images yields NO video evidence — which is the honest
/// answer, and much better than handing the pipeline a JPEG that fails
/// magic validation three stages later.
pub fn select_observed<'a>(
    observed: &'a [ObservedMedia],
    kind: ObservedMediaKind,
) -> Option<&'a ObservedMedia> {
    observed.iter().find(|media| media.kind == kind)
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
    let facts = page_facts(probe, provenance_url);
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
    let preview_url = facts
        .og_image
        .clone()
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

    // Captured HERE, while the page is still open: the tab is recycled long
    // before acquisition runs, so evidence not captured now is gone. The
    // preview is never promoted on its own — only a URL the page exposed as a
    // media resource qualifies (see `observed_media`).
    let observed = observed_media(probe, &facts.url);
    let direct_media_url = observed.first().map(|media| media.url.clone());
    let evidence = observed.first().map(evidence_statement);
    MediaCandidate {
        source_domain: facts.source_domain,
        title: facts.title,
        preview_url,
        direct_media_url,
        observed_media: observed,
        duration_ms,
        width,
        height,
        aspect_ratio: aspect_ratio(width, height),
        license: facts.license,
        downloadability: facts.downloadability,
        provenance_url: facts.url,
        tab_id: tab_id.map(str::to_string),
        trust: crate::browser::perception::model::Trust::tag().as_str().to_string(),
        retrieval_method: RetrievalMethod::BrowserProbe,
        evidence,
    }
}

/// Page-level facts shared by [`normalize`] and [`normalize_each`]: title,
/// license, download affordance, canonical URL. Extracted so the two shapes
/// cannot disagree about what the page stated — a per-video card and the
/// page card report the same terms, or the license story splits by code path.
struct PageFacts {
    title: Option<String>,
    og_image: Option<String>,
    license: Option<String>,
    downloadability: Downloadability,
    url: String,
    source_domain: String,
}

fn page_facts(probe: &serde_json::Value, provenance_url: &str) -> PageFacts {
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
    PageFacts {
        title: text(probe.get("title")),
        og_image: text(probe.get("ogImage")),
        license,
        downloadability,
        source_domain: crate::browser::research_budget::registrable_domain(&url)
            .unwrap_or_else(|| "unknown".to_string()),
        url,
    }
}

/// One candidate per exposed video element, for scan batches.
///
/// [`normalize`] answers "what is this page" (one card: first video's
/// dimensions, first duration, first observed URL). A scan batch must answer
/// "what NEW footage appeared in this viewport" — one card per `<video
/// src>`, each carrying its own duration, dimensions and direct URL, sharing
/// the page's title, license and provenance. That is what makes a batch yield
/// up to `SCAN_BATCH_TARGET` cards and four batches reach the 15–20 depth
/// the product requires, instead of one card per viewport (five total).
///
/// Entries without a `src` are skipped: a video element the page never gave a
/// source has no acquirable bytes, and a card without media evidence is the
/// failure `is_presentable` exists to prevent.
pub fn normalize_each(
    probe: &serde_json::Value,
    provenance_url: &str,
    tab_id: Option<&str>,
) -> Vec<MediaCandidate> {
    let facts = page_facts(probe, provenance_url);
    let trust = crate::browser::perception::model::Trust::tag()
        .as_str()
        .to_string();
    probe
        .get("videos")
        .and_then(|value| value.as_array())
        .map(|videos| {
            videos
                .iter()
                .filter_map(|video| {
                    let src = text(video.get("src"))?;
                    let width = number(video.get("width")).map(|n| n as u32);
                    let height = number(video.get("height")).map(|n| n as u32);
                    let duration_ms =
                        number(video.get("duration")).filter(|ms| *ms > 0);
                    let entry = ObservedMedia {
                        url: src.clone(),
                        kind: ObservedMediaKind::Video,
                        evidence: ObservedMediaEvidence::VideoElement,
                        width,
                        height,
                        duration_ms,
                    };
                    let statement = evidence_statement(&entry);
                    Some(MediaCandidate {
                        source_domain: facts.source_domain.clone(),
                        title: facts.title.clone(),
                        preview_url: text(video.get("poster"))
                            .or_else(|| facts.og_image.clone()),
                        direct_media_url: Some(src),
                        observed_media: vec![entry],
                        duration_ms,
                        width,
                        height,
                        aspect_ratio: aspect_ratio(width, height),
                        license: facts.license.clone(),
                        downloadability: facts.downloadability.clone(),
                        provenance_url: facts.url.clone(),
                        tab_id: tab_id.map(str::to_string),
                        trust: trust.clone(),
                        retrieval_method: RetrievalMethod::BrowserProbe,
                        evidence: Some(statement),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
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
    fn an_observed_video_element_becomes_direct_media_evidence() {
        // The exact bridge 8.2 needed: the page exposed <video src>, and that
        // observed URL is now carried by the candidate.
        let candidate = normalize(&payload(), "https://fallback.example", Some("tab-2"));
        assert_eq!(
            candidate.direct_media_url.as_deref(),
            Some("https://videos.pexels.com/a.mp4")
        );
        assert_eq!(
            candidate.observed_media[0].evidence,
            ObservedMediaEvidence::VideoElement
        );
        assert_eq!(candidate.observed_media[0].kind, ObservedMediaKind::Video);
    }

    #[test]
    fn retrieval_method_and_evidence_travel_with_the_candidate() {
        // Phase 14: ONE MediaCandidate contract, extended only with how it was
        // retrieved and why its direct URL is trusted — no second schema.
        let candidate = normalize(&payload(), "https://fallback.example", Some("tab-2"));
        assert_eq!(candidate.retrieval_method, RetrievalMethod::BrowserProbe);
        let evidence = candidate
            .evidence
            .as_deref()
            .expect("a browser-observed direct URL must carry its evidence");
        assert!(evidence.contains("video"), "{evidence}");
        assert!(evidence.contains("https://videos.pexels.com/a.mp4"), "{evidence}");
    }

    #[test]
    fn no_direct_url_means_no_evidence_statement() {
        // Evidence never outlives the URL it describes: a candidate with no
        // browser-observed media must not carry a dangling audit line.
        let probe = json!({ "url": "https://site.example/page", "title": "Page" });
        let candidate = normalize(&probe, "https://site.example/page", None);
        assert_eq!(candidate.direct_media_url, None);
        assert_eq!(candidate.evidence, None, "metadata is never download evidence");
        assert_eq!(candidate.retrieval_method, RetrievalMethod::BrowserProbe);
    }

    #[test]
    fn a_json_ld_content_url_is_metadata_never_direct_media() {
        // Phase 15's hard line: the probe now reads JSON-LD VideoObject, but
        // `contentUrl` is the PAGE'S CLAIM about its video, not a media
        // resource the browser observed. It must never reach direct_media_url.
        let probe = json!({
            "url": "https://site.example/watch/1",
            "title": "A clip",
            "author": "Some Creator",
            "uploadDate": "2026-01-02",
            "jsonLd": {
                "contentUrl": "https://cdn.example/claimed.mp4",
                "name": "A clip",
                "uploadDate": "2026-01-02",
                "author": "Some Creator"
            },
            "audio": [{ "src": "https://cdn.example/audio.ogg", "duration": 1200u64 }],
            "videos": [{ "src": null, "sources": ["https://cdn.example/ladder.m3u8"] }],
            "images": []
        });
        let candidate = normalize(&probe, "https://site.example/watch/1", None);
        assert_eq!(
            candidate.direct_media_url, None,
            "a JSON-LD contentUrl must never become direct_media_url"
        );
        assert!(candidate.observed_media.is_empty());
        assert_eq!(candidate.evidence, None);
        // The metadata itself is still captured for the human UI.
        assert_eq!(
            candidate.retrieval_method,
            RetrievalMethod::BrowserProbe,
            "metadata came from the probe but carries no acquisition claim"
        );
    }

    #[test]
    fn the_probe_does_not_read_forbidden_actuator_tokens() {
        // Guard the new metadata additions stayed read-only.
        for forbidden in ["fetch(", "eval(", "location.href =", "window.open"] {
            assert!(
                !MEDIA_PROBE.contains(forbidden),
                "MEDIA_PROBE must stay read-only; found `{forbidden}`"
            );
        }
    }

    #[test]
    fn each_exposed_video_becomes_its_own_card_with_its_own_measurements() {
        // The scan-batch contract: one probe, one card per <video src>, each
        // carrying its own duration, dimensions and direct URL while sharing
        // the page's title, license and provenance. The src-less element is
        // not a card — it has no acquirable bytes.
        let probe = json!({
            "url": "https://site.example/listing",
            "title": "Listing",
            "ogImage": "https://site.example/social.jpg",
            "licenseMeta": null,
            "licenseHref": "https://site.example/terms",
            "downloadHref": null,
            "downloadLabel": null,
            "videos": [
                {"src": "https://cdn.example/a.mp4", "poster": "https://cdn.example/a.jpg", "duration": 12_000u64, "width": 1920u64, "height": 1080u64},
                {"src": "https://cdn.example/b.mp4", "poster": null, "duration": 30_000u64, "width": 1080u64, "height": 1920u64},
                {"poster": "https://cdn.example/ghost.jpg", "duration": 5_000u64}
            ],
            "images": []
        });
        let cards = normalize_each(&probe, "https://fallback.example", Some("tab-9"));
        assert_eq!(cards.len(), 2, "the src-less element must not become a card");
        assert_eq!(
            cards[0].direct_media_url.as_deref(),
            Some("https://cdn.example/a.mp4")
        );
        assert_eq!(cards[0].duration_ms, Some(12_000));
        assert_eq!(cards[0].aspect_ratio.as_deref(), Some("16:9"));
        assert_eq!(
            cards[0].preview_url.as_deref(),
            Some("https://cdn.example/a.jpg")
        );
        assert_eq!(
            cards[1].direct_media_url.as_deref(),
            Some("https://cdn.example/b.mp4")
        );
        assert_eq!(cards[1].aspect_ratio.as_deref(), Some("9:16"));
        // Shared page facts, not per-video inventions.
        for card in &cards {
            assert_eq!(card.title.as_deref(), Some("Listing"));
            assert_eq!(card.provenance_url, "https://site.example/listing");
            assert_eq!(card.tab_id.as_deref(), Some("tab-9"));
            assert_eq!(
                card.license.as_deref(),
                Some("terms stated at https://site.example/terms")
            );
            assert!(card.is_presentable());
        }
        // And the page-level shape is unchanged by the refactor that shares
        // those facts: same probe, same single card as before.
        let page = normalize(&probe, "https://fallback.example", Some("tab-9"));
        assert_eq!(
            page.direct_media_url.as_deref(),
            Some("https://cdn.example/a.mp4")
        );
        assert_eq!(page.title.as_deref(), Some("Listing"));
    }

    #[test]
    fn an_observed_image_becomes_evidence_when_no_video_qualifies() {        let probe = json!({
            "url": "https://site.example/gallery",
            "title": "Gallery",
            "ogImage": "https://site.example/social.jpg",
            "videos": [],
            "images": [{
                "src": "https://site.example/photo.jpg",
                "width": 1600u64,
                "height": 900u64
            }]
        });
        let candidate = normalize(&probe, "https://fallback.example", None);
        assert_eq!(
            candidate.direct_media_url.as_deref(),
            Some("https://site.example/photo.jpg")
        );
        assert_eq!(
            candidate.observed_media[0].evidence,
            ObservedMediaEvidence::ImageElement
        );
    }

    #[test]
    fn an_exposed_download_href_is_evidence_but_a_non_media_href_is_not() {
        // The page pointing at a real media file IS observed evidence.
        let with_file = json!({
            "url": "https://site.example/clip",
            "title": "Clip",
            "downloadHref": "https://site.example/files/clip.mp4",
            "videos": [],
            "images": []
        });
        let candidate = normalize(&with_file, "https://fallback.example", None);
        assert_eq!(
            candidate.direct_media_url.as_deref(),
            Some("https://site.example/files/clip.mp4")
        );
        assert_eq!(
            candidate.observed_media[0].evidence,
            ObservedMediaEvidence::DownloadHref
        );

        // A "download" anchor that leads to a page is NOT a media file.
        let page_link = json!({
            "url": "https://site.example/clip",
            "title": "Clip",
            "downloadHref": "https://site.example/checkout",
            "downloadLabel": "Download",
            "videos": [],
            "images": []
        });
        let candidate = normalize(&page_link, "https://fallback.example", None);
        assert_eq!(
            candidate.direct_media_url, None,
            "an anchor to a page is never media evidence"
        );
        assert_eq!(candidate.downloadability, Downloadability::Interactive);
    }

    #[test]
    fn a_preview_url_alone_is_never_promoted_to_evidence() {
        // The forbidden inference. og:image/poster are real images the page
        // shows, but they are not the asset — and here the page exposes no
        // media resource at all, so there is nothing to promote.
        let probe = json!({
            "url": "https://site.example/clip",
            "title": "Clip",
            "ogImage": "https://site.example/social-preview.jpg",
            "videos": [{ "src": null, "poster": "https://site.example/poster.jpg" }],
            "images": []
        });
        let candidate = normalize(&probe, "https://fallback.example", None);
        assert_eq!(candidate.preview_url.as_deref(), Some("https://site.example/social-preview.jpg"));
        assert_eq!(
            candidate.direct_media_url, None,
            "preview_url must never become direct_media_url"
        );
        assert!(candidate.observed_media.is_empty());
    }

    #[test]
    fn the_page_url_is_never_its_own_media_evidence() {
        let probe = json!({
            "url": "https://site.example/video/123",
            "title": "Clip",
            "videos": [{ "src": "https://site.example/video/123" }],
            "images": []
        });
        let candidate = normalize(&probe, "https://fallback.example", None);
        assert_eq!(
            candidate.direct_media_url, None,
            "a page URL is not a media URL"
        );
    }

    #[test]
    fn a_guessed_extension_is_impossible_by_construction() {
        // Nothing in normalize appends, rewrites or completes a URL: the only
        // strings it can emit are strings the probe returned. A page exposing
        // an extensionless URL yields exactly that URL, never a `.mp4` guess.
        let probe = json!({
            "url": "https://site.example/video/123",
            "title": "Clip",
            "videos": [{ "src": "https://cdn.example/stream/123" }],
            "images": []
        });
        let candidate = normalize(&probe, "https://fallback.example", None);
        assert_eq!(
            candidate.direct_media_url.as_deref(),
            Some("https://cdn.example/stream/123")
        );
        assert!(!candidate
            .direct_media_url
            .as_deref()
            .unwrap_or("")
            .ends_with(".mp4"));
    }

    #[test]
    fn multiple_observed_urls_select_deterministically() {
        // Order is authority (video element, then download href, then image),
        // never "whichever the DOM happened to yield". Same input, same pick,
        // every time.
        let probe = json!({
            "url": "https://site.example/clip",
            "title": "Clip",
            "ogImage": "https://site.example/social.jpg",
            "downloadHref": "https://site.example/dl/clip.webm",
            "videos": [
                { "src": "https://cdn.example/first.mp4", "width": 640u64, "height": 360u64 },
                { "src": "https://cdn.example/second.mp4", "width": 1920u64, "height": 1080u64 }
            ],
            "images": [{ "src": "https://site.example/photo.jpg" }]
        });
        let first = normalize(&probe, "https://fallback.example", None);
        let second = normalize(&probe, "https://fallback.example", None);
        assert_eq!(first.direct_media_url, second.direct_media_url);
        assert_eq!(
            first.direct_media_url.as_deref(),
            Some("https://cdn.example/first.mp4"),
            "video elements outrank the download href, which outranks images"
        );
        assert_eq!(first.observed_media.len(), 4);
        // The whole set is retained so acquisition can choose on evidence.
        assert!(first
            .observed_media
            .iter()
            .any(|m| m.url == "https://cdn.example/second.mp4" && m.width == Some(1920)));
    }

    #[test]
    fn observed_evidence_survives_serialization_and_a_dead_tab() {
        // The recycling fact: by acquisition time the tab is gone. The
        // evidence must live in the candidate itself, so a round trip through
        // the persisted session keeps it.
        let candidate = normalize(&payload(), "https://fallback.example", Some("tab-2"));
        let json = serde_json::to_string(&candidate).unwrap();
        let back: MediaCandidate = serde_json::from_str(&json).unwrap();
        assert_eq!(back.direct_media_url, candidate.direct_media_url);
        assert_eq!(back.observed_media, candidate.observed_media);
        assert_eq!(back.observed_media[0].url, "https://videos.pexels.com/a.mp4");
    }

    #[test]
    fn a_candidate_without_media_evidence_stays_empty_rather_than_guessed() {
        let probe = json!({ "url": "https://site.example/page", "title": "Page" });
        let candidate = normalize(&probe, "https://fallback.example", None);
        assert_eq!(candidate.direct_media_url, None);
        assert!(candidate.observed_media.is_empty());
        // A title is enough to present the page; it is NOT enough to claim a
        // file exists. Presentable and acquirable are different questions.
        assert!(candidate.is_presentable());
        assert_eq!(candidate.downloadability, Downloadability::Unknown);
    }

    #[test]
    fn non_http_media_urls_are_not_evidence() {
        let probe = json!({
            "url": "https://site.example/clip",
            "title": "Clip",
            "videos": [{ "src": "blob:https://site.example/1234" }],
            "images": [{ "src": "data:image/png;base64,AAAA" }]
        });
        let candidate = normalize(&probe, "https://fallback.example", None);
        assert_eq!(
            candidate.direct_media_url, None,
            "blob:/data: URLs are not fetchable media evidence"
        );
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