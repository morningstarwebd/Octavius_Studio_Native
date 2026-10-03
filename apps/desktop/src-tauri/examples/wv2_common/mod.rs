//! Shared WebView2 + CDP harness for the architecture spikes.
//!
//! Extracted from the gate-1 spike so the perception gate drives the exact same
//! controller plumbing rather than a second, subtly different copy. If these two
//! ever disagree, the capability matrix stops meaning anything.
//!
//! Deliberately dependency-free (no serde): these spikes exist to answer a
//! handful of questions, and a JSON crate in the loop would be one more thing
//! that can be wrong.

#![allow(dead_code)]

use std::sync::mpsc;
use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler,
};

use windows::core::{PCWSTR, PWSTR, HSTRING};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const WINDOW_CLASS: &str = "OctaviusWv2SpikeHarness";

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Drain the message queue. WebView2 delivers every completion handler and
/// event through it, so nothing works without this running on the UI thread.
pub fn pump() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Spin the message loop until `done` flips or we run out of patience.
pub fn wait_for<F: Fn() -> bool>(done: F, what: &str, timeout: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        pump();
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    eprintln!("  TIMEOUT waiting for {what}");
    false
}

/// A live WebView2 controller plus the window it is attached to.
///
/// Dropping this closes the window. The browser process itself lives in the
/// shared user data folder, which is what makes a session survive the view.
pub struct Harness {
    pub hwnd: HWND,
    pub core: ICoreWebView2,
    pub controller: ICoreWebView2Controller,
    pub env: ICoreWebView2Environment,
}

impl Harness {
    /// Create a window and attach a WebView2 controller to it.
    ///
    /// `profile_dir` must be a dedicated directory. Sharing one with the app
    /// would let a spike observe or corrupt real user state.
    pub fn new(profile_dir: &str, title: &str, width: i32, height: i32) -> Result<Harness, String> {
        let _ = std::fs::create_dir_all(profile_dir);
        let dir_w = wide(profile_dir);
        let user_data = PCWSTR(dir_w.as_ptr());

        unsafe {
            let instance = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW: {e:?}"))?;
            let class_name = wide(WINDOW_CLASS);
            // Registering the same class twice across runs is fine and expected.
            let _ = RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: HINSTANCE(instance.0),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            });

            let title_w = wide(title);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title_w.as_ptr()),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                width,
                height,
                None,
                None,
                Some(HINSTANCE(instance.0)),
                None,
            )
            .map_err(|e| format!("CreateWindowExW: {e:?}"))?;

            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            pump();

