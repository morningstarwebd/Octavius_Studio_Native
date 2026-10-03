//! Gate 2, repointed at the production perception pipeline.
//!
//! ```text
//! real WebView2 -> real CDP payloads -> src/browser/perception/cdp -> PageModel v2
//! ```
//!
//! Nothing here reimplements perception. The only WebView2 work is creating a
//! browser and asking CDP for raw JSON; every assertion is made against the
//! production model. That is the difference between this and the prototype
//! gate, which asserted against `wv2_common::PageModel`.
//!
//! Each check is layered, so a failure names the stage that broke rather than
//! just reporting that the page looked wrong.

#[path = "wv2_common/mod.rs"]
mod wv2;

use std::time::Duration;

use octavius_tauri_shell::browser::perception::cdp::geometry::Viewport;
use octavius_tauri_shell::browser::perception::cdp::observe::{observe, RawObservation};
use octavius_tauri_shell::browser::perception::model::{
    AuthState, CredentialClass, Owner, PageType,
};

static mut PASSED: u32 = 0;
static mut TOTAL: u32 = 0;

fn check(label: &str, ok: bool, detail: impl std::fmt::Display) {
    unsafe {
        TOTAL += 1;
        if ok {
            PASSED += 1;
        }
    }
    let tag = if ok { "PASS" } else { "FAIL" };
    println!("  {tag}  {label}");
    if !ok {
        println!("        {detail}");
    }
}

/// Ten labelled cards, each with a Download and a Preview, plus the awkward
/// cases: a credential field, a disabled control, and a hidden one.
fn fixture_html() -> String {
    let mut html = String::from(
        r##"<body style="margin:0;font-family:sans-serif">
<h1 id="title">Production Perception Gate</h1>
<input id="pw" type="password" value="hunter2" aria-label="Password">
<div id="c1" role="group" aria-label="Alpine Drone 4K"><span>Alpine Drone 4K</span><button id="b1">Download</button><button id="p1">Preview</button></div>
"##,
    );
    for index in 2..=10u32 {
        html.push_str(&format!(
            r##"<div id="c{index}" role="group" aria-label="Clip {index}"><span>Clip {index}</span><button id="b{index}">Download</button><button id="p{index}">Preview</button></div>"##
        ));
    }
    html.push_str(
        r##"<button id="off" disabled>Disabled Control</button><button id="gone" style="display:none">Hidden Control</button><button id="lone">Unsolo Action</button></body>"##,
    );
    html
}

