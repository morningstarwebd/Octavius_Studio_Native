#![allow(non_snake_case)]

use super::*;
use std::ffi::c_void;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::browser::cdp_client::CdpClient;
use crate::browser::dispatch::{Cancellation, Priority};
use crate::browser::events::DownloadState;
use crate::browser::host::{
    self, BrowserReadiness, CdpPurpose, DownloadRecord, HostSessionInfo, SurfacePlacement, TabInfo,
    TabState, CssRectWire,
};
use crate::browser::interaction::{Attribution, InputSignal, InteractionMonitor};
use crate::browser::region::{self, CssRect, GeometryProof, PhysicalRect, RegionPlan};


pub fn ensure(host: &Arc<Shared>, app: &tauri::AppHandle, profile: PathBuf) -> Result<(), String> {
    ensure_with_entry(host, app, profile, "unknown")
}




/// One launch attempt: spawn (direct or broker), record bringup state, reset
/// the event channel, then run the HWND attach loop with early-death
/// detection (a dead child breaks the loop immediately instead of burning
/// the whole 15s timeout — that wait is what made every cold failure slow).
/// Spawn errors return `Err` (caller's stage=spawn path); attach outcomes
/// return `Ok` and the caller decides retry vs final failure.
#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_and_attach(
    host: &Arc<Shared>,
    exe: &std::path::Path,
    profile: &std::path::Path,
    port: u16,
    parent: *mut c_void,
    launch_id: &str,
    use_broker: bool,
    hwnd_secs: u64,
) -> Result<SpawnAttempt, String> {
    let spawn_stage = Instant::now();
    let child = spawn_for_session(exe, profile, port, launch_id, use_broker)?;
    let pid = child.id();
    host.bringup_port.store(port as u64, Ordering::SeqCst);
    host.bringup_pid.store(pid, Ordering::SeqCst);
    super::diag::info(
        "browser-process-spawned",
        launch_id,
        format!(
            "exe={} pid={pid} profile={} port={port} spawn_ms={} path={}",
            exe.display(),
            profile.display(),
            spawn_stage.elapsed().as_millis(),
            if use_broker { "broker" } else { "direct" },
        ),
    );
    crate::ai::trace::ai_trace(
        "browser-launch",
        format!(
            "spawn exe={} pid={pid} profile={} port={port} launch_id={launch_id} path={} args=--user-data-dir,--remote-debugging-port={port},--remote-debugging-address=127.0.0.1",
            exe.display(),
            profile.display(),
            if use_broker { "broker" } else { "direct" },
        ),
    );
    {
        let mut proc_guard = host.process.lock().unwrap_or_else(|e| e.into_inner());
        *proc_guard = Some(child);
    }

    // Fresh channel per attempt: destroy() takes the old receiver away, and
    // a retry must hand the CDP client a new one. Cheap either way.
    let (events_tx, events_rx) = mpsc::channel();
    *host.browser_events.lock().unwrap_or_else(|e| e.into_inner()) = Some(events_rx);
    *host
        .browser_events_tx
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = events_tx;

    let attach_deadline = Instant::now() + Duration::from_secs(hwnd_secs);
    let mut attached: Option<isize> = None;
    let mut early_exit: Option<Option<i32>> = None;
    while Instant::now() < attach_deadline {
        if let Some(hwnd) = find_browser_hwnd_by_pid(pid) {
            if attach_browser_window(parent, hwnd).is_ok() {
                attached = Some(hwnd);
                break;
            }
        }
        // Early-death detection: a crashed child will never grow a window.
        // Break now so a retry (or the final error) lands in ~100ms instead
        // of after the full deadline.
        match process_status(host) {
            (false, code) => {
                early_exit = Some(code);
                break;
            }
            (true, _) => {}
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let outcome = match (attached, early_exit) {
        (Some(h), _) => AttachOutcome::Attached(h),
        (None, Some(code)) => AttachOutcome::ChildDied(code),
        (None, None) => {
            let (alive, _) = process_status(host);
            AttachOutcome::NoWindow(alive)
        }
    };
    Ok(SpawnAttempt { pid, port, outcome })
}

pub fn ensure_with_entry(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    profile: PathBuf,
    entry: &str,
) -> Result<(), String> {
    let launch_id = super::diag::new_launch_id(entry);
    let t0 = Instant::now();
    *host
        .last_launch_id
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(launch_id.clone());
    super::diag::info(
        "browser-ensure-start",
        &launch_id,
        format!("entry={entry} profile={}", profile.display()),
    );
    {
        let inner = host.lock();
        if inner.initialized && inner.live {
            super::diag::info(
                "browser-ensure-reused",
                &launch_id,
                format!("elapsed_ms={} live=true", t0.elapsed().as_millis()),
            );
            return Ok(());
        }
    }
    // Reuse: an earlier ensure already attached a window and a bringup thread
    // is converging (or failed and the human keeps browsing). Never spawn a
    // second browser: re-trigger bringup singleflight and return visible.
    if host.lock().initialized {
        if is_live(host) {
            super::diag::info("browser-ensure-reused", &launch_id, "live=true");
            return Ok(());
        }
        if child_is_alive(host) {
            super::diag::info(
                "browser-ensure-reused",
                &launch_id,
                "child alive, re-trigger cdp bringup",
            );
            start_cdp_bringup(host, app, profile);
            return Ok(());
        }
        // Child died without ever going live: fall through to a fresh spawn.
        *host.hwnd.lock().unwrap_or_else(|e| e.into_inner()) = None;
        host.lock().initialized = false;
    }
    let stage0 = Instant::now();
    let exe = match browser_exe_path() {
        Ok(p) => p,
        Err(e) => {
            super::diag::error(
                "browser-ensure-failed",
                &launch_id,
                format!("stage=runtime-resolve elapsed_ms={} error={e}", stage0.elapsed().as_millis()),
            );
            *host.last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(e.clone());
            return Err(e);
        }
    };
    *host.last_exe.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(exe.display().to_string());
    // Best-effort exe fingerprint: size in bytes proves "complete runtime"
    // without hashing hundreds of MB on every launch.
    let exe_bytes = std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
    super::diag::info(
        "browser-runtime-resolved",
        &launch_id,
        format!(
            "exe={} bytes={exe_bytes} elapsed_ms={}",
            exe.display(),
            stage0.elapsed().as_millis()
        ),
    );
    let port = match free_port() {
        Ok(p) => p,
        Err(e) => {
            super::diag::error(
                "browser-ensure-failed",
                &launch_id,
                format!("stage=port-alloc error={e}"),
            );
            *host.last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(e.clone());
            return Err(e);
        }
    };
    let profile_ok = std::fs::create_dir_all(&profile).is_ok();
    super::diag::info(
        "browser-profile-resolved",
        &launch_id,
        format!("profile={} created={profile_ok} port={port}", profile.display()),
    );
    #[cfg(windows)]
    let parent = match hwnd_of(app) {
        Some(h) => h,
        None => {
            let e = format!("{}: no main window", host::HOST_UNAVAILABLE);
            super::diag::error(
                "browser-ensure-failed",
                &launch_id,
                format!("stage=parent-resolve error={e}"),
            );
            *host.last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(e.clone());
            return Err(e);
        }
    };
    #[cfg(not(windows))]
    let parent: *mut c_void = std::ptr::null_mut();

    // FAST PATH (visual): attach the native window first so the human sees
    // the real browser in ~seconds. CDP readiness no longer gates visibility.
    // Two attempts max: direct first (fast when healthy — the common case),
    // broker fallback when the direct child dies early or stays windowless
    // inside a job. A healthy launch never pays for the second attempt.
    #[cfg(windows)]
    let hwnd_stage = Instant::now();
    #[cfg(windows)]
    let (pid, port, attached): (u32, u16, Option<isize>) = {
        let mut cur_port = port;
        let mut attempt_no: u32 = 0;
        loop {
            let sa = match spawn_and_attach(
                host,
                &exe,
                &profile,
                cur_port,
                parent,
                &launch_id,
                attempt_no == 1,
                15,
            ) {
                Ok(sa) => sa,
                Err(e) => {
                    super::diag::error(
                        "browser-ensure-failed",
                        &launch_id,
                        format!("stage=spawn error={e}"),
                    );
                    *host.last_error.lock().unwrap_or_else(|e| e.into_inner()) =
                        Some(e.clone());
                    return Err(e);
                }
            };
            let retry = attempt_no == 0
                && match &sa.outcome {
                    AttachOutcome::Attached(_) => false,
                    // The broker changes the launch context: always worth one
                    // shot after an early death.
                    AttachOutcome::ChildDied(_) => true,
                    // Windowlessness without death is only worth a broker
                    // retry inside a job — outside one the broker changes
                    // nothing about window discovery.
                    AttachOutcome::NoWindow(_) => in_job_self(),
                };
            if !retry {
                let h = match sa.outcome {
                    AttachOutcome::Attached(h) => Some(h),
                    _ => None,
                };
                break (sa.pid, sa.port, h);
            }
            super::diag::warn(
                "browser-spawn-retry",
                &launch_id,
                format!(
                    "attempt={attempt_no} pid={} port={} outcome={} trying=broker",
                    sa.pid,
                    sa.port,
                    match &sa.outcome {
                        AttachOutcome::Attached(_) => "attached".to_string(),
                        AttachOutcome::ChildDied(code) => format!(
                            "child-died exit={}",
                            code.map(|c| c.to_string())
                                .unwrap_or_else(|| "<none>".to_string())
                        ),
                        AttachOutcome::NoWindow(alive) =>
                            format!("no-window alive={alive}"),
                    },
                ),
            );
            // Reap the dead/lost child before the broker attempt.
            if let Some(mut c) = host
                .process
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
            {
                let _ = c.kill();
                let _ = c.wait();
            }
            cur_port = free_port().unwrap_or(sa.port);
            attempt_no += 1;
        }
    };
    #[cfg(windows)]
    let hwnd = match attached {
            Some(h) => h,
            None => {
                // EVIDENCE BEFORE CLEANUP: the handoff's core demand. A bare
                // "no Chrome_WidgetWin_1 in 15s" cannot distinguish "Chromium
                // crashed" from "our filter rejected its window", so gather
                // process + CDP + window facts while the child still exists.
                let (alive, exit_code) = process_status(host);
                let cdp_ready = CdpClient::probe(port);
                let cdp_err =
                    CdpClient::probe_error(port).unwrap_or_else(|| "n/a".to_string());
                let cdp_version =
                    cdp_version_identity(port).unwrap_or_else(|| "<no-cdp>".to_string());
                let evidence = enumerate_windows_for_pid(pid);
                let saw_expected_class =
                    evidence.iter().any(|w| w.class == "Chrome_WidgetWin_1");
                let accepted = evidence.iter().filter(|w| w.verdict.starts_with("accept")).count();
                let detail = if evidence.is_empty() {
                    "no top-level windows at all for pid".to_string()
                } else {
                    evidence
                        .iter()
                        .take(12)
                        .map(|w| {
                            format!(
                                "[hwnd={:x} class={} title={:?} visible={} style={:x} area={} {}]",
                                w.hwnd, w.class, w.title, w.visible, w.style, w.area, w.verdict
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                super::diag::error(
                    if alive {
                        "browser-hwnd-discovery-failed"
                    } else {
                        "browser-proc-exited"
                    },
                    &launch_id,
                    format!(
                        "pid={pid} port={port} elapsed_ms={} process_alive={alive} exit_code={} cdp_ready={cdp_ready} cdp_err={cdp_err} cdp_version={cdp_version} expected_class=Chrome_WidgetWin_1 saw_expected_class={saw_expected_class} candidates={} accepted={accepted} windows={detail}",
                        hwnd_stage.elapsed().as_millis(),
                        exit_code.map(|c| c.to_string()).unwrap_or_else(|| "<running/none>".to_string()),
                        evidence.len(),
                    ),
                );
                // Rollback: nothing visible was ever produced; kill and reap.
                if let Some(mut c) = host
                    .process
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take()
                {
                    let _ = c.kill();
                    let _ = c.wait();
                }
                // Error classification (Task 5): an exited process is NOT a
                // window-discovery failure. Report WHAT died, with its exit
                // status in hex (Windows NTSTATUS, e.g. 0x80000003) as well
                // as decimal, plus where to look next (Crashpad reports live
                // under the profile dir).
                let err = if alive {
                    format!(
                        "{} ({}): browser main window not found pid={pid} port={port} launch_id={launch_id} (no Chrome_WidgetWin_1 in 15s; cdp_ready={cdp_ready} windows={})",
                        host::BROWSER_HWND_FAILED,
                        host::HOST_ENV_FAILED,
                        evidence.len(),
                    )
                } else {
                    let code = exit_code.unwrap_or(-1);
                    format!(
                        "{} ({}): browser process exited before its window appeared pid={pid} port={port} launch_id={launch_id} exit_code={code} (0x{:08X}) cdp_ready={cdp_ready} crash_reports={}\\Crashpad\\reports",
                        host::BROWSER_PROC_EXITED,
                        host::HOST_ENV_FAILED,
                        code as u32,
                        profile.display(),
                    )
                };
                *host.last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(err.clone());
                host.last_ensure_ms
                    .store(t0.elapsed().as_millis() as u64, Ordering::SeqCst);
                // On a process exit, automatically run the spawn-matrix ONCE per
                // app process in the background: it replays every CreateProcess
                // flag combination where the failure actually happens and logs
                // which recipe keeps Chromium alive. No UI is blocked; the next
                // launch reads the answer from the log instead of guessing.
                #[cfg(windows)]
                if !alive {
                    std::thread::spawn(|| {
                        static MATRIX_DONE: std::sync::atomic::AtomicBool =
                            std::sync::atomic::AtomicBool::new(false);
                        if MATRIX_DONE.swap(true, Ordering::SeqCst) {
                            return;
                        }
                        run_matrix_and_log("auto-run after proc-exited");
                        // Same failure context, minimal launcher: Command-style
                        // spawn as our child (inherits our job). Its verdict
                        // line separates "our API usage" from "our context".
                        run_reproducer_and_log("auto-run after proc-exited");
                        // Can anything escape the job at all? Distinguishes
                        // "job forbids breakaway" from "Chromium-specific".
                        probe_breakaway_cmd_and_log();
                        // Can the job run any child at all? Distinguishes a
                        // job that blocks children from a Chromium failure.
                        probe_trivial_cmd_and_log();
                    });
                }
                return Err(err);
            }
        };
    // Success tail: native window attached. Windows-only (HWND embedding,
    // native input observer); other platforms return from their own block.
    #[cfg(windows)]
    {
        {
            let mut guard = host.hwnd.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(hwnd);
        }
        {
            let mut inner = host.lock();
            inner.profile = Some(profile.clone());
            inner.visible = true;
            inner.initialized = true;
        }
        // Window ownership audit: enumerate every top-level window of our
        // Chromium PID, verify the attached parent really is the Octavius
        // main window, and hide stray top-level Chrome windows (each one is
        // a taskbar icon the user never asked for).
        audit_chromium_windows(pid, hwnd, parent);
        // Cross-process input observer (low-level hooks, not subclass: the
        // browser lives in another process). Best-effort, never fatal.
        if let Err(hook_error) =
            crate::browser::native_input::install(Arc::clone(host), hwnd, pid)
        {
            crate::ai::trace::ai_trace(
                "browser-launch",
                format!("native-input-observer-failed error={hook_error}"),
            );
        }
        crate::ai::trace::ai_trace(
            "browser-launch",
            format!("browser-visible hwnd={hwnd} pid={pid} port={port} launch_id={launch_id}"),
        );
        super::diag::info(
            "browser-embed-verified",
            &launch_id,
            format!(
                "hwnd={hwnd:x} pid={pid} port={port} hwnd_ms={} elapsed_ms={}",
                hwnd_stage.elapsed().as_millis(),
                t0.elapsed().as_millis()
            ),
        );
    }
    #[cfg(not(windows))]
    {
        let child = match spawn_browser_process(&exe, &profile, port) {
            Ok(c) => c,
            Err(e) => {
                super::diag::error(
                    "browser-ensure-failed",
                    &launch_id,
                    format!("stage=spawn error={e}"),
                );
                *host.last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(e.clone());
                return Err(e);
            }
        };
        let pid = child.id();
        host.bringup_port.store(port as u64, Ordering::SeqCst);
        host.bringup_pid.store(pid, Ordering::SeqCst);
        {
            let mut proc_guard = host.process.lock().unwrap_or_else(|e| e.into_inner());
            *proc_guard = Some(child);
        }
        let _ = (parent, pid);
        {
            let mut inner = host.lock();
            inner.profile = Some(profile.clone());
            inner.visible = true;
            inner.initialized = true;
        }
    }

    // SLOW PATH (control): CDP converges in the background. Agent calls wait
    // for it in `request_embedded`; the human already sees the browser.
    start_cdp_bringup(host, app, profile);
    host.last_ensure_ms
        .store(t0.elapsed().as_millis() as u64, Ordering::SeqCst);
    *host.last_error.lock().unwrap_or_else(|e| e.into_inner()) = None;
    super::diag::info(
        "browser-ensure-ok",
        &launch_id,
        format!(
            "pid={} port={} elapsed_ms={}",
            host.bringup_pid.load(Ordering::SeqCst),
            host.bringup_port.load(Ordering::SeqCst),
            t0.elapsed().as_millis()
        ),
    );
    Ok(())
}



/// True when we own a child process that has not exited.
pub(crate) fn child_is_alive(host: &Arc<Shared>) -> bool {
    match host
        .process
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
    {
        Some(c) => matches!(c.try_wait(), Ok(None)),
        None => false,
    }
}

/// Start (singleflight) the background CDP bringup for the current session.
/// Never kills the browser on failure: a CDP-dead browser is still a usable
/// visible browser for the human; the failure is recorded for agent calls.
pub(crate) fn start_cdp_bringup(host: &Arc<Shared>, app: &tauri::AppHandle, profile: PathBuf) {
    let _single = host
        .bringup_lock
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if is_live(host) {
        return;
    }
    let gen = host.cdp_gen.fetch_add(1, Ordering::SeqCst) + 1;
    *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let host = Arc::clone(host);
    let app = app.clone();
    std::thread::spawn(move || {
        cdp_bringup_thread(host, app, profile, gen);
    });
}

/// Background CDP convergence. Runs `start_cdp_bringup`'s generation; exits
/// silently when superseded (destroy / fresh spawn) instead of marking a
/// newer session with an older result.
pub(crate) fn cdp_bringup_thread(host: Arc<Shared>, app: tauri::AppHandle, profile: PathBuf, gen: u64) {
    use tauri::Emitter as _;
    if host.cdp_gen.load(Ordering::SeqCst) != gen {
        return;
    }
    // Recover the spawn port: it is the only per-session value the thread
    // needs, and it was fixed at spawn. Re-derive from the child's absence
    // is impossible, so read it from the last spawn trace context stored on
    // the host.
    let port = host.bringup_port.load(Ordering::SeqCst) as u16;
    if port == 0 {
        *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) =
            Some("no bringup port recorded".to_string());
        return;
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut attempts: u32 = 0;
    let mut last_err = String::from("no attempt");
    let mut ready = false;
    while Instant::now() < deadline {
        if host.cdp_gen.load(Ordering::SeqCst) != gen {
            return;
        }
        attempts += 1;
        if CdpClient::probe(port) {
            ready = true;
            break;
        }
        last_err = CdpClient::probe_error(port).unwrap_or_else(|| "unknown".to_string());
        std::thread::sleep(Duration::from_millis(150));
    }
    if host.cdp_gen.load(Ordering::SeqCst) != gen {
        return;
    }
    if !ready {
        let (alive, exit_code) = match host
            .process
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            Some(c) => match c.try_wait() {
                Ok(None) => (true, None),
                Ok(Some(s)) => (false, s.code()),
                Err(_) => (false, None),
            },
            None => (false, None),
        };
        let detail = format!(
            "{} ({}): browser did not open CDP port exe_port={port} attempts={attempts} alive={alive} exit_code={} last={last_err} profile={}",
            host::BROWSER_CDP_PORT_FAILED,
            host::HOST_ENV_FAILED,
            exit_code.map(|c| c.to_string()).unwrap_or_else(|| "<running/none>".to_string()),
            profile.display()
        );
        *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(detail.clone());
        crate::ai::trace::ai_trace("browser-launch", format!("cdp-bringup-failed {detail}"));
        let launch_id = host
            .last_launch_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_else(|| "b-000000-cdp".to_string());
        super::diag::error(
            "browser-cdp-failed",
            &launch_id,
            format!("port={port} attempts={attempts} {detail}"),
        );
        let _ = app.emit(
            "octavius://browser-host-state",
            session_info(&host, &app),
        );
        return;
    }
    crate::ai::trace::ai_trace("browser-launch", format!("cdp-ready port={port}"));
    super::diag::info(
        "browser-cdp-ready",
        &host
            .last_launch_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_else(|| "b-000000-cdp".to_string()),
        format!("port={port} attempts={attempts}"),
    );
    let events_tx = host
        .browser_events_tx
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let client = Arc::new(CdpClient::new(
        port,
        events_tx,
        super::downloads::browser_download_root(),
    ));
    {
        let mut guard = host.cdp.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(Arc::clone(&client));
    }
    if let Err(error) = client.start_event_stream() {
        let detail = format!(
            "{} ({}): browser session port={port}: {error}",
            host::BROWSER_CDP_SESSION_FAILED,
            host::HOST_ENV_FAILED
        );
        *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(detail.clone());
        crate::ai::trace::ai_trace("browser-launch", format!("cdp-bringup-failed {detail}"));
        let _ = app.emit(
            "octavius://browser-host-state",
            session_info(&host, &app),
        );
        return;
    }
    if host.cdp_gen.load(Ordering::SeqCst) != gen {
        return;
    }
    // The window Chromium showed at attach time may already be stale (it
    // recreates top-level windows during startup). Verify BEFORE seeding
    // tabs, so the tab registry and the visible window describe the same
    // browser. A repair re-attaches; a failed repair is fatal to control
    // (the human may still see a window, but we refuse to drive a browser
    // we cannot authoritatively name).
    #[cfg(windows)]
    {
        let pid = host.bringup_pid.load(Ordering::SeqCst);
        let parent = hwnd_of(&app);
        match (pid, parent) {
            (0, _) => {
                let detail = "bringup lost its child before verify".to_string();
                *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(detail.clone());
                crate::ai::trace::ai_trace("browser-launch", format!("cdp-bringup-failed {detail}"));
                return;
            }
            (_, None) => {
                let detail = "no main window for verify".to_string();
                *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(detail.clone());
                crate::ai::trace::ai_trace("browser-launch", format!("cdp-bringup-failed {detail}"));
                return;
            }
            (pid, Some(parent)) => {
                if let Err(error) = verify_attachment(&host, pid, parent) {
                    *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) =
                        Some(error.clone());
                    crate::ai::trace::ai_trace(
                        "browser-launch",
                        format!("cdp-bringup-failed {error}"),
                    );
                    let _ = app.emit(
                        "octavius://browser-host-state",
                        session_info(&host, &app),
                    );
                    return;
                }
            }
        }
    }
    {
        let targets = client.list_targets();
        let mut inner = host.lock();
        inner.live = true;
        host.session_generation.fetch_add(1, Ordering::SeqCst);
        for t in targets.into_iter().filter(|t| t.is_page()) {
            let seq = host.next_tab_seq();
            inner.tabs.push(TabInfo {
                id: t.id,
                title: if t.title.is_empty() { None } else { Some(t.title.clone()) },
                url: if t.url.is_empty() { None } else { Some(t.url.clone()) },
                created_seq: seq,
                display_title: if t.title.is_empty() {
                    "New Tab".to_string()
                } else {
                    t.title.clone()
                },
                state: TabState::Ready,
                navigation_seq: 0,
                title_seq: 0,
            });
        }
        inner.active_tab_id = inner.tabs.first().map(|t| t.id.clone());
        inner.url = inner.tabs.first().and_then(|t| t.url.clone());
        inner.title = inner.tabs.first().and_then(|t| t.title.clone());
        crate::ai::trace::ai_trace(
            "browser-launch",
            format!(
                "tabs initial={} active={}",
                inner.tabs.len(),
                inner.active_tab_id.as_deref().unwrap_or("none")
            ),
        );
    }
    std::thread::spawn({
        let host = Arc::clone(&host);
        move || pump_events(host)
    });
    let _ = app.emit(
        "octavius://browser-host-state",
        session_info(&host, &app),
    );
}



pub fn destroy(host: &Arc<Shared>, _app: &tauri::AppHandle) -> Result<(), String> {
    // 1. Stop the pump so it cannot race the kill.
    host.destroyed
        .store(true, std::sync::atomic::Ordering::SeqCst);
    // 1b. Cancel any in-flight CDP bringup so a stale thread can never mark
    // the next session live, and drop its hooks.
    host.cdp_gen.fetch_add(1, Ordering::SeqCst);
    *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) = None;
    host.bringup_port.store(0, Ordering::SeqCst);
    host.bringup_pid.store(0, Ordering::SeqCst);
    crate::browser::native_input::uninstall();

    // 2. Kill the process we own.
    if let Some(mut child) = host
        .process
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
    {
        let _ = child.kill();
        let _ = child.wait();
    }

    // 3. Clear the session state transactionally so a future ensure() starts
    //    fresh instead of short-circuiting on a stale `live` flag.
    {
        let mut inner = host.lock();
        inner.live = false;
        inner.initialized = false;
        inner.tabs.clear();
        inner.active_tab_id = None;
        inner.url = None;
        inner.title = None;
        inner.profile = None;
        inner.bounds = PhysicalRect::default();
        inner.visible = false;
    }

    // 4. Drop the CDP client, any HWND ref, and the event channel: taking the
    //    receiver ends the pump thread for this session, and the next ensure()
    //    allocates a fresh channel (§25).
    *host.cdp.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *host.hwnd.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *host.browser_events.lock().unwrap_or_else(|e| e.into_inner()) = None;

    // 5. Reset the pump gate AND the per-session bookkeeping, so a fresh
    //    session starts with the same baseline as the very first one. The
    //    pump thread re-reads `destroyed` and exits; the next ensure() spawns
    //    a new one against the cleared flag.
    host.destroyed
        .store(false, std::sync::atomic::Ordering::SeqCst);
    *host.pending_auth.lock().unwrap_or_else(|e| e.into_inner()) = None;
    host.downloads
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
    host.frame_to_tab
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
    Ok(())
}
