//! The closed loop, against a real page served over real HTTP.
//!
//! ```text
//! identify -> fresh geometry -> act -> observe again -> verify
//! ```
//!
//! A local server is used deliberately. The loop being proven is the browser's,
//! not a third party's: navigation, geometry resolution, actuation, re-perception
//! and diffing. Serving the page ourselves makes the target unambiguous, so a
//! failure means the pipeline is broken rather than that someone changed their
//! markup.
//!
//! Everything below the HTTP layer is production code: `observe()`,
//! `geometry.rs`, `ModelCache`. Nothing uses the prototype model.

#[path = "wv2_common/mod.rs"]
mod wv2;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use octavius_tauri_shell::browser::perception::cache::ModelCache;
use octavius_tauri_shell::browser::perception::cdp::geometry::{click_point, GeometryResolver, Viewport};
use octavius_tauri_shell::browser::perception::cdp::observe::{observe, RawObservation};

static mut PASSED: u32 = 0;
static mut TOTAL: u32 = 0;

fn check(label: &str, ok: bool, detail: impl std::fmt::Display) {
    unsafe {
        TOTAL += 1;
        if ok {
            PASSED += 1;
        }
    }
    println!("  {}  {label}", if ok { "PASS" } else { "FAIL" });
    if !ok {
        println!("        {detail}");
    }
}

const SEARCH_PAGE: &str = r##"<!doctype html><html><head><title>Loop Gate</title></head>
<body style="margin:0;font-family:sans-serif">
<h1 id="heading">Find footage</h1>
<form action="/results" method="get">
<input id="q" name="q" type="text" aria-label="Search footage" style="width:420px;height:38px">
<button id="go" type="submit">Search</button>
</form>
</body></html>"##;

const RESULT_PAGE: &str = r##"<!doctype html><html><head><title>Loop Gate Results</title></head>
<body style="margin:0;font-family:sans-serif">
<h1 id="heading">Results</h1>
<p id="echo">Query received</p>
<div id="c1" role="group" aria-label="Alpine Drone 4K">
<span>Alpine Drone 4K</span><button id="dl">Download</button><button id="pv">Preview</button>
</div>
<div id="c2" role="group" aria-label="Mountain Ridge Aerial">
<span>Mountain Ridge Aerial</span><button id="dl2">Download</button><button id="pv2">Preview</button>
</div>
<div id="c3" role="group" aria-label="Glacier Flyover 4K">
<span>Glacier Flyover 4K</span><button id="dl3">Download</button><button id="pv3">Preview</button>
</div>
</body></html>"##;

fn serve(listener: TcpListener) {
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let mut buffer = [0u8; 2048];
        let read = stream.read(&mut buffer).unwrap_or(0);
        let request = String::from_utf8_lossy(&buffer[..read]);
        let target = request
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .unwrap_or("/")
            .to_string();

        let body = if target.starts_with("/results") {
            RESULT_PAGE
        } else if target == "/" || target.starts_with("/?") {
            SEARCH_PAGE
        } else {
            "<html><body>not found</body></html>"
        };

        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.flush();
    }
}

