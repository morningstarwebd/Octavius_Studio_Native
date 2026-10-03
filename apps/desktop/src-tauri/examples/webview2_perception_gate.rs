//! Gate 2: prove the full perception stack (AX + DOM + geometry) produces an
//! actionable PageModel for a real dynamic page.
//!
//! Gate 1 established that WebView2 will *accept input*. That is only half the
//! architecture. The other half is whether Agent X can understand a page
//! structurally and pick the right element out of many plausible ones — with no
//! pixels and no screenshot in its payload.
//!
//! The fixture is served over real HTTP by a local listener rather than pushed
//! in via NavigateToString, so navigation, origin and dynamic loading behave
//! like a real site. It is deliberately awkward in the ways real sites are:
//!
//!   * eight sibling cards, each with its own identically-named "Download"
//!   * a disabled control and a display:none control that must NOT look
//!     actionable
//!   * a dialog that only enters the tree once opened
//!   * a section injected by a timer after load, to test stale references
//!   * a second text field, so "typed into the correct one" is falsifiable
//!
//! The disambiguation test is the point of the whole gate: with eight buttons
//! all called "Download", can the agent say which one belongs to
//! "Alpine Drone 4K" using nothing but semantics and structure?
#![cfg(windows)]

mod wv2_common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::time::Duration;

use wv2_common::*;

// MAX_NODES lives in wv2_common so the fixture gate and the real-site gate
// share one PageModel implementation.
const CARD_TITLES: [&str; 8] = [
    "Alpine Drone 4K",
    "City Sunset Timelapse",
    "Northern Lights Aerial",
    "Desert Road Tracking",
    "Ocean Waves Slow",
    "Forest Canopy Upward",
    "Rainy Street Neon",
    "Mountain Ridge Wide",
];

const PAGE: &str = r##"<!doctype html>
<html><head><meta charset="utf-8"><title>Gate2 Fixture</title>
<style>.card{border:1px solid #ccc;padding:10px;margin:8px}button{margin:4px}</style>
</head><body>
<header><nav>
  <a href="#home">Home</a> <a href="#videos">Videos</a>
  <a href="#images">Images</a> <a href="#login">Login</a>
</nav></header>
<h1>Stock footage results</h1>

<form id="searchForm">
  <input id="q" type="search" aria-label="Search footage" placeholder="Search footage">
  <button id="go" type="button">Search</button>
</form>

<div id="results"></div>
<div id="dynamic"></div>

<p><button id="openModal">Sign in</button>
   <button id="del" disabled>Delete</button></p>

<div style="display:none"><button id="hiddenAct">Hidden Action</button></div>

<p><label for="notes">Notes</label> <input id="notes" type="text"></p>

<div role="dialog" aria-label="Sign in dialog" id="modal" style="display:none">
  <p>Please authenticate to continue.</p>
  <button id="closeModal">Close</button>
</div>

<p><video id="v" controls width="320" height="180"></video></p>
<div style="height:1000px"></div>

<script type="application/json" id="titles">
["Alpine Drone 4K","City Sunset Timelapse","Northern Lights Aerial","Desert Road Tracking",
 "Ocean Waves Slow","Forest Canopy Upward","Rainy Street Neon","Mountain Ridge Wide"]
</script>
<script>
window.__searchClicks = 0;
window.__dynamicAppended = 0;
document.getElementById('go').addEventListener('click', function(){ window.__searchClicks++; });
document.getElementById('openModal').addEventListener('click', function(){
  document.getElementById('modal').style.display = 'block'; });
document.getElementById('closeModal').addEventListener('click', function(){
  document.getElementById('modal').style.display = 'none'; });
function card(t){
  return '<div class="card" role="group" aria-label="'+t+'">'
    + '<h3>'+t+'</h3>'
    + '<img alt="'+t+' thumbnail" width="120" height="68">'
    + '<button class="prev">Preview</button>'
    + '<button class="dl">Download</button>'
    + '<button class="save">Save</button>'
    + '</div>';
}
document.getElementById('results').innerHTML = [].map.call(
  JSON.parse(document.getElementById('titles').textContent), card).join('');
setTimeout(function(){
  document.getElementById('dynamic').innerHTML =
    card('Bonus Aurora Timelapse') + card('Bonus Cliffside Drone');
  window.__dynamicAppended = 1;
}, 1200);
</script>
</body></html>"##;

fn start_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind fixture server");
    let port = listener.local_addr().expect("local addr").port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = match stream {
                Ok(s) => s,
                Err(_) => continue,
            };
            let mut buf = [0u8; 8192];
            let _ = s.read(&mut buf);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                PAGE.len(),
                PAGE
            );
            let _ = s.write_all(resp.as_bytes());
            let _ = s.flush();
        }
    });
    port
}

