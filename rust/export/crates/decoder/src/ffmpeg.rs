use anyhow::{Context, Result};
use ner_protocol::snapshot::ExportSnapshot;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::sync::Weak;
use std::time::{Duration, Instant};
use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tokio::process::Command;
use tracing::{debug, info, warn};
use super::*;

// ─── Video info ──────────────────────────────────────────────────────────────

#[derive(Debug)]
pub(crate) struct VideoInfo {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) fps: f64,
    pub(crate) duration_ms: f64,
    /// The PTS of the LAST video packet — the media's real decoded frame
    /// range, in milliseconds.
    ///
    /// The container's duration is NOT this: it routinely overshoots the
    /// video stream's end (observed 9.11 s container vs 9.0757 s last
    /// packet, and a longer audio track makes the gap arbitrary). A seek at
    /// the container's estimate therefore lands PAST the last frame, ffmpeg
    /// discards every earlier frame and returns ZERO bytes, and the decoder
    /// has to spend another spawn stepping back to a frame that exists.
    ///
    /// `None` when ffprobe could not answer (the container estimate is then
    /// used, and the tail ladder covers the gap).
    pub(crate) last_pts_ms: Option<f64>,
}

/// Upper bound for one synchronous ffmpeg probe (`-i` header read).
///
/// Probing only reads container headers and normally finishes in well under a
/// second. Without a bound, a hung ffmpeg (network stall, AV lock, corrupt
/// file) blocks the caller forever — observed as the whole Tauri window going
/// "Not Responding" the moment native preview opened its first video source.
pub const FFMPEG_PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Upper bound for ONE synchronous ffmpeg frame-decode attempt.
///
/// A single 640p raw frame normally decodes in seconds at most. Each retry in
/// `decode_frame_sync` gets its own budget; the whole decode stays bounded by
/// `attempts × this value` instead of hanging indefinitely.
pub const FFMPEG_DECODE_TIMEOUT: Duration = Duration::from_secs(15);

/// Typed failure for a bounded ffmpeg invocation that exceeded its budget.
///
/// The child is killed before this is returned, so the caller can record the
/// source as failed/skipped instead of waiting forever.
#[derive(thiserror::Error, Debug)]
pub enum FfmpegTimeout {
    #[error("ffmpeg {op} timed out after {timeout:?} for {path}")]
    TimedOut {
        op: &'static str,
        timeout: Duration,
        path: String,
    },
}

/// Kill an ffmpeg child that exceeded its budget and reap it.
///
/// On Windows this kills the whole process TREE (`taskkill /T`): a plain
/// `Child::kill` only terminates the direct child, so any grandchild it
/// spawned keeps running with our drained pipes open — which would stall the
/// reader-thread joins in `run_ffmpeg_bounded` until the grandchild exits on
/// its own (the timeout that wasn't). Direct-spawned ffmpeg has no
/// grandchildren, so the tree kill is a no-op there beyond the child itself.
pub(crate) fn kill_child_tree(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        let _ = StdCommand::new("taskkill")
            .arg("/PID")
            .arg(child.id().to_string())
            .arg("/T")
            .arg("/F")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = child.kill();
    }
    let _ = child.wait();
}

