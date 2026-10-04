//! Page identity, page type, authentication state, and scroll.
//!
//! This is what lets the agent tell one observation from the next. Without it
//! every re-perceive looks like an unrelated webpage, and the agent cannot tell
//! a navigation from a re-render, a popup from a redirect, or an OAuth handoff
//! from a fresh session.
//!
//! The identifiers produced here are the *only* ones the agent sees. CDP's
//! `frameId`, `loaderId` and `nodeId` are consumed here and never forwarded.

use std::collections::BTreeMap;

use crate::browser::perception::model::{
    AuthState, Confidence, CredentialClass, PageElement, PageType, Scroll,
};

use super::ax_extract::AxTree;
use super::geometry::Viewport;

/// `scheme://host[:port]`, or empty when the URL is not parseable.
///
/// `about:blank` and `data:` deliberately produce an empty origin rather than a
/// fabricated one: an invented origin would look like a real site to anything
/// matching on it.
pub fn origin_of(url: &str) -> String {
    let trimmed = url.trim();
    let Some(scheme_end) = trimmed.find("://") else {
        return String::new();
    };
    let scheme = &trimmed[..scheme_end];
    let rest = &trimmed[scheme_end + 3..];
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    // `about:blank` and friends have no `://` at all, so they land here empty.
    if authority.is_empty() {
        return String::new();
    }
    format!("{scheme}://{authority}")
}

/// True for URLs that cannot be navigated meaningfully.
pub fn is_opaque_url(url: &str) -> bool {
    origin_of(url).is_empty()
}

/// Classify the page, with an honest confidence.
///
/// Page type is a hint for routing and for deciding whether a result page is
/// worth scanning; it is never used to justify an action. That is why a low
/// confidence is a normal outcome rather than an error.
pub fn classify_page_type(
    url: &str,
    title: &str,
    elements: &[PageElement],
) -> (PageType, Confidence) {
    let haystack = format!("{url} {title}").to_lowercase();

    if haystack.contains("captcha") || haystack.contains("are you a robot") {
        return (PageType::Error, Confidence::High);
    }
    if has_role(elements, "video")
        || haystack.contains("youtube.com/watch")
        || haystack.contains("vimeo.com/")
    {
        return (PageType::VideoPlayer, Confidence::High);
    }
    if haystack.contains("/login")
        || haystack.contains("/signin")
        || haystack.contains("/auth")
        || haystack.contains("accounts.google.com")
    {
        return (PageType::Login, Confidence::High);
    }
    if has_role(elements, "form") {
        return (PageType::Form, Confidence::Medium);
    }
    // A results page is recognisable by repetition: many sibling controls under
    // distinct named containers. That is a shape we already compute, so the
    // signal is free and hard to fake by title alone.
    let download_buttons = elements
        .iter()
        .filter(|e| e.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("download")))
        .count();
    let named = elements
        .iter()
        .filter(|e| e.name.as_deref().is_some_and(|n| !n.trim().is_empty()))
        .count();
    // Repeated identically-named controls are the evidence. Requiring extra
    // named elements alongside them was wrong: a card whose only control is
    // `Download` has no second interactive element, because the card title is
    // StaticText and carries no affordance.
    let _ = named;
    if download_buttons >= 3 {
        return (PageType::SearchResults, Confidence::Medium);
    }
    // Deliberately no URL-only branch. `?q=` is how a marketing page reached
    // through a query string once classified itself as SearchResults in a live
    // gate, and the agent was told it was looking at results it had not seen.
    // A results page must be evidenced by repeated, named result controls.
    if has_role(elements, "article") || haystack.contains("/blog") {
        return (PageType::Article, Confidence::Low);
    }
    if haystack.contains("/settings") || haystack.contains("/preferences") {
        return (PageType::Settings, Confidence::Medium);
    }
    (PageType::Unknown, Confidence::Low)
}

fn has_role(elements: &[PageElement], role: &str) -> bool {
    elements.iter().any(|e| e.role.eq_ignore_ascii_case(role))
}

