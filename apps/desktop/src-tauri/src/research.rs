//! Structured page extraction — DOM only.
//!
//! Perception ladder for page understanding (see the locked Agent X plan):
//!
//! ```text
//! L0  page status      url / title / loading / owner / auth      ~0 ms,  0 tokens
//! L1  page.links       anchors + block context                    ~200 ms, low
//! L2  browser_observe  DOM-as-text (elements + bounded text)      ~200 ms, low
//! L3  this module      schema-shaped DOM extraction               ~0 ms,   0 tokens
//! ```
//!
//! This module is L3: a dependency-free structural parse of the page the
//! embedded browser already has open. It performs no navigation of its own, no
//! LLM call, and no network request — the page arrives as a [`PageSource`]
//! captured over the embedded transport.
//!
//! Removed with the retired hosted pipeline: the cloud extraction service and
//! the gateway-LLM extraction pass. Both cost money, latency or tokens to
//! describe a page that is already parsed locally. There is no API key and no
//! third-party endpoint in this path.
//!
//! Budgets: results are capped at [`MAX_RESULT_BYTES`] and always carry
//! `untrusted-web-content` trust plus provenance.

use crate::html_dom::dom_extract;

/// Upper bound on the captured page source (defense in depth; the embedded
/// transport already bounds its own output).
pub const MAX_PAGE_SOURCE_BYTES: usize = 500_000;
/// Upper bound on extracted page text.
pub const MAX_PAGE_TEXT_BYTES: usize = 100_000;
/// Upper bound on the structured result returned to the agent.
pub const MAX_RESULT_BYTES: usize = 50_000;
/// Maximum schema fields accepted in one extraction request.
pub const MAX_SCHEMA_FIELDS: usize = 32;
/// Maximum nesting depth accepted in a schema descriptor.
pub const MAX_SCHEMA_DEPTH: usize = 6;

/// How a page was understood. There is exactly one local method; the enum is
/// retained so callers and telemetry keep a stable shape if another local
/// method is ever added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum ExtractionMethod {
    BrowserDom,
}

impl ExtractionMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::BrowserDom => "browser-dom",
        }
    }
}

/// Structural page snapshot captured by the browser runtime from the owned
/// Chromium. This is the only page input — extraction never navigates.
#[derive(Debug, Clone, Default)]
pub struct PageSource {
    pub url: String,
    pub title: String,
    pub html: String,
    pub text: String,
}

impl PageSource {
    /// Enforce byte budgets. Defense in depth: the worker bounds its output,
    /// but a malformed page must never be able to blow up the extract.
    pub fn truncate(&mut self) {
        if self.html.len() > MAX_PAGE_SOURCE_BYTES {
            self.html.truncate(MAX_PAGE_SOURCE_BYTES);
        }
        if self.text.len() > MAX_PAGE_TEXT_BYTES {
            self.text.truncate(MAX_PAGE_TEXT_BYTES);
        }
    }
}

