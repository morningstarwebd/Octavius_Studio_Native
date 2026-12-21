//! Process-lifetime hardening for media child processes.
//!
//! The 4B audit found two gaps that handled cancellation cannot cover:
//!
//! 1. A hard-killed shell left its ffmpeg child running; the child finished
//!    writing an orphaned `.ingest-*` staging file. On Windows a child does not
//!    die with its parent, so every bounded ffmpeg child is assigned to a job
//!    object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`. When the shell exits
//!    for any reason — including `TerminateProcess` — the OS closes the job
//!    handle and terminates the child.
//! 2. The orphaned staging file still needs reclaiming. On boot we sweep the
//!    active project's assets directory, removing a staging file only when the
//!    process id embedded in its name is gone. A live owner (another instance
//!    mid-extraction) is never disturbed.

use std::path::Path;

use octavius_app::asset_store::{sweep_abandoned_staging, StagingSweepReport};

/// Is `pid` still running?
///
/// Used only to decide whether a staging file is abandoned. A process we can
/// open is alive while `GetExitCodeProcess` reports `STILL_ACTIVE`; a query
/// failure keeps the file (treated as alive). A pid we cannot open is treated
/// as gone — that is the crash signature being reclaimed. Our own staging files
/// are created by this user's process tree, so `QUERY_LIMITED_INFORMATION` is
/// sufficient for the case that matters.
#[cfg(windows)]
pub(crate) fn pid_is_alive(pid: u32) -> bool {
    if pid == std::process::id() {
        return true;
    }
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    const STILL_ACTIVE: u32 = 259;
    // SAFETY: a query-only handle to another process; closed immediately after.
    unsafe {
        match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(handle) => {
                let mut code = 0u32;
                let queried = GetExitCodeProcess(handle, &mut code).is_ok();
                let _ = CloseHandle(handle);
                !queried || code == STILL_ACTIVE
            }
            Err(_) => false,
        }
    }
}

#[cfg(not(windows))]
pub(crate) fn pid_is_alive(pid: u32) -> bool {
    pid == std::process::id()
}

/// Reclaim abandoned `.ingest-*` staging files in a project assets directory.
/// Returns a report for logging; never fails the caller.
pub(crate) fn sweep_project_staging(dir: &Path) -> StagingSweepReport {
    let report = sweep_abandoned_staging(dir, &pid_is_alive);
    if report.removed > 0 || report.failed > 0 {
        eprintln!(
            "[staging-recovery] {}: removed={} kept_live={} kept_self={} skipped={} failed={}",
            dir.display(),
            report.removed,
            report.kept_live,
            report.kept_self,
            report.skipped,
            report.failed
        );
    }
    report
}

/// Reclaim abandoned staging across every project under the projects root.
///
/// The shell can start a fresh project, so sweeping only the active project
/// would leave a crashed sibling project's husk behind forever. Each
/// `<root>/project-*/assets` directory is swept with the same pid-liveness
/// guard, so concurrent live extractions anywhere are preserved.
pub(crate) fn sweep_all_project_staging(projects_root: &Path) -> StagingSweepReport {
    let mut total = StagingSweepReport::default();
    let entries = match std::fs::read_dir(projects_root) {
        Ok(entries) => entries,
        Err(_) => return total,
    };
    for entry in entries.flatten() {
        let assets = entry.path().join("assets");
        if !assets.is_dir() {
            continue;
        }
        let report = sweep_project_staging(&assets);
        total.removed += report.removed;
        total.kept_live += report.kept_live;
        total.kept_self += report.kept_self;
        total.skipped += report.skipped;
        total.failed += report.failed;
    }
    if total.removed > 0 || total.failed > 0 {
        eprintln!(
            "[staging-recovery] boot total: removed={} kept_live={} kept_self={} skipped={} failed={}",
            total.removed, total.kept_live, total.kept_self, total.skipped, total.failed
        );
    }
    total
}

/// Assign `pid` to the process-lifetime job so Windows terminates it when this
/// process exits. Returns false if the job could not be created or assigned;
/// the caller keeps working (cancel/timeout still kill the child).
#[cfg(windows)]
pub(crate) fn assign_kill_on_close(pid: u32) -> bool {
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};

    // The handle must outlive every extraction and be closed only when this
    // process exits, which is exactly what triggers the kill. One leaked
    // handle for the process lifetime is intentional.
    static JOB: OnceLock<usize> = OnceLock::new();
    let stored = JOB.get_or_init(|| {
        // SAFETY: creates a private, unnamed job object owned by this process.
        unsafe {
            let job = match CreateJobObjectW(None, PCWSTR::null()) {
                Ok(job) => job,
                Err(_) => return 0,
            };
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let configured = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .is_ok();
            if !configured {
                let _ = CloseHandle(job);
                return 0;
            }
            job.0 as usize
        }
    });
    if *stored == 0 {
        return false;
    }
    let job = HANDLE(*stored as *mut c_void);
    // SAFETY: `PROCESS_SET_QUOTA | PROCESS_TERMINATE` are the rights
    // `AssignProcessToJobObject` requires; the handle is closed just below.
    unsafe {
        let process = match OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, false, pid) {
            Ok(process) => process,
            Err(_) => return false,
        };
        let assigned = AssignProcessToJobObject(job, process).is_ok();
        let _ = CloseHandle(process);
        assigned
    }
}

#[cfg(not(windows))]
pub(crate) fn assign_kill_on_close(_pid: u32) -> bool {
    false
}

/// Cooperative shutdown coordinator and panic-visible worker supervisor (Volume D).
#[derive(Debug, Default)]
pub struct ShutdownCoordinator {
    shutting_down: std::sync::atomic::AtomicBool,
    active_workers: std::sync::atomic::AtomicUsize,
}

impl ShutdownCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn request_shutdown(&self) {
        self.shutting_down
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn active_workers(&self) -> usize {
        self.active_workers
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Execute `work` with active-worker accounting and panic capture so worker
    /// panics are logged and surfaced rather than silently vanishing.
    pub fn run_supervised<F, T>(&self, label: &'static str, work: F) -> Result<T, String>
    where
        F: FnOnce() -> T + std::panic::UnwindSafe,
    {
        if self.is_shutting_down() {
            return Err(format!("{label}: cancelled due to shutdown"));
        }
        self.active_workers
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let res = std::panic::catch_unwind(work);
        self.active_workers
            .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        match res {
            Ok(val) => Ok(val),
            Err(payload) => {
                let msg = payload
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "unknown panic".to_string());
                tracing::error!(target: "lifecycle", "[WORKER-PANIC] {label}: {msg}");
                Err(format!("{label} panicked: {msg}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shutdown_coordinator_cancels_new_work_and_captures_panics() {
        let coord = ShutdownCoordinator::new();
        let ok = coord.run_supervised("ok-task", || 42).unwrap();
        assert_eq!(ok, 42);
        assert_eq!(coord.active_workers(), 0);

        let panic_err = coord
            .run_supervised("panic-task", || -> i32 { panic!("boom") })
            .unwrap_err();
        assert!(panic_err.contains("boom"));
        assert_eq!(coord.active_workers(), 0);

        coord.request_shutdown();
        let cancelled = coord.run_supervised("after-shutdown", || 1).unwrap_err();
        assert!(cancelled.contains("shutdown"));
    }
}