// ---- environment + controller ---------------------------------
            // Delegated so the composition gate can attach a controller to its
            // own child HWND rather than a fresh top-level window.
            let env = create_environment(profile_dir)?;
            let controller = create_controller(&env, hwnd)?;
            let core = controller
                .CoreWebView2()
                .map_err(|e| format!("CoreWebView2(): {e:?}"))?;

            Ok(Harness {
                hwnd,
                core,
                controller,
                env,
            })
        }
    }

    pub fn navigate(&self, url: &str) -> Result<(), String> {
        unsafe { self.core.Navigate(&HSTRING::from(url)) }.map_err(|e| format!("Navigate: {e:?}"))
    }

    /// Issue one CDP command and block until its completion handler fires.
    pub fn cdp(&self, method: &str, params: &str) -> Result<String, String> {
        let (tx, rx) = mpsc::channel::<String>();
        let label = method.to_string();

        let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
            move |result: windows::core::Result<()>, json: String| {
                if let Err(e) = result {
                    eprintln!("  cdp {label} reported failure: {e:?}");
                }
                let _ = tx.send(json);
                Ok(())
            },
        ));

        unsafe {
            self.core.CallDevToolsProtocolMethod(
                &HSTRING::from(method),
                &HSTRING::from(params),
                &handler,
            )
        }
        .map_err(|e| format!("could not dispatch {method}: {e:?}"))?;

        // The handler must stay alive until Invoke fires, so pump first and
        // only release it once the completion has been delivered.
        let out = pump_for(rx, method, Duration::from_secs(20));
        drop(handler);
        out.ok_or_else(|| format!("{method} timed out"))
    }

    /// Evaluate an expression in the page and return its value.
    pub fn evaluate(&self, expr: &str) -> Result<String, String> {
        let params = format!(
            r#"{{"expression":{},"returnByValue":true,"awaitPromise":true}}"#,
            json_escape(expr)
        );
        let raw = self.cdp("Runtime.evaluate", &params)?;
        if let Some(v) = json_string_value(&raw) {
            return Ok(v);
        }
        Ok(raw)
    }

    pub fn eval_number(&self, expr: &str) -> Option<f64> {
        let out = self.evaluate(expr).ok()?;
        if let Ok(v) = out.trim().parse::<f64>() {
            return Some(v);
        }
        json_number(&out)
    }

    /// Wait for a selector to match, rather than for readyState. The initial
    /// about:blank is already "complete", so a readyState-only check can pass
    /// against a document that does not contain the page yet.
    pub fn wait_for_selector(&self, selector: &str, timeout: Duration) -> bool {
        let expr = format!("String(!!document.querySelector({}))", json_escape(selector));
        wait_for(
            || matches!(self.evaluate(&expr).as_deref(), Ok("true")),
            &format!("selector {selector}"),
            timeout,
        )
    }

    pub fn current_url(&self) -> String {
        self.evaluate("String(location.href)").unwrap_or_default()
    }

    /// Move the real OS cursor to a viewport point and click there.
    pub fn os_click_viewport(&self, vx: f64, vy: f64) -> Result<(), String> {
        let mut pt = POINT {
            x: vx as i32,
            y: vy as i32,
        };
        unsafe {
            ClientToScreen(self.hwnd, &mut pt);
            SetCursorPos(pt.x, pt.y);
        }
        std::thread::sleep(Duration::from_millis(120));
        unsafe {
            mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
            mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
        }
        std::thread::sleep(Duration::from_millis(200));
        pump();
        Ok(())
    }

    pub fn close(&self) {
        unsafe {
            let _ = self.controller.Close();
        }
        pump();
        unsafe {
            DestroyWindow(self.hwnd);
        }
        pump();
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.close();
    }
}

/// Pump the message loop until `rx` yields, or the timeout expires.
/// Create a WebView2 environment over a dedicated user data folder.
///
/// Split out from [`Harness`] because the composition gate needs to attach a
/// controller to a child HWND it owns, not to a fresh top-level window.
pub fn create_environment(profile_dir: &str) -> Result<ICoreWebView2Environment, String> {
    // WebView2 requires a COM apartment. The earlier gates only got away
    // without this because creating a window happened to initialise one
    // implicitly; the composition gate creates the environment before any
    // window exists and fails with `CoInitialize has not been called`. Do it
    // explicitly so no caller depends on that accident.
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
    }

    let _ = std::fs::create_dir_all(profile_dir);
    let dir_w = wide(profile_dir);
    let user_data = PCWSTR(dir_w.as_ptr());

    let (tx, rx) = mpsc::channel::<Option<ICoreWebView2Environment>>();
    let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |result: windows::core::Result<()>, env: Option<ICoreWebView2Environment>| {
            if let Err(e) = result {
                eprintln!("  env creation failed: {e:?}");
            }
            let _ = tx.send(env);
            Ok(())
        },
    ));
    unsafe { CreateCoreWebView2EnvironmentWithOptions(None, user_data, None, &handler) }
        .map_err(|e| format!("CreateCoreWebView2EnvironmentWithOptions: {e:?}"))?;

    pump_for(rx, "WebView2 environment", Duration::from_secs(45))
        .ok_or("environment never arrived")?
        .ok_or_else(|| "environment creation returned nothing".to_string())
}

/// Attach a WebView2 controller to an existing HWND.
///
/// `hwnd` may be a top-level window or a `WS_CHILD` window; WebView2 attaches
/// to either. That is what makes genuine in-process composition possible.
pub fn create_controller(
    env: &ICoreWebView2Environment,
    hwnd: HWND,
) -> Result<ICoreWebView2Controller, String> {
    let (tx, rx) = mpsc::channel::<Option<ICoreWebView2Controller>>();
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |result: windows::core::Result<()>, ctl: Option<ICoreWebView2Controller>| {
            if let Err(e) = result {
                eprintln!("  controller creation failed: {e:?}");
            }
            let _ = tx.send(ctl);
            Ok(())
        },
    ));
    unsafe { env.CreateCoreWebView2Controller(hwnd, &handler) }
        .map_err(|e| format!("CreateCoreWebView2Controller: {e:?}"))?;

    pump_for(rx, "WebView2 controller", Duration::from_secs(45))
        .ok_or("controller never arrived")?
        .ok_or_else(|| "controller creation returned nothing".to_string())
}

