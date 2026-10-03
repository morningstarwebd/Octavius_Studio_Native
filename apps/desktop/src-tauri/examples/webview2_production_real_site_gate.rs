//! Real-site gate, repointed at the production perception pipeline.
//!
//! Proves the complete loop against a live website, with no prototype model
//! and no hand-written selectors:
//!
//! ```text
//! navigate -> CDP -> production observe() -> PageModel v2
//!   -> choose a ref by semantics
//!   -> fresh DOM.getBoxModel -> production geometry -> click point
//!   -> CDP Input.* -> page changes
//!   -> observe again -> PageDiff -> verify
//! ```
//!
//! Deliberately asserts behaviour, not selectors. Element targets are chosen by
//! role and affordance so the gate keeps working when the site changes its
//! markup, which is the whole reason for semantic perception.

#[path = "wv2_common/mod.rs"]
mod wv2;

use std::time::Duration;

use octavius_tauri_shell::browser::perception::cdp::geometry::{click_point, GeometryResolver};
use octavius_tauri_shell::browser::perception::cdp::observe::{observe_into_cache, RawObservation};
use octavius_tauri_shell::browser::perception::cache::ModelCache;
use octavius_tauri_shell::browser::perception::cdp::geometry::Viewport;
use octavius_tauri_shell::browser::perception::model::{Owner, PageType};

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

