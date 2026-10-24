//! Browser-grounded web search (GATE 8).
//!
//! `web_search` runs the REAL agent contract through the embedded browser: a
//! persistent visible tab loads a search engine's HTML surface, structural
//! links (`page.links`: resolved href + block context) come back over the
//! embedded transport, and Rust normalizes them into `SearchCard`s.
//! DuckDuckGo HTML is primary, Bing HTML is a silent fallback; both need NO
//! API key and expose NO search-engine setting.
//!
//! Boundaries (locked): BrowserUse Pi owns acquisition/control, this module
//! owns normalization, Agent X owns decisions, Rust owns execution. The
//! search tab STAYS OPEN on every path — the ephemeral
//! create→reload→links→close cycle was the thing that kept research invisible
//! (and, before the cutover, kept it on the external worker). A search tab is
//! a research artifact the user can see. Results are untrusted web content.

use serde::{Deserialize, Serialize};
use std::time::Instant;

use super::runtime::BrowserRuntimeManager;
use crate::ai::trace::ai_trace;
use base64::Engine as _;

/// One normalized result. `snippet` is best-effort (block context minus the
/// title); `position` is 1-based over KEPT cards.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SearchCard {
    pub title: String,
    pub url: String,
    pub snippet: Option<String>,
    pub domain: String,
    pub position: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchReport {
    pub query: String,
    pub engine: String,
    pub results: Vec<SearchCard>,
    pub latency_ms: u64,
    /// Wall-clock capture time (provenance for web-derived facts).
    pub retrieved_at_ms: u64,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Raw worker link (`page.links`): resolved href, anchor text, block context.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct PageLink {
    text: Option<String>,
    href: Option<String>,
    context: Option<String>,
}

/// Minimal query encoder: unreserved + space-as-+; everything else %XX.
/// Only used for the `?q=` value, never for whole URLs.
pub fn encode_query(query: &str) -> String {
    let mut out = String::with_capacity(query.len());
    for byte in query.bytes() {
        match byte {
            b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Percent-decode (`%XX` + `+` as space). Malformed sequences pass through.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() + 1 && i + 2 <= bytes.len() {
            if let (Some(hi), Some(lo)) = (
                (bytes.get(i + 1).copied()).and_then(hex_val),
                (bytes.get(i + 2).copied()).and_then(hex_val),
            ) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub fn duckduckgo_url(query: &str) -> String {
    format!("https://html.duckduckgo.com/html/?q={}", encode_query(query))
}

pub fn bing_url(query: &str) -> String {
    format!("https://www.bing.com/search?q={}", encode_query(query))
}

fn query_param(href: &str, name: &str) -> Option<String> {
    let query_start = href.find('?')?;
    for pair in href[query_start + 1..].split('&') {
        let mut parts = pair.splitn(2, '=');
        if parts.next() == Some(name) {
            return parts.next().map(str::to_owned);
        }
    }
    None
}

/// Unwrap DuckDuckGo redirect links (`//duckduckgo.com/l/?uddg=<urlenc>`).
fn unwrap_ddg_href(href: &str) -> Option<String> {
    let lower = href.to_ascii_lowercase();
    if !lower.contains("duckduckgo.com/l/") {
        return None;
    }
    let encoded = query_param(href, "uddg")?;
    let decoded = percent_decode(&encoded);
    let decoded = decoded.trim();
    if decoded.to_ascii_lowercase().starts_with("https://") {
        Some(decoded.to_owned())
    } else {
        None
    }
}

/// Unwrap Bing click wrappers (`/ck/a?...&u=a1<base64url>`). Best-effort:
/// undecodable entries are skipped, never fabricated.
fn unwrap_bing_href(href: &str) -> Option<String> {
    if !href.contains("/ck/a") {
        return None;
    }
    let encoded = query_param(href, "u")?;
    // Strip the `a<digit>` version prefix (e.g. `a1`).
    let stripped = encoded
        .strip_prefix('a')
        .and_then(|rest| {
            let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
            if digits == 0 {
                None
            } else {
                Some(&rest[digits..])
            }
        })
        .unwrap_or(&encoded);
    let mut padded = stripped.replace('-', "+").replace('_', "/");
    while padded.len() % 4 != 0 {
        padded.push('=');
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(&padded)
        .ok()?;
    let url = String::from_utf8(decoded).ok()?;
    let url = url.trim().to_owned();
    if url.to_ascii_lowercase().starts_with("https://") {
        Some(url)
    } else {
        None
    }
}

/// True for engine redirect wrappers. Such hrefs are ONLY usable unwrapped —
/// passing one through as an absolute URL would hand Agent X a link back to
/// the search engine itself.
fn is_redirect_wrapper(href: &str) -> bool {
    href.to_ascii_lowercase().contains("duckduckgo.com/l/") || href.contains("/ck/a")
}

/// Resolve a worker href to a directly usable https URL, or None.
/// Engine-internal wrappers that cannot be unwrapped are dropped.
fn normalize_result_href(href: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty() {
        return None;
    }
    if is_redirect_wrapper(href) {
        return unwrap_ddg_href(href).or_else(|| unwrap_bing_href(href));
    }
    let absolute = if href.starts_with("//") {
        format!("https:{href}")
    } else {
        href.to_owned()
    };
    if absolute.to_ascii_lowercase().starts_with("https://") {
        Some(absolute)
    } else {
        None
    }
}

fn host_of(url: &str) -> Option<String> {
    let rest = url.split("://").nth(1)?;
    let host = rest
        .split(['/', '?', '#', ':'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host.is_empty() || !host.contains('.') {
        return None;
    }
    Some(host)
}

pub fn domain_of(url: &str) -> Option<String> {
    host_of(url)
}

/// Engine-internal hosts whose links are chrome, not results.
fn is_engine_host(host: &str) -> bool {
    matches!(
        host,
        "duckduckgo.com"
            | "html.duckduckgo.com"
            | "lite.duckduckgo.com"
            | "bing.com"
            | "www.bing.com"
            | "r.bing.com"
            | "microsoft.com"
            | "www.microsoft.com"
            | "google.com"
            | "www.google.com"
    )
}

fn collapse_ws(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Normalize worker links into capped, deduplicated search cards.
pub fn parse_search_cards(links: &[PageLink], max: usize) -> Vec<SearchCard> {
    let mut cards = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for link in links {
        if cards.len() >= max {
            break;
        }
        let title = collapse_ws(link.text.as_deref().unwrap_or_default());
        if title.is_empty() {
            continue;
        }
        let href = link.href.as_deref().unwrap_or_default();
        let url = match normalize_result_href(href) {
            Some(url) => url,
            None => continue,
        };
        let domain = match domain_of(&url) {
            Some(domain) => domain,
            None => continue,
        };
        if is_engine_host(&domain) {
            continue;
        }
        if !seen.insert(url.clone()) {
            continue;
        }
        // Snippet: block context minus the title, bounded. Absent when the
        // block carries nothing beyond the title itself.
        let context = collapse_ws(link.context.as_deref().unwrap_or_default());
        let snippet = context
            .strip_prefix(title.as_str())
            .unwrap_or(&context)
            .trim()
            .to_string();
        let snippet = snippet.chars().take(200).collect::<String>().trim().to_owned();
        let snippet = if snippet.is_empty() || snippet == title {
            None
        } else {
            Some(snippet)
        };
        cards.push(SearchCard {
            title,
            url,
            snippet,
            domain,
            position: (cards.len() + 1) as u32,
        });
    }
    cards
}

pub(crate) fn active_tab_id(response: &serde_json::Value) -> Option<String> {
    response
        .get("observation")?
        .get("active_tab_id")?
        .as_str()
        .map(str::to_owned)
}

/// Worker-level failures arrive as `Ok({type: "operation.error", ...})`,
/// not as `Err` — surface them explicitly instead of misreading an empty
/// observation as "no results". Shared with the extraction orchestrator.
pub(crate) fn ensure_ok(response: &serde_json::Value) -> Result<(), String> {
    let is_error = response.get("type").and_then(|t| t.as_str()) == Some("operation.error");
    if !is_error {
        return Ok(());
    }
    let code = response
        .get("code")
        .and_then(|c| c.as_str())
        .unwrap_or("BROWSER_PROTOCOL_ERROR");
    let message = response
        .get("message")
        .and_then(|m| m.as_str())
        .unwrap_or("browser operation failed");
    Err(format!("{code}: {message}"))
}

/// One engine attempt over the embedded browser: persistent search tab →
/// settled reload → structural links → cards.
///
/// The tab is deliberately LEFT OPEN (see module docs): closing it per source
/// is the banned cycle. Each command goes through `request_embedded` — the
/// same gates as the worker path, the owned Chromium browser instead of the worker —
/// so this function can never boot the external Chromium.
fn search_one_engine(
    manager: &mut BrowserRuntimeManager,
    host: &super::host::BrowserHost,
    app: &tauri::AppHandle,
    url: &str,
    max: usize,
) -> Result<Vec<SearchCard>, String> {
    // Each step is traced: a bare "fetch failed" from the UI cannot say
    // whether tab.create, the reload, or link extraction failed, and that is
    // the difference between "engine blocked" and "browser not running".
    ai_trace("browser-search-step", format!("op=tab.create url={url}"));
    let created = manager.request_embedded(
        serde_json::json!({ "type": "tab.create", "url": url }),
        host,
        app,
    )?;
    ensure_ok(&created)?;
    // The new tab stays open as a visible research artifact; its id goes on
    // the trace so a later "which tab holds these results" has an answer.
    let tab_id = active_tab_id(&created);
    // `tab.create` navigates but does not wait for ready; reload settles the
    // DOM so link extraction reads the rendered results, not a half-loaded
    // page. The result was once discarded with `let _ =`, so a failed reload
    // looked identical to a successful one and extraction then read an empty
    // page. It is checked.
    ai_trace("browser-search-step", "op=page.reload");
    let reloaded = manager.request_embedded(
        serde_json::json!({ "type": "page.reload" }),
        host,
        app,
    )?;
    ensure_ok(&reloaded).map_err(|error| {
        ai_trace(
            "browser-search-step-error",
            format!("op=page.reload err={error}"),
        );
        error
    })?;
    ai_trace("browser-search-step", "op=page.links");
    let links_resp = manager.request_embedded(
        serde_json::json!({ "type": "page.links" }),
        host,
        app,
    )?;
    ensure_ok(&links_resp).map_err(|error| {
        ai_trace(
            "browser-search-step-error",
            format!("op=page.links err={error}"),
        );
        error
    })?;
    let links: Vec<PageLink> = links_resp
        .get("links")
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default();
    let cards = parse_search_cards(&links, max);
    ai_trace(
        "browser-search-parsed",
        format!(
            "url={url} tab={} links={} cards={} max={max}",
            tab_id.as_deref().unwrap_or("-"),
            links.len(),
            cards.len()
        ),
    );
    Ok(cards)
}

/// Browser-grounded web search: DDG HTML primary, Bing HTML silent fallback.
/// Browser-level failures (`BROWSER_*`) propagate immediately (systemic);
/// engine-level emptiness falls through to the next engine. The search tabs
/// stay open as visible research artifacts.
pub fn web_search(
    manager: &mut BrowserRuntimeManager,
    host: &super::host::BrowserHost,
    app: &tauri::AppHandle,
    query: String,
    count: Option<u8>,
) -> Result<WebSearchReport, String> {
    let started = Instant::now();
    let query = query.trim().to_owned();
    if query.is_empty() {
        return Err("AI_SEARCH_QUERY_REQUIRED".into());
    }
    if query.chars().count() > 300 {
        return Err("AI_SEARCH_QUERY_TOO_LONG".into());
    }
    let max = count.unwrap_or(6).clamp(1, 10) as usize;
    ai_trace(
        "browser-search-begin",
        format!("query_len={} max={max} primary=duckduckgo fallback=bing", query.chars().count()),
    );

    let outcome = match search_one_engine(manager, host, app, &duckduckgo_url(&query), max) {
        Ok(cards) if !cards.is_empty() => Ok(WebSearchReport {
            query,
            engine: "duckduckgo".into(),
            results: cards,
            latency_ms: started.elapsed().as_millis() as u64,
            retrieved_at_ms: now_ms(),
        }),
        Ok(cards) => {
            ai_trace("browser-search-engine-empty", format!("engine=duckduckgo cards={}", cards.len()));
            match search_one_engine(manager, host, app, &bing_url(&query), max) {
                Ok(fallback) if !fallback.is_empty() => Ok(WebSearchReport {
                    query,
                    engine: "bing".into(),
                    results: fallback,
                    latency_ms: started.elapsed().as_millis() as u64,
                    retrieved_at_ms: now_ms(),
                }),
                Ok(_fallback) => Err(
                    "AI_SEARCH_UNAVAILABLE: neither search engine returned usable results".into(),
                ),
                Err(error) => Err(error),
            }
        }
        // A `BROWSER_*` failure is systemic (worker dead, not running) and must
        // not be papered over by a second engine attempt.
        Err(error) if error.starts_with("BROWSER_") => {
            ai_trace("browser-search-failed", format!("engine=duckduckgo systemic={error}"));
            Err(error)
        }
        Err(error) => {
            ai_trace(
                "browser-search-failed",
                format!("engine=duckduckgo retrying_bing={error}"),
            );
            match search_one_engine(manager, host, app, &bing_url(&query), max) {
                Ok(fallback) if !fallback.is_empty() => Ok(WebSearchReport {
                    query,
                    engine: "bing".into(),
                    results: fallback,
                    latency_ms: started.elapsed().as_millis() as u64,
                    retrieved_at_ms: now_ms(),
                }),
                Ok(_fallback) => Err(
                    "AI_SEARCH_UNAVAILABLE: neither search engine returned usable results".into(),
                ),
                Err(fallback_error) => {
                    ai_trace(
                        "browser-search-failed",
                        format!("engine=bing err={fallback_error}"),
                    );
                    Err(fallback_error)
                }
            }
        }
    };
    ai_trace(
        "browser-search-end",
        format!(
            "ok={} elapsed_ms={}",
            outcome.is_ok(),
            started.elapsed().as_millis()
        ),
    );
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str, href: &str, context: &str) -> PageLink {
        PageLink {
            text: Some(text.into()),
            href: Some(href.into()),
            context: Some(context.into()),
        }
    }

    #[test]
    fn query_encoding_keeps_unreserved_and_escapes_the_rest() {
        assert_eq!(encode_query("kolkata night"), "kolkata+night");
        assert_eq!(encode_query("a/b?c=d&e"), "a%2Fb%3Fc%3Dd%26e");
        assert_eq!(duckduckgo_url("a b"), "https://html.duckduckgo.com/html/?q=a+b");
        assert_eq!(bing_url("a b"), "https://www.bing.com/search?q=a+b");
    }

    #[test]
    fn ddg_redirects_unwrap_to_direct_https() {
        let href = "//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fpage&rut=abc";
        assert_eq!(
            normalize_result_href(href).as_deref(),
            Some("https://example.com/page")
        );
        // Non-https unwraps are dropped, never downgraded.
        let href = "//duckduckgo.com/l/?uddg=http%3A%2F%2Fexample.com%2Fpage";
        assert_eq!(normalize_result_href(href), None);
    }

    #[test]
    fn bing_wrappers_decode_or_drop() {
        use base64::Engine as _;
        let target = "https://example.com/article";
        let encoded: String = base64::engine::general_purpose::STANDARD
            .encode(target)
            .chars()
            .filter(|c| *c != '=')
            .collect();
        let href = format!("https://www.bing.com/ck/a?u=a1{encoded}&p=1");
        assert_eq!(
            normalize_result_href(&href).as_deref(),
            Some("https://example.com/article")
        );
        // Garbage wrappers are skipped, not fabricated.
        assert_eq!(
            normalize_result_href("https://www.bing.com/ck/a?u=a1!!!&p=1"),
            None
        );
    }

    #[test]
    fn cards_drop_chrome_dedupe_and_cap() {
        let links = vec![
            link("Docs", "https://duckduckgo.com/?q=x", "Docs search"),
            link("Example", "https://example.com/", "Example An example site example.com"),
            link("Example dup", "https://example.com/", "Example dup"),
            link("Script", "javascript:void(0)", "Script"),
            link("", "https://empty.example/", ""),
            link("Second", "//other.example/post", "Second post"),
        ];
        let cards = parse_search_cards(&links, 10);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].domain, "example.com");
        assert_eq!(cards[0].position, 1);
        assert_eq!(cards[0].snippet.as_deref(), Some("An example site example.com"));
        assert_eq!(cards[1].url, "https://other.example/post");
        assert_eq!(cards[1].position, 2);
        let capped = parse_search_cards(&links, 1);
        assert_eq!(capped.len(), 1);
    }

    #[test]
    fn domains_parse_and_engine_hosts_filter() {
        assert_eq!(
            domain_of("https://Example.COM:443/a?b#c"),
            Some("example.com".into())
        );
        assert_eq!(domain_of("https://localhost/x"), None);
        assert_eq!(domain_of("not a url"), None);
        assert!(is_engine_host("www.bing.com"));
        assert!(!is_engine_host("example.com"));
    }

    #[test]
    fn worker_operation_errors_surface_explicitly() {
        let ok = serde_json::json!({"type": "operation.ok", "observation": {}});
        assert!(ensure_ok(&ok).is_ok());
        let err = serde_json::json!({
            "type": "operation.error",
            "code": "BROWSER_NOT_READY",
            "message": "nope",
        });
        assert_eq!(ensure_ok(&err).unwrap_err(), "BROWSER_NOT_READY: nope");
        // Missing code/message still surfaces (never silent empty results).
        let bare = serde_json::json!({"type": "operation.error"});
        assert!(ensure_ok(&bare).is_err());
    }
}