fn pump_for<T>(rx: mpsc::Receiver<T>, what: &str, timeout: Duration) -> Option<T> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        pump();
        if let Ok(v) = rx.try_recv() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    eprintln!("  TIMEOUT waiting for {what}");
    None
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Pull `.result.value` out of a CDP response when it is a string.
pub fn json_string_value(raw: &str) -> Option<String> {
    let key = "\"value\":\"";
    let start = raw.find(key)? + key.len();
    let mut out = String::new();
    let mut chars = raw[start..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = (0..4).filter_map(|_| chars.next()).collect();
                    if let Ok(cp) = u32::from_str_radix(&hex, 16) {
                        if let Some(c) = char::from_u32(cp) {
                            out.push(c);
                        }
                    }
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

/// Pull `.result.value` out of a CDP response when it is a bare number.
pub fn json_number(raw: &str) -> Option<f64> {
    let key = "\"value\":";
    let start = raw.find(key)? + key.len();
    let rest = raw[start..].trim_start();
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.' ||c == 'e' || c == '+'))
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn cx(&self) -> f64 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f64 {
        self.y + self.h / 2.0
    }
}

/// Read `{"x":..,"y":..,"w":..,"h":..}` as produced by the probe expression.
pub fn parse_rect(raw: &str) -> Option<Rect> {
    fn field(src: &str, key: &str) -> Option<f64> {
        let pat = format!("\"{key}\":");
        let start = src.find(&pat)? + pat.len();
        let rest = src[start..].trim_start();
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.' || c == 'e' || c == '+'))
            .unwrap_or(rest.len());
        rest[..end].parse().ok()
    }
    Some(Rect {
        x: field(raw, "x")?,
        y: field(raw, "y")?,
        w: field(raw, "w")?,
        h: field(raw, "h")?,
    })
}

use windows::Win32::UI::Input::KeyboardAndMouse::{
    mouse_event, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
};

/// Extract a string value for a given key from a raw CDP JSON response.
///
/// The AX tree is large and deeply nested, so the spikes index into it with
/// targeted key lookups rather than building a general JSON parser.
pub fn field_str(raw: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\":\"");
    let start = raw.find(&pat)? + pat.len();
    let rest = &raw[start..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = (0..4).filter_map(|_| chars.next()).collect();
                    if let Ok(cp) = u32::from_str_radix(&hex, 16) {
                        if let Some(c) = char::from_u32(cp) {
                            out.push(c);
                        }
                    }
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

pub fn field_num(raw: &str, key: &str) -> Option<f64> {
    let pat = format!("\"{key}\":");
    let start = raw.find(&pat)? + pat.len();
    let rest = raw[start..].trim_start();
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.' || c == 'e' || c == '+'))
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// Split a flat JSON array body into its top-level element chunks.
///
/// Adequate for the AX tree, where each node object is self-contained. It is
/// not a general parser and does not pretend to be.
pub fn split_objects(body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = body.as_bytes();
    let mut depth = 0i32;
    let mut start: Option<usize> = None;
    let mut in_str = false;
    let mut esc = false;
    for (i, &b) in bytes.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    start = Some(i);
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start {
                        out.push(&body[s..=i]);
                    }
                    start = None;
                }
            }
            _ => {}
        }
    }
    out
}