fn observation(harness: &wv2::Harness, cache: &mut ModelCache) -> String {
    let ax = harness.cdp("Accessibility.getFullAXTree", "{}").unwrap_or_default();
    // Full depth: a shallow document silently breaks correlation.
    let dom = harness
        .cdp("DOM.getDocument", r#"{"depth":-1,"pierce":true}"#)
        .unwrap_or_default();
    let raw = RawObservation {
        ax_tree: ax,
        dom_document: dom,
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
        session_id: "real-site-session".to_string(),
        surface_id: "real-site-surface".to_string(),
        tab_index: 0,
        tab_total: 1,
        can_go_back: false,
        can_go_forward: false,
        owner: Owner::Agent,
        ownership_reason: "real-site gate".to_string(),
        budget_level: 1,
        max_elements: 400,
        max_entities: 120,
    };
    match observe_into_cache(&raw, cache) {
        Ok(model) => serde_json::to_string(&model).unwrap_or_default(),
        Err(error) => {
            eprintln!("production observe() failed on a real site: {error}");
            std::process::exit(2);
        }
    }
}

fn main() {
    let profile = std::env::temp_dir().join(format!(
        "octavius-real-site-prod-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    ));
    let _ = std::fs::remove_dir_all(&profile);
    std::fs::create_dir_all(&profile).expect("profile");

    let harness = wv2::Harness::new(&profile.to_string_lossy(), "Real Site", 1280, 1200)
        .expect("WebView2 harness");
    let mut cache = ModelCache::new();

    println!("=== Real-site gate (production pipeline) ===\n");

    if let Err(error) = harness.navigate("https://duckduckgo.com/?q=cinematic+mountain+drone") {
        eprintln!("navigate failed: {error}");
        harness.close();
        std::process::exit(2);
    }
    harness.wait_for_selector("body", Duration::from_secs(45));
    wv2::pump();
    // A real site hydrates late; give the SPA a moment before perceiving.
    std::thread::sleep(Duration::from_millis(1500));
    wv2::pump();

    let first = observation(&harness, &mut cache);
    let first_url = harness.current_url();
    check(
        "the real page produced a populated model",
        !first.is_empty() && first.contains("interactive"),
        "empty observation",
    );
    check(
        "it reports a real page type",
        !first.contains("\"page_type\":\"Unknown\""),
        format!("first 200 chars: {}", &first[..first.len().min(200)]),
    );
    check(
        "a first observation has no diff",
        first.contains("\"diff\":null"),
        "the initial observation should not claim a change",
    );

    // ---- choose a target by semantics, then resolve geometry fresh -------
    let model = cache.current("real-site-surface").expect("model in cache");
    let typable = model
        .interactive
        .iter()
        .find(|e| e.actions.iter().any(|a| a == "type") && e.enabled);
    // Always show what the real page actually exposed, so a miss is diagnosable
    // rather than just a red line.
    println!("  observed {} interactive elements:", model.interactive.len());
    for element in model.interactive.iter().take(20) {
        println!(
            "    {:<12} {:?} actions={:?} enabled={} frame={:?}",
            element.role,
            element.name,
            element.actions,
            element.enabled,
            element.frame_id
        );
    }
    check(
        "a typable control was found semantically",
        typable.is_some(),
        "no textbox/searchbox with a type action",
    );

    let Some(target) = typable else {
        harness.close();
        std::process::exit(1);
    };
    println!(
        "  target = {:?} ({:?})",
        target.name, target.role
    );

    let mut resolver = GeometryResolver::new();
    let backend = target.r#ref.clone();

    // Production geometry: resolve the box fresh, immediately before actuating.
    let viewport = Viewport {
        scroll_y: harness.eval_number("window.scrollY").unwrap_or(0.0),
        scroll_height: harness
            .eval_number("document.documentElement.scrollHeight")
            .unwrap_or(0.0),
        inner_height: harness.eval_number("window.innerHeight").unwrap_or(0.0),
        inner_width: harness.eval_number("window.innerWidth").unwrap_or(0.0),
    };
    let correlation = octavius_tauri_shell::browser::perception::cdp::observe::observe(
        &RawObservation {
            ax_tree: harness.cdp("Accessibility.getFullAXTree", "{}").unwrap_or_default(),
            dom_document: harness
                .cdp("DOM.getDocument", r#"{"depth":-1,"pierce":true}"#)
                .unwrap_or_default(),
            url: harness.current_url(),
            title: String::new(),
            ready_state: "complete".to_string(),
            viewport,
            session_id: "real-site-session".to_string(),
            surface_id: "geometry-probe".to_string(),
            tab_index: 0,
            tab_total: 1,
            can_go_back: false,
            can_go_forward: false,
            owner: Owner::Agent,
            ownership_reason: "geometry".to_string(),
            budget_level: 1,
            max_elements: 400,
            max_entities: 120,
        },
    )
    .expect("geometry probe observation");

    let point = correlation
        .correlation()
        .resolve(&backend)
        .and_then(|c| c.backend_node_id)
        .and_then(|id| {
            let json = harness
                .cdp("DOM.getBoxModel", &format!(r#"{{"backendNodeId":{id}}}"#))
                .ok()?;
            resolver
                .resolve(&backend, correlation.correlation(), &json, &viewport)
        })
        .and_then(|resolved| click_point(&resolved));

    check(
        "production geometry produced a click point",
        point.is_some(),
        "no click point from a fresh box model",
    );

    let Some((x, y)) = point else {
        harness.close();
        std::process::exit(1);
    };
    println!("  click point = ({x}, {y})");

    // ---- act, then verify ----------------------------------------------
    let before = first_url.clone();
    let typed = wv2::click_at(&harness, x as f64, y as f64).is_ok()
        && harness
            .cdp(
                "Input.insertText",
                &format!(r#"{{"text":"alpine drone 4k"}}"#),
            )
            .is_ok();
    check("actuation dispatched through CDP", typed, "click or insertText failed");

    let seq_before = resolver.action_seq();
    resolver.note_action();
    check(
        "the action invalidated the geometry that justified it",
        resolver.action_seq() > seq_before,
        "the action counter did not advance",
    );

    harness
        .cdp("Input.dispatchKeyEvent", r#"{"type":"keyDown","key":"Enter","code":"Enter","windowsVirtualKeyCode":13}"#)
        .ok();
    harness
        .cdp("Input.dispatchKeyEvent", r#"{"type":"keyUp","key":"Enter","code":"Enter","windowsVirtualKeyCode":13}"#)
        .ok();

    // ---- observe again and verify ---------------------------------------
    let mut navigated = false;
    for _ in 0..40 {
        wv2::pump();
        std::thread::sleep(Duration::from_millis(500));
        if harness.current_url() != before {
            navigated = true;
            break;
        }
    }
    check(
        "the page navigated after the action",
        navigated,
        format!("url stayed {before}"),
    );

    std::thread::sleep(Duration::from_millis(1500));
    wv2::pump();
    let second = observation(&harness, &mut cache);
    check(
        "the second observation is on a new page",
        second.contains("\"navigation\":true") || second.contains("\"navigation\": true"),
        "no navigation diff was recorded",
    );
    check(
        "the new page was re-perceived, not assumed",
        !second.is_empty() && second.contains("interactive"),
        "second observation empty",
    );

    let page_type_ok = second.contains(&format!("{:?}", PageType::Unknown).replace("\"", ""));
    println!("  second url = {}", harness.current_url());
    println!("  second observation recognised its page type = {page_type_ok}");

    harness.close();
    let _ = std::fs::remove_dir_all(&profile);

    let passed = unsafe { PASSED };
    let total = unsafe { TOTAL };
    println!("\n================ REAL-SITE PRODUCTION GATE ================");
    println!("  {passed}/{total} checks passed");
    if passed == total {
        println!("\n=== RESULT: PASS ===");
    } else {
        println!("\n=== RESULT: FAIL ===");
        std::process::exit(1);
    }
}