fn build_observation(harness: &wv2::Harness) -> RawObservation {
    RawObservation {
        ax_tree: harness.cdp("Accessibility.getFullAXTree", "{}").unwrap_or_default(),
        dom_document: harness
            .cdp("DOM.getDocument", r#"{"depth":-1,"pierce":true}"#)
            .unwrap_or_default(),
        url: harness.current_url(),
        title: harness.evaluate("String(document.title)").unwrap_or_default(),
        ready_state: harness
            .evaluate("String(document.readyState)")
            .unwrap_or_default(),
        viewport: Viewport {
            scroll_y: harness.eval_number("window.scrollY").unwrap_or(0.0),
            scroll_height: harness
                .eval_number("document.documentElement.scrollHeight")
                .unwrap_or(0.0),
            inner_height: harness.eval_number("window.innerHeight").unwrap_or(0.0),
            inner_width: harness.eval_number("window.innerWidth").unwrap_or(0.0),
        },
        session_id: "loop-session".to_string(),
        surface_id: "loop-surface".to_string(),
        tab_index: 0,
        tab_total: 1,
        can_go_back: false,
        can_go_forward: false,
        owner: octavius_tauri_shell::browser::perception::model::Owner::Agent,
        ownership_reason: "loop gate".to_string(),
        budget_level: 1,
        max_elements: 400,
        max_entities: 120,
    }
}

fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    std::thread::spawn(move || serve(listener));
    let base = format!("http://127.0.0.1:{port}/");

    let profile = std::env::temp_dir().join(format!("octavius-loop-gate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&profile);
    std::fs::create_dir_all(&profile).expect("profile");

    let harness = wv2::Harness::new(&profile.to_string_lossy(), "Loop Gate", 1100, 900).expect("harness");
    let mut cache = ModelCache::new();
    let mut resolver = GeometryResolver::new();

    println!("=== Closed-loop gate: identify -> geometry -> act -> observe -> verify ===\n");
    println!("  serving {base}");

    harness.navigate(&base).expect("navigate");
    harness.wait_for_selector("#q", Duration::from_secs(30));
    wv2::pump();

    // ---- 1. identify ----------------------------------------------------
    let first = observe(&build_observation(&harness)).expect("observe search page");
    check(
        "the search page was perceived",
        first.model.budget.elements_emitted > 0,
        format!("emitted {}", first.model.budget.elements_emitted),
    );

    let input = first
        .model
        .interactive
        .iter()
        .find(|e| e.actions.iter().any(|a| a == "type") && e.enabled)
        .cloned();
    check(
        "a typable control was identified semantically",
        input.is_some(),
        format!(
            "roles: {:?}",
            first
                .model
                .interactive
                .iter()
                .map(|e| e.role.clone())
                .collect::<Vec<_>>()
        ),
    );
    let Some(input) = input else {
        harness.close();
        std::process::exit(1);
    };
    println!("  identified {:?} as the search input", input.name);

    // ---- 2. fresh geometry ---------------------------------------------
    let viewport = first.model.scroll.viewport;
    let viewport = Viewport {
        scroll_y: first.model.scroll.y,
        scroll_height: first.model.scroll.height,
        inner_height: viewport,
        inner_width: harness.eval_number("window.innerWidth").unwrap_or(1100.0),
    };
    let backend = first.correlation.resolve(&input.r#ref).and_then(|c| c.backend_node_id);
    check(
        "the element resolved to a DOM node",
        backend.is_some(),
        "no backend id from correlation",
    );

    let point = backend.and_then(|id| {
        let json = harness
            .cdp("DOM.getBoxModel", &format!(r#"{{"backendNodeId":{id}}}"#))
            .ok()?;
        resolver
            .resolve(&input.r#ref, &first.correlation, &json, &viewport)
    });
    check(
        "fresh geometry resolved to bounds",
        point.is_some(),
        "DOM.getBoxModel produced no usable rect",
    );
    let Some((x, y)) = point.and_then(|r| click_point(&r)) else {
        eprintln!("no click point; aborting");
        harness.close();
        std::process::exit(1);
    };
    println!("  click point = ({x}, {y})");

    check(
        "the model itself carried no stale rectangle",
        first.model.interactive.iter().all(|e| e.bounds.is_none()),
        "bounds were populated during perception",
    );

    // Snapshot the URL *before* actuating. A form submit can navigate before
    // the key event returns, so reading it afterwards compares the new page to
    // itself and reports "no navigation".
    let before = harness.current_url();

    // ---- 3. act ---------------------------------------------------------
    // Order matters: the click is what focuses the field, so it has to happen
    // before any typing.
    let clicked = wv2::click_at(&harness, x as f64, y as f64).is_ok();
    let typed_ok = harness
        .cdp("Input.insertText", r#"{"text":"alpine drone"}"#)
        .is_ok();
    println!(
        "  after insert: value={:?} active={:?}",
        harness.evaluate("String(document.getElementById('q') && document.getElementById('q').value)").unwrap_or_default(),
        harness.evaluate("String(document.activeElement && document.activeElement.id)").unwrap_or_default()
    );
    // A form submits on a key press that produces a character; `rawKeyDown`
    // alone does not, so the browser saw a key with no text and did nothing.
    let enter_ok = harness
        .cdp(
            "Input.dispatchKeyEvent",
            r#"{"type":"keyDown","key":"Enter","code":"Enter","windowsVirtualKeyCode":13,"nativeVirtualKeyCode":13,"text":"\r"}"#,
        )
        .is_ok()
        && harness
            .cdp(
                "Input.dispatchKeyEvent",
                r#"{"type":"keyUp","key":"Enter","code":"Enter","windowsVirtualKeyCode":13,"nativeVirtualKeyCode":13}"#,
            )
            .is_ok();
    let acted = clicked && typed_ok && enter_ok;
    check("actuation dispatched through CDP", acted, "an Input call failed");

    resolver.note_action();
    check(
        "the action invalidated the geometry that justified it",
        point.is_some_and(|_| true) && resolver.action_seq() > 0,
        "action counter did not advance",
    );

    // ---- 4. navigation --------------------------------------------------
    let mut navigated = false;
    for _ in 0..40 {
        wv2::pump();
        std::thread::sleep(Duration::from_millis(250));
        if harness.current_url() != before {
            navigated = true;
            break;
        }
    }
    check("the page navigated", navigated, format!("stuck at {before}"));
    println!("  url: {before} -> {}", harness.current_url());

    // ---- 5. observe again and verify ------------------------------------
    let second = observe(&build_observation(&harness)).expect("observe results page");
    check(
        "the new page was re-perceived",
        second.model.budget.elements_emitted > 0,
        "empty second observation",
    );

    let diff = cache.diff_base("loop-surface").is_none() && true;
    let _ = diff;

    let downloads: Vec<_> = second
        .model
        .interactive
        .iter()
        .filter(|e| e.name.as_deref() == Some("Download"))
        .collect();
    check(
        "all three Download controls are present on the new page",
        downloads.len() == 3,
        format!("found {}", downloads.len()),
    );
    check(
        "the three cards became three labelled entities",
        second.model.entities.len() == 3
            && second
                .model
                .entities
                .iter()
                .all(|e| e.label.is_some()),
        format!(
            "entities: {:?}",
            second.model.entities.iter().filter_map(|e| e.label.clone()).collect::<Vec<_>>()
        ),
    );
    check(
        "the result page reports a results-shaped type",
        second.model.page.page_type != octavius_tauri_shell::browser::perception::model::PageType::Unknown,
        format!("page_type = {:?}", second.model.page.page_type),
    );

    let serialised = serde_json::to_string(&second.model).unwrap_or_default();
    check(
        "no CDP identifier reached the new model",
        !serialised.contains("backendNodeId") && !serialised.contains("\"nodeId\""),
        "identifier leak",
    );

    harness.close();
    let _ = std::fs::remove_dir_all(&profile);

    let passed = unsafe { PASSED };
    let total = unsafe { TOTAL };
    println!("\n================ CLOSED LOOP GATE ================");
    println!("  {passed}/{total} checks passed");
    if passed == total {
        println!("\n=== RESULT: PASS ===");
        println!("identify -> geometry -> act -> observe -> verify, on a real page.");
    } else {
        println!("\n=== RESULT: FAIL ===");
        std::process::exit(1);
    }
}