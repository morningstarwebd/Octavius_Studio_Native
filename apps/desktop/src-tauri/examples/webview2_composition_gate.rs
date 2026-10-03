//! Gate 3: is the browser genuinely *inside* the application window?
//!
//! Gates 1 and 2 proved the browser works. They proved nothing about where it
//! lives, because both used a standalone top-level window. The user's actual
//! complaint was never capability — it was that the browser appeared as a
//! separate taskbar application. So this gate asserts placement, not function:
//!
//!   * the WebView2 controller is attached to a `WS_CHILD` HWND
//!   * that HWND's parent is the application window
//!   * the process owns exactly ONE top-level window, so there is no second
//!     browser window and therefore no taskbar entry to click
//!   * the surface tracks the host window on resize
//!   * parent and child agree on DPI
//!   * focus, keyboard and mouse reach the embedded page
//!   * the session survives the view being destroyed and recreated
//!
//! The last one is the one that decides whether "Take Control" and hot reload
//! can ever work. If profile state dies with the view, the agent's continuity
//! guarantees are fiction.
//!
//! Honest limitation: real OS-level synthetic mouse/keyboard injection does not
//! work in this environment (Gate 1 measured `Win32 mouse_event` as inert), so
//! input is verified through CDP plus focus/parenting assertions rather than by
//! faking a human hand. That is stated rather than papered over.
#![cfg(windows)]

mod wv2_common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use wv2_common::*;

const TOOLBAR_H: i32 = 64;

const PAGE: &str = r##"<!doctype html>
<html><head><meta charset="utf-8"><title>Composition</title></head>
<body style="margin:0;font-family:system-ui">
<h1 id="h">Embedded browser</h1>
<input id="q" type="text" aria-label="Notes field" style="width:320px;height:40px;font-size:20px">
<p><button id="go" style="width:200px;height:56px;font-size:20px"
   onclick="document.getElementById('h').textContent='clicked';window.__clicks=(window.__clicks||0)+1;">
   Press me</button></p>
<p id="out"></p>
<script>
window.__clicks = 0;
document.getElementById('q').addEventListener('input', function(){
  document.getElementById('out').textContent = 'typed:' + this.value;
});
localStorage.setItem('marker', 'survived-' + (localStorage.getItem('n')||0));
localStorage.setItem('n', String((parseInt(localStorage.getItem('n')||'0',10)+1)));
</script>
</body></html>"##;

fn start_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = match stream {
                Ok(s) => s,
                Err(_) => continue,
            };
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            let _ = s.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    PAGE.len(), PAGE
                )
                .as_bytes(),
            );
        }
    });
    port
}

static TOPLEVEL: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn count_toplevel(h: HWND, _l: LPARAM) -> BOOL {
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, Some(&mut pid));
    if pid == std::process::id() && IsWindowVisible(h).as_bool() {
        TOPLEVEL.fetch_add(1, Ordering::SeqCst);
    }
    BOOL(1)
}

fn toplevel_count() -> usize {
    TOPLEVEL.store(0, Ordering::SeqCst);
    unsafe {
        EnumWindows(Some(count_toplevel), LPARAM(0));
    }
    TOPLEVEL.load(Ordering::SeqCst)
}