/// Return the substring between the first occurrence of `key` and its matching
/// bracket, which is how the spikes carve a field out of a large response.
pub fn field_slice<'a>(raw: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\":");
    let start = raw.find(&pat)? + pat.len();
    let rest = &raw[start..];
    let open = rest.find(['[', '{'])?;
    let open_ch = rest.as_bytes()[open];
    let close_ch = if open_ch == b'[' { b']' } else { b'}' };
    let bytes = rest.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for (j, &b) in bytes.iter().enumerate().skip(open) {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            c if c == open_ch => depth += 1,
            c if c == close_ch => {
                depth -= 1;
                if depth == 0 {
                    return Some(&rest[open..=j]);
                }
            }
            _ => {}
        }
    }
    None
}
// ===========================================================================
// Perception model
//
// Promoted here so the fixture gate and the real-site gate exercise one
// implementation. These four bug fixes are the load-bearing part of this file:
// nested AX name provenance, depth-0 DOM extraction, AX parentId vs our own
// ref ids, and nested boolean properties. Each one produced a *confident wrong
// answer* rather than a crash, which is the dangerous failure mode for an
// autonomous browser. Keep them under regression test.
// ===========================================================================

/// Upper bound on nodes carried into a model. A pageModel must be a summary an
/// agent can reason over, not a DOM dump.
pub const MAX_NODES: usize = 500;

#[derive(Debug, Clone)]
pub struct Node {
    /// Our own stable handle, handed to the agent as `e1`, `e2`, ...
    pub id: String,
    /// The AX nodeId. Distinct from `id`; needed for parent/child traversal.
    pub ax_id: String,
    pub role: String,
    pub name: String,
    pub backend: u64,
    pub parent_ax: Option<String>,
    pub disabled: bool,
}

#[derive(Debug, Default)]
pub struct PageModel {
    pub nodes: Vec<Node>,
    pub discovered: usize,
    pub truncated: bool,
}

impl PageModel {
    pub fn find_all(&self, role: &str, name: &str) -> Vec<&Node> {
        self.nodes
            .iter()
            .filter(|n| n.role == role && n.name == name)
            .collect()
    }

    pub fn find(&self, role: &str, name: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.role == role && n.name == name)
    }

    /// Any node of a role with a non-empty name.
    pub fn find_any_named(&self, role: &str) -> Vec<&Node> {
        self.nodes
            .iter()
            .filter(|n| n.role == role && !n.name.is_empty())
            .collect()
    }

    /// Walk up the AX parent chain to the nearest enclosing named group.
    ///
    /// This is what makes identical controls distinguishable: a page can have
    /// ten buttons called "Download", and only ancestry says which card each
    /// one belongs to.
    pub fn enclosing_group(&self, target: &Node) -> Option<String> {
        let mut cursor = target.parent_ax.clone();
        let mut guard = 0;
        while let Some(ax) = cursor {
            guard += 1;
            if guard > 64 {
                return None;
            }
            let parent = self.nodes.iter().find(|n| n.ax_id == ax)?;
            if parent.role == "group" && !parent.name.is_empty() {
                return Some(parent.name.clone());
            }
            cursor = parent.parent_ax.clone();
        }
        None
    }

    /// Compact text projection, for leak checks and debugging.
    pub fn summary(&self) -> Vec<String> {
        self.nodes
            .iter()
            .map(|n| format!("{}:{}:{}", n.id, n.role, n.name))
            .collect()
    }
}

pub fn read_token(s: &str, i: usize) -> Option<String> {
    let b = s.as_bytes();
    let mut i = i;
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | b'\r') {
        i += 1;
    }
    if i >= b.len() {
        return None;
    }
    if b[i] == b'"' {
        let mut out = String::new();
        let mut ch = s[i + 1..].chars();
        while let Some(c) = ch.next() {
            match c {
                '"' => return Some(out),
                '\\' => match ch.next()? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'u' => {
                        let hex: String = (0..4).filter_map(|_| ch.next()).collect();
                        if let Ok(cp) = u32::from_str_radix(&hex, 16) {
                            if let Some(c) = char::from_u32(cp) {
                                out.push(c);
                            }
                        }
                    }
                    o => out.push(o),
                },
                c => out.push(c),
            }
        }
        return None;
    }
    let tail = &s[i..];
    let end = tail
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_'))
        .unwrap_or(tail.len());
    if end == 0 {
        None
    } else {
        Some(tail[..end].to_string())
    }
}