/// Run one ffmpeg child to completion with a hard wall-clock budget.
///
/// Spawns the child with piped stdout/stderr, drains both on reader threads
/// (so a large raw frame can never fill the OS pipe and deadlock the wait),
/// then polls for exit. On expiry the child is killed and reaped before the
/// typed timeout error is returned — no orphan ffmpeg survives the call.
///
/// `cancel` is polled on the same 10 ms cadence as the deadline: when a newer
/// preview generation supersedes the request that spawned this child, the
/// child is killed and the canonical [`preview_cancel_error`] is returned
/// instead of parking the rest of the budget. Pass `&|| false` for
/// fire-and-forget callers (probe) that own no generation flag.
pub(crate) fn run_ffmpeg_bounded(
    command: &mut StdCommand,
    timeout: Duration,
    op: &'static str,
    path: &Path,
    cancel: &dyn Fn() -> bool,
) -> Result<std::process::Output> {
    use std::io::Read as _;

    tracing::debug!(
        target: "native_preview",
        op,
        timeout_ms = timeout.as_millis() as u64,
        path = %path.display(),
        "ffmpeg.start",
    );
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().context("failed to spawn ffmpeg")?;

    let mut stdout = child.stdout.take();
    let stdout_drain = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(handle) = stdout.as_mut() {
            let _ = handle.read_to_end(&mut buf);
        }
        buf
    });
    let mut stderr = child.stderr.take();
    let stderr_drain = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(handle) = stderr.as_mut() {
            let _ = handle.read_to_end(&mut buf);
        }
        buf
    });

    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait().context("failed to wait on ffmpeg")? {
            Some(status) => {
                let stdout = stdout_drain.join().unwrap_or_default();
                let stderr = stderr_drain.join().unwrap_or_default();
                return Ok(std::process::Output {
                    status,
                    stdout,
                    stderr,
                });
            }
            None => {
                // Cooperative generation boundary INSIDE the run: a newer
                // request superseded this decode while the child was still
                // producing. Kill it now — the 15 s budget belongs to a
                // frame nobody will display.
                if cancel() {
                    kill_child_tree(&mut child);
                    let _ = stdout_drain.join();
                    let _ = stderr_drain.join();
                    tracing::debug!(
                        target: "native_preview",
                        op,
                        path = %path.display(),
                        "ffmpeg.cancelled",
                    );
                    return Err(preview_cancel_error());
                }
                if Instant::now() >= deadline {
                    kill_child_tree(&mut child);
                    let _ = stdout_drain.join();
                    let _ = stderr_drain.join();
                    tracing::warn!(
                        target: "native_preview",
                        op,
                        timeout_ms = timeout.as_millis() as u64,
                        path = %path.display(),
                        "ffmpeg.timeout",
                    );
                    return Err(FfmpegTimeout::TimedOut {
                        op,
                        timeout,
                        path: path.display().to_string(),
                    }
                    .into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

/// Split a raw `PATH` value into directory entries, tolerating the malformed
/// shapes real Windows installers leave behind.
///
/// `std::env::split_paths` treats a double-quoted element as a *single* path
/// and refuses to split on the `;` inside it. Several installers write
/// `PATH="C:\a;C:\b;C:\c"` with literal quotes, so the whole tail of `PATH`
/// collapses into one unusable entry and every tool behind it becomes
/// invisible — observed in the wild as `ffmpeg` being "not found" while
/// `which ffmpeg` resolves fine. Splitting on `;` ourselves and stripping
/// surrounding quotes recovers the real directories.
pub fn split_path_entries(raw: &std::ffi::OsStr) -> Vec<PathBuf> {
    let lossy = raw.to_string_lossy();
    let mut out = Vec::new();
    for chunk in lossy.split(';') {
        // A quoted element can also carry a trailing quote fragment; trim both.
        let trimmed = chunk.trim().trim_matches('"').trim();
        if trimmed.is_empty() {
            continue;
        }
        out.push(PathBuf::from(trimmed));
    }
    out
}

/// Deterministic well-known install locations, tried after `PATH` so an
/// explicit user configuration always wins but a standard installer is still
/// found when `PATH` is unusable. `%VAR%` is expanded from the environment.
#[cfg(windows)]
pub(crate) fn well_known_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let env = |k: &str| std::env::var(k).ok();
    // WinGet shims.
    if let Some(la) = env("LOCALAPPDATA") {
        out.push(PathBuf::from(&la).join("Microsoft/WinGet/Links"));
    }
    // Chocolatey / Scoop shims.
    if let Some(pd) = env("ProgramData") {
        out.push(PathBuf::from(&pd).join("chocolatey/bin"));
    }
    if let Some(up) = env("USERPROFILE") {
        out.push(PathBuf::from(&up).join("scoop/shims"));
    }
    // Portable/versioned layouts: `C:\ffmpeg\<version>\bin`, and the same
    // under Program Files. These are the layouts produced by extracting an
    // official ffmpeg build, which is by far the most common manual install.
    let mut roots: Vec<PathBuf> = vec![PathBuf::from("C:/ffmpeg")];
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(pf) = env(var) {
            roots.push(PathBuf::from(pf).join("ffmpeg"));
        }
    }
    for root in roots {
        out.push(root.clone());
        out.push(root.join("bin"));
        if let Ok(entries) = std::fs::read_dir(&root) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    out.push(p.join("bin"));
                }
            }
        }
    }
    out
}