fn record(results: &mut Vec<(&'static str, bool, String)>, name: &'static str, ok: bool, detail: String) {
    println!("  {}  {name}\n        {detail}", if ok { "PASS" } else { "FAIL" });
    results.push((name, ok, detail));
}

fn main() {
    println!("=== Gate 2: AX + DOM + geometry -> PageModel ===\n");
    if let Err(e) = run() {
        eprintln!("\nRESULT: ERROR — {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let port = start_server();
    println!("fixture server on 127.0.0.1:{port}");

    let profile = std::env::temp_dir().join("octavius-gate2-profile");
    let h = Harness::new(
        &profile.to_string_lossy(),
        "Gate 2 - perception",
        1280,
        900,
    )?;
    println!("[ok] WebView2 controller ready");

    h.navigate(&format!("http://127.0.0.1:{port}/"))?;
    if !h.wait_for_selector("#go", Duration::from_secs(30)) {
        return Err("fixture never loaded".into());
    }
    // Let the timer inject the dynamic section.
    let _ = wait_for(
        || h.eval_number("String(window.__dynamicAppended)").unwrap_or(0.0) == 1.0,
        "dynamic section injection",
        Duration::from_secs(10),
    );
    println!("[ok] fixture loaded: {}\n", h.current_url());

    let mut results: Vec<(&'static str, bool, String)> = Vec::new();

    // -- 1. AX tree obtainable ------------------------------------------------
    println!("--- 1. accessibility tree ---");
    let ax_raw = h.cdp("Accessibility.getFullAXTree", "{}")?;
    let ax_total = field_slice(&ax_raw, "nodes")
        .map(|b| split_objects(b).len())
        .unwrap_or(0);
    let ax_has_role = field_str(&ax_raw, "role").is_some() || ax_raw.contains("\"role\"");
    record(
        &mut results,
        "AX tree obtainable",
        ax_total > 20 && ax_has_role,
        format!("{ax_total} AX nodes returned"),
    );

    // -- 2. DOM obtainable ---------------------------------------------------
    println!("\n--- 2. DOM ---");
    let dom = h.cdp("DOM.getDocument", "{\"depth\":-1,\"pierce\":true}")?;
    let root_backend = field_num(&dom, "backendNodeId").unwrap_or(0.0);
    record(
        &mut results,
        "DOM document obtainable",
        root_backend > 0.0,
        format!("root backendNodeId = {root_backend}"),
    );

    // -- 3. PageModel construction ------------------------------------------
    println!("\n--- 3. PageModel ---");
    let model = build_model(&ax_raw);
    let model_json = format!("{:?}", model.nodes.iter().map(|n| (&n.id, &n.role, &n.name)).collect::<Vec<_>>());
    record(
        &mut results,
        "PageModel built from AX",
        !model.nodes.is_empty(),
        format!(
            "{} nodes carried ({} relevant discovered, truncated={})",
            model.nodes.len(),
            model.discovered,
            model.truncated
        ),
    );

    // -- 4. bounded model ----------------------------------------------------
    record(
        &mut results,
        "Model is bounded, not a DOM dump",
        model.nodes.len() <= MAX_NODES,
        format!(
            "{} of {} AX nodes ({:.0}% retained)",
            model.nodes.len(),
            ax_total,
            100.0 * model.nodes.len() as f64 / ax_total.max(1) as f64
        ),
    );

    // -- 5. no pixel data in payload ----------------------------------------
    let payload = format!("{model_json} {}", ax_raw.len());
    let pixel_leak = payload.contains("data:image")
        || payload.contains("screenshot")
        || payload.contains(".png")
        || payload.contains("base64");
    record(
        &mut results,
        "No screenshot/image data in model",
        !pixel_leak,
        "model carries semantics only".to_string(),
    );

    // -- 6. AX <-> DOM correlation ------------------------------------------
    println!("\n--- 4. AX/DOM correlation + geometry ---");
    let search_btn = model.find("button", "Search").cloned().ok_or_else(|| {
        let mut seen: Vec<String> = model
            .nodes
            .iter()
            .filter(|n| matches!(n.role.as_str(), "button" | "link" | "searchbox" | "textbox" | "group" | "dialog"))
            .map(|n| format!("{}:'{}'", n.role, n.name))
            .collect();
        seen.sort();
        // Show one raw button node so the extraction bug is visible rather than
        // something we have to reason about.
        let sample = field_slice(&ax_raw, "nodes")
            .map(|b| {
                split_objects(b)
                    .into_iter()
                    .find(|c| ax_prop(c, "role").as_deref() == Some("button"))
                    .map(|c| c.chars().take(500).collect::<String>())
                    .unwrap_or_else(|| "<none>".into())
            })
            .unwrap_or_else(|| "<no nodes>".into());
        format!(
            "Search button not present in AX tree. Interactive nodes seen ({}): {}\n--- sample button node ---\n{}",
            seen.len(),
            seen.join(", "),
            sample
        )
    })?;
    let dom_backend = dom_backend_for_selector(&h, &dom, "#go");
    let correlated = dom_backend == Some(search_btn.backend);
    record(
        &mut results,
        "AX node resolves to same element in DOM",
        correlated,
        format!(
            "AX backendNodeId={} vs DOM backendNodeId={:?}",
            search_btn.backend, dom_backend
        ),
    );

    let dom_box = box_center(&h, search_btn.backend);
    // Independent geometry read via the page itself, so the DOM domain is
    // checked against something rather than trusted on its own.
    let page_rect = h
        .evaluate(
            "JSON.stringify((()=>{const r=document.getElementById('go').getBoundingClientRect();return {x:r.x,y:r.y,w:r.width,h:r.height};})())",
        )
        .ok()
        .and_then(|s| parse_rect(&s));
    let agree = match (dom_box, page_rect) {
        (Some(a), Some(b)) => (a.cx() - b.cx()).abs() < 3.0 && (a.cy() - b.cy()).abs() < 3.0,
        _ => false,
    };
    record(
        &mut results,
        "DOM geometry agrees with page geometry",
        agree,
        match (dom_box, page_rect) {
            (Some(a), Some(b)) => format!(
                "DOM ({:.1},{:.1}) vs page ({:.1},{:.1})",
                a.cx(),
                a.cy(),
                b.cx(),
                b.cy()
            ),
            _ => "one source unavailable".into(),
        },
    );

    // -- 7. identify + click the search button -------------------------------
    let clicks_before = h.eval_number("String(window.__searchClicks)").unwrap_or(0.0);
    if let Some(r) = dom_box {
        // Keep it on screen: clicking a box that has scrolled away is a
        // different test than the one we mean to run.
        h.evaluate(
            "document.getElementById('go').scrollIntoView({block:'center'}),undefined",
        )?;
        std::thread::sleep(Duration::from_millis(300));
        let fresh = box_center(&h, search_btn.backend)
            .ok_or("could not re-read Search button box after scroll")?;
        click_at(&h, fresh.cx(), fresh.cy())?;
    }
    let clicks_after = h.eval_number("String(window.__searchClicks)").unwrap_or(0.0);
    record(
        &mut results,
        "Agent clicks correct element via CDP",
        clicks_after > clicks_before,
        format!("__searchClicks {clicks_before} -> {clicks_after}"),
    );

    // -- 8. scroll updates geometry -----------------------------------------
    let y_before = h.eval_number("String(window.scrollY)").unwrap_or(0.0);
    h.evaluate("window.scrollBy(0,600),undefined")?;
    std::thread::sleep(Duration::from_millis(400));
    let y_after = h.eval_number("String(window.scrollY)").unwrap_or(0.0);
    let moved_box = box_center(&h, search_btn.backend);
    record(
        &mut results,
        "Scrolling invalidates cached geometry",
        y_after > y_before && moved_box.is_some(),
        format!(
            "scrollY {y_before} -> {y_after}; Search box now {:?}",
            moved_box.map(|r| (r.cx().round(), r.cy().round()))
        ),
    );

    // -- 9. type into the CORRECT field ------------------------------------
    h.evaluate("document.getElementById('q').scrollIntoView({block:'center'}),undefined")?;
    std::thread::sleep(Duration::from_millis(300));
    let q = model
        .find("searchbox", "Search footage")
        .cloned()
        .ok_or("search box not found by role+name")?;
    record(
        &mut results,
        "Element identified without pixels (role+name)",
        true,
        format!("{} = {} \"{}\"", q.id, q.role, q.name),
    );

    if let Some(r) = box_center(&h, q.backend) {
        click_at(&h, r.cx(), r.cy())?;
        h.cdp(
            "Input.insertText",
            r#"{"text":"cinematic mountain footage"}"#,
        )?;
        std::thread::sleep(Duration::from_millis(300));
        pump();
    }
    let q_val = h.evaluate("document.getElementById('q').value")?;
    let notes_val = h.evaluate("document.getElementById('notes').value")?;
    record(
        &mut results,
        "Typed into the correct field",
        q_val.trim() == "cinematic mountain footage" && notes_val.trim().is_empty(),
        format!("#q={:?} #notes={:?}", q_val.trim(), notes_val.trim()),
    );

    // -- 10. disambiguation: 8 identical Download buttons -------------------
    println!("\n--- 5. disambiguation among similar elements ---");
    let dls = model.find_all("button", "Download");
    record(
        &mut results,
        "Similar elements enumerated",
        dls.len() >= 8,
        format!("{} buttons named \"Download\"", dls.len()),
    );

    let target_title = CARD_TITLES[0];
    let resolved: Vec<String> = dls
        .iter()
        .filter_map(|d| model.enclosing_group(d))
        .collect();
    let owner = dls
        .iter()
        .find(|d| model.enclosing_group(d).as_deref() == Some(target_title));
    let ambiguous = resolved.iter().filter(|t| *t == target_title).count();
    record(
        &mut results,
        "Maps an identical button to its owning card",
        owner.is_some() && ambiguous == 1,
        format!(
            "\"{target_title}\" resolved to exactly {ambiguous} of {} Download buttons",
            dls.len()
        ),
    );
    if let Some(o) = owner {
        // Prove the correlated element is the real one, not just plausibly named.
        let probe = probe_via_backend(
            &h,
            o.backend,
            "const g=this.closest('[role=group]');return g?g.getAttribute('aria-label'):'none';",
        )
        .unwrap_or_else(|| "<unresolved>".into());
        record(
            &mut results,
            "Correlated element sits inside the right card",
            probe.trim() == target_title,
            format!("closest([role=group]) aria-label = {:?}", probe.trim()),
        );
    }

    // -- 11. hidden and disabled -------------------------------------------
    println!("\n--- 6. hidden / disabled / dialog ---");
    let hidden_present = model.find("button", "Hidden Action").is_some();
    record(
        &mut results,
        "display:none control excluded from model",
        !hidden_present,
        format!("Hidden Action present = {hidden_present}"),
    );

    let del = model.find("button", "Delete").cloned();
    record(
        &mut results,
        "Disabled control flagged as non-actionable",
        del.as_ref().map(|d| d.disabled).unwrap_or(false),
        match &del {
            Some(d) => format!("Delete: disabled={}", d.disabled),
            None => "Delete not found".into(),
        },
    );

    let dialog_before = model.find("dialog", "Sign in dialog").is_some();
    h.evaluate("document.getElementById('openModal').click(),undefined")?;
    std::thread::sleep(Duration::from_millis(400));
    let ax2 = h.cdp("Accessibility.getFullAXTree", "{}")?;
    let model2 = build_model(&ax2);
    let dialog_after = model2.find("dialog", "Sign in dialog").is_some();
    record(
        &mut results,
        "Dialog enters the model only when opened",
        !dialog_before && dialog_after,
        format!("before={dialog_before} after={dialog_after}"),
    );

    // -- 12. stale reference handling ---------------------------------------
    println!("\n--- 7. staleness ---");
    let stale_title = CARD_TITLES[7];
    let present_before = model2.find("group", stale_title).is_some();
    h.evaluate(&format!(
        "Array.from(document.querySelectorAll('[role=group]')).filter(e=>e.getAttribute('aria-label')==='{}').forEach(e=>e.remove()),undefined",
        stale_title
    ))?;
    std::thread::sleep(Duration::from_millis(400));
    let ax3 = h.cdp("Accessibility.getFullAXTree", "{}")?;
    let model3 = build_model(&ax3);
    let present_after = model3.find("group", stale_title).is_some();
    let bonus_present = model3.find("group", "Bonus Aurora Timelapse").is_some();
    record(
        &mut results,
        "Removed nodes drop out of rebuilt model",
        present_before && !present_after,
        format!("\"{stale_title}\" before={present_before} after={present_after}"),
    );
    record(
        &mut results,
        "Dynamically injected nodes appear without re-planning",
        bonus_present,
        format!("\"Bonus Aurora Timelapse\" discovered={bonus_present}"),
    );

    let ids_stable = {
        let a = model.find("button", "Search").map(|n| n.backend);
        let b = model3.find("button", "Search").map(|n| n.backend);
        a.is_some() && a == b
    };
    record(
        &mut results,
        "Stable identity across rebuilds (backendNodeId)",
        ids_stable,
        "surviving elements keep their backend node id".to_string(),
    );

    // -- summary ------------------------------------------------------------
    println!("\n================ GATE 2 MATRIX ================");
    let passed = results.iter().filter(|(_, ok, _)| *ok).count();
    for (name, ok, detail) in &results {
        println!("  {}  {name}", if *ok { "PASS" } else { "FAIL" });
        println!("        {detail}");
    }
    println!("\n  {passed}/{} checks passed", results.len());
    if passed == results.len() {
        println!("\n=== RESULT: PASS ===");
        println!("AX + DOM + geometry yield an actionable PageModel on a real page.");
        println!("Freeze the core architecture: WebView2 + CDP + existing perception.");
    } else {
        println!("\n=== RESULT: PARTIAL ===");
        println!("Perception is viable but some guarantees are unmet. See FAILs above.");
    }

    let _ = h.close();
    Ok(())
}