/// Depth-0 member read for a JSON object.
///
/// A flat textual search is wrong for nested documents: `DOM.getDocument`
/// embeds every descendant, so searching for "nodeId" lands on an arbitrary
/// child, which is then rejected with "Not a container node".
pub fn depth_member(obj: &str, key: &str) -> Option<String> {
    let b = obj.as_bytes();
    let mut depth = 0i32;
    let mut i = 0usize;
    while i < b.len() {
        match b[i] {
            b'"' => {
                if depth == 0 {
                    let close = obj[i + 1..].find('"')? + i + 1;
                    if &obj[i + 1..close] == key {
                        let mut j = close + 1;
                        while j < b.len() && matches!(b[j], b':' | b' ' | b'\n' | b'\r') {
                            j += 1;
                        }
                        return read_token(obj, j);
                    }
                    i = close + 1;
                    continue;
                }
                let mut j = i + 1;
                while j < b.len() {
                    if b[j] == b'\\' {
                        j += 2;
                        continue;
                    }
                    if b[j] == b'"' {
                        break;
                    }
                    j += 1;
                }
                i = j + 1;
                continue;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Top-level `"value"` of `"<key>":{ ... }` in an AX node.
///
/// Depth is essential. A real node looks like:
/// `"name":{"sources":[{"type":"contents","value":{"value":"Search"}}],
///           "type":"computedString","value":"Search"}`
/// Taking the first `"value":` yields the provenance, and every button on the
/// page ends up with an empty accessible name.
pub fn ax_prop(chunk: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\":{{");
    let start = chunk.find(&pat)? + pat.len();
    let rest = &chunk[start..];
    let b = rest.as_bytes();
    let mut depth = 0i32;
    let mut i = 0usize;
    while i < b.len() {
        match b[i] {
            b'"' => {
                if depth == 0 {
                    let close = rest[i + 1..].find('"')? + i + 1;
                    if &rest[i + 1..close] == "value" {
                        let mut j = close + 1;
                        while j < b.len() && matches!(b[j], b':' | b' ' | b'\n' | b'\r') {
                            j += 1;
                        }
                        return read_token(rest, j);
                    }
                    i = close + 1;
                    continue;
                }
                let mut j = i + 1;
                while j < b.len() {
                    if b[j] == b'\\' {
                        j += 2;
                        continue;
                    }
                    if b[j] == b'"' {
                        break;
                    }
                    j += 1;
                }
                i = j + 1;
                continue;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Is a boolean AX property present and true?
///
/// The value is itself an object:
/// `{"name":"disabled","value":{"type":"boolean","value":true}}`
pub fn has_prop_true(chunk: &str, prop: &str) -> bool {
    let needle = format!("\"name\":\"{prop}\"");
    let start = match chunk.find(&needle) {
        Some(i) => i,
        None => return false,
    };
    let window = &chunk[start..];
    let vi = match window.find("\"value\":") {
        Some(i) => i + 8,
        None => return false,
    };
    let rest = window[vi..].trim_start();
    if let Some(stripped) = rest.strip_prefix('{') {
        match stripped.find("\"value\":") {
            Some(j) => read_token(stripped, j + 8).as_deref() == Some("true"),
            None => false,
        }
    } else {
        read_token(rest, 0).as_deref() == Some("true")
    }
}

/// Roles worth carrying. Everything else is context the agent should not pay
/// for.
pub fn interesting(role: &str) -> bool {
    matches!(
        role,
        "button" | "link" | "textbox" | "searchbox" | "combobox" | "checkbox"
            | "radio" | "group" | "dialog" | "alertdialog" | "heading" | "video"
            | "image" | "img" | "list" | "listitem" | "menu" | "menuitem" | "tab"
            | "option" | "article" | "main" | "navigation" | "banner"
    )
}

pub fn build_model(ax_raw: &str) -> PageModel {
    let mut model = PageModel::default();
    let body = match field_slice(ax_raw, "nodes") {
        Some(b) => b,
        None => return model,
    };
    for chunk in split_objects(body) {
        let role = match ax_prop(chunk, "role") {
            Some(r) => r,
            None => continue,
        };
        if !interesting(&role) {
            continue;
        }
        let backend = field_num(chunk, "backendDOMNodeId").unwrap_or(0.0) as u64;
        let ax_id = field_str(chunk, "nodeId").unwrap_or_default();
        let name = ax_prop(chunk, "name").unwrap_or_default();
        let parent_ax = field_str(chunk, "parentId");
        let disabled = has_prop_true(chunk, "disabled");

        model.discovered += 1;
        if model.nodes.len() >= MAX_NODES {
            model.truncated = true;
            continue;
        }
        model.nodes.push(Node {
            id: format!("e{}", model.nodes.len() + 1),
            ax_id,
            role,
            name,
            backend,
            parent_ax,
            disabled,
        });
    }
    model
}

/// Centre of an element's content box via the DOM domain.
pub fn box_center(h: &Harness, backend: u64) -> Option<Rect> {
    if backend == 0 {
        return None;
    }
    let raw = h
        .cdp("DOM.getBoxModel", &format!("{{\"backendNodeId\":{backend}}}"))
        .ok()?;
    let content = field_slice(&raw, "content")?;
    let nums: Vec<f64> = content
        .trim_matches(|c| c == '[' || c == ']')
        .split(',')
        .filter_map(|s| s.trim().parse::<f64>().ok())
        .collect();
    if nums.len() < 8 {
        return None;
    }
    let xs = [nums[0], nums[2], nums[4], nums[6]];
    let ys = [nums[1], nums[3], nums[5], nums[7]];
    let min_x = xs.iter().cloned().fold(f64::MAX, f64::min);
    let max_x = xs.iter().cloned().fold(f64::MIN, f64::max);
    let min_y = ys.iter().cloned().fold(f64::MAX, f64::min);
    let max_y = ys.iter().cloned().fold(f64::MIN, f64::max);
    Some(Rect {
        x: min_x,
        y: min_y,
        w: max_x - min_x,
        h: max_y - min_y,
    })
}

/// Resolve a selector to a backendNodeId through the DOM domain, so AX and DOM
/// can be asked to identify the same element independently and compared.
pub fn dom_backend_for_selector(h: &Harness, doc: &str, selector: &str) -> Option<u64> {
    let root_start = doc.find("\"root\":{")? + 8;
    let root = depth_member(&doc[root_start..], "nodeId")?;
    let q = h
        .cdp(
            "DOM.querySelector",
            &format!(r#"{{"nodeId":{root},"selector":{}}}"#, json_escape(selector)),
        )
        .ok()?;
    // Be liberal: nodeId is a string in some responses and a number in others.
    let node = field_str(&q, "nodeId")
        .or_else(|| depth_member(&q, "nodeId"))
        .or_else(|| field_num(&q, "nodeId").map(|v| v.to_string()))?;
    let d = h
        .cdp("DOM.describeNode", &format!(r#"{{"nodeId":{node}}}"#))
        .ok()?;
    field_num(&d, "backendNodeId").map(|v| v as u64)
}

/// Run a function against the node a backendNodeId refers to.
pub fn probe_via_backend(h: &Harness, backend: u64, body: &str) -> Option<String> {
let resolved = h
        .cdp("DOM.resolveNode", &format!(r#"{{"backendNodeId":{backend}}}"#))
        .ok()?;
    // `objectId` is nested inside "object", so this must be a flat search.
    // A depth-0 read would return None here.
    let obj = field_str(&resolved, "objectId")?;
    let decl = format!("function(){{ {body} }}");
    let out = h
        .cdp(
            "Runtime.callFunctionOn",
            &format!(
                r#"{{"objectId":"{obj}","functionDeclaration":{},"returnByValue":true}}"#,
                json_escape(&decl)
            ),
        )
        .ok()?;
    json_string_value(&out).or(Some(out))
}

/// Synthesise a click at viewport coordinates.
pub fn click_at(h: &Harness, x: f64, y: f64) -> Result<(), String> {
    let press = format!(
        r#"{{"type":"mousePressed","x":{x},"y":{y},"button":"left","buttons":1,"clickCount":1}}"#
    );
    let release = format!(
        r#"{{"type":"mouseReleased","x":{x},"y":{y},"button":"left","buttons":0,"clickCount":1}}"#
    );
    h.cdp("Input.dispatchMouseEvent", &press)?;
    h.cdp("Input.dispatchMouseEvent", &release)?;
    std::thread::sleep(Duration::from_millis(250));
    pump();
    Ok(())
}
