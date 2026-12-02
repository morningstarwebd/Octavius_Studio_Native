//! Domain module: win32_e2e.rs

use crate::*;

// ---------------------------------------------------------------------------
// Embedded browser host.
//
// These five commands are the whole native surface of the embedded browser, and
// their split is the ownership contract from `browser::host` made visible at the
// boundary:
//
//   ensure       ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ create the environment, the WS_CHILD window and the
//                  controller. Idempotent, because a React remount must NOT
//                  produce a second browser.
//   set_bounds   ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ React reports the region it laid out. Native converts units,
//                  reads the real viewport and webview origin, clamps, and
//                  moves the child. Returns the plan it actually applied.
//   set_visible  ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ hide or show. Hiding preserves the session; it is what a React
//                  unmount calls. Destroying is a different, explicit command.
//   session_info ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ what is alive, where, and on what URL. Never fails.
//   destroy      ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ the real teardown. App shutdown and an explicit user reset
//                  only.
//
// Phase 9 repaired the two `octavius_browser_window_*` commands Phase 1.4 left
// behind: `..._front` now gives the active tab keyboard focus and `..._minimize`
// hides the child. Neither resolves a process handle, because the external
// Chromium process no longer exists — a command that still targeted it would be
// dead. There is deliberately NO `set_window_*`/`maximize`/`close` pair for the
// embedded host: the child has no title bar, no taskbar entry and nothing to
// maximize, and "close" is not a concept because the session must outlive the
// panel.
// ---------------------------------------------------------------------------

/// Where the embedded browser keeps its user data.
///
/// A dedicated folder rather than the legacy browser profile: that profile
/// belongs to the external Chrome-for-Testing process and its lock file, and
/// sharing it would mean two browsers fighting over one profile directory. This
/// folder *is* the session, so it is deliberately stable across launches.
///
/// NOTE: historically this was `webview2-profile`, but that directory became a
/// mixed-use soup (Edge EBWebView data, CEF logs, newer-Chrome Local State).
/// Chromium-for-Testing 157 hits STATUS_BREAKPOINT (exit 0x80000003) reading
/// it, so the embedded browser now uses a clean dedicated `chromium-profile`.
/// The old folder is left untouched (Tauri WebView2 may still use it) — do NOT
/// point this back.
pub(crate) fn browser_host_profile_dir(app: &tauri::AppHandle) -> PathBuf {
    use tauri::Manager as _;
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("chromium-profile")
}

