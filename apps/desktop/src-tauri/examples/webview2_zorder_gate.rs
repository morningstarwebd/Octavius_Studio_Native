//! Gate 4: can a child-HWND WebView2 actually live *above* the host's own
//! WebView2?
//!
//! Gate 3 proved a child-HWND browser works inside a window we built ourselves.
//! The real application is a different situation: Tauri already fills its main
//! window with a WebView2. So the integration question is not "can WebView2 be
//! a child" — it is:
//!
//!   1. does the child paint above the host webview?
//!   2. do clicks in the browser region land on the BROWSER, not the editor?
//!   3. do clicks in the surrounding UI still land on the editor?
//!
//! This is decided by z-order and hit-testing, and it is easy to get wrong in a
//! way that looks fine in code and broken on screen: if the child is behind the
//! editor webview, the page renders invisibly and every click types into the
//! timeline instead.
//!
//! `WindowFromPoint` is the decisive test. It answers "which window receives
//! input at this screen point", which is exactly the question that decides
//! whether the browser is genuinely embedded or merely allocated.
//!
//! Layout mirrors the target UI: an editor region on the left/top and a browser
//! region on the right, so both input-routing assertions can be made.
#![cfg(windows)]

mod wv2_common;

use std::time::Duration;

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::PCWSTR;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use wv2_common::*;

/// Fraction of the client width given to the browser panel.
const BROWSER_LEFT_PCT: f64 = 0.55;

const CLICK_PAGE: &str = "data:text/html,<body style='margin:0'><button id='b' style='width:300px;height:120px;font-size:28px' onclick=\"document.title='clicked'\">Go</button></body>";

const RECT_EXPR: &str = "JSON.stringify((()=>{const r=document.getElementById('b').getBoundingClientRect();return {x:r.x,y:r.y,w:r.width,h:r.height};})())";

fn main() {
    println!("=== Gate 4: child webview above a host webview ===\n");
    match run() {
        Ok(true) => {
            println!("\n=== RESULT: PASS ===");
            println!("Composition works over an existing webview. Safe to integrate.");
        }
        Ok(false) => {
            println!("\n=== RESULT: FAIL ===");
            println!("Child webview does not own its region. Do not integrate yet.");
            std::process::exit(1);
        }
        Err(e) => {
            println!("\n=== RESULT: ERROR --- {e}");
            std::process::exit(2);
        }
    }
}