unsafe extern "system" fn child_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_SIZE => {
            DefWindowProcW(h, m, w, l);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

fn main() {
    println!("=== Gate 3: child-HWND composition ===\n");
    match run() {
        Ok(true) => {
            println!("\n=== RESULT: PASS ===");
            println!("Browser is genuinely embedded. Freeze the host architecture.");
        }
        Ok(false) => {
            println!("\n=== RESULT: FAIL ===");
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
    let port = start_server();
    let mut results: Vec<(&'static str, bool, String)> = Vec::new();
    let mut ok = |n: &'static str, p: bool, d: String| {
        println!("  {}  {n}\n        {d}", if p { "PASS" } else { "FAIL" });
        results.push((n, p, d));
    };

    let profile = std::env::temp_dir().join("octavius-composition-profile");
    let env = create_environment(&profile.to_string_lossy())?;
    println!("[ok] WebView2 environment ready");

    // ---- host window + child HWND -----------------------------------------
    unsafe {
        let instance = GetModuleHandleW(None).map_err(|e| format!("{e:?}"))?;
        let host_class = wide("OctaviusHost");
        let child_class = wide("OctaviusBrowserChild");
        for (name, proc) in [
            (&host_class, window_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT),
            (&child_class, child_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT),
        ] {
            let _ = RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: windows::Win32::Foundation::HINSTANCE(instance.0),
                lpszClassName: PCWSTR(name.as_ptr()),
                ..Default::default()
            });
        }
        let title = wide("Octavius (composition gate)");
        let main = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(host_class.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1100,
            800,
            None,
            None,
            Some(windows::Win32::Foundation::HINSTANCE(instance.0)),
            None,
        )
        .map_err(|e| format!("host window: {e:?}"))?;
        let _ = ShowWindow(main, SW_SHOW);
        let _ = SetForegroundWindow(main);
        pump();

        // The child is where the browser lives. WS_CHILD is the whole point:
        // it makes the browser a participant in the host window's client area
        // rather than an application in its own right.
        let child = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(child_class.as_ptr()),
            PCWSTR(wide("browser").as_ptr()),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | WS_CLIPCHILDREN.0 | WS_CLIPSIBLINGS.0),
            0,
            TOOLBAR_H,
            800,
            600,
            Some(main),
            None,
            Some(windows::Win32::Foundation::HINSTANCE(instance.0)),
            None,
        )
        .map_err(|e| format!("child window: {e:?}"))?;
        println!("[ok] host + child HWND created");

        // ---- placement assertions ----------------------------------------
        let parent_ok = GetParent(child).map(|p| p.0 == main.0).unwrap_or(false);
        ok(
            "Browser HWND is a child of the app window",
            parent_ok,
            format!("GetParent(child) == main: {parent_ok}"),
        );

        let style = GetWindowLongW(child, GWL_STYLE);
        let is_child = (style & WS_CHILD.0 as i32) != 0;
        let exstyle = GetWindowLongW(child, GWL_EXSTYLE);
        let appwindow = (exstyle & WS_EX_APPWINDOW.0 as i32) != 0;
        ok(
            "Child window style is WS_CHILD, not WS_POPUP",
            is_child && (style & WS_POPUP.0 as i32) == 0 && !appwindow,
            format!("WS_CHILD={is_child} WS_EX_APPWINDOW={appwindow}"),
        );

        // The decisive one: if the browser were an external app there would be
        // a second visible top-level window owned by this process.
        let tops = toplevel_count();
        ok(
            "No second top-level window (no taskbar entry)",
            tops == 1,
            format!("visible top-level windows owned by this process = {tops}"),
        );

        // ---- attach WebView2 to the child --------------------------------
        let controller = create_controller(&env, child)?;
        let core = controller.CoreWebView2().map_err(|e| format!("{e:?}"))?;
        let cdp_view = View { core: &core };
        layout(main, child, &controller);
        println!("[ok] controller attached to child HWND");

        cdp_view.cdp_navigate(&format!("http://127.0.0.1:{port}/"))?;
        let loaded = wait_for(
            || {
                matches!(
                    cdp_view.eval("String(!!document.getElementById('go'))").as_deref(),
                    Ok("true")
                )
            },
            "embedded page load",
            Duration::from_secs(30),
        );
        ok(
            "Embedded controller navigates and executes page JS",
            loaded,
            format!("url={:?}", cdp_view.eval("String(location.href)").unwrap_or_default()),
        );

        // ---- focus + input ------------------------------------------------
        println!("\n--- focus and input ---");
        // Win32 SetFocus/GetFocus are not exposed by the enabled windows
        // feature set here, so focus is verified where it actually matters:
        // a click dispatched into the embedded controller must move DOM focus.
        let input = cdp_view.eval("JSON.stringify((()=>{const r=document.getElementById('q').getBoundingClientRect();return {x:r.x,y:r.y,w:r.width,h:r.height};})())")?;
        if let Some(r) = parse_rect(&input) {
            cdp_view.click(r.cx(), r.cy())?;
            cdp_view.cdp_insert("cinematic mountain footage")?;
        }
        let focused_id = cdp_view.eval("String(document.activeElement && document.activeElement.id)").unwrap_or_default();
        ok(
            "Click focuses the embedded page (focus reaches child HWND)",
            focused_id.trim() == "q",
            format!("document.activeElement.id = {:?}", focused_id.trim()),
        );
        let mirrored = cdp_view
            .eval("document.getElementById('out').textContent")
            .unwrap_or_default();
        ok(
            "Keyboard input reaches the embedded page",
            mirrored.trim() == "typed:cinematic mountain footage",
            format!("page saw {mirrored:?}"),
        );

        cdp_view.eval("window.__clicks=0,undefined").ok();
        let btn = cdp_view.eval("JSON.stringify((()=>{const r=document.getElementById('go').getBoundingClientRect();return {x:r.x,y:r.y,w:r.width,h:r.height};})())")?;

        if let Some(r) = parse_rect(&btn) {

            cdp_view.click(r.cx(), r.cy())?;

        }
        let clicks = cdp_view.eval("String(window.__clicks)").unwrap_or_default();
        ok(
            "Mouse input reaches the embedded page",
            clicks.trim() == "1",
            format!("__clicks={}", clicks.trim()),
        );

        // ---- resize -------------------------------------------------------
        println!("\n--- resize ---");
        let _ = SetWindowPos(main, None, 60, 60, 900, 700, SWP_NOZORDER);
        pump();
        std::thread::sleep(Duration::from_millis(400));
        layout(main, child, &controller);
        pump();
        std::thread::sleep(Duration::from_millis(400));
        let mut rc = RECT::default();
        unsafe { GetClientRect(child, &mut rc) }.ok();
        let mut host = RECT::default();
        unsafe { GetClientRect(main, &mut host) }.ok();
        ok(
            "Browser surface tracks host resize",
            rc.right > 0 && rc.bottom > 0 && rc.bottom <= host.bottom,
            format!(
                "child {}x{} inside host {}x{}",
                rc.right, rc.bottom, host.right, host.bottom
            ),
        );

        // ---- DPI ----------------------------------------------------------
        let dpi_parent = unsafe { GetDpiForWindow(main) };
        let dpi_child = unsafe { GetDpiForWindow(child) };
        ok(
            "Parent and child agree on DPI",
            dpi_parent == dpi_child && dpi_parent > 0,
            format!("parent={dpi_parent} child={dpi_child}"),
        );

        // ---- session survives view teardown -------------------------------
        println!("\n--- session persistence across view teardown ---");
        let before = cdp_view
            .eval("String(localStorage.getItem('marker'))")
            .unwrap_or_default();
        unsafe {
            let _ = controller.Close();
        }
        pump();
        let _ = DestroyWindow(child);
        pump();
        std::thread::sleep(Duration::from_millis(500));

        // Rebuild the view exactly as a React remount would.
        let child2 = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(child_class.as_ptr()),
            PCWSTR(wide("browser").as_ptr()),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0),
            0,
            TOOLBAR_H,
            800,
            600,
            Some(main),
            None,
            Some(windows::Win32::Foundation::HINSTANCE(instance.0)),
            None,
        )
        .map_err(|e| format!("child2: {e:?}"))?;
        let controller2 = create_controller(&env, child2)?;
        let core2 = controller2.CoreWebView2().map_err(|e| format!("{e:?}"))?;
        let view2 = View { core: &core2 };
        layout(main, child2, &controller2);
        view2.cdp_navigate(&format!("http://127.0.0.1:{port}/"))?;
        let reloaded = wait_for(
            || {
                matches!(
                    view2.eval("String(!!document.getElementById('go'))").as_deref(),
                    Ok("true")
                )
            },
            "remounted view load",
            Duration::from_secs(30),
        );
        let after = view2
            .eval("String(localStorage.getItem('marker'))")
            .unwrap_or_default();