/// Canonical native tool resolver — the ONE implementation shared by the
/// decoder, the muxer, and the native application (`octavius-media`).
///
/// Resolution order (deterministic — every step is a fixed, inspectable rule):
/// 1. `env_var` override (installer / user setting)
/// 2. Bundled next to the executable (`exe_dir/<name>` and `exe_dir/ffmpeg/<name>`)
/// 3. **Filesystem PATH scan** — finds `<dir>\<name>` for every PATH entry,
///    using [`split_path_entries`] so a quoted/glued PATH is still usable.
///    This exists because on some Windows setups CreateProcess's own PATH
///    search fails for tools that are demonstrably on PATH (broken shims,
///    App Execution Alias interception, non-UTC PATH quirks). Scanning the
///    directories directly always resolves to a full path.
/// 4. Well-known install locations (WinGet Links, Chocolatey, Scoop,
///    `C:\ffmpeg\<version>\bin`, `%ProgramFiles%\ffmpeg\<version>\bin`)
/// 5. Well-known unix locations
/// 6. `where`/`which` fallback
pub fn resolve_tool(env_var: &str, names: &[&str], unix_paths: &[&str]) -> Option<String> {
    if let Ok(p) = std::env::var(env_var) {
        if std::path::Path::new(&p).exists() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sub = dir.join("ffmpeg");
            for base in [dir, sub.as_path()] {
                for name in names {
                    let p = base.join(name);
                    if p.is_file() {
                        return Some(p.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }
    // Filesystem PATH scan.
    let mut scan_dirs: Vec<PathBuf> = Vec::new();
    if let Some(path_var) = std::env::var_os("PATH") {
        scan_dirs.extend(split_path_entries(&path_var));
    }
    #[cfg(windows)]
    scan_dirs.extend(well_known_dirs());
    for dir in scan_dirs {
        if dir.as_os_str().is_empty() {
            continue;
        }
        for name in names {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
    }
    for candidate in unix_paths {
        if std::path::Path::new(candidate).is_file() {
            return Some(candidate.to_string());
        }
    }
    #[cfg(windows)]
    {
        for name in names {
            if let Ok(output) = std::process::Command::new("where").arg(name).output() {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    if let Some(first_line) = stdout.lines().next() {
                        let p = first_line.trim();
                        if !p.is_empty() && std::path::Path::new(p).exists() {
                            return Some(p.to_string());
                        }
                    }
                }
            }
        }
    }
    #[cfg(unix)]
    {
        for name in names {
            if let Ok(output) = std::process::Command::new("which").arg(name).output() {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    let p = stdout.lines().next().unwrap_or("").trim();
                    if !p.is_empty() {
                        return Some(p.to_string());
                    }
                }
            }
        }
    }
    None
}

pub fn find_ffmpeg() -> Result<String> {
    resolve_tool(
        "OCTAVIUS_FFMPEG",
        &["ffmpeg.exe", "ffmpeg"],
        &["/usr/bin/ffmpeg", "/usr/local/bin/ffmpeg"],
    )
    .ok_or_else(|| anyhow::anyhow!("ffmpeg not found"))
}

pub fn find_ffprobe() -> Result<String> {
    resolve_tool(
        "OCTAVIUS_FFPROBE",
        &["ffprobe.exe", "ffprobe"],
        &["/usr/bin/ffprobe", "/usr/local/bin/ffprobe"],
    )
    .ok_or_else(|| anyhow::anyhow!("ffprobe not found"))
}

pub(crate) async fn probe_video(path: &Path) -> Result<VideoInfo> {
    let ffmpeg = find_ffmpeg()?;
    let output = Command::new(&ffmpeg)
        .arg("-i")
        .arg(path)
        .arg("-hide_banner")
        .output()
        .await
        .context("Failed to run ffmpeg")?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_video_info(&stderr)
}

/// Blocking twin of [`probe_video`], for callers that are not on an async
/// runtime.
///
/// WHY THIS EXISTS: the native preview render loop and `octavius_render_frame`
/// open media providers from threads the shell owns (a plain `std::thread`
/// render loop, and Tauri's command thread). Neither can `await`, and blocking
/// on an async runtime from inside one would either panic (nested runtime) or
/// stall the executor. The probe itself is a single process spawn that the
/// caller has already accepted as a one-off cost (providers are cached), so a
/// synchronous variant is the honest shape rather than a `block_on` shim.
///
/// Identical parsing to the async path — both funnel through
/// [`parse_video_info`], so the two cannot drift.
///
/// Probe with a caller-supplied budget, clamped to [`FFMPEG_PROBE_TIMEOUT`].
///
/// The snapshot path passes its *remaining* whole-operation budget here so a
/// single probe can never outlive the snapshot deadline (a bare
/// between-sources deadline check would still let one 10 s probe blow an 8 s
/// budget). A non-positive budget fails fast without spawning.
pub(crate) fn probe_video_sync_with_timeout(path: &Path, timeout: Duration) -> Result<VideoInfo> {
    if timeout.is_zero() {
        return Err(FfmpegTimeout::TimedOut {
            op: "probe",
            timeout,
            path: path.display().to_string(),
        }
        .into());
    }
    let ffmpeg = find_ffmpeg()?;
    let mut cmd = StdCommand::new(&ffmpeg);
    cmd.arg("-i").arg(path).arg("-hide_banner");
    let output = run_ffmpeg_bounded(&mut cmd, timeout.min(FFMPEG_PROBE_TIMEOUT), "probe", path, &|| false)
        .context("Failed to run ffmpeg")?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut info = parse_video_info(&stderr)?;
    // The media's REAL last frame. Best-effort: a failure here must not fail
    // the open — the container estimate plus the tail ladder still resolve the
    // tail, just with one more spawn.
    info.last_pts_ms = probe_last_video_pts(path, info.duration_ms, timeout);
    Ok(info)
}

/// The PTS of the media's last video packet, in milliseconds.
///
/// WHY
/// ---
/// The container's duration is the max over the tracks, so it routinely
/// overshoots the VIDEO stream's end — by one frame in the common case, and
/// by an arbitrary amount when the file carries a longer audio track. A seek
/// at the container's estimate lands past the last frame; ffmpeg's `-ss T`
/// discards every frame before T, so the decode returns ZERO bytes and the
/// decoder has to spend another spawn stepping back.
///
/// Reading the last packet's PTS gives the media's real decoded frame range,
/// so the tail seek can land ON the last frame — one spawn, exact pixels.
///
/// The read is bounded to the file's LAST TWO SECONDS (`-read_intervals`),
/// so it does not walk a long file's whole packet index.
pub(crate) fn probe_last_video_pts(path: &Path, duration_ms: f64, timeout: Duration) -> Option<f64> {
    let ffprobe = find_ffprobe().ok()?;
    let start_sec = (duration_ms / 1000.0 - 2.0).max(0.0);
    let mut cmd = StdCommand::new(&ffprobe);
    cmd.arg("-v")
        .arg("error")
        .arg("-read_intervals")
        // `start` (no duration): ffprobe seeks to the keyframe before it and
        // reads to the end of the file. A `%` duration would be a PERCENTAGE
        // of the file, not seconds — `6.000%2` reads 2 % of the file, which
        // is how this probe first answered with a packet from 1.8 s.
        .arg(format!("{start_sec:.3}"))
        .arg("-select_streams")
        .arg("v:0")
        .arg("-show_entries")
        .arg("packet=pts_time")
        .arg("-of")
        .arg("csv=p=0")
        .arg(path);
    let output = run_ffmpeg_bounded(
        &mut cmd,
        timeout.min(FFMPEG_PROBE_TIMEOUT),
        "probe-last-pts",
        path,
        &|| false,
    )
    .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .filter_map(|line| line.trim().parse::<f64>().ok())
        .filter(|pts| pts.is_finite() && *pts >= 0.0)
        .fold(None::<f64>, |acc, pts| {
            Some(match acc {
                Some(best) if best >= pts => best,
                _ => pts,
            })
        })
        .map(|pts| pts * 1000.0)
}

pub(crate) fn parse_video_info(output: &str) -> Result<VideoInfo> {
    let mut width = 0u32;
    let mut height = 0u32;
    let mut fps = 30.0f64;
    let mut duration_ms = 0.0f64;

    for line in output.lines() {
        let line = line.trim();
        if line.contains("Video:") {
            // Search for resolution pattern like "32x32" anywhere in the line
            for word in line.split_whitespace() {
                if let Some(x_pos) = word.find('x') {
                    let before = &word[..x_pos];
                    let after = &word[x_pos + 1..];
                    // Strip trailing non-digit chars like "[SAR" or ","
                    let before_clean: String =
                        before.chars().take_while(|c| c.is_ascii_digit()).collect();
                    let after_clean: String =
                        after.chars().take_while(|c| c.is_ascii_digit()).collect();
                    if let (Ok(w), Ok(h)) =
                        (before_clean.parse::<u32>(), after_clean.parse::<u32>())
                    {
                        if w > 0 && h > 0 {
                            width = w;
                            height = h;
                            break;
                        }
                    }
                }
            }
            if let Some(pos) = line.find(" fps") {
                let before = &line[..pos];
                if let Some(sp) = before.rfind(' ') {
                    let fps_str = &before[sp + 1..];
                    if fps_str.contains('/') {
                        let parts: Vec<&str> = fps_str.split('/').collect();
                        if parts.len() == 2 {
                            if let (Ok(n), Ok(d)) = (
                                parts[0].trim().parse::<f64>(),
                                parts[1].trim().parse::<f64>(),
                            ) {
                                if d > 0.0 {
                                    fps = n / d;
                                }
                            }
                        }
                    } else if let Ok(f) = fps_str.parse::<f64>() {
                        fps = f;
                    }
                }
            }
        }
        if let Some(pos) = line.find("Duration: ") {
            let dur = &line[pos + 10..];
            if let Some(end) = dur.find(|c: char| !c.is_ascii_digit() && c != ':' && c != '.') {
                duration_ms = parse_duration_ms(&dur[..end]);
            }
        }
    }

    if width == 0 || height == 0 {
        anyhow::bail!("Could not parse video dimensions");
    }
    Ok(VideoInfo {
        width,
        height,
        fps,
        duration_ms,
        last_pts_ms: None,
    })
}

pub(crate) fn parse_duration_ms(dur: &str) -> f64 {
    let parts: Vec<&str> = dur.split(':').collect();
    if parts.len() == 3 {
        if let (Ok(h), Ok(m), Ok(s)) = (
            parts[0].parse::<f64>(),
            parts[1].parse::<f64>(),
            parts[2].parse::<f64>(),
        ) {
            return (h * 3600.0 + m * 60.0 + s) * 1000.0;
        }
    }
    0.0
}

// ─── Diagnostic capture (gated by NATIVE_DIAG env var) ───────────────────────

pub(crate) fn is_diagnostic_enabled() -> bool {
    std::env::var("NATIVE_DIAG").is_ok()
}

pub(crate) fn diag_capture_rgba(data: &[u8], width: u32, height: u32, label: &str, frame_id: &str) {
    if !is_diagnostic_enabled() {
        return;
    }
    let dir = Path::new("diag_dump");
    let _ = std::fs::create_dir_all(dir);

    let rgba_path = dir.join(format!("{}_{}_{}x{}.rgba", label, frame_id, width, height));
    let _ = std::fs::write(&rgba_path, data);

    let n = data.len() / 4;
    let mut r_min = 255u8;
    let mut r_max = 0u8;
    let mut r_sum = 0u64;
    let mut g_min = 255u8;
    let mut g_max = 0u8;
    let mut g_sum = 0u64;
    let mut b_min = 255u8;
    let mut b_max = 0u8;
    let mut b_sum = 0u64;
    let mut a_min = 255u8;
    let mut a_max = 0u8;
    let mut a_sum = 0u64;
    for chunk in data.chunks(4) {
        let (r, g, b, a) = (chunk[0], chunk[1], chunk[2], chunk[3]);
        r_min = r_min.min(r);
        r_max = r_max.max(r);
        r_sum += r as u64;
        g_min = g_min.min(g);
        g_max = g_max.max(g);
        g_sum += g as u64;
        b_min = b_min.min(b);
        b_max = b_max.max(b);
        b_sum += b as u64;
        a_min = a_min.min(a);
        a_max = a_max.max(a);
        a_sum += a as u64;
    }
    let nf = n as f64;
    info!(
        "[DIAG] {} {} {}x{} bytes={} R({}-{})/G({}-{})/B({}-{})/A({}-{}) mean=({:.0},{:.0},{:.0},{:.0})",
        label, frame_id, width, height, data.len(),
        r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
        r_sum as f64 / nf, g_sum as f64 / nf, b_sum as f64 / nf, a_sum as f64 / nf,
    );
}