fn run() -> Result<bool, String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let mut results: Vec<(&'static str, bool, String)> = Vec::new();
    let mut ok = |n: &'static str, p: bool, d: String| {
        println!("  {}  {n}\n        {d}", if p { "PASS" } else { "FAIL" });
        results.push((n, p, d));
    };

    let tmp = std::env::temp_dir();

    // ---- host window, exactly as Tauri would have it ---------------------
    let host = make_window("OctaviusHost4", 1200, 800)?;
    unsafe { let _ = ShowWindow(host, SW_SHOW); }
    unsafe { let _ = SetForegroundWindow(host); }
    pump();

    // The editor webview: fills the whole client area.
    let editor_env = create_environment(&tmp.join("octavius-gate4-editor").to_string_lossy())?;
    let editor_ctl = create_controller(&editor_env, host)?;
    let editor_core = unsafe { editor_ctl.CoreWebView2() }.map_err(|e| format!("{e:?}"))?;
    let editor = View { core: &editor_core };
    editor.navigate("data:text/html,<body style='margin:0'><h1 id='e'>EDITOR</h1></body>")?;
    pump();
    println!("[ok] host window + full-area editor webview");

    // ---- child browser HWND + its own webview ----------------------------
    let child = make_child(host)?;
    let browser_env = create_environment(&tmp.join("octavius-gate4-browser").to_string_lossy())?;
    let browser_ctl = create_controller(&browser_env, child)?;
    let browser_core = unsafe { browser_ctl.CoreWebView2() }.map_err(|e| format!("{e:?}"))?;
    let browser = View { core: &browser_core };
    browser.navigate("data:text/html,<body style='margin:0'><h1 id='b'>BROWSER</h1></body>")?;
    pump();

    let (cl, cr, ct, cb) = layout_regions(host, child);
    // The child must be explicitly raised above the editor webview's window,
    // otherwise it is allocated but invisible and unclickable.
    unsafe {
    SetWindowPos(
        child,
        Some(HWND_TOP),
        cl,
        ct,
        cr - cl,
        cb - ct,
        SWP_SHOWWINDOW | SWP_NOACTIVATE,
    )
    .ok();
    }
    pump();
    std::thread::sleep(Duration::from_millis(600));
    println!("[ok] child browser webview created and raised");

    // ---- 1. both webviews are alive -------------------------------------
    let editor_alive = editor.eval("String(document.getElementById('e').textContent)").unwrap_or_default();
    let browser_alive = browser.eval("String(document.getElementById('b').textContent)").unwrap_or_default();
    ok(
        "Both webviews render independently",
        editor_alive.trim() == "EDITOR" && browser_alive.trim() == "BROWSER",
        format!("editor={editor_alive:?} browser={browser_alive:?}"),
    );

    // ---- 2. input routing: browser region --------------------------------
    let browser_hit = host_point_hits_child(host, child, (cl + cr) / 2, (ct + cb) / 2);
    ok(
        "Clicks in the browser region hit the BROWSER",
        browser_hit,
        format!(
            "point in browser region resolves inside child hwnd = {browser_hit}"
        ),
    );

    // ---- 3. input routing: editor region ---------------------------------
    // Sample the left-hand strip, which belongs to the editor.
    let ex = cl / 2;
    let ey = (ct + cb) / 2;
    let editor_hit_child = host_point_hits_child(host, child, ex, ey);
    ok(
        "Clicks outside the browser region bypass it",
        !editor_hit_child,
        format!("editor-region point resolves inside child hwnd = {editor_hit_child}"),
    );

    // ---- 4. CDP actuation reaches the embedded browser -------------------
    // Staged so a failure names the layer that broke. Previously the click sat
    // inside `if let Some(rect)`, so a page that had not committed yet silently
    // dispatched nothing and reported a misleading end-state failure.
    browser.navigate(CLICK_PAGE)?;
    let appeared = wait_for(
        || matches!(
            browser.eval("String(!!document.getElementById('b'))").as_deref(),
            Ok("true")
        ),
        "click target to exist",
        Duration::from_secs(20),
    );
    ok(
        "Browser page committed before actuation",
        appeared,
        format!("title={:?}", browser.eval("String(document.title)").unwrap_or_default()),
    );

    let rect_raw = browser.eval(RECT_EXPR)?;
    let rect = parse_rect(&rect_raw);
    ok(
        "Click target has resolvable geometry",
        rect.is_some(),
        format!("rect={}", rect_raw.trim()),
    );

    let dispatched = match rect {
        Some(r) => browser.click(r.cx(), r.cy()),
        None => Err("no geometry; click not dispatched".to_string()),
    };
    ok(
        "CDP click dispatched into the embedded browser",
        dispatched.is_ok(),
        format!("{dispatched:?}"),
    );

    let reacted = wait_for(
        || browser
            .eval("String(document.title)")
            .map(|t| t.trim() == "clicked")
            .unwrap_or(false),
        "page to react to the click",
        Duration::from_secs(10),
    );
    ok(
        "Embedded page reacted to the agent click",
        reacted,
        format!("document.title = {:?}", browser.eval("String(document.title)").unwrap_or_default()),
    );
    // ---- 5. DPI agreement across both webviews ---------------------------
    let dpi_host = unsafe { GetDpiForWindow(host) };
    let dpi_child = unsafe { GetDpiForWindow(child) };
    ok(
        "Editor and browser agree on DPI",
        dpi_host == dpi_child && dpi_host > 0,
        format!("host={dpi_host} child={dpi_child}"),
    );

    // ---- production perception over the embedded child ------------------
    // The composition checks above prove the child HWND exists, is raised, owns
    // its region and survives a click. These prove that the *production*
    // perception path reads that same embedded webview, so Gate 4 exercises the
    // real stack rather than the prototype model.
    use octavius_tauri_shell::browser::perception::cdp::geometry::Viewport as ProdViewport;
    use octavius_tauri_shell::browser::perception::cdp::observe::{
        observe as prod_observe, RawObservation as ProdRaw,
    };
    use octavius_tauri_shell::browser::perception::cdp::outcome::{
        classify_observation, Outcome as ProdOutcome,
    };
    use octavius_tauri_shell::browser::perception::model::{CredentialClass as ProdCred, Owner as ProdOwner};

    // A data: URL, deliberately. This child webview is proven to load them, and
    // it is not guaranteed to have file access: a failed file:// load leaves an
    // empty AX tree that is indistinguishable from a perception failure.
    let fixture_url = String::from("data:text/html,<body style='margin:0'><input id='pw' type='password' value='hunter2' aria-label='Password'><div role='group' aria-label='Alpine Drone 4K'><span>Alpine Drone 4K</span><button>Download</button><button>Preview</button></div><div role='group' aria-label='Mountain Ridge'><span>Mountain Ridge</span><button>Download</button><button>Preview</button></div></body>");    browser.navigate(&fixture_url)?;
    pump();
    // Wait for the page to actually commit rather than sleeping. A fixed delay
    // races the load: perceiving an uncommitted document yields an empty AX tree
    // that looks exactly like a perception failure.
    let mut committed = false;
    for _ in 0..60 {
        pump();
        std::thread::sleep(Duration::from_millis(150));
        if browser
            .eval("String(!!document.getElementById('pw'))")
            .unwrap_or_default()
            .trim()
            == "true"
        {
            committed = true;
            break;
        }
    }
    ok(
        "Embedded child committed before perception",
        committed,
        "fixture never appeared in the child webview".to_string(),
    );

    let num = |expr: &str| -> f64 {
        browser
            .eval(expr)
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .unwrap_or(0.0)
    };

    let perception = prod_observe(&ProdRaw {
        ax_tree: browser.cdp_raw("Accessibility.getFullAXTree", "{}")?,
        dom_document: browser.cdp_raw("DOM.getDocument", r#"{"depth":-1,"pierce":true}"#)?,
        url: browser.eval("String(location.href)").unwrap_or_default(),
        title: browser.eval("String(document.title)").unwrap_or_default(),
        ready_state: browser.eval("String(document.readyState)").unwrap_or_default(),
        viewport: ProdViewport {
            scroll_y: num("window.scrollY"),
            scroll_height: num("document.documentElement.scrollHeight"),
            inner_height: num("window.innerHeight"),
            inner_width: num("window.innerWidth"),
        },
        ..ProdRaw::minimal("", "", "")
    });

    const PERCEPTION_CHECKS: [&str; 7] = [
        "Embedded child produces a populated PageModel",
        "Embedded child yields labelled entities",
        "Semantic control resolves to its entity",
        "Credential value absent from the embedded model",
        "AX/DOM correlation joins inside the embedded child",
        "No CDP identifier reaches the embedded model",
        "Outcome classifies a credential page as AuthRequired",
    ];

    match perception {
        Ok(observation) => {
            let model = &observation.model;
            let emitted = model.budget.elements_emitted;
            ok(
                PERCEPTION_CHECKS[0],
                emitted > 0,
                format!("emitted {emitted} from {} ax nodes", model.budget.ax_scanned),
            );

            let mut labels: Vec<String> =
                model.entities.iter().filter_map(|e| e.label.clone()).collect();
            labels.sort();
            ok(
                PERCEPTION_CHECKS[1],
                labels.len() == 2,
                format!("labels {labels:?}"),
            );

            let alpine = model
                .entities
                .iter()
                .find(|e| e.label.as_deref() == Some("Alpine Drone 4K"));
            ok(
                PERCEPTION_CHECKS[2],
                alpine.is_some_and(|e| e.refs.contains_key("download")),
                format!("alpine entity: {alpine:?}"),
            );

            let secret = model
                .interactive
                .iter()
                .find(|e| e.credential == ProdCred::Password);
            ok(
                PERCEPTION_CHECKS[3],
                secret.is_some_and(|e| e.value.is_none()),
                format!("value {:?}", secret.and_then(|e| e.value.clone())),
            );

            let joined = model
                .interactive
                .iter()
                .filter(|e| {
                    observation
                        .correlation
                        .resolve(&e.r#ref)
                        .is_some_and(|c| c.dom_node_id.is_some())
                })
                .count();
            ok(
                PERCEPTION_CHECKS[4],
                joined > 0,
                format!("{joined} of {} joined to the DOM", model.interactive.len()),
            );

            let serialised = serde_json::to_string(model).unwrap_or_default();
            ok(
                PERCEPTION_CHECKS[5],
                !serialised.contains("backendNodeId") && !serialised.contains("\"nodeId\""),
                "a CDP identifier reached the agent-facing model".to_string(),
            );

            let outcome = classify_observation(model, false);
            ok(
                PERCEPTION_CHECKS[6],
                matches!(outcome, ProdOutcome::AuthRequired),
                format!("{outcome:?}"),
            );
        }
        Err(error) => {
            for label in PERCEPTION_CHECKS {
                ok(label, false, format!("production observe() failed: {error}"));
            }
        }
    }

    // Isolation must survive the navigation and the re-perception above.
    ok(
        "Browser stays isolated to its HWND region after navigation",
        host_point_hits_child(host, child, (cl + cr) / 2, (ct + cb) / 2)
            && !host_point_hits_child(host, child, 12, 12),
        "region routing changed after navigating the child".to_string(),
    );

    // ---- teardown --------------------------------------------------------
    unsafe {
        let _ = browser_ctl.Close();
        let _ = editor_ctl.Close();
        let _ = DestroyWindow(child);
        let _ = DestroyWindow(host);
    }
    pump();

    let passed = results.iter().filter(|(_, p, _)| *p).count();
    println!("\n================ GATE 4 MATRIX ================");
    for (n, p, d) in &results {
        println!("  {}  {n}", if *p { "PASS" } else { "FAIL" });
        println!("        {d}");
    }
    println!("\n  {passed}/{} checks passed", results.len());
    Ok(passed == results.len())
}

/// Does the window receiving input at this client-relative point live inside
/// `ancestor`?
///
/// This is the whole ballgame: it is what decides whether a click in the
/// browser region is delivered to the browser or swallowed by the editor.
fn host_point_hits_child(host: HWND, child: HWND, hx: i32, hy: i32) -> bool {
    unsafe {
        let mut screen = POINT { x: hx, y: hy };
        ClientToScreen(host, &mut screen);
        let hit = WindowFromPoint(screen);
        if hit.0.is_null() {
            return false;
        }
        // Walk up from the hit window; WebView2 nests several child windows, so
        // the topmost match is not necessarily the one we created.
        let mut cursor = hit;
        for _ in 0..16 {
            if cursor.0 == child.0 {
                return true;
            }
            match GetParent(cursor) { Ok(p) if !p.0.is_null() => cursor = p, _ => return false }
        }
        false
    }
}

fn layout_regions(host: HWND, child: HWND) -> (i32, i32, i32, i32) {
    unsafe {
        let mut c = RECT::default();
        GetClientRect(host, &mut c).ok();
        let w = c.right - c.left;
        let h = c.bottom - c.top;
        let split = (w as f64 * BROWSER_LEFT_PCT) as i32;
        let _ = SetWindowPos(child, None, split, 0, w - split, h, SWP_NOZORDER | SWP_NOACTIVATE);
        pump();
        (split, w, 0, h)
    }
}

fn make_window(class: &str, width: i32, height: i32) -> Result<HWND, String> {
    unsafe {
        let instance = GetModuleHandleW(None).map_err(|e| format!("{e:?}"))?;
        let name = wide(class);
        let _ = RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: windows::Win32::Foundation::HINSTANCE(instance.0),
            lpszClassName: PCWSTR(name.as_ptr()),
            ..Default::default()
        });
        let title = wide(class);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            width,
            height,
            None,
            None,
            Some(windows::Win32::Foundation::HINSTANCE(instance.0)),
            None,
        )
        .map_err(|e| format!("{class}: {e:?}"))
    }
}