/// Detect whether the page is blocking on authentication.
///
/// Signals are recorded rather than a bare boolean so the agent can say *why*
/// it is stuck, and so a later observation can tell "still blocked" from
/// "blocked differently".
pub fn detect_auth(elements: &[PageElement], page_type: PageType) -> (AuthState, Vec<String>) {
    let mut signals: Vec<String> = Vec::new();

    let credential_fields = elements
        .iter()
        .filter(|e| e.credential != CredentialClass::None)
        .count();
    if credential_fields > 0 {
        signals.push(format!("{credential_fields} credential field(s) present"));
    }

    if elements
        .iter()
        .any(|e| e.name.as_deref().unwrap_or_default().to_lowercase().contains("captcha"))
    {
        signals.push("captcha".to_string());
        return (AuthState::CaptchaRequired, signals);
    }

    if page_type == PageType::Login || !signals.is_empty() {
        return (AuthState::Required, signals);
    }
    (AuthState::None, signals)
}

/// Build the scroll view of the page.
pub fn scroll_model(viewport: &Viewport) -> Scroll {
    Scroll {
        y: viewport.scroll_y,
        height: viewport.scroll_height,
        viewport: viewport.inner_height,
        at_bottom: viewport.at_bottom(),
    }
}

/// A coarse band for a count, so ordinary churn cannot move the page id.
///
/// Exact counts made the id hypersensitive: DuckDuckGo's home page rotates
/// promotional tiles, so `element_count`/`entity_count` fluctuated by a couple
/// between two perceives seconds apart. Every ref then read as `STALE_PAGE` and
/// the research coordinator could not click a search box it had just found on a
/// page that had not meaningfully changed. Powers of two keep the property the
/// id exists for — a real structural change (10 → 40 elements) still crosses a
/// band and moves the id — while absorbing the noise a live page produces.
fn band(count: usize) -> usize {
    if count < 2 {
        return count;
    }
    let mut edge = 1usize;
    while edge.saturating_mul(2) <= count {
        edge *= 2;
    }
    edge
}

/// A page identity that changes when the page meaningfully changes.
///
/// Deliberately derived from observable page state rather than a CDP loader id:
/// it must be reproducible by anything that can see the page, and it must move
/// on navigation so [`crate::browser::perception::cache`] treats the next
/// observation as mandatory rather than optional.
pub fn state_id(url: &str, loading: bool, element_count: usize, entity_count: usize) -> String {
    format!(
        "{url}|{loading}|{}|{}",
        band(element_count),
        band(entity_count)
    )
}

/// Bounded page prose, for the agent to read when elements are not enough.
///
/// Hard-capped: `relevant_text` is the one field that could smuggle a whole
/// page into the model's context, which is the "here are 500,000 characters of
/// HTML" failure the model exists to avoid.
pub const RELEVANT_TEXT_LIMIT: usize = 2_000;

pub fn relevant_text(ax: &AxTree) -> String {
    let mut out = String::new();
    for node in ax.iter() {
        if node.role != "StaticText" {
            continue;
        }
        let Some(text) = node.name.as_deref() else {
            continue;
        };
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(text);
        if out.len() >= RELEVANT_TEXT_LIMIT {
            out.truncate(RELEVANT_TEXT_LIMIT);
            break;
        }
    }
    out
}