/// Minimal Win32 helpers for the live driver only: a real OS click/keystroke is
/// the only honest stand-in for a human hand (the native watchdog cannot tell
/// them apart, which is exactly what the monitor is supposed to detect).
#[cfg(windows)]
mod e2e_win32 {
    pub type HWND = isize;
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct RECT {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct POINT {
        pub x: i32,
        pub y: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct MOUSEINPUT {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        dw_flags: u32,
        time: u32,
        dw_extra: usize,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct KEYBDINPUT {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra: usize,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    union INPUTU {
        mi: MOUSEINPUT,
        ki: KEYBDINPUT,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct INPUT {
        input_type: u32,
        u: INPUTU,
    }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(cls: *const u16, name: *const u16) -> HWND;
        fn GetParent(h: HWND) -> HWND;
        fn SetForegroundWindow(h: HWND) -> i32;
        fn GetWindowRect(h: HWND, r: *mut RECT) -> i32;
        fn SetCursorPos(x: i32, y: i32) -> i32;
        fn SendInput(n: u32, p: *mut std::ffi::c_void, cb: u32) -> u32;
        fn WindowFromPoint(p: POINT) -> HWND;
        fn GetForegroundWindow() -> HWND;
    }
    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    pub fn find_window(title: &str) -> HWND {
        let t = wide(title);
        unsafe { FindWindowW(std::ptr::null(), t.as_ptr()) }
    }
    fn mouse(flags: u32) {
        let mut input = INPUT {
            input_type: 0,
            u: INPUTU {
                mi: MOUSEINPUT {
                    dw_flags: flags,
                    // Agent marker (see browser::native_input::AGENT_EXTRA_INFO):
                    // e2e-driven clicks must not read back as human takeover.
                    dw_extra: crate::browser::native_input::AGENT_EXTRA_INFO,
                    ..Default::default()
                },
            },
        };
        unsafe {
            SendInput(1, (&mut input as *mut INPUT).cast(), std::mem::size_of::<INPUT>() as u32);
        }
    }
    fn key(vk: u16, up: bool) {
        let mut input = INPUT {
            input_type: 1,
            u: INPUTU {
                ki: KEYBDINPUT {
                    w_vk: vk,
                    dw_flags: if up { 2 } else { 0 },
                    // Same agent marker as mouse() above.
                    dw_extra: crate::browser::native_input::AGENT_EXTRA_INFO,
                    ..Default::default()
                },
            },
        };
        unsafe {
            SendInput(1, (&mut input as *mut INPUT).cast(), std::mem::size_of::<INPUT>() as u32);
        }
    }
    pub fn type_text(text: &str) {
        for b in text.bytes() {
            let vk = if b.is_ascii_lowercase() {
                (b - 32) as u16
            } else {
                b as u16
            };
            key(vk, false);
            key(vk, true);
        }
    }
    pub fn tap(vk: u16) {
        key(vk, false);
        key(vk, true);
    }
    /// Click the centre of the live browser child with a real OS click.
    /// Returns (sent, hit_child): `hit_child` is false when another window
    /// owns the point, which means the click never reached the watchdog.
    pub fn click_child_center(child: i64) -> (bool, bool) {
        if child == 0 {
            return (false, false);
        }
        unsafe {
            let parent = GetParent(child as HWND);
            if parent != 0 {
                SetForegroundWindow(parent);
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
            let mut rect = RECT::default();
            if GetWindowRect(child as HWND, &mut rect) == 0 {
                return (false, false);
            }
            let x = rect.left + (rect.right - rect.left) / 2;
            let y = rect.top + (rect.bottom - rect.top) / 2;
            if x <= 0 || y <= 0 {
                return (false, false);
            }
            SetCursorPos(x, y);
            std::thread::sleep(std::time::Duration::from_millis(120));
            let hit = WindowFromPoint(POINT { x, y }) == child as HWND;
            let fg = GetForegroundWindow();
            let _ = fg;
            mouse(0x0002);
            std::thread::sleep(std::time::Duration::from_millis(60));
            mouse(0x0004);
            (true, hit)
        }
    }
    /// Fill the native auth dialog exactly as a human would: username field
    /// has focus on open, so select-all + type, Tab through, submit.
    pub fn type_auth(dialog: HWND) {
        unsafe {
            SetForegroundWindow(dialog);
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        key(0x11, false);
        tap(0x41);
        key(0x11, true);
        type_text("octavius");
        tap(0x09);
        std::thread::sleep(std::time::Duration::from_millis(200));
        key(0x11, false);
        tap(0x41);
        key(0x11, true);
        type_text("secret");
        tap(0x09);
        std::thread::sleep(std::time::Duration::from_millis(150));
        tap(0x09);
        std::thread::sleep(std::time::Duration::from_millis(150));
        tap(0x0D);
    }
}

/// Env-gated live preview verifier (`OCTAVIUS_PREVIEW_VERIFY=1`).
///
/// This is RUNTIME VERIFICATION, not more telemetry: it drives the real
/// transport entry point (`AppState::transport_play`, the exact body behind
/// `octavius_playback_play`) and then reports whether the production chain
/// actually produced frames — render requests, completed renders, ring
/// publications, delivery takes and sink posts — while the clock ran.
///
/// The question it answers is the one unit tests cannot: does a real Play
/// advance `diag.ring_published` and `diag.delivery_takes`? A run where those
/// stay flat while `diag.clock_ticks` climbs is the frozen-preview signature.
///
/// Everything is written to `%TEMP%\octavius_preview_verify.txt` and it never
/// runs unless the env var is set. It changes no product behaviour: it calls
/// the same public transport methods the UI's IPC commands already call.
pub(crate) fn spawn_preview_verify(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        use std::io::Write as _;
        let log_path = std::env::temp_dir().join("octavius_preview_verify.txt");
        let log = std::sync::Mutex::new(std::fs::File::create(&log_path).ok());
        let say = |line: String| {
            if let Ok(mut guard) = log.lock() {
                if let Some(file) = guard.as_mut() {
                    let _ = writeln!(file, "{line}");
                    let _ = file.flush();
                }
            }
        };

        // One line per sample: the five producer/consumer counters that must
        // all climb together for the preview to actually move.
        let sample = |tag: &str, elapsed: std::time::Duration| {
            let d = preview_diag::diag();
            let s = d.snapshot();
            let get = |k: &str| s.get(k).cloned().unwrap_or_else(|| "-".into());
            say(format!(
                "{tag} t+{:.1}s worker={} stage={} stage_ms={} clock={} sched={} \
                 render_req={} render_done={} ring_pub={} stale_gen={} delivery={} \
                 sink_shared={} sink_png={} loops={} since_progress_ms={}",
                elapsed.as_secs_f64(),
                get("diag.worker_state"),
                get("diag.active_stage"),
                get("diag.active_stage_ms"),
                get("diag.clock_ticks"),
                get("diag.sched_published"),
                get("diag.render_requests"),
                get("diag.render_completed"),
                get("diag.ring_published"),
                get("diag.ring_reject_stale_generation"),
                get("diag.delivery_takes"),
                get("diag.sink_shared_ok"),
                get("diag.sink_png_ok"),
                get("diag.worker_loops"),
                get("diag.worker_ms_since_progress"),
            ));
        };

        let start = std::time::Instant::now();
        // Generous: a cold dev boot compiles the frontend for tens of seconds,
        // and the webview must mount, hydrate the project and configure the
        // preview before `transport_play` can render anything.
        for _ in 0..90 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let state = app.state::<AppState>();
            let (enabled, clips, duration) = {
                let cfg = state.preview.lock();
                let store = state.store.lock();
                (
                    cfg.enabled,
                    store.project.clips.len(),
                    octavius_playback::scene::select_duration_ms(&store.project),
                )
            };
            if enabled && clips > 0 {
                say(format!(
                    "ready t+{:.1}s preview_enabled={enabled} clips={clips} duration_ms={duration:.1}",
                    start.elapsed().as_secs_f64()
                ));
                break;
            }
            if start.elapsed().as_secs_f64() > 80.0 {
                say(format!(
                    "NOT_READY preview_enabled={enabled} clips={clips} duration_ms={duration:.1}"
                ));
                return;
            }
        }

        // Pre-play baseline. The frontend attaches a frame stream and renders
        // boot stills BEFORE we drive anything, so "ring_published > 0" alone
        // is a false positive (it counted those attach stills in an earlier
        // run and reported PASS while the live preview was frozen). The only
        // honest PASS is a delta measured against this snapshot.
        let baseline = {
            let s = preview_diag::diag().snapshot();
            let num = |k: &str| s.get(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            (
                num("diag.ring_published"),
                num("diag.delivery_takes"),
                num("diag.render_requests"),
            )
        };
        say(format!(
            "baseline_before_play ring_published={} delivery_takes={} render_requests={}",
            baseline.0, baseline.1, baseline.2
        ));

        // ---- Phase 1: Play -------------------------------------------------
        say("--- PHASE 1: play ---".into());
        {
            let state = app.state::<AppState>();
            let t = state.transport_play();
            say(format!(
                "play -> playing={} playhead_ms={:.1} seq={}",
                t.playing, t.playhead_ms, t.sequence
            ));
        }
        for _ in 0..10 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            sample("P1", start.elapsed());
        }

        // ---- Phase 2: Pause -> Seek -> Play again --------------------------
        // The stated recovery case: a paused seek must not leave the worker
        // parked, and playback must resume moving.
        say("--- PHASE 2: pause / seek / resume ---".into());
        {
            let state = app.state::<AppState>();
            let t = state.transport_pause();
            say(format!("pause -> playing={} playhead_ms={:.1}", t.playing, t.playhead_ms));
        }
        {
            let state = app.state::<AppState>();
            let target = {
                let store = state.store.lock();
                (octavius_playback::scene::select_duration_ms(&store.project) * 0.25).max(0.0)
            };
            let t = AppState::transport_seek(&state, target);
            say(format!(
                "seek({target:.1}) -> playing={} playhead_ms={:.1}",
                t.playing, t.playhead_ms
            ));
        }
        for _ in 0..3 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            sample("P2-seek", start.elapsed());
        }
        {
            let state = app.state::<AppState>();
            let t = state.transport_play();
            say(format!("resume -> playing={}", t.playing));
        }
        for _ in 0..8 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            sample("P2", start.elapsed());
        }

        // ---- Phase 3: T1 transport still ----------------------------------
        // T1 fixed a still request cancelling itself after it bumped the
        // still generation. Exercise the real allocation (`begin_still_request`,
        // the exact fn T1 changed) plus a real still render at a paused,
        // near-start position. A deep AV1 seek can fail for decode reasons
        // unrelated to T1, so we probe near t=0 where decode is known good.
        say("--- PHASE 3: T1 transport still ---".into());
        {
            let state = app.state::<AppState>();
            let _ = state.transport_pause();
            let t = AppState::transport_seek(&state, 500.0);
            std::thread::sleep(std::time::Duration::from_millis(400));
            let head = t.playhead_ms;
            match state.begin_still_request(head, true) {
                Ok(epoch) => {
                    let self_cancel = epoch
                        .cancel
                        .load(std::sync::atomic::Ordering::Acquire);
                    say(format!(
                        "T1 begin_still_request OK gen={} rev={} self_cancel={} (head={head:.1})",
                        epoch.generation, epoch.revision, self_cancel
                    ));
                    let t0 = std::time::Instant::now();
                    match state.render_frame_with_app(
                        Some(&app),
                        head,
                        726,
                        409,
                        Some(99_001),
                        Some("transport"),
                        None,
                    ) {
                        Ok(_) => say(format!(
                            "T1 transport still rendered in {}us",
                            t0.elapsed().as_micros()
                        )),
                        Err(e) => say(format!("T1 transport still render ERR: {e}")),
                    }
                }
                Err(e) => {
                    say(format!("T1 begin_still_request ERR: {e} (head={head:.1})"));
                    let t0 = std::time::Instant::now();
                    match state.render_frame_with_app(
                        Some(&app),
                        head,
                        726,
                        409,
                        Some(99_002),
                        Some("manual"),
                        None,
                    ) {
                        Ok(_) => say(format!(
                            "T1-direct still rendered in {}us",
                            t0.elapsed().as_micros()
                        )),
                        Err(e2) => say(format!("T1-direct still render ERR: {e2}")),
                    }
                }
            }
        }

        // ---- Phase 4: R12 context-scoped detach ---------------------------
        // Last, because detaching our own context tears the live stream down. A
        // canvas unmount must never tear down a newer canvas's stream: a bogus
        // context id MUST return false and leave the stream attached.
        say("--- PHASE 4: R12 context detach ---".into());
        {
            let state = app.state::<AppState>();
            if state.frame_stream.is_attached() {
                let ctx = state.frame_stream.context_id();
                let bogus_ctx = ctx.wrapping_add(1);
                let bogus = state.frame_stream.detach_if_context(bogus_ctx);
                let still_attached = state.frame_stream.is_attached();
                say(format!(
                    "R12 detach_bogus({bogus_ctx})={bogus} still_attached={still_attached} ctx={ctx}"
                ));
                let own = state.frame_stream.detach_if_context(ctx);
                say(format!("R12 detach_own(ctx={ctx})={own}"));
            } else {
                say("R12 frame stream not attached; probe skipped".into());
            }
        }

        // ---- Verdict -------------------------------------------------------
        let d = preview_diag::diag();
        let s = d.snapshot();
        let num = |k: &str| s.get(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let ring = num("diag.ring_published");
        let delivery = num("diag.delivery_takes");
        let requests = num("diag.render_requests");
        let d_ring = ring.saturating_sub(baseline.0);
        let d_delivery = delivery.saturating_sub(baseline.1);
        let d_requests = requests.saturating_sub(baseline.2);
        say("--- VERDICT ---".into());
        say(format!(
            "clock_ticks={} render_completed={} ring_published={} delivery_takes={} \
             sink_shared_ok={} sink_png_ok={} worker_state={}",
            num("diag.clock_ticks"),
            num("diag.render_completed"),
            ring,
            delivery,
            num("diag.sink_shared_ok"),
            num("diag.sink_png_ok"),
            s.get("diag.worker_state").cloned().unwrap_or_default(),
        ));
        say(format!(
            "live_delta render_requests=+{d_requests} ring_published=+{d_ring} \
             delivery_takes=+{d_delivery} (baseline ring={} delivery={})",
            baseline.0, baseline.1
        ));
        say(format!(
            "last_error={}",
            s.get("diag.last_error").cloned().unwrap_or_default()
        ));
        // A live preview must advance frames PAST the boot stills. If the ring
        // and delivery counters do not move during the driven playback window,
        // the preview is frozen and this is a FAIL no matter how many clock
        // ticks or render requests ran.
        say(
            if d_ring >= 3 && d_delivery >= 3 {
                "RESULT=PASS (live playback advanced frames past the pre-play baseline)"
            } else {
                "RESULT=FAIL (preview frozen: no frames advanced during live playback)"
            }
            .into(),
        );
        say(format!("log={}", log_path.display()));
    });
}

/// Env-gated live driver (`OCTAVIUS_CHROMIUM_E2E=1`): runs the automatable half of
/// the golden scenario through the real `request_embedded` funnel and writes
/// every step's outcome to `%TEMP%\octavius_e2e.txt`. Never runs in production.
pub(crate) fn spawn_chromium_e2e(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        use std::io::Write as _;
        use tauri::Manager as _;
        let log_path = std::env::temp_dir().join("octavius_e2e.txt");
        let log = std::sync::Mutex::new(std::fs::File::create(&log_path).ok());
        let say = |line: String| {
            if let Ok(mut guard) = log.lock() {
                if let Some(file) = guard.as_mut() {
                    let _ = writeln!(file, "{line}");
                    let _ = file.flush();
                }
            }
        };
        std::thread::sleep(std::time::Duration::from_secs(4));
        let state = app.state::<AppState>();
        let profile = browser_host_profile_dir(&app);
        say(format!("1 ensure: {:?}", state.browser_host.ensure(&app, profile)));
        let scale = app
            .get_webview_window("main")
            .and_then(|w| w.scale_factor().ok())
            .unwrap_or(1.0);
        let rect = browser::region::CssRect::new(40.0, 60.0, 1000.0, 700.0);
        say(format!(
            "2 surface: {:?}",
            state.browser_host.set_surface(&app, rect, scale, true).map(|p| p.applied)
        ));
        let run = |label: &str, command: serde_json::Value| {
            let result = state
                .browser
                .lock()
                .request_embedded(command, &state.browser_host, &app);
            match result {
                Ok(value) => {
                    let obs = value.get("observation");
                    say(format!(
                        "{label}: OK url={} title={} owner={}",
                        obs.and_then(|o| o.get("url")).and_then(|v| v.as_str()).unwrap_or("-"),
                        obs.and_then(|o| o.get("title")).and_then(|v| v.as_str()).unwrap_or("-"),
                        obs.and_then(|o| o.get("owner")).and_then(|v| v.as_str()).unwrap_or("-"),
                    ));
                }
                Err(error) => say(format!("{label}: ERR {error}")),
            }
        };
        let dump = |label: &str| {
            let info = state.browser_host.session_info(&app);
            let tabs: Vec<String> = info
                .tabs
                .iter()
                .map(|t| format!("{}={}", t.id, t.url.clone().unwrap_or_default()))
                .collect();
            say(format!(
                "{label}: active={:?} child={:?} tabs=[{}]",
                info.active_tab_id,
                info.child_handle,
                tabs.join(", ")
            ));
        };
        let pause = |secs: u64| std::thread::sleep(std::time::Duration::from_secs(secs));
        let active = || state.browser_host.active_tab_id().unwrap_or_default();
        // Persistence probe (`OCTAVIUS_CHROMIUM_E2E_PERSIST=write|read`): write a
        // localStorage marker, quit, start again, read it back. Proves the
        // Octavius-owned Chromium profile survives a restart.
        if let Ok(persist_mode) = std::env::var("OCTAVIUS_CHROMIUM_E2E_PERSIST") {
            let eval = |expr: &str| {
                let params = serde_json::json!({"expression": expr, "returnByValue": true}).to_string();
                state
                    .browser_host
                    .cdp(&app, None, "Runtime.evaluate", &params)
                    .unwrap_or_else(|e| format!("ERR {e}"))
            };
            run("persist navigate", serde_json::json!({"type":"page.navigate","url":"https://example.com/"}));
            pause(3);
            if persist_mode == "write" {
                say(format!("PERSIST_WRITE set: {}", eval("localStorage.setItem('oct_persist','tab-model-v1')")));
                say(format!("PERSIST_WRITE readback: {}", eval("localStorage.getItem('oct_persist')")));
            } else {
                let info = state.browser_host.session_info(&app);
                say(format!(
                    "PERSIST_READ value: {} tabs={} active={:?}",
                    eval("localStorage.getItem('oct_persist')"),
                    info.tabs.len(),
                    info.active_tab_id
                ));
            }
            say("DONE".to_string());
            return;
        }
        // Focused fast modes (`OCTAVIUS_CHROMIUM_E2E_FOCUS=download|input|auth`):
        // verify one subsystem without the whole suite.
        if let Ok(focus) = std::env::var("OCTAVIUS_CHROMIUM_E2E_FOCUS") {
            if focus == "download" {
                let dl_seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
                let dl_seen2 = dl_seen.clone();
                let _dl_listen = {
                    use tauri::Listener as _;
                    app.listen("octavius://browser-download", move |event| {
                        eprintln!("DL_GOT {}", event.payload());
                        if let Ok(mut guard) = dl_seen2.lock() {
                            guard.push(event.payload().to_string());
                        }
                    })
                };
                run("f navigate", serde_json::json!({"type":"page.navigate","url":"https://example.com/"}));
                pause(3);
                run(
                    "f download",
                    serde_json::json!({"type":"download.request","url":"https://httpbin.org/response-headers?Content-Disposition=attachment%3B%20filename%3Dtest.txt"}),
                );
                say(format!("f downloads: {:?}", state.browser_host.downloads_snapshot()));
                let stages: Vec<String> = dl_seen
                    .lock()
                    .map(|guard| {
                        guard
                            .iter()
                            .filter_map(|p| serde_json::from_str::<serde_json::Value>(p).ok())
                            .filter_map(|j| {
                                j.get("phase").and_then(|s| s.as_str()).or_else(|| j.get("stage").and_then(|s| s.as_str())).map(str::to_string)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                say(format!("f download events on bus: {stages:?}"));
                say("DONE".to_string());
                return;
            }
            if focus == "input" {
                run("f navigate", serde_json::json!({"type":"page.navigate","url":"https://example.com/"}));
                pause(3);
                pause(2);
                let seq0 = state.browser_host.human_signal_seq();
                let child_now =
                    state.browser_host.session_info(&app).child_handle.unwrap_or(0);
                let (clicked, hit) = e2e_win32::click_child_center(child_now);
                std::thread::sleep(std::time::Duration::from_millis(400));
                let seq1 = state.browser_host.human_signal_seq();
                say(format!("f os-click: clicked={clicked} hit_child={hit} seq {seq0}->{seq1} (expect +1)"));
                run("f agent ping", serde_json::json!({"type":"tab.list"}));
                let (clicked_in, hit_in) = e2e_win32::click_child_center(child_now);
                std::thread::sleep(std::time::Duration::from_millis(300));
                let seq2 = state.browser_host.human_signal_seq();
                pause(1);
                let (clicked_after, hit_after) = e2e_win32::click_child_center(child_now);
                std::thread::sleep(std::time::Duration::from_millis(300));
                let seq3 = state.browser_host.human_signal_seq();
                say(format!(
                    "f suppression: in-window clicked={clicked_in} hit={hit_in} advanced={} (expect false), after-window clicked={clicked_after} hit={hit_after} advanced={} (expect true)",
                    seq2 != seq1,
                    seq3 != seq2
                ));
                say("DONE".to_string());
                return;
            }
            if focus == "auth" {
                if let Ok(auth_url) = std::env::var("OCTAVIUS_CHROMIUM_E2E_AUTH") {
                    run("f navigate", serde_json::json!({"type":"page.navigate","url":"https://example.com/"}));
                    pause(3);
                    let tab_a = active();
                    run("f navigate to basic-auth", serde_json::json!({"type":"page.navigate","tabId":tab_a,"url":auth_url}));
                    for _ in 0..10 {
                        if state.browser_host.auth_prompt().is_some() {
                            break;
                        }
                        pause(1);
                    }
                    let origin = state.browser_host.auth_prompt().unwrap_or_default();
                    say(format!("f auth prompt={origin:?}"));
                    let title = format!("Sign in - {origin}");
                    let mut dialog: isize = 0;
                    for _ in 0..6 {
                        dialog = e2e_win32::find_window(&title);
                        if dialog != 0 {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(500));
                    }
                    say(format!("f native dialog hwnd={dialog} (0 = auto-answered via env)"));
                    let mut resolved = false;
                    if dialog != 0 {
                        say("DIALOG_READY_FOR_SCREENSHOT".to_string());
                        pause(5);
                        e2e_win32::type_auth(dialog);
                        for _ in 0..30 {
                            if state.browser_host.auth_prompt().is_none() {
                                resolved = true;
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(500));
                        }
                    } else {
                        for _ in 0..10 {
                            if state.browser_host.auth_prompt().is_none() {
                                resolved = true;
                                break;
                            }
                            pause(1);
                        }
                    }
                    pause(2);
                    say(format!(
                        "f after dialog: resolved={resolved} prompt={:?} waiting={}",
                        state.browser_host.auth_prompt(),
                        state.browser_host.session_info(&app).waiting_for_user
                    ));
                    run("f observe after auth", serde_json::json!({"type":"page.observe","tabId":tab_a}));
                    say("DONE".to_string());
                    return;
                }
            }
        }
        run("3 navigate A", serde_json::json!({"type":"page.navigate","url":"https://example.com/"}));
        pause(3);
        let tab_a = active();
        run("4 create B (duckduckgo)", serde_json::json!({"type":"tab.create","url":"https://duckduckgo.com/"}));
        pause(4);
        let tab_b = active();
        run("5 create C (example.org)", serde_json::json!({"type":"tab.create","url":"https://example.org/"}));
        pause(4);
        let tab_c = active();
        say(format!("ids A={tab_a} B={tab_b} C={tab_c} distinct={}", tab_a != tab_b && tab_b != tab_c && tab_a != tab_c));
        dump("6 after creates");
        for (name, id) in [("A", &tab_a), ("B", &tab_b), ("C", &tab_c)] {
            run(
                &format!("7 observe {name} (own url/title)"),
                serde_json::json!({"type":"page.observe","tabId":id}),
            );
        }
        for (name, id) in [("A", &tab_a), ("B", &tab_b), ("C", &tab_c)] {
            run(
                &format!("8 switch to {name}"),
                serde_json::json!({"type":"tab.switch","tabId":id}),
            );
            dump(&format!("8 after switch {name}"));
        }
        run("9 agent navigates B only", serde_json::json!({"type":"page.navigate","tabId":tab_b,"url":"https://example.net/"}));
        pause(3);
        for (name, id) in [("A", &tab_a), ("B", &tab_b), ("C", &tab_c)] {
            run(
                &format!("10 observe {name} after acting on B"),
                serde_json::json!({"type":"page.observe","tabId":id}),
            );
        }
        run("11 close B", serde_json::json!({"type":"tab.close","tabId":tab_b}));
        dump("11 after close B");
        for (name, id) in [("A", &tab_a), ("C", &tab_c)] {
            run(
                &format!("12 observe {name} after closing B"),
                serde_json::json!({"type":"page.observe","tabId":id}),
            );
        }
        run("13 switch to A", serde_json::json!({"type":"tab.switch","tabId":tab_a}));
        let child_before = state.browser_host.session_info(&app).child_handle;
        run("14 take_control A", serde_json::json!({"type":"session.take_control","tabId":tab_a}));
        run("15 agent refused on A", serde_json::json!({"type":"input.press","key":"Tab","tabId":tab_a}));
        run("16 resume A", serde_json::json!({"type":"session.resume","tabId":tab_a}));
        run("17 observe A after resume", serde_json::json!({"type":"page.observe","tabId":tab_a}));
        let child_after = state.browser_host.session_info(&app).child_handle;
        say(format!(
            "18 same A browser after resume: {} (before={child_before:?} after={child_after:?} active={})",
            child_before == child_after,
            active()
        ));
        // Human-input monitor: a real OS click on the live child, outside any
        // agent window, must advance humanSeq exactly once.
        pause(2);
        let seq0 = state.browser_host.human_signal_seq();
        let child_now = state.browser_host.session_info(&app).child_handle.unwrap_or(0);
        let (clicked, hit) = e2e_win32::click_child_center(child_now);
        std::thread::sleep(std::time::Duration::from_millis(400));
        let seq1 = state.browser_host.human_signal_seq();
        say(format!("18b os-click: clicked={clicked} hit_child={hit} seq {seq0}->{seq1} (expect +1)"));
        // Suppression: an agent command opens the 750ms window; a click inside
        // it must NOT advance the sequence, one after it must.
        run("18c agent ping (opens agent window)", serde_json::json!({"type":"tab.list"}));
        let (clicked_in, hit_in) = e2e_win32::click_child_center(child_now);
        std::thread::sleep(std::time::Duration::from_millis(300));
        let seq2 = state.browser_host.human_signal_seq();
        pause(1);
        let (clicked_after, hit_after) = e2e_win32::click_child_center(child_now);
        std::thread::sleep(std::time::Duration::from_millis(300));
        let seq3 = state.browser_host.human_signal_seq();
        say(format!(
            "18c suppression: in-window clicked={clicked_in} hit={hit_in} advanced={} (expect false), after-window clicked={clicked_after} hit={hit_after} advanced={} (expect true)",
            seq2 != seq1,
            seq3 != seq2
        ));
        // Download events: capture what the Tauri event bus actually carries.
        let dl_seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let dl_seen2 = dl_seen.clone();
        let _dl_listen = {
            use tauri::Listener as _;
            app.listen("octavius://browser-download", move |event| {
                if let Ok(mut guard) = dl_seen2.lock() {
                    guard.push(event.payload().to_string());
                }
            })
        };
        run(
            "19 download from A",
            serde_json::json!({"type":"download.request","tabId":tab_a,"url":"https://httpbin.org/response-headers?Content-Disposition=attachment%3B%20filename%3Dtest.txt"}),
        );
        say(format!("20 downloads: {:?}", state.browser_host.downloads_snapshot()));
        let stages: Vec<String> = dl_seen
            .lock()
            .map(|guard| {
                guard
                    .iter()
                    .filter_map(|p| serde_json::from_str::<serde_json::Value>(p).ok())
                    .filter_map(|j| {
                        j.get("phase").and_then(|s| s.as_str()).or_else(|| j.get("stage").and_then(|s| s.as_str())).map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        say(format!("20b download events on bus: {stages:?} (expect started+completed)"));
        say(format!("21 popup policy: {:?}", state.browser_host.set_popup_policy("same_browser")));
        if let Ok(auth_url) = std::env::var("OCTAVIUS_CHROMIUM_E2E_AUTH") {
            run("22 navigate to basic-auth", serde_json::json!({"type":"page.navigate","tabId":tab_a,"url":auth_url}));
            for _ in 0..10 {
                if state.browser_host.auth_prompt().is_some() {
                    break;
                }
                pause(1);
            }
            let origin = state.browser_host.auth_prompt().unwrap_or_default();
            say(format!(
                "23 auth prompt={origin:?} waiting={}",
                state.browser_host.session_info(&app).waiting_for_user
            ));
            say("AUTH_DIALOG_UP".to_string());
            // Find the native dialog, give the operator a screenshot window,
            // then type the credentials exactly as a human would.
            let title = format!("Sign in - {origin}");
            let mut dialog: isize = 0;
            for _ in 0..30 {
                dialog = e2e_win32::find_window(&title);
                if dialog != 0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            say(format!("23b native dialog hwnd={dialog}"));
            let mut resolved = false;
            if dialog != 0 {
                say("DIALOG_READY_FOR_SCREENSHOT".to_string());
                pause(10);
                e2e_win32::type_auth(dialog);
                for _ in 0..30 {
                    if state.browser_host.auth_prompt().is_none() {
                        resolved = true;
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            }
            pause(2);
            say(format!(
                "24 after dialog: resolved={resolved} prompt={:?} waiting={} humanSeq={}",
                state.browser_host.auth_prompt(),
                state.browser_host.session_info(&app).waiting_for_user,
                state.browser_host.human_signal_seq()
            ));
            run("25 observe after auth", serde_json::json!({"type":"page.observe","tabId":tab_a}));
        }
        say("DONE".to_string());
    });
}