fn make_child(parent: HWND) -> Result<HWND, String> {
    unsafe {
        let instance = GetModuleHandleW(None).map_err(|e| format!("{e:?}"))?;
        let name = wide("OctaviusBrowserChild4");
        let _ = RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: windows::Win32::Foundation::HINSTANCE(instance.0),
            lpszClassName: PCWSTR(name.as_ptr()),
            ..Default::default()
        });
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(name.as_ptr()),
            PCWSTR(wide("browser").as_ptr()),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0),
            0,
            0,
            400,
            400,
            Some(parent),
            None,
            Some(windows::Win32::Foundation::HINSTANCE(instance.0)),
            None,
        )
        .map_err(|e| format!("child: {e:?}"))
    }
}

/// Minimal CDP surface for a specific controller.
struct View<'a> {
    core: &'a ICoreWebView2,
}

impl<'a> View<'a> {
    fn navigate(&self, url: &str) -> Result<(), String> {
        unsafe { self.core.Navigate(&windows::core::HSTRING::from(url)) }
            .map_err(|e| format!("navigate: {e:?}"))
    }

    fn cdp_raw(&self, method: &str, params: &str) -> Result<String, String> {
        use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
        use windows::core::HSTRING;
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
            move |_r: windows::core::Result<()>, json: String| {
                let _ = tx.send(json);
                Ok(())
            },
        ));
        unsafe {
            self.core
                .CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params), &handler)
        }
        .map_err(|e| format!("dispatch {method}: {e:?}"))?;
        let start = std::time::Instant::now();
        loop {
            pump();
            if let Ok(v) = rx.try_recv() {
                drop(handler);
                return Ok(v);
            }
            if start.elapsed() > Duration::from_secs(20) {
                drop(handler);
                return Err(format!("{method} timed out"));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn eval(&self, expr: &str) -> Result<String, String> {
        let params = format!(
            r#"{{"expression":{},"returnByValue":true,"awaitPromise":true}}"#,
            json_escape(expr)
        );
        let raw = self.cdp_raw("Runtime.evaluate", &params)?;
        Ok(json_string_value(&raw).unwrap_or(raw))
    }

    fn click(&self, x: f64, y: f64) -> Result<(), String> {
        let press = format!(
            r#"{{"type":"mousePressed","x":{x},"y":{y},"button":"left","buttons":1,"clickCount":1}}"#
        );
        let release = format!(
            r#"{{"type":"mouseReleased","x":{x},"y":{y},"button":"left","buttons":0,"clickCount":1}}"#
        );
        self.cdp_raw("Input.dispatchMouseEvent", &press)?;
        self.cdp_raw("Input.dispatchMouseEvent", &release)?;
        std::thread::sleep(Duration::from_millis(250));
        pump();
        Ok(())
    }
}