/// Collect the accessible names of the page's elements, for logging and diff
/// summaries. Not agent-facing context.
pub fn name_index(elements: &[PageElement]) -> BTreeMap<String, String> {
    elements
        .iter()
        .filter_map(|e| e.name.as_deref().map(|n| (e.r#ref.clone(), n.to_string())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::perception::model::{CredentialClass, MediaField, PageEntity};

    fn element(role: &str, name: Option<&str>) -> PageElement {
        PageElement {
            r#ref: "e1".to_string(),
            role: role.to_string(),
            name: name.map(str::to_string),
            value: None,
            credential: CredentialClass::None,
            actions: vec!["click".to_string()],
            enabled: true,
            visible: true,
            confidence: Confidence::High,
            bounds: None,
            frame_id: None,
            ordinal: None,
        }
    }

    fn text_element() -> PageElement {
        let mut e = element("textbox", Some("Password"));
        e.actions = vec!["click".to_string(), "type".to_string()];
        e.credential = CredentialClass::Password;
        e
    }

    #[test]
    fn extracts_origins() {
        assert_eq!(origin_of("https://www.pexels.com/search/videos/"), "https://www.pexels.com");
        assert_eq!(origin_of("http://localhost:5173/x"), "http://localhost:5173");
        assert_eq!(origin_of("https://a.b/c?d=e#f"), "https://a.b");
    }

    #[test]
    fn opaque_urls_have_no_origin() {
        assert_eq!(origin_of("about:blank"), "");
        assert_eq!(origin_of("data:text/html,<b>x"), "");
        assert!(is_opaque_url("about:blank"));
        assert!(!is_opaque_url("https://x.com"));
    }

    #[test]
    fn classifies_login_pages() {
        let (kind, confidence) =
            classify_page_type("https://site.com/login", "Sign in", &[]);
        assert_eq!(kind, PageType::Login);
        assert_eq!(confidence, Confidence::High);
    }

    #[test]
    fn classifies_video_players() {
        let (kind, _) =
            classify_page_type("https://youtube.com/watch?v=1", "", &[]);
        assert_eq!(kind, PageType::VideoPlayer);
    }

    /// Repetition is the signal, not the word "results".
    #[test]
    fn classifies_result_pages_by_repetition() {
        let mut elements: Vec<PageElement> = (0..6)
            .map(|i| {
                let mut e = element("button", Some("Download"));
                e.r#ref = format!("e{i}");
                e
            })
            .collect();
        for (i, e) in elements.iter_mut().enumerate() {
            if i % 2 == 0 {
                e.name = Some(format!("Clip {}", i));
            }
        }
        let (kind, _) = classify_page_type("https://site.com/browse", "Browse", &elements);
        assert_eq!(kind, PageType::SearchResults);
    }

    #[test]
    fn a_single_download_is_not_a_result_page() {
        let (kind, _) = classify_page_type(
            "https://site.com/item",
            "Item",
            &[element("button", Some("Download"))],
        );
        assert_eq!(kind, PageType::Unknown);
    }

    /// Regression from a live gate: DuckDuckGo served its browser-upsell page
    /// at a `?q=` URL. The URL heuristic classified that marketing page as
    /// SearchResults, so the agent believed it was looking at results it had
    /// never perceived.
    #[test]
    fn a_search_url_alone_never_implies_a_results_page() {
        let (kind, confidence) = classify_page_type(
            "https://duckduckgo.com/?q=cinematic+mountain+drone",
            "DuckDuckGo",
            &[
                element("button", Some("Close menu")),
                element("link", Some("iOS Browser")),
                element("link", Some("About Our Browser")),
            ],
        );
        assert_eq!(
            kind,
            PageType::Unknown,
            "a query string is not evidence of results"
        );
        assert_eq!(confidence, Confidence::Low);
    }

    /// The positive case must still work, or the fix would just blind us.
    #[test]
    fn repeated_named_controls_still_prove_a_results_page() {
        let mut elements: Vec<PageElement> = Vec::new();
        for index in 0..4u32 {
            for name in ["Download", "Preview"] {
                let mut e = element("button", Some(name));
                e.r#ref = format!("e{index}{name}");
                elements.push(e);
            }
        }
        let (kind, confidence) =
            classify_page_type("https://site.com/", "Browse", &elements);
        assert_eq!(kind, PageType::SearchResults);
        assert_eq!(confidence, Confidence::Medium);
    }

    /// Classification is metadata for routing, never a licence to act, so low
    /// confidence must be reachable and must never be silently upgraded.
    #[test]
    fn confidence_is_never_optimistic() {
        let cases = [
            classify_page_type("https://site.com/", "", &[]),
            classify_page_type("https://site.com/x", "x", &[element("button", Some("Go"))]),
            classify_page_type("https://site.com/settings", "Settings", &[]),
        ];
        for (_, confidence) in cases {
            assert_ne!(confidence, Confidence::High, "unknown pages must not be High");
        }
    }

    #[test]
    fn unknown_is_a_normal_outcome() {
        let (kind, confidence) = classify_page_type("https://site.com/", "", &[]);
        assert_eq!(kind, PageType::Unknown);
        assert_eq!(confidence, Confidence::Low, "honest about not knowing");
    }

    #[test]
    fn detects_required_auth_with_a_reason() {
        let (state, signals) = detect_auth(&[text_element()], PageType::Login);
        assert_eq!(state, AuthState::Required);
        assert!(!signals.is_empty(), "the agent must be told why it is stuck");
    }

    #[test]
    fn login_url_alone_is_enough() {
        let (state, _) = detect_auth(&[], PageType::Login);
        assert_eq!(state, AuthState::Required);
    }

    #[test]
    fn captcha_outranks_plain_auth() {
        let (state, signals) = detect_auth(
            &[text_element(), element("textbox", Some("Enter the captcha"))],
            PageType::Login,
        );
        assert_eq!(state, AuthState::CaptchaRequired);
        assert!(signals.contains(&"captcha".to_string()));
    }

    #[test]
    fn an_ordinary_page_needs_no_auth() {
        let (state, signals) =
            detect_auth(&[element("button", Some("Search"))], PageType::SearchResults);
        assert_eq!(state, AuthState::None);
        assert!(signals.is_empty());
    }

    #[test]
    fn state_id_moves_on_navigation() {
        let a = state_id("https://a.com", false, 10, 2);
        let b = state_id("https://b.com", false, 10, 2);
        assert_ne!(a, b);
    }

    #[test]
    fn state_id_moves_when_the_page_keeps_its_url_but_changes() {
        // A single-page app changes its content without changing its URL. If the
        // id did not move, the cache would treat a new page as the old one.
        let before = state_id("https://app.com/", false, 10, 2);
        let after = state_id("https://app.com/", false, 40, 9);
        assert_ne!(before, after);
    }

    #[test]
    fn state_id_is_stable_for_an_unchanged_page() {
        assert_eq!(
            state_id("https://a.com", false, 10, 2),
            state_id("https://a.com", false, 10, 2)
        );
    }

    #[test]
    fn state_id_moves_on_load_state_change() {
        assert_ne!(
            state_id("https://a.com", false, 10, 2),
            state_id("https://a.com", true, 10, 2)
        );
    }

    #[test]
    fn page_churn_does_not_invalidate_refs() {
        // The live failure: a page whose promotional tiles rotate changed its
        // element count by a couple between two perceives, and every ref read
        // as stale. Identity must survive ordinary churn…
        let before = state_id("https://duckduckgo.com/", false, 131, 44);
        let after = state_id("https://duckduckgo.com/", false, 133, 45);
        assert_eq!(
            before, after,
            "a couple of elements coming and going is not a page change"
        );
        // …while a real structural change still moves it.
        assert_ne!(
            before,
            state_id("https://duckduckgo.com/", false, 400, 90)
        );
    }

    #[test]
    fn scroll_reflects_the_viewport() {
        let viewport = Viewport {
            scroll_y: 500.0,
            scroll_height: 3000.0,
            inner_height: 800.0,
            inner_width: 1200.0,
        };
        let scroll = scroll_model(&viewport);
        assert_eq!(scroll.y, 500.0);
        assert_eq!(scroll.height, 3000.0);
        assert_eq!(scroll.viewport, 800.0);
        assert!(!scroll.at_bottom);
    }

    #[test]
    fn relevant_text_collects_static_text_only() {
        let ax = crate::browser::perception::cdp::ax_extract::parse_ax_tree(
            r#"{"nodes":[
                 {"nodeId":"1","role":"StaticText","name":"Alpine Drone 4K"},
                 {"nodeId":"2","role":"button","name":"Download"},
                 {"nodeId":"3","role":"StaticText","name":"  "},
                 {"nodeId":"4","role":"StaticText","name":"18.4s 4K"}]}"#,
        )
        .unwrap();
        assert_eq!(relevant_text(&ax), "Alpine Drone 4K\n18.4s 4K");
    }

    #[test]
    fn relevant_text_is_capped() {
        let long = "x".repeat(RELEVANT_TEXT_LIMIT * 2);
        let ax = crate::browser::perception::cdp::ax_extract::parse_ax_tree(&format!(
            r#"{{"nodes":[{{"nodeId":"1","role":"StaticText","name":"{long}"}}]}}"#
        ))
        .unwrap();
        assert_eq!(relevant_text(&ax).len(), RELEVANT_TEXT_LIMIT);
    }

    #[test]
    fn empty_page_yields_no_text() {
        let ax = crate::browser::perception::cdp::ax_extract::parse_ax_tree(
            r#"{"nodes":[{"nodeId":"1","role":"button","name":"Go"}]}"#,
        )
        .unwrap();
        assert_eq!(relevant_text(&ax), "");
    }

    #[test]
    fn name_index_maps_refs_to_names() {
        let index = name_index(&[element("button", Some("Download"))]);
        assert_eq!(index.get("e1").map(String::as_str), Some("Download"));
    }

    #[test]
    fn media_field_unverified_is_the_default_state() {
        // Present so the module's dependency on the model types is explicit: a
        // missing duration must be `null`, never inferred.
        let field = MediaField::unverified();
        assert_eq!(field.value, None);
        assert!(!field.verified);
        let _ = PageEntity {
            id: "entity-1".to_string(),
            ordinal: 0,
            label: None,
            fields: BTreeMap::new(),
            refs: BTreeMap::new(),
        };
    }
}