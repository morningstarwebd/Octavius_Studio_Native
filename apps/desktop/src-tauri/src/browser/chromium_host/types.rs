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

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct NativeWindowState {
    pub exists: bool,
    pub visible: bool,
    pub minimized: bool,
}


/// Owned Chromium child process.
///
/// std `Child` cannot express the spawn recipe Chromium 157 requires on
/// Windows: `CREATE_NEW_CONSOLE` + hidden console window + NO handle
/// inheritance. Proven experimentally (Oct 2026):
/// - `CREATE_NO_WINDOW` + inherited stdio → STATUS_BREAKPOINT when Studio's
///   own stdio are pipes (always true under `tauri dev`, and there is no
///   console at all in the packaged GUI exe);
/// - NUL / pipe / file / redirected stdio → STATUS_BREAKPOINT;
/// - inherited stdio (bInheritHandles=true) → STATUS_BREAKPOINT for the same
///   reason: the child inherits our pipes instead of console handles;
/// - fresh hidden console + inherit=false → CDP opens, no visible window.
/// Raw `CreateProcessW` is the only API that expresses that combination, and
/// `Child` cannot wrap a raw handle, hence this small owner.
#[cfg(windows)]
pub struct BrowserProc {
    pub(crate) handle: isize,
    pub(crate) pid: u32,
}

#[cfg(windows)]
unsafe impl Send for BrowserProc {}
#[cfg(windows)]
unsafe impl Sync for BrowserProc {}

#[cfg(windows)]
impl BrowserProc {
    pub(crate) fn id(&self) -> u32 {
        self.pid
    }

    pub(crate) fn kill(&mut self) -> std::io::Result<()> {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Threading::TerminateProcess;
        unsafe {
            TerminateProcess(HANDLE(self.handle as *mut _), 0)
                .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))?;
        }
        Ok(())
    }

    pub(crate) fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{
            GetExitCodeProcess, WaitForSingleObject, INFINITE,
        };
        use std::os::windows::process::ExitStatusExt;
        unsafe {
            if WaitForSingleObject(HANDLE(self.handle as *mut _), INFINITE) != WAIT_OBJECT_0 {
                return Err(std::io::Error::other("WaitForSingleObject failed"));
            }
            let mut code: u32 = 0;
            GetExitCodeProcess(HANDLE(self.handle as *mut _), &mut code)
                .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))?;
            Ok(std::process::ExitStatus::from_raw(code))
        }
    }

    pub(crate) fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
        use std::os::windows::process::ExitStatusExt;
        unsafe {
            let r = WaitForSingleObject(HANDLE(self.handle as *mut _), 0);
            if r.0 == 258 {
                // WAIT_TIMEOUT
                return Ok(None);
            }
            if r != WAIT_OBJECT_0 {
                return Err(std::io::Error::other("WaitForSingleObject failed"));
            }
            let mut code: u32 = 0;
            GetExitCodeProcess(HANDLE(self.handle as *mut _), &mut code)
                .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))?;
            Ok(Some(std::process::ExitStatus::from_raw(code)))
        }
    }
}

#[cfg(windows)]
impl Drop for BrowserProc {
    fn drop(&mut self) {
        use windows::Win32::Foundation::HANDLE;
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(HANDLE(self.handle as *mut _));
        }
    }
}

#[cfg(not(windows))]
type BrowserProc = std::process::Child;



/// Spawn-recipe knobs, so the failure matrix in `run_spawn_matrix` can vary
/// exactly one thing at a time instead of guessing which flag kills Chromium.
#[cfg(windows)]
#[derive(Debug, Clone)]
pub(crate) struct SpawnOptions {
    /// `CREATE_NEW_CONSOLE`: child gets a fresh (hidden) console instead of
    /// sharing ours (which may be piped under `tauri dev` or absent packaged).
    pub(crate) new_console: bool,
    /// `bInheritHandles`: whether the child inherits our handles (notably our
    /// stdio, which are pipes under `tauri dev`).
    pub(crate) inherit_handles: bool,
    /// `STARTF_USESHOWWINDOW + SW_HIDE`: hides the initial window. Only
    /// affects first-show state for a GUI app; kept for parity probing.
    pub(crate) hide_window: bool,
    /// Replace the inherited environment with a minimal block. Isolates
    /// whether a parent-process env var kills Chromium at startup.
    pub(crate) clean_env: bool,
    /// `CREATE_BREAKAWAY_FROM_JOB`: the child escapes our job object (if the
    /// job allows it). Diagnostic only: `in_job=true` was observed on the
    /// failing parent, and Chromium's sandbox-vs-job interaction is a known
    /// early-crash area. A spawn failure here is itself evidence (job forbids
    /// escape) and is logged, not hidden.
    pub(crate) breakaway: bool,
}

#[cfg(windows)]
impl SpawnOptions {
    pub(crate) fn production() -> Self {
        Self {
            new_console: true,
            inherit_handles: false,
            hide_window: true,
            clean_env: false,
            breakaway: false,
        }
    }
}



/// One spawn-matrix probe outcome. Plain data so the Tauri command can
/// serialize it and the terminal log can print it on one line.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpawnProbeResult {
    pub variant: String,
    pub pid: u32,
    pub port: u16,
    pub alive: bool,
    pub exit_code: Option<i32>,
    pub cdp_ready: bool,
    pub cdp_version: Option<String>,
    pub elapsed_ms: u64,
}


/// Everything the diagnostics panel needs in one comparable snapshot.
///
/// Plain data, `None`-tolerant: every field answers one of the six states the
/// handoff demands (process started / CDP responding / window created /
/// attached / visible / agent-action ok) without inferring one from another.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDiagSnapshot {
    pub launch_id: Option<String>,
    pub exe: Option<String>,
    pub pid: u32,
    pub port: u16,
    pub profile_dir: Option<String>,
    pub process_alive: bool,
    pub exit_code: Option<i32>,
    pub cdp_ready: bool,
    pub cdp_error: Option<String>,
    pub browser_version: Option<String>,
    pub hwnd: Option<i64>,
    pub visible: bool,
    pub live: bool,
    pub last_error: Option<String>,
    pub last_ensure_ms: u64,
    pub session_generation: u64,
}

/// One enumerated top-level window of the Chromium PID, with the exact reason
/// it was accepted or rejected as the browser main window.
#[derive(Debug, Clone)]
pub(crate) struct WindowEvidence {
    pub(crate) hwnd: isize,
    pub(crate) class: String,
    pub(crate) title: String,
    pub(crate) visible: bool,
    pub(crate) style: u32,
    pub(crate) area: i64,
    pub(crate) verdict: String,
}

/// Enumerate EVERY top-level window owned by `pid` with per-candidate


/// Outcome of one spawn+attach attempt inside `ensure_with_entry`.
#[cfg(windows)]
pub(crate) enum AttachOutcome {
    Attached(isize),
    ChildDied(Option<i32>),
    /// Deadline passed. Carries whether the child was still alive then.
    NoWindow(bool),
}

#[cfg(windows)]
pub(crate) struct SpawnAttempt {
    pub(crate) pid: u32,
    pub(crate) port: u16,
    pub(crate) outcome: AttachOutcome,
}