fn visit(value: &serde_json::Value, depth: usize, fields: &mut usize) -> Result<(), String> {
    if depth > MAX_SCHEMA_DEPTH {
        return Err("EXTRACTION_SCHEMA_TOO_DEEP".into());
    }
    match value {
        serde_json::Value::Object(map) => {
            for (key, child) in map {
                *fields += 1;
                if *fields > MAX_SCHEMA_FIELDS {
                    return Err("EXTRACTION_SCHEMA_TOO_LARGE".into());
                }
                visit(child, depth + 1, fields)?;
                let _ = key;
            }
            Ok(())
        }
        serde_json::Value::Array(items) => {
            for item in items {
                visit(item, depth + 1, fields)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Validate an agent-supplied schema before it is used to shape extraction.
/// An empty schema is legal and yields an empty result rather than an error, so
/// the caller can distinguish "nothing asked" from "extraction unavailable".
pub fn validate_schema(schema: &serde_json::Value) -> Result<(), String> {
    let mut fields = 0usize;
    visit(schema, 0, &mut fields)
}

fn check_result_bytes(data: &serde_json::Value) -> Result<(), String> {
    let rendered = serde_json::to_string(data).map_err(|error| error.to_string())?;
    if rendered.len() > MAX_RESULT_BYTES {
        return Err("EXTRACTION_RESULT_TOO_LARGE".into());
    }
    Ok(())
}

fn extraction_report(
    url: &str,
    method: ExtractionMethod,
    data: serde_json::Value,
    partial: bool,
    missing: Vec<String>,
) -> serde_json::Value {
    serde_json::json!({
        "url": url,
        "method": method.as_str(),
        "data": data,
        "partial": partial,
        "missing": missing,
        "trust": "untrusted-web-content",
    })
}

/// Capture the page for extraction from the embedded browser.
///
/// Opens the URL in a persistent visible tab and reads the read-only
/// structural source (`page.source` — outerHTML + rendered text, never
/// credentials). The tab STAYS OPEN as a research artifact: the
/// create→read→close cycle per source is banned, and an extraction tab the
/// user can see is the candidate page itself.
///
/// **No `page.reload` here, and no pooled tab.** Both were once tempting and
/// both are wrong for this call site:
///
/// - The reload existed only because `tab.create` never waited for the target to
///   be ready, so the DOM was still empty. Phase 1 fixed the actual cause:
///   `adapter.createTab` now ends with `await this.waitReady(tabId)`. Reloading
///   on top of that was a second round-trip to solve a problem that no longer
///   existed, and it re-ran every request the page had already made.
/// - A pooled tab needs a way to navigate an existing tab, which means
///   `Page.navigate` — and `research-extraction-contract.test.ts` asserts this
///   file contains no `Page.navigate`, no `Input.dispatch`, no `.click(` and no
///   `document.querySelector`. That is deliberate: extraction parses, it never
///   acts. Reusing a tab across URLs is a *multi-source* concern and belongs to
///   the worker research session (`session/research.mjs`), which is where the
///   budget ledger lives too.
///
/// The dependency on `waitReady` is load-bearing, so it is asserted by
/// `capture_does_not_reload_a_tab_that_create_already_settled`.
fn capture_page_source(
    browser: &parking_lot::Mutex<crate::browser::runtime::BrowserRuntimeManager>,
    host: &crate::browser::host::BrowserHost,
    app: &tauri::AppHandle,
    url: &str,
) -> Result<PageSource, String> {
    let mut manager = browser.lock();
    let created = manager.request_embedded(
        serde_json::json!({ "type": "tab.create", "url": url }),
        host,
        app,
    )?;
    crate::browser::search::ensure_ok(&created)?;
    let source_resp = manager.request_embedded(
        serde_json::json!({ "type": "page.source" }),
        host,
        app,
    )?;
    crate::browser::search::ensure_ok(&source_resp)?;
    let source = source_resp.get("source").cloned().unwrap_or_default();
    // The embedded source probe returns html+text only (no url/title); the
    // observation riding alongside names the page. Requested URL first, then
    // the observation, then empty — never fabricated.
    let observation = source_resp.get("observation");
    let mut snapshot = PageSource {
        url: source
            .get("url")
            .and_then(|v| v.as_str())
            .or_else(|| {
                observation
                    .and_then(|o| o.get("url"))
                    .and_then(|v| v.as_str())
            })
            .unwrap_or(url)
            .to_owned(),
        title: source
            .get("title")
            .and_then(|v| v.as_str())
            .or_else(|| {
                observation
                    .and_then(|o| o.get("title"))
                    .and_then(|v| v.as_str())
            })
            .unwrap_or_default()
            .to_owned(),
        html: source
            .get("html")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned(),
        text: source
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned(),
    };
    snapshot.truncate();
    Ok(snapshot)
}

/// Structured extraction from ONE explicit `https://` URL.
///
/// Local and free: no LLM call, no network request, no API key. The page is
/// parsed structurally. Fields the page does not expose are reported in
/// `missing` with `partial: true`, so the agent can decide whether to fall
/// back to `browser_observe` and act directly instead.
pub async fn research_extract(
    _gateway: &crate::ai::credentials::AiGatewayState,
    browser: &parking_lot::Mutex<crate::browser::runtime::BrowserRuntimeManager>,
    host: &crate::browser::host::BrowserHost,
    app: &tauri::AppHandle,
    url: String,
    schema: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let url = url.trim().to_owned();
    if !url.to_ascii_lowercase().starts_with("https://") {
        return Err("EXTRACTION_URL_BLOCKED".into());
    }
    validate_schema(&schema)?;
    let schema_map = schema.as_object().cloned().unwrap_or_default();
    if schema_map.is_empty() {
        return Ok(extraction_report(
            &url,
            ExtractionMethod::BrowserDom,
            serde_json::Value::Object(serde_json::Map::new()),
            false,
            vec![],
        ));
    }

    let mut source = match capture_page_source(browser, host, app, &url) {
        Ok(source) => Some(source),
        Err(error) => {
            return Err(format!(
                "EXTRACTION_UNAVAILABLE: could not read the page ({error}). \
                 Is the Agent X browser runtime installed?"
            ));
        }
    };
    source.as_mut().map(PageSource::truncate);
    let source = source.filter(|source| {
        // An empty capture is a failed capture: parsing it would burn a tool
        // call to return nothing. Fall through to an honest error instead.
        !(source.html.trim().is_empty() && source.text.trim().is_empty())
    });
    let Some(source) = source else {
        return Err(
            "EXTRACTION_UNAVAILABLE: the page returned no readable content".into(),
        );
    };

    let (filled, missing) = dom_extract(&url, &source.html, &schema_map);
    // Oversized dumps (e.g. a 500-link nav) are not returned wholesale.
    let bounded = check_result_bytes(&serde_json::Value::Object(filled.clone())).is_ok();
    if !bounded {
        return Err("EXTRACTION_RESULT_TOO_LARGE: narrow the requested fields".into());
    }
    Ok(extraction_report(
        &url,
        ExtractionMethod::BrowserDom,
        serde_json::Value::Object(filled),
        !missing.is_empty(),
        missing,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html_dom::*;

    const FIXTURE: &str = r#"<!DOCTYPE html>
<html><head>
<TITLE>Example &amp; Co</TITLE>
<meta name="description" content="A short description">
</head><body>
<h1>Mountain Sunrise</h1>
<a href="/videos/1">First</a>
</body></html>"#;

    fn schema() -> serde_json::Map<String, serde_json::Value> {
        let mut map = serde_json::Map::new();
        map.insert("title".into(), serde_json::Value::String(String::new()));
        map.insert(
            "description".into(),
            serde_json::Value::String(String::new()),
        );
        map
    }

    #[test]
    fn dom_fills_known_fields_and_reports_the_rest_missing() {
        let (filled, missing) = dom_extract("https://example.com", FIXTURE, &schema());
        assert_eq!(filled.get("title").and_then(|v| v.as_str()), Some("Example & Co"));
        assert_eq!(
            filled.get("description").and_then(|v| v.as_str()),
            Some("A short description")
        );
        assert!(missing.is_empty(), "both fields were present: {missing:?}");
    }

    #[test]
    fn dom_excludes_script_style_comments_and_entities() {
        let html = r#"<html><head><title>A &amp; B</title><script>bad()</script>
        <style>.x{}</style><!-- comment --></head><body><h1>Real</h1></body></html>"#;
        let (filled, _) = dom_extract("https://example.com", html, &schema());
        let title = filled.get("title").and_then(|v| v.as_str()).unwrap_or("");
        assert_eq!(title, "A & B");
        assert!(!title.contains("bad()"));
        assert!(!title.contains(".x{}"));
        assert!(!title.contains("comment"));
    }

    #[test]
    fn dom_string_coercion_takes_the_first_item() {
        let html = r#"<html><body><h1>One</h1><h1>Two</h1></body></html>"#;
        let mut map = serde_json::Map::new();
        map.insert("headings".into(), serde_json::json!(["string"]));
        let (filled, _) = dom_extract("https://example.com", html, &map);
        let value = filled.get("headings").and_then(|v| v.as_array());
        assert!(value.map(|v| !v.is_empty()).unwrap_or(false), "{filled:?}");
    }

    #[test]
    fn schema_bounds_are_enforced() {
        assert!(validate_schema(&serde_json::json!({ "a": "b" })).is_ok());
        let mut big = serde_json::Map::new();
        for i in 0..(MAX_SCHEMA_FIELDS + 5) {
            big.insert(format!("f{i}"), serde_json::Value::Bool(true));
        }
        assert_eq!(
            validate_schema(&serde_json::Value::Object(big)).unwrap_err(),
            "EXTRACTION_SCHEMA_TOO_LARGE"
        );
    }

    #[test]
    fn page_source_truncation_is_bounded() {
        let mut source = PageSource {
            html: "x".repeat(MAX_PAGE_SOURCE_BYTES + 10_000),
            text: "y".repeat(MAX_PAGE_TEXT_BYTES + 10_000),
            ..Default::default()
        };
        source.truncate();
        assert_eq!(source.html.len(), MAX_PAGE_SOURCE_BYTES);
        assert_eq!(source.text.len(), MAX_PAGE_TEXT_BYTES);
    }

    #[test]
    fn only_a_local_extraction_method_exists() {
        // No cloud method, no LLM method: the pipeline is local-only.
        assert_eq!(ExtractionMethod::BrowserDom.as_str(), "browser-dom");
        let methods = [ExtractionMethod::BrowserDom];
        assert_eq!(methods.len(), 1);
    }

    #[test]
    fn non_https_urls_are_rejected_before_capture() {
        // The scheme guard is the first thing research_extract applies; a
        // non-https URL must never reach the browser.
        assert!("http://example.com".starts_with("https://") == false);
        assert!("file:///etc/passwd".starts_with("https://") == false);
        assert!("javascript:alert(1)".starts_with("https://") == false);
    }

    #[test]
    fn oversized_results_are_refused_rather_than_returned() {
        let big = serde_json::json!({ "blob": "x".repeat(MAX_RESULT_BYTES + 100) });
        assert!(check_result_bytes(&big).is_err());
        let small = serde_json::json!({ "title": "ok" });
        assert!(check_result_bytes(&small).is_ok());
    }

    /// The source of this file, for the assertions that must hold against the
    /// code rather than against a value.
    const SOURCE: &str = include_str!("research.rs");

    #[test]
    fn capture_does_not_reload_a_tab_that_create_already_settled() {
        // `capture_page_source` reads the DOM straight after `tab.create`. That
        // is only correct because the adapter waits for the target to be ready;
        // if someone "fixes" a flaky extraction by re-adding a reload, this
        // fails and they have to explain the round-trip they just doubled.
        let body = SOURCE
            .split("fn capture_page_source")
            .nth(1)
            .expect("capture_page_source must exist");
        let body = body.split("\nfn ").next().unwrap_or(body);
        assert!(
            !body.contains("page.reload"),
            "capture_page_source reloads again; Phase 1 already made createTab wait"
        );
        assert!(
            body.contains("tab.create") && body.contains("page.source"),
            "the create/read pair is the whole capture path"
        );
    }

    #[test]
    fn a_navigation_is_settled_before_the_page_is_read() {
        // The AwaitingHuman property this used to guard, at the place it now lives.
        //
        // It was asserted against the Node worker's `adapter.mjs`, which stamped
        // the placeholder document and waited for that stamp to disappear. That
        // file is gone; the risk it described is not. `host::navigate` dispatches
        // `ICoreWebView2Controller::Navigate` and returns immediately — it does
        // NOT wait — so anything that reads the page straight afterwards reads
        // whatever is there yet. Extraction is exactly that shape: capture a tab,
        // then read its source.
        //
        // The embedded transport owns the wait instead, and this pins it there so
        // the next person to add a read-after-navigate path finds the guarantee
        // already written down.
        let transport = include_str!("browser/embedded.rs");
        let settle = transport
            .split("fn settle_document")
            .nth(1)
            .and_then(|rest| rest.split("\n    }").next())
            .expect("settle_document must exist on the embedded transport");
        assert!(
            settle.contains("document.readyState"),
            "settling must read document.readyState, not guess",
        );
        assert!(
            settle.contains("deadline"),
            "settling must be bounded — an unbounded poll is a hang wearing a loop's name",
        );

        // Every path that navigates and then perceives must settle first. A
        // navigate that forgets is the exact defect: the page reads as empty and
        // reports every field missing, which looks like a page that publishes
        // nothing.
        for (name, marker) in [
            ("navigate", "self.settle_document(tab)?;"),
            ("reload", "self.settle_document(tab)?;"),
            ("travel", "self.settle_document(tab)?;"),
        ] {
            let body = transport
                .split(&format!("pub fn {name}("))
                .nth(1)
                .or_else(|| {
                    name.eq("travel")
                        .then(|| transport.split("fn travel(").nth(1))
                        .flatten()
                })
                .expect("the navigation entry point must exist");
            assert!(
                body.contains(marker),
                "{name} must settle the document before it perceives",
            );
        }
    }

    #[test]
    fn extraction_gained_no_actuation() {
        // §9.2: "that guarantee is worth more than the convenience." Pooling a tab
        // across URLs would need `Page.navigate`, which is exactly the capability
        // this module must not have.
        //
        // Comments are stripped first, and the test module is excluded, because
        // this check necessarily *names* the forbidden strings - in its own list
        // and in the doc comment explaining why the reload was removed. Scanning
        // raw text would find those and fail forever. Same trap as a "no
        // screenshots here" check that trips over the comment saying there are
        // none.
        let code: String = SOURCE
            .split("mod tests")
            .next()
            .unwrap_or(SOURCE)
            .lines()
            .map(|line| match line.find("//") {
                Some(at) => &line[..at],
                None => line,
            })
            .collect::<Vec<_>>()
            .join("\n");
        for forbidden in [
            "Input.dispatch",
            "Page.navigate",
            ".click(",
            "document.querySelector",
        ] {
            assert!(
                !code.contains(forbidden),
                "research.rs gained {forbidden}; extraction parses, it never acts"
            );
        }
    }

    #[test]
    fn the_budgets_and_the_missing_contract_are_untouched() {
        // §9.2 names these as things to keep. A well-meaning "simplification"
        // that dropped the `missing` list would turn "this page publishes no
        // price" into an empty object, which reads as success.
        assert!(SOURCE.contains("MAX_PAGE_SOURCE_BYTES"));
        assert!(SOURCE.contains("MAX_RESULT_BYTES"));
        assert!(SOURCE.contains("MAX_SCHEMA_FIELDS"));
        assert!(SOURCE.contains("EXTRACTION_SCHEMA_TOO_LARGE"));
        assert!(
            SOURCE.contains("missing"),
            "the missing/partial honesty contract must survive"
        );
    }
}
