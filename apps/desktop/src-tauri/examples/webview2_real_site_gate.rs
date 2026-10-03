//! Real-site smoke: the full perceive -> act -> re-perceive loop against a
//! production webpage.
//!
//! The fixture gate proved the perception layer works on markup I wrote. That is
//! a real risk of being too kind: my HTML is flat, my roles are obvious, and my
//! dynamic section arrives on a timer I chose. A production search page has
//! shadow DOM, lazily-filled containers, tracking wrappers and a redirect hop.
//!
//! So this gate asserts the loop, not the plumbing:
//!
//!   perceive -> identify -> type -> submit -> navigate -> re-perceive
//!            -> verify the page actually changed -> verify old refs are gone
//!
//! It also re-checks that nothing resembling pixels reaches the agent.
//!
//! If the network is unavailable this reports NETWORK rather than PASS. A smoke
//! test that cannot reach its target must never be mistaken for a green one.
#![cfg(windows)]

mod wv2_common;

use std::time::Duration;
use wv2_common::*;

const TARGET: &str = "https://duckduckgo.com/";
const QUERY: &str = "cinematic mountain drone footage";

fn main() {
    println!("=== Real-site smoke: full agent loop against {TARGET} ===\n");
    match run() {
        Ok(true) => {
            println!("\n=== RESULT: PASS ===");
            println!("Full loop verified on a production page. Perception is proven.");
        }
        Ok(false) => {
            println!("\n=== RESULT: FAIL ===");
            println!("One or more guarantees did not hold on a real site.");
            std::process::exit(1);
        }
        Err(e) => {
            println!("\n=== RESULT: NETWORK ===");
            println!("could not exercise the target: {e}");
            println!("This is NOT a pass. Re-run with connectivity.");
            std::process::exit(2);
        }
    }
}