fn main() {
    let profile = std::env::temp_dir().join(format!(
        "octavius-production-gate-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    ));
    let _ = std::fs::remove_dir_all(&profile);
    std::fs::create_dir_all(&profile).expect("profile dir");

    let html_path = profile.join("fixture.html");
    std::fs::write(&html_path, fixture_html()).expect("write fixture");
    let url = format!("file:///{}", html_path.display().to_string().replace('\\', "/"));

    let harness = match wv2::Harness::new(&profile.to_string_lossy(), "Production Gate", 1280, 1400) {
        Ok(harness) => harness,
        Err(error) => {
            eprintln!("could not create WebView2: {error}");
            std::process::exit(2);
        }
    };

    println!("=== Gate 2 (production pipeline): WebView2 -> CDP -> PageModel v2 ===\n");

    if let Err(error) = harness.navigate(&url) {
        eprintln!("navigate failed: {error}");
        harness.close();
        std::process::exit(2);
    }
    // The page must commit before perception runs, or we would be modelling a
    // blank document and calling it a perception failure.
    let committed = harness.wait_for_selector("#b10", Duration::from_secs(30));
    wv2::pump();
    check(
        "page committed before perception",
        committed,
        "fixture #b10 never appeared",
    );

    // ---- raw CDP, exactly as production expects to receive it -----------
    let ax_raw = harness
        .cdp("Accessibility.getFullAXTree", "{}")
        .unwrap_or_else(|e| panic!("getFullAXTree: {e}"));
    let dom_raw = harness
        .cdp("DOM.getDocument", r#"{"depth":-1,"pierce":true}"#)
        .unwrap_or_else(|e| panic!("getDocument: {e}"));

    check(
        "CDP returned a non-trivial AX tree",
        ax_raw.len() > 2_000,
        format!("ax payload was {} bytes", ax_raw.len()),
    );
    check(
        "CDP returned a document",
        dom_raw.contains("nodeName"),
        format!("dom payload was {} bytes", dom_raw.len()),
    );

    let dom_complete = match octavius_tauri_shell::browser::perception::cdp::dom::parse_document(&dom_raw) {
        Ok(document) => !document.truncated,
        Err(_) => false,
    };
    check(
        "the DOM tree was requested at full depth",
        dom_complete,
        "DOM.getDocument returned a truncated tree; correlation would silently resolve nothing",
    );

    // ---- production pipeline -------------------------------------------
    let page_url = harness.current_url();
    let title = harness
        .evaluate("String(document.title)")
        .unwrap_or_default();
    let ready_state = harness
        .evaluate("String(document.readyState)")
        .unwrap_or_default();
    let viewport = Viewport {
        scroll_y: harness.eval_number("window.scrollY").unwrap_or(0.0),
        scroll_height: harness
            .eval_number("document.documentElement.scrollHeight")
            .unwrap_or(0.0),
        inner_height: harness.eval_number("window.innerHeight").unwrap_or(0.0),
        inner_width: harness.eval_number("window.innerWidth").unwrap_or(0.0),
    };

    let raw = RawObservation {
        ax_tree: ax_raw,
        dom_document: dom_raw,
        url: page_url,
        title,
        ready_state,
        viewport,
        session_id: "gate-session".to_string(),
        surface_id: "gate-surface".to_string(),
        tab_index: 0,
        tab_total: 1,
        can_go_back: false,
        can_go_forward: false,
        owner: Owner::Agent,
        ownership_reason: "gate".to_string(),
        budget_level: 1,
        max_elements: 400,
        max_entities: 120,
    };

    let observation = match observe(&raw) {
        Ok(observation) => observation,
        Err(error) => {
            eprintln!("production observe() failed on a real page: {error}");
            harness.close();
            std::process::exit(2);
        }
    };
    let model = &observation.model;

    // ---- structure ------------------------------------------------------
    check(
        "real page produces a populated model",
        model.budget.ax_scanned > 0 && model.budget.elements_emitted > 0,
        format!(
            "scanned={} emitted={}",
            model.budget.ax_scanned, model.budget.elements_emitted
        ),
    );

    let downloads: Vec<_> = model
        .interactive
        .iter()
        .filter(|e| e.name.as_deref() == Some("Download"))
        .collect();
    check(
        "all ten Download buttons are present",
        downloads.len() == 10,
        format!("found {}", downloads.len()),
    );

    // The headline capability, proven against real Chromium.
    let mut labels: Vec<String> = model.entities.iter().filter_map(|e| e.label.clone()).collect();
    labels.sort();
    labels.dedup();
    check(
        "every card becomes a distinctly labelled entity",
        labels.len() >= 10,
        format!("{} unique entity labels: {:?}", labels.len(), &labels[..labels.len().min(4)]),
    );

    let alpine = model.entities.iter().find(|e| e.label.as_deref() == Some("Alpine Drone 4K"));
    check(
        "the first card keeps its own name",
        alpine.is_some(),
        "Alpine Drone 4K entity missing",
    );
    if let Some(alpine) = alpine {
        let downloadable = alpine.refs.get("download").is_some();
        check(
            "its Download is addressable by name",
            downloadable,
            format!("refs: {:?}", alpine.refs.keys().collect::<Vec<_>>()),
        );
    }

    // ---- the awkward cases ---------------------------------------------
    let disabled = model
        .interactive
        .iter()
        .find(|e| e.name.as_deref() == Some("Disabled Control"));
    check(
        "a disabled control is perceived",
        disabled.is_some(),
        "disabled control missing from the model",
    );
    check(
        "and is reported as not enabled",
        disabled.is_some_and(|e| !e.enabled),
        format!("enabled={:?}", disabled.map(|e| e.enabled)),
    );

    check(
        "a hidden control is not emitted",
        !model
            .interactive
            .iter()
            .any(|e| e.name.as_deref() == Some("Hidden Control")),
        "display:none control leaked into the model",
    );

    // ---- credentials ----------------------------------------------------
    let secret = model
        .interactive
        .iter()
        .find(|e| e.credential != CredentialClass::None);
    check(
        "the password field is classified",
        secret.is_some(),
        "no credential field was classified on a page with type=password",
    );
    check(
        "its plaintext never enters the model",
        secret.is_some_and(|e| e.value.is_none()),
        format!("value={:?}", secret.and_then(|e| e.value.clone())),
    );
    check(
        "and the page is reported as needing auth",
        model.authentication.state == AuthState::Required,
        format!("state={:?}", model.authentication.state),
    );

    // ---- architecture invariants ---------------------------------------
    let serialised = serde_json::to_string(model).unwrap_or_default();
    check(
        "no CDP identifier reaches the model",
        !serialised.contains("backendDOMNodeId") && !serialised.contains("\"nodeId\""),
        "a CDP identifier leaked into the agent-facing model",
    );

    check(
        "geometry is absent until actuation",
        model.interactive.iter().all(|e| e.bounds.is_none()),
        "bounds were populated during perception",
    );

    let unresolved: Vec<String> = model
        .interactive
        .iter()
        .filter(|e| observation.correlation.resolve(&e.r#ref).is_none())
        .map(|e| e.r#ref.clone())
        .collect();
    check(
        "every perceived ref resolves to a DOM node",
        unresolved.is_empty(),
        format!("unresolved: {unresolved:?}"),
    );

    let dom_matched = model
        .interactive
        .iter()
        .filter(|e| {
            observation
                .correlation
                .resolve(&e.r#ref)
                .is_some_and(|c| c.dom_node_id.is_some())
        })
        .count();
    check(
        "the AX/DOM correlation actually joined",
        dom_matched > 0,
        format!("{dom_matched} of {} elements joined to the DOM", model.interactive.len()),
    );

    check(
        "the observation was not truncated",
        !model.budget.truncated,
        format!(
            "dropped {} elements, {} entities",
            model.budget.dropped_elements, model.budget.dropped_entities
        ),
    );

    check(
        "relevant text is bounded",
        model.relevant_text.len() <= 2_000,
        format!("{} chars", model.relevant_text.len()),
    );

    check(
        "page identity is populated",
        !model.page.state_id.is_empty() && model.page.lifecycle.len() > 0,
        format!("state_id={:?} lifecycle={:?}", model.page.state_id, model.page.lifecycle),
    );

    println!("\n  page_type = {:?}", model.page.page_type);
    println!(
        "  {} elements, {} entities, {} relationships",
        model.interactive.len(),
        model.entities.len(),
        model.relationships.len()
    );
    println!("  labels = {labels:?}");

    harness.close();
    let _ = std::fs::remove_dir_all(&profile);

    let passed = unsafe { PASSED };
    let total = unsafe { TOTAL };
    println!("\n================ PRODUCTION GATE MATRIX ================");
    println!("  {passed}/{total} checks passed");
    if passed == total {
        println!("\n=== RESULT: PASS ===");
        println!("Real WebView2 -> production cdp/* -> PageModel v2 verified.");
    } else {
        println!("\n=== RESULT: FAIL ===");
        std::process::exit(1);
    }
}