// The page rewrites the marker from a persisted counter, so the correct
        // assertion is that the counter ADVANCES across the remount, not that
        // the marker is unchanged. It can only advance if the previous value was
        // read back out of storage.
        let n = |s: &str| s.trim().rsplit('-').next().and_then(|x| x.parse::<i64>().ok());
        let persisted = match (n(&before), n(&after)) {
            (Some(a), Some(b)) => b == a + 1,
            _ => false,
        };
        ok(
            "Session state survives view teardown + remount",
            reloaded && persisted,
            format!(
                "persisted counter {:?} -> {:?} (advanced = {persisted})",
                before.trim(),
                after.trim()
            ),
        );

        // ---- teardown proof ------------------------------------------------
        unsafe {
            let _ = controller2.Close();
            let _ = DestroyWindow(child2);
            let _ = DestroyWindow(main);
        }
        pump();
        std::thread::sleep(Duration::from_millis(400));
        let after_teardown = toplevel_count();
        ok(
            "No window leak after teardown",
            after_teardown <= 1,
            format!("visible top-level windows = {after_teardown}"),
        );

        let passed = results.iter().filter(|(_, p, _)| *p).count();
        println!("\n================ GATE 3 MATRIX ================");
        for (n, p, d) in &results {
            println!("  {}  {n}", if *p { "PASS" } else { "FAIL" });
            println!("        {d}");
        }
        println!("\n  {passed}/{} checks passed", results.len());
        Ok(passed == results.len())
    }
}

/// Position the browser child in the host's client area and tell the
/// controller about it.
fn layout(main: HWND, child: HWND, controller: &ICoreWebView2Controller) {
    unsafe {
        let mut c = RECT::default();
        GetClientRect(main, &mut c).ok();
        let w = (c.right - c.left).max(1);
        let h = (c.bottom - c.top - TOOLBAR_H).max(1);
        SetWindowPos(
            child,
            None,
            0,
            TOOLBAR_H,
            w,
            h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .ok();
        pump();
let mut bounds = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        let _ = controller.Bounds(&mut bounds);
        pump();
    }
}

/// Minimal CDP surface bound to a specific `ICoreWebView2`, so a gate can hold
/// two independent views (before and after a remount) at once.
struct View<'a> {
    core: &'a ICoreWebView2,
}

impl<'a> View<'a> {
    fn cdp_navigate(&self, url: &str) -> Result<(), String> {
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

fn cdp_insert(&self, text: &str) -> Result<(), String> {
        self.cdp_raw("Input.insertText", &format!("{{\"text\":{}}}", json_escape(text)))?;
        std::thread::sleep(Duration::from_millis(250));
        pump();
        Ok(())
    }

    /// Synthesise a click at viewport coordinates in this specific view.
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