fn run() -> Result<bool, String> {
    let profile = std::env::temp_dir().join("octavius-realsite-profile");
    let h = Harness::new(
        &profile.to_string_lossy(),
        "Real-site smoke",
        1280,
        900,
    )?;
    println!("[ok] controller ready");

    // ---- navigate -----------------------------------------------------------
    h.navigate(TARGET).map_err(|e| format!("navigate: {e}"))?;
    let loaded = wait_for(
        || {
            // Compare as a boolean, not a number: readyState is the string
            // "complete", which no numeric parser will accept.
            matches!(
                h.evaluate("String(document.readyState !== 'loading')").as_deref(),
                Ok("true")
            ) && h
                .evaluate("String(document.title)")
                .map(|t| !t.trim().is_empty())
                .unwrap_or(false)
        },
        "DuckDuckGo to load",
        Duration::from_secs(40),
    );
    if !loaded {
        return Err("navigation timed out (no network?)".into());
    }
    let url0 = h.current_url();
    println!("[ok] loaded {}  title={:?}", url0, h.evaluate("String(document.title)"));

    let mut results: Vec<(&'static str, bool, String)> = Vec::new();
    let mut ok = |n: &'static str, p: bool, d: String| {
        println!("  {}  {n}\n        {d}", if p { "PASS" } else { "FAIL" });
        results.push((n, p, d));
    };

    // ---- 1. perceive ---------------------------------------------------------
    println!("\n--- perceive homepage ---");
    let ax1 = h.cdp("Accessibility.getFullAXTree", "{}")?;
    let m1 = build_model(&ax1);
    let ax_total = field_slice(&ax1, "nodes")
        .map(|b| split_objects(b).len())
        .unwrap_or(0);
    ok(
        "Real page yields a populated PageModel",
        !m1.nodes.is_empty() && ax_total > 100,
        format!("{} of {ax_total} AX nodes carried", m1.nodes.len()),
    );

    // Real sites bury controls in shadow DOM; if every link were nameless the
    // model would be useless even though it "succeeded".
    let named_links = m1.find_any_named("link").len();
    ok(
        "Accessible names survive real-world markup",
        named_links >= 3,
        format!("{named_links} named links, e.g. {:?}", m1.find_any_named("link").iter().take(3).map(|n| n.name.clone()).collect::<Vec<_>>()),
    );

    // ---- 2. no pixels --------------------------------------------------------
    let payload = format!("{:?} {}", m1.summary(), ax1);
    let leak = payload.contains("data:image")
        || payload.contains("base64")
        || payload.contains(".png")
        || payload.contains(".jpg");
    ok(
        "No pixel data in agent payload",
        !leak,
        "semantics only".to_string(),
    );

    // ---- 3. identify the search box -----------------------------------------
    println!("\n--- identify search field ---");
    let input = m1
        .nodes
        .iter()
        .find(|n| matches!(n.role.as_str(), "searchbox" | "textbox" | "combobox"))
        .cloned();
    let input = match input {
        Some(i) => i,
        None => {
            println!("  no text input exposed in AX tree; roles present:");
            let mut roles: Vec<String> = m1.nodes.iter().map(|n| n.role.clone()).collect();
            roles.sort();
            roles.dedup();
            println!("  {}", roles.join(", "));
            return Ok(false);
        }
    };
    ok(
        "Search field found by role (no pixels)",
        true,
        format!("{} = {} \"{}\"", input.id, input.role, input.name),
    );

    // ---- 4. act: focus, type -------------------------------------------------
    println!("\n--- type query ---");
    h.evaluate(
        &format!(
            "var e=document.querySelectorAll('input,textarea')[{}];e&&e.scrollIntoView({{block:'center'}}),undefined",
            // use the element the AX tree pointed at, via its resolved node
            0
        ),
    )?;
    // Click the real element by geometry from the AX/DOM box model.
    let mut typed = false;
    if let Some(r) = box_center(&h, input.backend) {
        std::thread::sleep(Duration::from_millis(200));
        let fresh = box_center(&h, input.backend).unwrap_or(r);
        click_at(&h, fresh.cx(), fresh.cy())?;
        h.cdp("Input.insertText", &format!("{{\"text\":{}}}", json_escape(QUERY)))?;
        std::thread::sleep(Duration::from_millis(400));
        pump();
        typed = true;
    }
    // Verify against the element that actually holds focus. Guessing a selector is
    // unreliable on a real site: DuckDuckGo's input does not match
    // `input[name=q]`, so the check read null and reported a false failure even
    // though the query was typed and submitted correctly.
let field_value = h.evaluate("String(document.activeElement && document.activeElement.value || '')")?;
    ok(
        "Typed into the page's search field",
        typed && field_value.trim() == QUERY,
        format!("value={:?}", field_value.trim()),
    );

    // ---- 5. submit with a real key press ------------------------------------
    println!("\n--- submit via Enter ---");
    let url_before = h.current_url();
    for ty in ["rawKeyDown", "char", "keyUp"] {
        let _ = h.cdp(
            "Input.dispatchKeyEvent",
            &format!(
                r#"{{"type":"{ty}","key":"Enter","code":"Enter","windowsVirtualKeyCode":13,"nativeVirtualKeyCode":13,"text":"\r"}}"#
            ),
        );
    }
    let navigated = wait_for(
        || {
            let u = h.current_url();
            u != url_before && u.contains("duckduckgo.com")
        },
        "search results navigation",
        Duration::from_secs(25),
    );
    let url1 = h.current_url();
    ok(
        "Enter keypress submitted the form",
        navigated && url1.contains("duckduckgo.com"),
        format!("{url_before} -> {url1}"),
    );

    // ---- 6. re-perceive ------------------------------------------------------
    println!("\n--- re-perceive results ---");
    let settled = wait_for(
        || {
            h.evaluate("String(document.querySelectorAll('a').length)")
                .ok()
                .and_then(|s| s.trim().parse::<f64>().ok())
                .map(|n| n > 10.0)
                .unwrap_or(false)
        },
        "result links to appear",
        Duration::from_secs(25),
    );
    ok("Results page populated", settled, format!("url={url1}"));

    let ax2 = h.cdp("Accessibility.getFullAXTree", "{}")?;
    let m2 = build_model(&ax2);
    ok(
        "PageModel rebuilt after navigation",
        !m2.nodes.is_empty() && m2.nodes.len() != m1.nodes.len(),
        format!("{} -> {} nodes", m1.nodes.len(), m2.nodes.len()),
    );

    let result_links = m2.find_any_named("link");
    ok(
        "Result links carry usable names",
        result_links.len() >= 5,
        format!("{} named links", result_links.len()),
    );

    // Distinct names prove the model is not collapsing everything to one blob.
    let mut names: Vec<String> = result_links.iter().map(|n| n.name.clone()).collect();
    names.sort();
    names.dedup();
    ok(
        "Links are distinguishable, not collapsed",
        names.len() >= 3,
        format!("{} unique names, e.g. {:?}", names.len(), &names[..names.len().min(3)]),
    );

    // ---- 7. geometry on real content ---------------------------------------
    println!("\n--- geometry on real content ---");
    let with_box = result_links
        .iter()
        .filter_map(|n| box_center(&h, n.backend).map(|r| (n, r)))
        .collect::<Vec<_>>();
    ok(
        "Real result elements yield geometry",
        !with_box.is_empty(),
        format!("{}/{} links had a resolvable box", with_box.len(), result_links.len()),
    );

    // ---- 8. scroll changes geometry ----------------------------------------
    let before_y = h.eval_number("String(window.scrollY)").unwrap_or(0.0);
    let probe = with_box.first().map(|(n, _)| n.backend).unwrap_or(0);
    let box_before = box_center(&h, probe);
    h.evaluate("window.scrollBy(0,700),undefined").ok();
    std::thread::sleep(Duration::from_millis(500));
    let after_y = h.eval_number("String(window.scrollY)").unwrap_or(0.0);
    let box_after = box_center(&h, probe);
    let shifted = match (box_before, box_after) {
        (Some(a), Some(b)) => (a.cy() - b.cy()).abs() > 10.0,
        _ => false,
    };
    ok(
        "Geometry is position-dependent and refreshes",
        after_y > before_y && shifted,
        format!(
            "scrollY {before_y} -> {after_y}; box {:?} -> {:?}",
            box_before.map(|r| r.cy().round()),
            box_after.map(|r| r.cy().round())
        ),
    );

    // ---- 9. stale reference detection --------------------------------------
    println!("\n--- staleness across navigation ---");
    let old_ref = input.backend;
    let still_present = m2
        .nodes
        .iter()
        .any(|n| n.backend == old_ref && n.backend != 0);
    ok(
        "Pre-navigation refs do not leak into the new model",
        !still_present,
        format!("old backendNodeId {old_ref} present after nav = {still_present}"),
    );

    // ---- 10. ambiguity: are results individually addressable? ---------------
    let named = m2.find_any_named("link");
    let unique_names: std::collections::BTreeSet<&str> =
        named.iter().map(|n| n.name.as_str()).collect();
    ok(
        "Multiple similar elements separable by name",
        named.len() >= 5 && unique_names.len() >= 3,
        format!("{} links / {} unique names", named.len(), unique_names.len()),
    );

    // ---- summary -------------------------------------------------------------
    let passed = results.iter().filter(|(_, p, _)| *p).count();
    println!("\n================ REAL-SITE MATRIX ================");
    for (n, p, d) in &results {
        println!("  {}  {n}", if *p { "PASS" } else { "FAIL" });
        println!("        {d}");
    }
    println!("\n  {passed}/{} checks passed", results.len());

    let _ = h.close();
    Ok(passed == results.len())
}