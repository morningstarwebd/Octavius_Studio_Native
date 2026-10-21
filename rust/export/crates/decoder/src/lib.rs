use anyhow::{Context, Result};
use ner_protocol::snapshot::ExportSnapshot;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::sync::Weak;
use std::sync::Arc;
use std::time::{Duration, Instant};
use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tokio::process::Command;
use tracing::{debug, info, warn};

pub mod formats;
pub mod prefetch;
pub use formats::{
    class_for_extension, class_for_path, class_for_path_or_content, mime_for_extension,
    opens_frame_provider, DetectionSource, MediaClass,
};
pub use prefetch::{PrefetchBuffer, PrefetchProvider};
pub mod streaming;
pub use streaming::{
    set_stream_diagnosis, streaming_diagnosis_enabled, StreamOpRecord, StreamingVideoProvider,
    CAPACITY_EXHAUSTED,
};

// ─── Frame data types ────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub pts_ms: f64,
    /// True when this frame is a synthetic placeholder rather than decoded
    /// pixels.
    ///
    /// This is an EXPLICIT producer-set flag, never inferred from pixel
    /// content. The previous contract sniffed the RGBA bytes for a uniform
    /// `16` sentinel, which mistook a genuinely flat frame for a decoder
    /// failure and could not distinguish "not ready" from "corrupt". A
    /// producer that has no pixels to give says so here.
    pub synthetic: bool,
}

/// Why a frame's pixel payload cannot be used as an image.
///
/// This is a METADATA contract: the transport tells us the frame's shape and
/// the byte count it promised. A visual pixel pattern is never part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FramePayloadProblem {
    /// The frame claims a zero width.
    ZeroWidth,
    /// The frame claims a zero height.
    ZeroHeight,
    /// The frame carries no bytes at all.
    Empty,
    /// The byte count does not match `width * height * 4`.
    LengthMismatch { expected: usize, actual: usize },
}

impl std::fmt::Display for FramePayloadProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroWidth => write!(f, "frame width is zero"),
            Self::ZeroHeight => write!(f, "frame height is zero"),
            Self::Empty => write!(f, "frame carries no pixel data"),
            Self::LengthMismatch { expected, actual } => {
                write!(f, "frame carries {actual} bytes, expected {expected}")
            }
        }
    }
}

/// Bytes an RGBA8 frame of this shape must carry.
#[inline]
pub fn expected_rgba_bytes(width: u32, height: u32) -> usize {
    width as usize * height as usize * 4
}

/// Validate a frame's transport metadata. `None` means the frame is usable.
///
/// The three checks are: a positive width, a positive height, and exactly
/// `width * height * 4` bytes of RGBA8 data.
pub fn frame_payload_problem(frame: &VideoFrame) -> Option<FramePayloadProblem> {
    if frame.width == 0 {
        return Some(FramePayloadProblem::ZeroWidth);
    }
    if frame.height == 0 {
        return Some(FramePayloadProblem::ZeroHeight);
    }
    let expected = expected_rgba_bytes(frame.width, frame.height);
    if frame.data.len() != expected {
        return Some(FramePayloadProblem::LengthMismatch {
            expected,
            actual: frame.data.len(),
        });
    }
    None
}

/// True when the frame's payload is a well-formed RGBA8 image.
#[inline]
pub fn is_valid_frame(frame: &VideoFrame) -> bool {
    frame_payload_problem(frame).is_none()
}

/// True when the frame may be used AS PIXELS: it is not a synthetic
/// placeholder and its payload matches its declared shape.
///
/// This is the single admission check every consumer of a decoded frame
/// should use. It never inspects pixel content.
#[inline]
pub fn is_usable_frame(frame: &VideoFrame) -> bool {
    !frame.synthetic && frame_payload_problem(frame).is_none()
}

/// True when `frame` is a synthetic placeholder rather than decoded pixels.
///
/// Backed by the producer-set [`VideoFrame::synthetic`] flag: the transport
/// states it, the pixels are never inspected.
pub fn is_synthetic_fallback(frame: &VideoFrame) -> bool {
    frame.synthetic
}

#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub sample_rate: u32,
    pub channels: u16,
    pub data: Vec<f32>,
}

// ─── Video info ──────────────────────────────────────────────────────────────

#[derive(Debug)]
struct VideoInfo {
    width: u32,
    height: u32,
    fps: f64,
    duration_ms: f64,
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
    last_pts_ms: Option<f64>,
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
fn kill_child_tree(child: &mut std::process::Child) {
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
fn run_ffmpeg_bounded(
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
fn well_known_dirs() -> Vec<PathBuf> {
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

async fn probe_video(path: &Path) -> Result<VideoInfo> {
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
fn probe_video_sync_with_timeout(path: &Path, timeout: Duration) -> Result<VideoInfo> {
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
fn probe_last_video_pts(path: &Path, duration_ms: f64, timeout: Duration) -> Option<f64> {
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

fn parse_video_info(output: &str) -> Result<VideoInfo> {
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

fn parse_duration_ms(dur: &str) -> f64 {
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

fn is_diagnostic_enabled() -> bool {
    std::env::var("NATIVE_DIAG").is_ok()
}

fn diag_capture_rgba(data: &[u8], width: u32, height: u32, label: &str, frame_id: &str) {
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

// ─── FrameProvider trait ─────────────────────────────────────────────────────

/// Aggregate decode-stall counters for one provider (measurement only).
///
/// WHY THIS EXISTS
/// ---------------
/// `render.scene.decode` says how long the rasterizer spent inside
/// `provider.get_frame`, but not WHY. The three candidate causes have opposite
/// fixes and are indistinguishable from a total:
///
///   - the ffmpeg child is being **respawned per frame** (sequential reads not
///     covering the request) → fix the stream's coverage window;
///   - the reader is **starved** (buffer empty, waiting) → fix prefetch depth;
///   - the provider **fell back** to one-shot decode → fix the stream itself.
///
/// So this is a cumulative fold of the per-call [`streaming::StreamOpRecord`]
/// data, reachable through [`FrameProvider::stall_summary`] so a caller holding
/// `Arc<dyn FrameProvider>` needs no downcast. Every field is a counter or a
/// microsecond total; `None` means the provider has no streaming leg to measure.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DecodeStallSummary {
    /// `get_frame` calls observed while diagnosis was enabled.
    pub calls: u64,
    /// Served from the memoize cache — no stream interaction.
    pub cache_hits: u64,
    /// Served by the live child with no kill/respawn (the healthy case).
    pub covered: u64,
    /// The live child did NOT cover the request and was respawned.
    pub respawns: u64,
    /// A wait round exhausted `STREAM_READ_TIMEOUT`.
    pub timeouts: u64,
    /// The live child pushed nothing for the no-arrival cutoff mid-wait and
    /// was killed early (stalled, not slow — see `NO_ARRIVAL_CUTOFF`).
    pub stall_cutoffs: u64,
    /// Served through the single-frame fallback path.
    pub fallbacks: u64,
    /// Served through the known-dead-tail short-circuit (no spawn, no wait —
    /// the dead-tail memo already covered the request). A climbing count with
    /// flat timeouts/stall-cutoffs means the memo is absorbing a dead region
    /// as designed; timeouts climbing alongside it means tails are being
    /// discovered faster than memoized.
    pub tail_skips: u64,
    /// Cumulative `kill_child_tree` wall time.
    pub kill_us: u64,
    /// Cumulative `spawn_stream` wall time.
    pub spawn_us: u64,
    /// Cumulative time parked in the buffer-wait loop.
    pub wait_us: u64,
    /// Worst single `get_frame` wall time observed.
    pub max_total_us: u64,
}

/// The live-stream state of one frame provider, readable through
/// [`FrameProvider::stream_diagnostics`] without a downcast.
///
/// WHY IT EXISTS
/// -------------
/// A media node that could not get its frame used to report only THAT it
/// missed. The terminal then showed "media-not-ready" and left the reader
/// to guess whether the decoder was dead, starved, mis-positioned, or
/// simply had no window for that source position. This snapshot answers the
/// "why" with numbers, so the log line can name the cause instead of the
/// symptom.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamDiagnostics {
    /// Live source windows this provider currently holds.
    pub live_windows: usize,
    /// Requests DEFERRED because the window pool was full.
    pub capacity_deferrals: u64,
    /// Windows RECYCLED (re-opened for another position) to rescue a request
    /// the full pool could not serve.
    pub recycled_windows: u64,
    /// How often the ffmpeg child was (re)spawned.
    pub restarts: u64,
    /// Live peeks that served a frame.
    pub try_hits: u64,
    /// Live peeks that could not serve a frame.
    pub try_misses: u64,
    /// The most recent peek-miss reason, as a short stable token
    /// (`stream-not-covering`, `buffer-empty`, `dead-tail-unmemoized`).
    pub last_miss_reason: String,
}

/// Marker text for preview-generation cancellation errors.
///
/// A provider whose installed cancel flag is set (the worker already targets
/// a newer frame, a seek superseded this request) must fail FAST with this
/// error instead of burning decode timeouts — and, crucially, callers must
/// NOT record it as a decode failure. One canonical text (built only by
/// [`preview_cancel_error`], matched only by [`is_preview_cancel_error`]) so
/// the two sides cannot drift apart.
pub const PREVIEW_CANCEL_MESSAGE: &str =
    "stream wait cancelled: preview generation superseded mid-wait";

/// Build the canonical preview-cancellation error.
pub fn preview_cancel_error() -> anyhow::Error {
    anyhow::anyhow!(PREVIEW_CANCEL_MESSAGE)
}

/// True when `e` (possibly wrapped in `.context()`) is a preview-generation
/// cancellation rather than a genuine decode failure. Scans the full chain
/// because providers add context between raising and returning.
pub fn is_preview_cancel_error(e: &anyhow::Error) -> bool {
    e.chain()
        .any(|cause| cause.to_string().contains(PREVIEW_CANCEL_MESSAGE))
}

pub trait FrameProvider: Send + Sync {
    fn dimensions(&self) -> (u32, u32);
    fn get_frame(&self, time_ms: f64) -> Result<VideoFrame>;
    fn duration_ms(&self) -> f64 {
        0.0
    }
    fn fps(&self) -> f64 {
        0.0
    }

    /// Streaming stall counters, when this provider has a streaming leg.
    ///
    /// Diagnostic only, and cumulative since process start. The default is
    /// `None` so a provider with no stream (an image, a one-shot decoder)
    /// answers honestly instead of reporting zeroes that look like a healthy
    /// stream.
    fn stall_summary(&self) -> Option<DecodeStallSummary> {
        None
    }

    /// Non-blocking peek for live playback: the frame for `time_ms` iff it
    /// can be served WITHOUT waiting on decode, running a fallback decode,
    /// blocking on stream setup, spawning or killing a decoder child, or
    /// blocking on any lock held across a slow operation. `None` means "not
    /// available right now" — the caller must hold its last frame and retry
    /// on the next tick, never block the render worker.
    ///
    /// Spawning, killing, repositioning, and end-of-stream discovery belong
    /// in [`FrameProvider::prime_for`], which runs on the background warmer
    /// thread. A peek that spawns synchronously is a blocking decode with a
    /// non-blocking name — the exact failure this contract exists to prevent.
    ///
    /// The default has no buffer to peek (a one-shot decoder), so it honestly
    /// answers `None` and the caller falls back to
    /// [`FrameProvider::get_frame`]. Object-safe: no generics, `&self`
    /// receiver, so it dispatches through `Arc<dyn FrameProvider>` with no
    /// downcast. Implementations must return immediately.
    fn try_get_frame(&self, _time_ms: f64) -> Option<VideoFrame> {
        None
    }

    /// Non-blocking peek for a NAMED consumer — the clip's own provider key
    /// (`{src}\u{1}{clip_id}`).
    ///
    /// A provider that holds source windows for more than one clip must not
    /// let one clip read another clip's window: that window may sit at a
    /// different source timestamp, and the renderer would publish the wrong
    /// picture. The default delegates to [`FrameProvider::try_get_frame`],
    /// which is correct for every provider that serves one position at a
    /// time.
    fn try_get_frame_for(&self, _consumer: &str, time_ms: f64) -> Option<VideoFrame> {
        self.try_get_frame(time_ms)
    }

    /// Off-loop decode priming for live playback: make a future `time_ms`
    /// cheaper to serve WITHOUT consuming anything the live tick still needs.
    /// Runs on the background warmer thread, which has no frame budget, so
    /// bounded blocking (spawn, EOS discovery) is allowed here — with two
    /// hard rules:
    ///
    /// 1. Never pop, discard, or otherwise consume buffered frames another
    ///    tick may still read. The live tick consumes in order; a primer that
    ///    drop-lates the buffer ahead of it starves the very path it warms.
    /// 2. Never hold a lock the live peek path also takes across a slow
    ///    operation, or the peek blocks on the primer through the mutex.
    ///
    /// The default performs a plain blocking fetch and discards it, which is
    /// correct for stateless providers (images, synthetics, test fakes) and
    /// must be overridden by any provider with shared stream state.
    fn prime_for(&self, time_ms: f64) {
        let _ = self.get_frame(time_ms);
    }

    /// Off-loop priming for a NAMED consumer — the clip's own provider key.
    ///
    /// The consumer's own source window is opened (or repositioned) for it;
    /// no other consumer's window is touched. This is what lets two clips of
    /// the same file that are live at the same instant each hold their own
    /// source position without stealing each other's cursor.
    ///
    /// The default delegates to [`FrameProvider::prime_for`].
    fn prime_for_consumer(&self, _consumer: &str, time_ms: f64) {
        self.prime_for(time_ms);
    }

    /// The transport frame index the NEXT request belongs to.
    ///
    /// The shell installs it before every render, so a provider-side log
    /// line (a peek miss, a tail resolution, a prime) can be joined with the
    /// shell's own line for the same frame. Without it the decoder's lines
    /// carry a WORKER tick counter while the shell's carry the transport's
    /// frame index — two different numbers, so the two logs cannot be read
    /// as one story.
    ///
    /// `None` for a provider nobody installed a frame index on.
    fn frame_context(&self) -> Option<u64> {
        None
    }

    /// Install the transport frame index of the frame being rendered.
    ///
    /// The default does nothing; a provider that logs needs it.
    fn note_frame_index(&self, _frame_index: u64) {}

    /// The provider's live-stream state, when it has one.    ///
    /// Diagnostic only. A caller that missed a frame asks the provider WHY
    /// (`last_miss_reason`) and what the pool looked like
    /// (`live_windows`, `capacity_deferrals`, `recycled_windows`), so the
    /// terminal can name the cause instead of only the symptom.
    ///
    /// The default is `None` so a provider with no stream (an image, a
    /// one-shot decoder, a test fake) answers honestly instead of reporting
    /// zeroes that look like a healthy stream.
    fn stream_diagnostics(&self) -> Option<StreamDiagnostics> {
        None
    }

    /// Correlated live-tick identifier for Task-1 tracing: the render worker
    /// stores its per-tick counter here once per tick so every provider-side
    /// log (peek miss, prime spawn, stall record) carries the same tick the
    /// worker, render graph, and Media node log. Default: ignored (most
    /// providers never log). Object-safe (`u64` by value, no generics).
    fn note_live_tick(&self, _tick: u64) {}

    /// Install (or clear with `None`) the current render generation's
    /// cancellation flag. A blocking provider (the streaming wait) aborts as
    /// soon as the flag is set, so one stalled source cannot freeze the
    /// render worker for the whole stream timeout — the worker is already
    /// targeting a newer frame. Default: ignored (most providers never
    /// block). Object-safe (`Arc` by value, no generics); callers scope the
    /// install tightly around the render call and clear it after, so a stale
    /// set flag can never fail unrelated later requests.
    fn set_cancel_flag(&self, _cancel: Option<Arc<AtomicBool>>) {}
}

/// True when `target_ms` sits in the source tail zone where the container
/// duration routinely overshoots the last video packet by several frames
/// (observed: 9.11 s container vs 9.0757 s last packet). Pure so the boundary
/// is unit-testable without spawning ffmpeg: requests here skip the
/// two-stage ladder rungs and the decode-from-zero last resort, resolving
/// through the direct seek plus hold-last step-back instead.
///
/// The window is three frame durations — the same horizon the decoder
/// already treated as near-end — plus any request past the last decodable
/// frame timestamp itself.
pub fn is_tail_zone(target_ms: f64, duration_ms: f64, fps: f64) -> bool {
    let frame_duration_ms = if fps > 0.0 { 1000.0 / fps } else { 33.333 };
    let max_ms = (duration_ms - frame_duration_ms).max(0.0);
    target_ms >= (duration_ms - frame_duration_ms * 3.0).max(0.0) || target_ms > max_ms
}

// ─── ImageProvider ───────────────────────────────────────────────────────────
pub struct ImageProvider {
    frame: VideoFrame,
}

impl ImageProvider {
    pub fn open(path: &Path) -> Result<Self> {
        debug!("Decoding image: {}", path.display());
        // Two decoders, in order of cost:
        //
        // 1. The `image` crate, which is in-process and fast, and covers the
        //    common stills (PNG, JPEG, WebP, GIF, BMP, TIFF, TGA, ICO, PNM...).
        // 2. ffmpeg, which covers the rest of the registry — AVIF, HEIC/HEIF,
        //    JPEG XL, PSD/PSB, EXR, Radiance HDR, DDS, QOI, PCX, SVG raster,
        //    TGA variants — and anything a future build adds to the `image`
        //    crate without a code change here.
        //
        // The second decoder is the reason every image format in
        // `formats::IMAGE_EXTENSIONS` is editable rather than "recognised but
        // dead". An unrecognised extension never fails the open outright: it
        // goes to ffmpeg, which probes the content itself.
        let img = match load_with_image_crate(path) {
            Ok(img) => img,
            Err(native_err) => {
                debug!(
                    "image crate could not decode {} ({native_err:#}); retrying via ffmpeg",
                    path.display()
                );
                load_with_ffmpeg(path).with_context(|| {
                    format!(
                        "Failed to open image: {} (in-process decoder: {native_err:#})",
                        path.display()
                    )
                })?
            }
        };
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        Ok(Self {
            frame: VideoFrame {
                width: w,
                height: h,
                data: rgba.into_raw(),
                pts_ms: 0.0,
                synthetic: false,
            },
        })
    }
}

/// First decoder: the in-process `image` crate, by extension when there is one
/// and by sniffed header when there is not.
fn load_with_image_crate(path: &Path) -> Result<image::DynamicImage> {
    if path.extension().is_some() {
        return image::open(path).map_err(anyhow::Error::from);
    }
    let format = detect_image_format(path)
        .ok_or_else(|| anyhow::anyhow!("cannot detect image format from file header"))?;
    let bytes = std::fs::read(path).map_err(anyhow::Error::from)?;
    image::load_from_memory_with_format(&bytes, format).map_err(anyhow::Error::from)
}

/// Second decoder: ask ffmpeg for one raw RGBA frame on stdout.
///
/// Raw RGBA carries no header of its own, so the geometry comes from a
/// separate ffprobe call first. Reading raw RGBA rather than transcoding to a
/// temp file keeps this single-shot, allocation-light, and free of temp-path and
/// cleanup concerns on every platform. `-f rawvideo -pix_fmt rgba` is exactly
/// what the video path already uses, so the behaviour is proven on the
/// frames-per-second path.
fn load_with_ffmpeg(path: &Path) -> Result<image::DynamicImage> {
    let ffmpeg = find_ffmpeg()?;
    let (width, height) = probe_image_dimensions(path)?;

    let expected = width as usize * height as usize * 4;
    // A still decoded at full resolution is the only thing this path produces, so
    // a wildly larger answer means ffmpeg ignored `-frames:v 1`; the cap keeps
    // that from exhausting memory.
    let hard_cap = expected.saturating_mul(4).max(1 << 20);
    let expect_bytes = expected.min(hard_cap);

    let mut child = StdCommand::new(&ffmpeg)
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-i")
        .arg(path)
        .arg("-frames:v")
        .arg("1")
        .arg("-f")
        .arg("rawvideo")
        .arg("-pix_fmt")
        .arg("rgba")
        .arg("pipe:1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| anyhow::anyhow!("failed to spawn ffmpeg for image decode: {e}"))?;

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow::anyhow!("ffmpeg produced no stdout"))?;
    let stderr = child.stderr.take();

    let mut buf: Vec<u8> = Vec::with_capacity(expect_bytes.min(64 * 1024 * 1024));
    {
        use std::io::Read;
        let _ = (&mut stdout)
            .take(hard_cap as u64)
            .read_to_end(&mut buf);
    }

    let status = child
        .wait()
        .map_err(|e| anyhow::anyhow!("failed to wait for ffmpeg image decode: {e}"))?;

    let mut stderr_text = String::new();
    if let Some(mut e) = stderr {
        use std::io::Read as _;
        let _ = e.read_to_string(&mut stderr_text);
    }

    if buf.len() < expected {
        let detail = if stderr_text.trim().is_empty() {
            format!(
                "ffmpeg returned {} of {expected} expected bytes for {width}x{height} (status {status})",
                buf.len()
            )
        } else {
            format!(
                "ffmpeg returned {} of {expected} expected bytes: {}",
                buf.len(),
                stderr_text.trim()
            )
        };
        return Err(anyhow::anyhow!(detail));
    }
    buf.truncate(expected);

    let buffer = image::RgbaImage::from_raw(width, height, buf)
        .ok_or_else(|| anyhow::anyhow!("ffmpeg returned a malformed {width}x{height} frame"))?;
    Ok(image::DynamicImage::ImageRgba8(buffer))
}

/// Read the pixel geometry of a still image with ffprobe.
///
/// Covers everything ffmpeg's image decoders accept, which is strictly more
/// than the in-process `image` crate, and it reads the container's own header
/// rather than trusting the file name — so a `.png` that is really an AVIF
/// still resolves.
fn probe_image_dimensions(path: &Path) -> Result<(u32, u32)> {
    let ffprobe = find_ffprobe()?;
    let output = StdCommand::new(&ffprobe)
        .arg("-v")
        .arg("error")
        .arg("-print_format")
        .arg("json")
        .arg("-show_streams")
        .arg("-select_streams")
        .arg("v:0")
        .arg(path)
        .output()
        .map_err(|e| anyhow::anyhow!("failed to run ffprobe on {}: {e}", path.display()))?;

    if !output.status.success() {
        return Err(anyhow::anyhow!(
            "ffprobe could not read {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| anyhow::anyhow!("ffprobe returned malformed JSON for {}: {e}", path.display()))?;

    let stream = parsed
        .get("streams")
        .and_then(|s| s.as_array())
        .and_then(|a| a.first())
        .ok_or_else(|| anyhow::anyhow!("{} has no video/image stream", path.display()))?;

    let width = stream
        .get("width")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| anyhow::anyhow!("{} reported no width", path.display()))? as u32;
    let height = stream
        .get("height")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| anyhow::anyhow!("{} reported no height", path.display()))? as u32;

    if width == 0 || height == 0 {
        return Err(anyhow::anyhow!("{} reported a {width}x{height} frame", path.display()));
    }
    Ok((width, height))
}

fn detect_image_format(path: &Path) -> Option<image::ImageFormat> {
    let mut file = std::fs::File::open(path).ok()?;
    use std::io::Read;
    let mut header = [0u8; 16];
    file.read_exact(&mut header).ok()?;

    if header.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        return Some(image::ImageFormat::Png);
    }
    if header.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(image::ImageFormat::Jpeg);
    }
    if header.starts_with(b"GIF8") {
        return Some(image::ImageFormat::Gif);
    }
    if header.starts_with(b"BM") {
        return Some(image::ImageFormat::Bmp);
    }
    if &header[0..4] == b"RIFF" && &header[8..12] == b"WEBP" {
        return Some(image::ImageFormat::WebP);
    }
    None
}

impl FrameProvider for ImageProvider {
    fn dimensions(&self) -> (u32, u32) {
        (self.frame.width, self.frame.height)
    }
    fn get_frame(&self, _time_ms: f64) -> Result<VideoFrame> {
        Ok(self.frame.clone())
    }
    /// Live playback must never hold on a still image: the pixels are fully
    /// decoded at open, so the peek is a memory clone, not a decode. Without
    /// this override the default `None` would make every live image clip an
    /// eternal underrun (frozen picture) even though the frame is free.
    fn try_get_frame(&self, _time_ms: f64) -> Option<VideoFrame> {
        Some(self.frame.clone())
    }
    /// Nothing to prime: the frame is already in memory. The default (a
    /// blocking fetch) would be harmless but pointless work per warm tick.
    fn prime_for(&self, _time_ms: f64) {}
}

// ─── VideoProvider (ffmpeg CLI) ──────────────────────────────────────────────

pub struct VideoProvider {
    width: u32,
    height: u32,
    duration_ms: f64,
    fps: f64,
    path: PathBuf,
    cache: std::sync::Mutex<HashMap<i64, VideoFrame>>,
    cache_size: usize,
    /// Current render generation's cancellation flag (weak: the shell owns
    /// it). Checked between decode rungs so a superseded request aborts
    /// before burning the next ffmpeg spawn instead of after the whole
    /// ladder. `None` (the default) decodes normally.
    cancel_flag: std::sync::Mutex<Option<Weak<AtomicBool>>>,
    /// Tail-zone requests seen (source-boundary fast path below). Read via
    /// `stall_summary` as `calls`; one-shot providers have no streaming leg,
    /// so every other field stays zero by construction.
    tail_requests: AtomicU64,
    /// Tail-zone requests resolved to a real frame (rung-1 hit or hold-last
    /// rescue). Read via `stall_summary` as `fallbacks`.
    tail_resolves: AtomicU64,
    /// EVERY ffmpeg seek spent on a tail-zone request.
    ///
    /// The honest cost of a tail: one spawn is the target (the seek lands on
    /// a frame that exists). Two means the first seek hit the container's
    /// dead zone and a second spawn had to step back to a real frame — the
    /// 341 ms / 449 ms media fetch that turned one transition frame into a
    /// 936 ms render.
    tail_attempts: AtomicU64,
    /// Lowest source timestamp at/above which decode already proved there is
    /// no frame (end-of-stream floor, per asset). Requests here return the
    /// cached final frame with zero ffmpeg spawns instead of re-running the
    /// hold-last recovery ladder on the playback-critical path. `None` until
    /// the first proven tail rescue or served hold.
    eos_from_ms: std::sync::Mutex<Option<f64>>,
    /// Last successfully decoded frame (pixels plus TRUE pts). Served
    /// verbatim for requests at/above [`Self::eos_from_ms`]; updated on every
    /// successful decode so the held frame is always the freshest real one.
    last_good: std::sync::Mutex<Option<VideoFrame>>,
    /// The media's REAL last frame (the last video packet's PTS), when the
    /// probe could establish it.
    ///
    /// The tail seek lands HERE, so it lands on a frame that exists. Without
    /// it the tail seek uses the container's estimate, which routinely
    /// overshoots the video stream's end and makes ffmpeg return zero bytes.
    last_pts_ms: Option<f64>,
}

impl VideoProvider {
    const DEFAULT_CACHE_SIZE: usize = 32;

    /// How many ffmpeg seeks this provider spent on tail-zone requests.
    ///
    /// One per tail request is the target; two means the first seek landed in
    /// the container's dead zone and a second spawn had to step back to a
    /// frame that exists — the 341 ms / 449 ms media fetch that turned one
    /// transition frame into a 936 ms render.
    pub fn tail_attempts(&self) -> u64 {
        self.tail_attempts.load(Ordering::Relaxed)
    }

    /// Remember a proven end-of-stream floor for this asset.
    ///
    /// The floor is what lets every request at/above it be served from the
    /// held final frame with ZERO ffmpeg spawns. The streaming leg knows the
    /// overshoot (it sees the raw request); the one-shot leg does not,
    /// because it is handed an already-clamped position — so the streaming
    /// leg pushes the evidence down here.
    pub fn note_eos_floor(&self, rescued_pts_ms: f64) {
        self.note_eos(rescued_pts_ms);
    }

    /// Build without probing (probe already done at open): the streaming
    /// fallback's persistent instance and unit tests share this so every
    /// construction site carries the EOS memo fields by construction.
    pub(crate) fn from_parts(
        width: u32,
        height: u32,
        duration_ms: f64,
        fps: f64,
        path: PathBuf,
    ) -> Self {
        Self::from_parts_with_last_pts(width, height, duration_ms, fps, path, None)
    }

    /// [`Self::from_parts`] with the media's real last frame.
    ///
    /// `last_pts_ms` is the last video packet's PTS: the tail seek lands on
    /// it, so the tail resolves in ONE spawn instead of a zero-byte seek plus
    /// a step-back.
    pub(crate) fn from_parts_with_last_pts(
        width: u32,
        height: u32,
        duration_ms: f64,
        fps: f64,
        path: PathBuf,
        last_pts_ms: Option<f64>,
    ) -> Self {
        Self {
            width,
            height,
            duration_ms,
            fps,
            path,
            cache: std::sync::Mutex::new(HashMap::new()),
            cache_size: Self::DEFAULT_CACHE_SIZE,
            cancel_flag: std::sync::Mutex::new(None),
            tail_requests: AtomicU64::new(0),
            tail_resolves: AtomicU64::new(0),
            tail_attempts: AtomicU64::new(0),
            eos_from_ms: std::sync::Mutex::new(None),
            last_good: std::sync::Mutex::new(None),
            last_pts_ms,
        }
    }

    pub async fn open(path: &Path) -> Result<Self> {
        let info = probe_video(path).await?;
        info!(
            "Video: {}x{} @ {:.2}fps, {:.1}s",
            info.width,
            info.height,
            info.fps,
            info.duration_ms / 1000.0
        );
        Ok(Self::from_parts_with_last_pts(
            info.width,
            info.height,
            info.duration_ms,
            info.fps,
            path.to_path_buf(),
            info.last_pts_ms,
        ))
    }

    /// Blocking constructor — the preview path's entry point.
    ///
    /// The native preview opens providers from the shell's own threads (the
    /// render loop, the Tauri command thread), where there is no async context
    /// to await in and no executor to block on. Same probe, same result as
    /// [`VideoProvider::open`]; only the wait differs. Callers cache the
    /// provider, so this spawns ffmpeg once per distinct source.
    pub fn open_blocking(path: &Path) -> Result<Self> {
        Self::open_blocking_with_timeout(path, FFMPEG_PROBE_TIMEOUT)
    }

    /// Blocking open with a caller-supplied probe budget.
    ///
    /// Carries the snapshot's remaining budget into the probe so enabling
    /// native preview can never stall on one source past the whole-snapshot
    /// deadline. Fails fast (no spawn) on a non-positive budget.
    pub fn open_blocking_with_timeout(path: &Path, timeout: Duration) -> Result<Self> {
        let info = probe_video_sync_with_timeout(path, timeout)?;
        info!(
            "Video (blocking): {}x{} @ {:.2}fps, {:.1}s",
            info.width,
            info.height,
            info.fps,
            info.duration_ms / 1000.0
        );
        Ok(Self::from_parts(
            info.width,
            info.height,
            info.duration_ms,
            info.fps,
            path.to_path_buf(),
        ))
    }

    pub fn with_cache_size(mut self, size: usize) -> Self {
        self.cache_size = size;
        self
    }

    fn decode_frame_sync(&self, target_ms: f64) -> Result<VideoFrame> {
        self.decode_frame_sync_with_timeout(target_ms, FFMPEG_DECODE_TIMEOUT)
    }

    /// True when the installed render-generation flag (if any) has been set:
    /// a newer request superseded this decode. Same weak-flag semantics as
    /// the streaming wait — a dropped flag or no flag means "decode normally".
    fn cancel_requested(&self) -> bool {
        self.cancel_flag
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .and_then(|weak| weak.upgrade())
            .is_some_and(|flag| flag.load(Ordering::Acquire))
    }

    fn frame_duration_ms(&self) -> f64 {
        if self.fps > 0.0 {
            1000.0 / self.fps
        } else {
            33.333
        }
    }

    /// Last timestamp the source can actually produce.
    ///
    /// With the probe's last-packet PTS this is the media's REAL last frame.
    /// Without it, this is a CONTAINER bound — the video stream routinely ends
    /// several frames earlier (observed 9.11 s container vs 9.0757 s last
    /// packet), so hitting it proves nothing about the stream.
    fn last_decodable_ms(&self) -> f64 {
        self.last_pts_ms
            .unwrap_or_else(|| (self.duration_ms - self.frame_duration_ms()).max(0.0))
    }

    /// The media's effective duration: the VIDEO stream's real end when the
    /// probe established it, otherwise the container's duration.
    ///
    /// Every "how close to the end are we?" question must be asked about the
    /// VIDEO, not the container: a file with a longer audio track has a
    /// container that runs on past the last picture, and asking about the
    /// container would put the whole last second of the picture into the
    /// "source tail" fast path.
    fn effective_duration_ms(&self) -> f64 {
        match self.last_pts_ms {
            Some(last) => (last + self.frame_duration_ms()).max(0.0),
            None => self.duration_ms,
        }
    }

    /// True only inside the source-boundary dead zone where a hold rescue is
    /// evidence of end-of-stream rather than a mid-file transient (same guard
    /// the streaming leg uses before memoizing a dead tail).
    fn in_eos_dead_zone(&self, requested_ms: f64) -> bool {
        requested_ms >= self.effective_duration_ms() - self.frame_duration_ms() * 7.0
    }

    /// End-of-stream fast path: a request at/above the memoized floor returns
    /// the cached final frame with zero ffmpeg spawns. `None` when this asset
    /// has no proven floor yet, or no frame has ever decoded (nothing to
    /// hold) — the caller then decodes normally.
    fn eos_cached(&self, target_ms: f64) -> Option<VideoFrame> {
        let floor = (*self
            .eos_from_ms
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()))?;
        if target_ms < floor {
            return None;
        }
        self.last_good
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Remember a proven end-of-stream floor: `rescued_pts_ms` is the older
    /// frame hold-last-frame fell back to, so the stream dies just after it.
    /// Folds with `min` — floors only shrink as more evidence arrives, never
    /// grow back over a transient.
    fn note_eos(&self, rescued_pts_ms: f64) {
        let floor = rescued_pts_ms + self.frame_duration_ms();
        let mut slot = self
            .eos_from_ms
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *slot = Some(slot.map_or(floor, |prev| prev.min(floor)));
    }

    /// Record a successful decode: refresh the held final frame, and — only
    /// when the served pixels are genuinely older than requested inside the
    /// dead zone — memoize the end-of-stream floor. A rung-1 hit at the
    /// clamped timestamp is a REAL frame there, never EOS evidence.
    fn note_success(&self, frame: &VideoFrame, requested_ms: f64) {
        *self
            .last_good
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(frame.clone());
        let tol = self.frame_duration_ms() * 0.5;
        if frame.pts_ms < requested_ms - tol && self.in_eos_dead_zone(requested_ms) {
            self.note_eos(frame.pts_ms);
        }
    }

    /// Nearest cached frame at/under `retry_ms` (hold-last ladder probe):
    /// during sequential tail playback the rescue target decoded moments
    /// earlier, so the ladder reuses it instead of re-spawning ffmpeg for the
    /// same bytes.
    fn cache_probe_at_or_before(&self, retry_ms: f64) -> Option<VideoFrame> {
        let cache = self.cache.lock().unwrap();
        cache
            .values()
            .filter(|f| f.pts_ms <= retry_ms + self.frame_duration_ms() * 0.5)
            .max_by(|a, b| {
                a.pts_ms
                    .partial_cmp(&b.pts_ms)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .cloned()
    }

    /// Decode with a caller-supplied per-attempt budget, clamped to
    /// [`FFMPEG_DECODE_TIMEOUT`].
    ///
    /// Each retry gets at most `timeout`, so the whole decode stays within
    /// `attempts × timeout` instead of hanging past the snapshot deadline.
    fn decode_frame_sync_with_timeout(
        &self,
        target_ms: f64,
        timeout: Duration,
    ) -> Result<VideoFrame> {
        let attempt_budget = timeout.min(FFMPEG_DECODE_TIMEOUT);
        let ffmpeg = find_ffmpeg()?;
        let expected = (self.width * self.height * 4) as usize;
        let duration_sec = self.duration_ms / 1000.0;

        let frame_duration_ms = if self.fps > 0.0 {
            1000.0 / self.fps
        } else {
            33.333
        };
        let max_ms = self.last_decodable_ms();
        let original_target_ms = target_ms;
        // Source-tail fast path (transition-tail stall fix): a request inside
        // the container's trailing dead zone — the container duration
        // routinely overshoots the last video packet by several frames —
        // cannot be served by seeking EARLIER input and decoding forward into
        // the same dead tail. Runs 2 and 3 do exactly that, so on this path
        // they are guaranteed zero-byte spawns on the render-critical path:
        // run the direct seek once, then step back to the last real frame.
        let tail_zone = is_tail_zone(original_target_ms, self.effective_duration_ms(), self.fps);
        let near_end = tail_zone;
        if tail_zone {
            self.tail_requests.fetch_add(1, Ordering::Relaxed);
            debug!(
                target: "native_preview",
                requested_source_ms = original_target_ms,
                clamped_ms = max_ms.min(original_target_ms),
                skipped_rungs = 2,
                "video.decode-tail-fastpath",
            );
            // Proven end-of-stream: serve the cached final frame with zero
            // ffmpeg spawns. This is what keeps a transition tail at 60 fps
            // instead of re-running the recovery ladder for every tick past
            // the last decodable frame.
            if let Some(held) = self.eos_cached(original_target_ms) {
                self.tail_resolves.fetch_add(1, Ordering::Relaxed);
                debug!(
                    target: "native_preview",
                    requested_source_ms = original_target_ms,
                    served_pts_ms = held.pts_ms,
                    "video.decode-eos-cached",
                );
                return Ok(held);
            }
        }

        // Clamp target_ms to the last decodable frame BEFORE any ffmpeg
        // invocation. Without this, ffmpeg's -ss receives a timestamp beyond
        // the source duration and returns black frames instead of the last
        // real frame.
        let target_ms = original_target_ms.min(max_ms);

        // THE TAIL SEEK POSITION — the fix for the zero-byte near-end decode.
        //
        // `max_ms` is the last timestamp the source can produce: the media's
        // REAL last frame when the probe established it, otherwise the
        // container's estimate (which routinely overshoots the video stream's
        // end — observed 9.11 s container vs 9.0757 s last packet).
        //
        // ffmpeg's `-ss T` DISCARDS every frame whose PTS is before T, so a
        // seek at the container's estimate lands 0.04 ms PAST the real last
        // packet and yields ZERO bytes — the observed "frame_too_small: 0
        // bytes" — and the ladder has to spend ANOTHER spawn stepping back
        // to a frame that exists.
        //
        // The seek position therefore depends on WHICH bound applies:
        //
        // * With the real last frame known: seek a hair BEFORE it (50 µs, so
        //   the packet's own rounding can never discard it). One spawn, and
        //   the served PTS is the media's real last frame.
        // * Without it: step back half a frame from the container's estimate,
        //   which lands inside the last frame for the usual one-frame
        //   overshoot. ffmpeg emits the first frame at or after the seek
        //   point, so the real last frame is still what comes out.
        //
        // The step applies ONLY when the request was actually clamped to the
        // end. A request inside the file seeks exactly, as before.
        let seek_ms = if tail_zone && original_target_ms >= max_ms {
            match self.last_pts_ms {
                Some(last) => (last - 0.05).max(0.0),
                None => (max_ms - frame_duration_ms * 0.5).max(0.0),
            }
        } else {
            target_ms
        };

        let time_sec = seek_ms / 1000.0;

        // Attempt 1: direct input seek (fast, works for most keyframe-aligned seeks)
        // Attempt 2: two-stage seek (0.5s earlier input + output seek forward)
        // Attempt 3: two-stage seek (2.0s earlier input + output seek forward)
        //
        // In the source tail zone only attempt 1 runs (see `tail_zone`
        // above): attempts 2-3 decode forward into the same dead tail.
        let offsets = [0.0_f64, 0.5, 2.0];
        let rung_total = if tail_zone { 1 } else { offsets.len() };

        for (attempt, offset) in offsets.iter().enumerate().take(rung_total) {
            if tail_zone {
                // EVERY seek in the tail zone is a spawn. The count is the
                // honest measure of what a tail request costs: the tail seek
                // position must land on a frame that EXISTS, or the request
                // pays for a zero-byte spawn and then a second one stepping
                // back to a real frame.
                self.tail_attempts.fetch_add(1, Ordering::Relaxed);
            }
            // Cooperative generation boundary: a superseded request must not
            // burn another (up to 15 s) ffmpeg spawn for a frame nobody will
            // display. Checked per rung — and now also INSIDE each run via
            // the flag threaded into `run_ffmpeg_bounded` — so a supersede
            // during a slow child aborts that child instead of waiting it out.
            if self.cancel_requested() {
                debug!(
                    target: "native_preview",
                    path = %self.path.display(),
                    requested_source_ms = target_ms,
                    attempt = attempt + 1,
                    "video.decode-cancelled",
                );
                return Err(preview_cancel_error());
            }
            let mut cmd = StdCommand::new(&ffmpeg);
            if *offset == 0.0 {
                // Direct input seek — current approach
                cmd.arg("-hide_banner")
                    .arg("-loglevel")
                    .arg("error")
                    .arg("-ss")
                    .arg(format!("{:.6}", time_sec))
                    .arg("-i")
                    .arg(&self.path)
                    .arg("-frames:v")
                    .arg("1")
                    .arg("-f")
                    .arg("rawvideo")
                    .arg("-pix_fmt")
                    .arg("rgba")
                    .arg("-");
            } else {
                // Two-stage seek: input seek earlier for keyframe stability,
                // then output seek forward to the exact requested timestamp.
                let early_sec = (time_sec - offset).max(0.0);
                let fwd_sec = time_sec - early_sec;
                cmd.arg("-hide_banner")
                    .arg("-loglevel")
                    .arg("error")
                    .arg("-ss")
                    .arg(format!("{:.6}", early_sec))
                    .arg("-i")
                    .arg(&self.path)
                    .arg("-ss")
                    .arg(format!("{:.6}", fwd_sec))
                    .arg("-frames:v")
                    .arg("1")
                    .arg("-f")
                    .arg("rawvideo")
                    .arg("-pix_fmt")
                    .arg("rgba")
                    .arg("-");
            }
            let attempt_t0 = Instant::now();
            let output = run_ffmpeg_bounded(&mut cmd, attempt_budget, "decode", &self.path, &|| {
                self.cancel_requested()
            })
            .context("ffmpeg decode failed")?;
            let attempt_elapsed_us = attempt_t0.elapsed().as_micros() as u64;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                warn!(
                    "[DECODE] attempt={}/{} path={} target_ms={:.2} FAILED: {}",
                    attempt + 1,
                    rung_total,
                    self.path.display(),
                    target_ms,
                    stderr.trim()
                );
                continue;
            }

            let data = output.stdout;
            if data.len() == expected {
                let frame_data = data[..expected].to_vec();
                diag_capture_rgba(
                    &frame_data,
                    self.width,
                    self.height,
                    "pre_native_decoder_output",
                    &format!("t{:.0}", target_ms),
                );
                // Phase 0 frame-identity trace (diagnostic only): which
                // attempt produced the frame, and which (possibly clamped)
                // timestamp its `pts_ms` carries.
                debug!(
                    target: "native_preview",
                    requested_source_ms = original_target_ms,
                    decoded_pts_ms = target_ms,
                    attempt = attempt + 1,
                    attempt_elapsed_us = attempt_elapsed_us,
                    "video.decode",
                );
                if tail_zone {
                    self.tail_resolves.fetch_add(1, Ordering::Relaxed);
                }
                let served = VideoFrame {
                    width: self.width,
                    height: self.height,
                    data: frame_data,
                    pts_ms: target_ms,
                    synthetic: false,
                };
                self.note_success(&served, original_target_ms);
                return Ok(served);
            }

            if data.len() < expected {
                warn!(
                    "[DECODE] attempt={}/{} path={} target_ms={:.2} frame_too_small: {} bytes (expected {})",
                    attempt + 1,
                    rung_total,
                    self.path.display(),
                    target_ms,
                    data.len(),
                    expected
                );
                continue;
            }

            // data.len() > expected: truncate to exactly one frame
            // Phase 0 frame-identity trace (diagnostic only).
            debug!(
                target: "native_preview",
                requested_source_ms = original_target_ms,
                decoded_pts_ms = target_ms,
                attempt = attempt + 1,
                attempt_elapsed_us = attempt_elapsed_us,
                data_len = data.len(),
                "video.decode-truncated",
            );
            if tail_zone {
                self.tail_resolves.fetch_add(1, Ordering::Relaxed);
            }
            let served = VideoFrame {
                width: self.width,
                height: self.height,
                data: data[..expected].to_vec(),
                pts_ms: target_ms,
                synthetic: false,
            };
            self.note_success(&served, original_target_ms);
            return Ok(served);
        }

        // All three seek strategies exhausted — step back through the last
        // decodable frames as a hold-last-frame fallback (mirrors the
        // preview's HTMLVideoElement clamp / clip_eval trim clamp, and avoids
        // returning near-black for the outgoing tail of BETWEEN transitions
        // on butt-joined clips).
        //
        // A single retry at `max_ms` is NOT enough: the container duration
        // routinely overshoots the video stream end by several frames
        // (observed: duration 9.11s, last packet pts 9.0757s — a ~35ms
        // dead-zone), so `duration - 1 frame` itself decodes to zero bytes.
        // Each step seeks to a strictly earlier, real timestamp — never a
        // fabricated frame — and the first success wins with byte-exact
        // pixels from that timestamp.
        if tail_zone {
            // Bounded: 6 input-seek spawns worst case, each failing fast past
            // EOF, and only on this near-end path. The output-seek fallback
            // below is untouched for non-dead-zone failures (FLV quirk).
            const HOLD_LAST_STEPS: usize = 6;
            for step in 1..=HOLD_LAST_STEPS {
                let retry_ms = (max_ms - frame_duration_ms * step as f64).max(0.0);
                // Another spawn (see `tail_attempts` above).
                self.tail_attempts.fetch_add(1, Ordering::Relaxed);
                if self.cancel_requested() {
                    debug!(
                        target: "native_preview",
                        path = %self.path.display(),
                        requested_source_ms = target_ms,
                        "video.decode-cancelled",
                    );
                    return Err(preview_cancel_error());
                }
                // Sequential tail playback already decoded this rescue
                // target moments earlier: reuse it instead of re-spawning
                // ffmpeg for identical bytes.
                if let Some(held) = self.cache_probe_at_or_before(retry_ms) {
                    warn!(
                        "[DECODE] path={} target_ms={:.2} near_end={} — all {} attempt(s) failed, hold-last-frame step {}/{} at {:.2}ms CACHE HIT (pts {:.2}) — holding last frame",
                        self.path.display(), target_ms, near_end, rung_total, step, HOLD_LAST_STEPS, retry_ms, held.pts_ms,
                    );
                    self.tail_resolves.fetch_add(1, Ordering::Relaxed);
                    self.note_success(&held, original_target_ms);
                    return Ok(held);
                }
                warn!(
                    "[DECODE] path={} target_ms={:.2} near_end={} — all {} attempt(s) failed, hold-last-frame step {}/{} at {:.2}",
                    self.path.display(), target_ms, near_end, rung_total, step, HOLD_LAST_STEPS, retry_ms,
                );
                let time_sec = retry_ms / 1000.0;
                let mut cmd = StdCommand::new(&ffmpeg);
                cmd.arg("-hide_banner")
                    .arg("-loglevel")
                    .arg("error")
                    .arg("-ss")
                    .arg(format!("{:.6}", time_sec))
                    .arg("-i")
                    .arg(&self.path)
                    .arg("-frames:v")
                    .arg("1")
                    .arg("-f")
                    .arg("rawvideo")
                    .arg("-pix_fmt")
                    .arg("rgba")
                    .arg("-");
                let out = run_ffmpeg_bounded(&mut cmd, attempt_budget, "decode", &self.path, &|| {
                    self.cancel_requested()
                });
                if let Ok(output) = out {
                    if output.status.success() && output.stdout.len() == expected {
                        warn!(
                            "[DECODE] path={} hold-last-frame step {} at {:.2}ms SUCCEEDED — holding last frame",
                            self.path.display(), step, retry_ms,
                        );
                        // Phase 0 frame-identity trace (diagnostic only).
                        // `pts_ms` carries the TRUE timestamp the pixels were
                        // decoded at (`retry_ms`), not the requested one: the
                        // streaming leg's hold detection (`frame.pts_ms <
                        // target - tol`) depends on the difference to memoize
                        // the dead tail, and mislabeling it as the target kept
                        // that memoization dead — every tail tick re-ran this
                        // ladder (the 647.9 ms transition frame in the
                        // 15 Oct capture).
                        debug!(
                            target: "native_preview",
                            requested_source_ms = original_target_ms,
                            decoded_pts_ms = retry_ms,
                            retry_ms = retry_ms,
                            hold_step = step,
                            "video.decode-last-frame",
                        );
                        self.tail_resolves.fetch_add(1, Ordering::Relaxed);
                        let served = VideoFrame {
                            width: self.width,
                            height: self.height,
                            data: output.stdout[..expected].to_vec(),
                            pts_ms: retry_ms,
                            synthetic: false,
                        };
                        self.note_success(&served, original_target_ms);
                        return Ok(served);
                    }
                }
            }
        }

        // Last resort: output seek with NO input seek (decode from the start
        // and drop until the target). Input seeks can make some demuxers drop
        // the video stream entirely — observed: FLV/F4V carrying an audio
        // stream returns zero video bytes on `-ss` before `-i` at ANY
        // timestamp, while `-ss` after `-i` decodes correctly. Slower (full
        // decode from 0), so it runs only after every input-seek strategy and
        // the near-end retry have failed.
        //
        // Skipped outright in the tail zone: a full-file decode for a
        // timestamp the container provably has no frame for is seconds of
        // synchronous work on the render-critical path for an answer already
        // known (fail fast; the renderer holds its last frame). Only
        // mid-file failures — where the FLV quirk above genuinely applies —
        // may pay for it.
        if !tail_zone {
            if self.cancel_requested() {
                debug!(
                    target: "native_preview",
                    path = %self.path.display(),
                    requested_source_ms = target_ms,
                    "video.decode-cancelled",
                );
                return Err(preview_cancel_error());
            }
            let mut cmd = StdCommand::new(&ffmpeg);
            cmd.arg("-hide_banner")
                .arg("-loglevel")
                .arg("error")
                .arg("-i")
                .arg(&self.path)
                .arg("-ss")
                .arg(format!("{:.6}", time_sec))
                .arg("-frames:v")
                .arg("1")
                .arg("-f")
                .arg("rawvideo")
                .arg("-pix_fmt")
                .arg("rgba")
                .arg("-");
            let attempt_t0 = Instant::now();
            match run_ffmpeg_bounded(&mut cmd, attempt_budget, "decode", &self.path, &|| {
                self.cancel_requested()
            }) {
                Ok(output) if output.status.success() && output.stdout.len() == expected => {
                    debug!(
                        target: "native_preview",
                        requested_source_ms = original_target_ms,
                        decoded_pts_ms = target_ms,
                        attempt_elapsed_us = attempt_t0.elapsed().as_micros() as u64,
                        "video.decode-output-seek",
                    );
                    return Ok(VideoFrame {
                        width: self.width,
                        height: self.height,
                        data: output.stdout[..expected].to_vec(),
                        pts_ms: target_ms,
                        synthetic: false,
                    });
                }
                Ok(output) => {
                    warn!(
                        "[DECODE] path={} target_ms={:.2} output-seek fallback failed: status={} bytes={} (expected {})",
                        self.path.display(),
                        target_ms,
                        output.status,
                        output.stdout.len(),
                        expected,
                    );
                }
                Err(e) => {
                    warn!(
                        "[DECODE] path={} target_ms={:.2} output-seek fallback error: {e:#}",
                        self.path.display(),
                        target_ms,
                    );
                }
            }
        }

        // All strategies exhausted: FAIL the frame instead of publishing
        // near-black. A failed primary frame must never become a successful
        // gray frame — the renderer records the error (clip skipped, UI keeps
        // its last frame, next valid request recovers) while a fabricated
        // `Ok` would sail through every success check as valid pixels. The
        // near-EOF hold-last retry and the output-seek fallback above already
        // cover the legitimate tail and seek-averse containers; reaching here
        // means ffmpeg has nothing decodable at this timestamp.
        tracing::error!(
            "[DECODE] path={} target_ms={:.2} (duration={:.2}s) — all decode strategies failed, failing the frame (no gray fallback)",
            self.path.display(), target_ms, duration_sec,
        );
        Err(anyhow::anyhow!(
            "[DECODE] path={} target_ms={:.2}s — ffmpeg returned no decodable frame after all strategies",
            self.path.display(),
            target_ms / 1000.0,
        ))
    }
}

impl FrameProvider for VideoProvider {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    fn duration_ms(&self) -> f64 {
        self.duration_ms
    }
    fn fps(&self) -> f64 {
        self.fps
    }

    /// Tail-zone EOF status for one-shot providers. `None` until the first
    /// tail-zone request (nothing to report yet — the `None` contract for
    /// "no data" is preserved); afterwards `calls` counts requests that
    /// entered the source-tail fast path and `fallbacks` counts the ones
    /// resolved to a real frame (direct-seek hit or hold-last rescue). Every
    /// other field is zero by construction — a one-shot provider has no
    /// streaming leg to measure, and the zeros say exactly that.
    fn stall_summary(&self) -> Option<DecodeStallSummary> {
        let requests = self.tail_requests.load(Ordering::Relaxed);
        if requests == 0 {
            return None;
        }
        Some(DecodeStallSummary {
            calls: requests,
            fallbacks: self.tail_resolves.load(Ordering::Relaxed),
            ..DecodeStallSummary::default()
        })
    }

    /// Install (or clear) the render generation's cancellation flag; the
    /// one-shot decode ladder observes it between rungs. Weak reference, so
    /// a dropped generation can never pin the flag alive — and a dead weak
    /// reference simply decodes normally.
    fn set_cancel_flag(&self, cancel: Option<Arc<AtomicBool>>) {
        *self
            .cancel_flag
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) =
            cancel.map(|flag| Arc::downgrade(&flag));
    }

    fn get_frame(&self, time_ms: f64) -> Result<VideoFrame> {
        let frame_idx = (time_ms * self.fps / 1000.0).round() as i64;
        // Phase 0 frame-identity trace (diagnostic only): requested source
        // time → quantized cache key. No behavior change.
        debug!(
            target: "native_preview",
            requested_source_ms = time_ms,
            requested_frame_idx = frame_idx,
            provider_fps = self.fps,
            "video.request",
        );
        {
            let cache = self.cache.lock().unwrap();
            if let Some(cached) = cache.get(&frame_idx) {
                debug!(
                    target: "native_preview",
                    requested_source_ms = time_ms,
                    requested_frame_idx = frame_idx,
                    decoded_pts_ms = cached.pts_ms,
                    "video.cache-hit",
                );
                return Ok(cached.clone());
            }
        }
        // Diagnostic only: wall time of the ffmpeg decode (cache misses only).
        let decode_t0 = Instant::now();
        let frame = self.decode_frame_sync(time_ms)?;
        debug!(
            target: "native_preview",
            requested_source_ms = time_ms,
            requested_frame_idx = frame_idx,
            decoded_pts_ms = frame.pts_ms,
            data_len = frame.data.len(),
            decode_elapsed_us = decode_t0.elapsed().as_micros() as u64,
            "video.decode-result",
        );
        {
            let mut cache = self.cache.lock().unwrap();
            if cache.len() >= self.cache_size {
                if let Some(min_key) = cache.keys().min().copied() {
                    cache.remove(&min_key);
                }
            }
            cache.insert(frame_idx, frame.clone());
        }
        Ok(frame)
    }
}

// ─── AudioProvider (symphonia, with an ffmpeg fallback) ──────────────────────

pub struct AudioProvider {
    decoded: DecodedAudio,
}

impl AudioProvider {
    pub fn open(path: &Path) -> Result<Self> {
        info!("Decoding audio: {}", path.display());
        // symphonia is in-process and fast, and it covers WAV, AIFF, FLAC, MP3,
        // AAC, MP4/M4A, Ogg (Vorbis/Opus/FLAC/Speex) and Musepack. It does NOT
        // carry demuxers or decoders for ASF/WMA, Dolby AC-3/E-AC-3, DTS,
        // TrueHD, AMR, Monkey's Audio, Sun AU or MIDI — all of which are in the
        // format registry and all of which ffmpeg reads. So symphonia is the
        // fast path and ffmpeg is the general path, exactly as the image decoder
        // is layered. Neither is a gate.
        match Self::open_symphonia(path) {
            Ok(provider) => Ok(provider),
            Err(symphonia_err) => {
                debug!(
                    "symphonia could not decode {} ({symphonia_err:#}); retrying via ffmpeg",
                    path.display()
                );
                let decoded = decode_audio_via_ffmpeg(path).with_context(|| {
                    format!(
                        "Failed to open audio: {} (in-process decoder: {symphonia_err:#})",
                        path.display()
                    )
                })?;
                Ok(Self { decoded })
            }
        }
    }

    fn open_symphonia(path: &Path) -> Result<Self> {
        let file = std::fs::File::open(path)
            .with_context(|| format!("Failed to open audio: {}", path.display()))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .context("Failed to probe audio format")?;
        let mut format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.sample_rate.is_some())
            .context("No audio track found")?;
        let codec_params = track.codec_params.clone();
        let sample_rate = codec_params.sample_rate.unwrap_or(48000);
        let channels = codec_params.channels.map(|c| c.count() as u16).unwrap_or(2);
        let mut decoder: Box<dyn Decoder> = symphonia::default::get_codecs()
            .make(&codec_params, &DecoderOptions::default())
            .context("Failed to create audio decoder")?;
        let mut all_samples: Vec<f32> = Vec::new();

        loop {
            let packet = match format.next_packet() {
                Ok(p) => p,
                Err(symphonia::core::errors::Error::IoError(ref e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    break
                }
                Err(e) => {
                    warn!("Audio read error: {}", e);
                    break;
                }
            };
            match decoder.decode(&packet) {
                Ok(audio_buf) => extract_samples(&audio_buf, &mut all_samples),
                Err(e) => {
                    warn!("Audio decode error: {}", e);
                }
            }
        }

        let duration_secs = all_samples.len() as f64 / (sample_rate as f64 * channels as f64);
        info!(
            "Audio decoded: {}Hz, {}ch, {:.1}s",
            sample_rate, channels, duration_secs
        );
        Ok(Self {
            decoded: DecodedAudio {
                sample_rate,
                channels,
                data: all_samples,
            },
        })
    }

    pub fn decoded(&self) -> &DecodedAudio {
        &self.decoded
    }
}

/// Decode any audio file ffmpeg can read into interleaved `f32` PCM.
///
/// This is the general audio decoder, used as the fallback when symphonia
/// cannot handle the container or codec. It is what makes the whole audio
/// registry editable rather than "recognised but silent":
///
/// - ffmpeg's container set covers ASF (`.wma`), Matroska, MPEG-TS, MXF, MP4,
///   Ogg, FLV, VOB and every other container in `formats::AUDIO_EXTENSIONS`.
/// - ffmpeg's decoder set covers AC-3, E-AC-3, DTS, TrueHD, WMA Pro/Lossless,
///   AMR, A-law, mu-law, PCM variants and every lossless codec in the registry.
///
/// Audio is decoded to `f32le` on stdout rather than through a temp file, which
/// keeps this single-shot with no temp-path or cleanup concerns, and `-vn`
/// guarantees only the audio stream is taken even for files that also carry a
/// picture track.
pub fn decode_audio_via_ffmpeg(path: &Path) -> Result<DecodedAudio> {
    let ffmpeg = find_ffmpeg()?;

    // Geometry first: raw PCM carries no header, so the sample rate and channel
    // count have to come from the container's own header.
    let (sample_rate, channels) = probe_audio_geometry(path)?;

    let mut child = StdCommand::new(&ffmpeg)
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-i")
        .arg(path)
        .arg("-vn")
        .arg("-f")
        .arg("f32le")
        .arg("-acodec")
        .arg("pcm_f32le")
        .arg("pipe:1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| anyhow::anyhow!("failed to spawn ffmpeg for audio decode: {e}"))?;

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow::anyhow!("ffmpeg produced no stdout"))?;
    let stderr = child.stderr.take();

    let mut raw: Vec<u8> = Vec::new();
    {
        use std::io::Read;
        let _ = (&mut stdout).take(4 * 1024 * 1024 * 1024u64).read_to_end(&mut raw);
    }

    let status = child
        .wait()
        .map_err(|e| anyhow::anyhow!("failed to wait for ffmpeg audio decode: {e}"))?;

    let mut stderr_text = String::new();
    if let Some(mut e) = stderr {
        use std::io::Read as _;
        let _ = e.read_to_string(&mut stderr_text);
    }

    let frame_bytes = std::mem::size_of::<f32>();
    if raw.len() < frame_bytes {
        let detail = if stderr_text.trim().is_empty() {
            format!("ffmpeg produced no audio samples (status {status})")
        } else {
            format!("ffmpeg produced no audio samples: {}", stderr_text.trim())
        };
        return Err(anyhow::anyhow!(detail));
    }
    // Drop a trailing partial sample rather than reading past the buffer.
    let usable = raw.len() - (raw.len() % frame_bytes);
    let samples: Vec<f32> = raw[..usable]
        .chunks_exact(frame_bytes)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();

    let duration_secs = samples.len() as f64 / (sample_rate as f64 * channels as f64);
    info!(
        "Audio decoded via ffmpeg: {}Hz, {}ch, {:.1}s",
        sample_rate, channels, duration_secs
    );
    Ok(DecodedAudio {
        sample_rate,
        channels,
        data: samples,
    })
}

/// Read an audio stream's sample rate and channel count with ffprobe.
///
/// Falls back to the container's first stream, and to 48 kHz stereo when even
/// that is absent, because the resampler downstream can fix a rate but cannot
/// invent a channel count.
fn probe_audio_geometry(path: &Path) -> Result<(u32, u16)> {
    let ffprobe = find_ffprobe()?;
    let output = StdCommand::new(&ffprobe)
        .arg("-v")
        .arg("error")
        .arg("-print_format")
        .arg("json")
        .arg("-show_streams")
        .arg("-select_streams")
        .arg("a:0")
        .arg(path)
        .output()
        .map_err(|e| anyhow::anyhow!("failed to run ffprobe on {}: {e}", path.display()))?;

    if !output.status.success() {
        return Err(anyhow::anyhow!(
            "ffprobe found no audio stream in {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| anyhow::anyhow!("ffprobe returned malformed JSON for {}: {e}", path.display()))?;

    let stream = parsed
        .get("streams")
        .and_then(|s| s.as_array())
        .and_then(|a| a.first())
        .ok_or_else(|| anyhow::anyhow!("{} has no audio stream", path.display()))?;

    let sample_rate = stream
        .get("sample_rate")
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|r| *r > 0)
        .unwrap_or(48000);
    let channels = stream
        .get("channels")
        .and_then(serde_json::Value::as_u64)
        .filter(|c| *c > 0)
        .unwrap_or(2) as u16;

    Ok((sample_rate, channels))
}

fn extract_samples(audio_buf: &AudioBufferRef, out: &mut Vec<f32>) {
    match audio_buf {
        AudioBufferRef::F32(buf) => {
            let ch_count = buf.spec().channels.count();
            let frames = buf.frames();
            for f in 0..frames {
                for ch in 0..ch_count {
                    out.push(buf.chan(ch)[f]);
                }
            }
        }
        AudioBufferRef::F64(buf) => {
            let ch_count = buf.spec().channels.count();
            let frames = buf.frames();
            for f in 0..frames {
                for ch in 0..ch_count {
                    out.push(buf.chan(ch)[f] as f32);
                }
            }
        }
        AudioBufferRef::S32(buf) => {
            let ch_count = buf.spec().channels.count();
            let frames = buf.frames();
            for f in 0..frames {
                for ch in 0..ch_count {
                    out.push(buf.chan(ch)[f] as f32 / i32::MAX as f32);
                }
            }
        }
        AudioBufferRef::S16(buf) => {
            let ch_count = buf.spec().channels.count();
            let frames = buf.frames();
            for f in 0..frames {
                for ch in 0..ch_count {
                    out.push(buf.chan(ch)[f] as f32 / i16::MAX as f32);
                }
            }
        }
        _ => {
            warn!("Unsupported audio format");
        }
    }
}

// ─── Canonical media-source resolution ───────────────────────────────────────
//
// One `details.src` string (+ optional `details.nativePath`) → one real file.
// This is the export runtime's equivalent of the preview's
// `octavius_media::resolve_clip_media`: every native consumer (video
// providers, audio mixer, thumbnail reads) must agree about the same
// project, or a clip can render but stay silent — or play but render black.
//
// Resolution order:
// 1. `nativePath` — the shell's own record of the stored file. Absolute,
//    needs no URL decoding, tried first.
// 2. Tauri asset-protocol URLs (`http(s)://asset.localhost/…`,
//    `asset://localhost/…`) — what native import writes into `details.src`.
// 3. `runtime://sha256:` content-addressed assets, with extension probing.
// 4. Plain `file://` URLs.
// 5. Paths: absolute as-is, relative against `assets_dir` (the export
//    equivalent of the preview's relative-`src` base).
// 6. The reference's bare file name inside `assets_dir` — the last resort
//    for a stored asset whose URL lost its path upstream.
//
// Anything else (notably `blob:`) is honestly unresolvable: `None`, never a
// fabricated path.

/// Decode a Tauri asset-protocol URL back to the file it points at.
fn decode_asset_url(src: &str) -> Option<PathBuf> {
    for prefix in [
        "http://asset.localhost/",
        "https://asset.localhost/",
        "asset://localhost/",
    ] {
        if let Some(rest) = src.strip_prefix(prefix) {
            // The query/fragment is protocol scope, never part of the path.
            let without_query = rest.split(['?', '#']).next().unwrap_or(rest);
            let decoded = percent_decode(without_query);
            return Some(normalize_decoded_path(&decoded));
        }
    }
    None
}

/// Percent-decode a URL path segment (`%5C` → `\`, `%20` → ` `).
/// Total: a malformed escape passes through verbatim — the caller's contract
/// is "the best path you can", and existence is checked by the caller.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Tidy a decoded URL path: on Windows an asset URL decodes to `/C:/x/y`
/// when the encoder kept a leading slash, which must be dropped before a
/// drive letter for the path to be usable.
fn normalize_decoded_path(decoded: &str) -> PathBuf {
    let trimmed = decoded.trim_start_matches(['/', '\\']);
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        return PathBuf::from(trimmed);
    }
    if decoded.starts_with('/') && !trimmed.is_empty() {
        return PathBuf::from(format!("/{trimmed}"));
    }
    PathBuf::from(trimmed)
}

/// The trailing file name of a media reference, query/fragment stripped.
fn reference_file_name(src: &str) -> Option<String> {
    let without_query = src.split(['?', '#']).next().unwrap_or(src);
    let decoded = percent_decode(without_query);
    let name = decoded
        .rsplit(['/', '\\'])
        .find(|segment| !segment.is_empty())?;
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn probe_runtime_path(assets_dir: &Path, hash: &str) -> Option<PathBuf> {
    let bare = assets_dir.join(hash);
    if bare.is_file() {
        return Some(bare);
    }
    for ext in formats::all_extensions() {
        let with_ext = assets_dir.join(format!("{hash}.{ext}"));
        if with_ext.is_file() {
            return Some(with_ext);
        }
    }
    None
}

/// Resolve one media reference to a real file on disk.
///
/// `native_path` is the clip's `details.nativePath` when present; `src` is
/// `details.src`; `assets_dir` is the fallback base for relative references.
/// Returns `None` when nothing names an existing file — the caller must fail
/// loudly (export) or degrade explicitly (preview), never invent pixels.
pub fn resolve_media_path(
    src: &str,
    native_path: Option<&str>,
    assets_dir: &Path,
) -> Option<PathBuf> {
    // 1. The shell's own record wins outright.
    if let Some(candidate) = native_path.map(str::trim).filter(|s| !s.is_empty()) {
        let path = PathBuf::from(candidate);
        if path.is_file() {
            return Some(path);
        }
        // A dead nativePath names a moved/deleted file — that is a different
        // problem from a bad URL, so do NOT silently downgrade to `src`.
        return None;
    }

    let trimmed = src.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 2. Tauri asset protocol (what native import writes into `src`).
    if let Some(candidate) = decode_asset_url(trimmed) {
        if candidate.is_file() {
            return Some(candidate);
        }
        // Fall through to the basename rescue before giving up: a scope or
        // token failure upstream can mangle the URL path while the stored
        // file itself is intact.
    }

    // 3. Content-addressed export-runtime assets.
    if let Some(hash) = trimmed.strip_prefix("runtime://sha256:") {
        return probe_runtime_path(assets_dir, hash);
    }

    // 4. Plain file URL.
    if let Some(rest) = trimmed.strip_prefix("file://") {
        let candidate = normalize_decoded_path(&percent_decode(rest));
        if candidate.is_file() {
            return Some(candidate);
        }
        return None;
    }

    // 5. A path already: absolute as-is, relative against the assets dir.
    // `blob:` and other webview-only schemes land here and correctly fail.
    let as_path = PathBuf::from(trimmed);
    let candidate = if as_path.is_absolute() {
        as_path
    } else {
        assets_dir.join(&as_path)
    };
    if candidate.is_file() {
        return Some(candidate);
    }

    // 6. Last resort: the bare file name inside the assets dir.
    if let Some(name) = reference_file_name(trimmed) {
        let candidate = assets_dir.join(&name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

// ─── AssetStore ──────────────────────────────────────────────────────────────

pub struct AssetStore {
    assets_dir: PathBuf,
    resolved_paths: HashMap<String, PathBuf>,
    providers: HashMap<String, Arc<dyn FrameProvider>>,
}

impl AssetStore {
    pub fn new(assets_dir: PathBuf) -> Self {
        Self {
            assets_dir,
            resolved_paths: HashMap::new(),
            providers: HashMap::new(),
        }
    }

    pub fn resolve_path(&self, src: &str) -> Option<PathBuf> {
        if let Some(p) = self.resolved_paths.get(src) {
            return Some(p.clone());
        }
        // One interpretation shared by video providers, audio reads and the
        // preloader below — see `resolve_media_path`. In particular this now
        // understands the Tauri asset-protocol URLs native import writes into
        // `details.src`, which previously resolved to `None` here and rendered
        // every natively-imported clip as transparent export footage.
        resolve_media_path(src, None, &self.assets_dir)
    }

    pub async fn get_provider(&mut self, src: &str) -> Result<Arc<dyn FrameProvider>> {
        if let Some(p) = self.providers.get(src) {
            tracing::info!("[ASSET_PROVIDER] uri={} lookup=true cached=true", src);
            return Ok(p.clone());
        }
        let provider = self.open_provider(src).await?;
        self.providers.insert(src.to_string(), provider.clone());
        Ok(provider)
    }

    /// Open a NEW provider instance for `src`, bypassing the per-source cache.
    ///
    /// The cache holds ONE provider per source. Two clips of the same file
    /// that CONFLICT — they can be live at the same instant and need
    /// different source positions — must not share a decoder cursor, so the
    /// second cursor needs its OWN instance. Sharing one is the failure mode
    /// where each clip's fetch moves the other's cursor and a frame is
    /// published from the wrong source timestamp.
    ///
    /// The allocation itself lives in `ner_evaluation::cursor_slots`, so the
    /// desktop preview and the export cannot disagree about which clips
    /// conflict.
    pub async fn open_provider(&mut self, src: &str) -> Result<Arc<dyn FrameProvider>> {
        let resolved = self.resolve_path(src);
        match &resolved {
            Some(path) => {
                let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
                tracing::info!(
                    "[ASSET_PROVIDER] uri={} lookup=true resolved={:?} exists=true size={}",
                    src,
                    path,
                    size
                );
            }
            None => {
                tracing::warn!(
                    "[ASSET_PROVIDER] uri={} lookup=true resolved=None exists=false",
                    src
                );
            }
        }
        let path = resolved.ok_or_else(|| anyhow::anyhow!("Asset not found: {}", src))?;
        let (class, detected_by) = formats::class_for_path_or_content(&path);
        // An extension decides only WHICH decoder to try first. Anything that is
        // not a still picture goes to the video stack, which is ffmpeg and
        // therefore decodes every container in the registry — `ts`, `mxf`,
        // `flv`, `wmv`, `asf`, `vob`, `ogv`, `dv`, `3gp`, `y4m` and anything a
        // future ffmpeg adds. There is deliberately no rejection arm left: an
        // unrecognised file is one ffmpeg error message instead of a hardcoded
        // list that would have to be edited every time a format is added.
        let provider: Arc<dyn FrameProvider> = match class {
            MediaClass::Image => Arc::new(ImageProvider::open(&path)?),
            _ => Arc::new(VideoProvider::open(&path).await?),
        };
        tracing::info!(
            "[ASSET_PROVIDER] uri={} provider_created=true class={} detected_by={}",
            src,
            class.as_str(),
            detected_by.as_str()
        );
        Ok(provider)
    }

    pub fn get_audio_provider(&self, src: &str) -> Result<AudioProvider> {
        let path = self
            .resolve_path(src)
            .ok_or_else(|| anyhow::anyhow!("Audio asset not found: {}", src))?;
        AudioProvider::open(&path)
    }

    pub fn has_asset(&self, src: &str) -> bool {
        self.resolve_path(src).is_some()
    }

    pub fn preload_paths(&mut self, snapshot: &ExportSnapshot) {
        for clip in &snapshot.clips {
            let Some(src) = clip.details.get("src").and_then(|s| s.as_str()) else {
                continue;
            };
            // `nativePath` is the shell's canonical record and wins outright:
            // the resolver must never need URL decoding when it already holds
            // a real path (and must not downgrade a dead one to `src`).
            let native = clip
                .details
                .get("nativePath")
                .or_else(|| clip.details.get("native_path"))
                .and_then(|v| v.as_str());
            if let Some(p) = resolve_media_path(src, native, &self.assets_dir) {
                self.resolved_paths.insert(src.to_string(), p);
            }
        }
    }
}

impl Default for AssetStore {
    fn default() -> Self {
        Self::new(PathBuf::from("."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_flag_is_producer_declared_not_pixel_inferred() {
        // The synthetic signal is EXPLICIT: the producer sets the flag. A
        // uniformly-16 frame is a legitimate image unless the producer says
        // otherwise — pixel content is never the transport status code.
        let gray = VideoFrame {
            width: 2,
            height: 2,
            data: vec![16u8; 16],
            pts_ms: 0.0,
            synthetic: false,
        };
        assert!(!is_synthetic_fallback(&gray));
        assert!(is_valid_frame(&gray));
        assert!(is_usable_frame(&gray));

        let flagged = VideoFrame {
            width: 2,
            height: 2,
            data: vec![16u8; 16],
            pts_ms: 0.0,
            synthetic: true,
        };
        assert!(is_synthetic_fallback(&flagged));
        assert!(!is_usable_frame(&flagged));
    }

    #[test]
    fn frame_payload_validation_uses_metadata_not_pixels() {
        // Zero dimensions.
        assert_eq!(
            frame_payload_problem(&VideoFrame {
                width: 0,
                height: 2,
                data: vec![0u8; 16],
                pts_ms: 0.0,
                synthetic: false,
            }),
            Some(FramePayloadProblem::ZeroWidth)
        );
        assert_eq!(
            frame_payload_problem(&VideoFrame {
                width: 2,
                height: 0,
                data: vec![0u8; 16],
                pts_ms: 0.0,
                synthetic: false,
            }),
            Some(FramePayloadProblem::ZeroHeight)
        );
        // Short buffer.
        assert_eq!(
            frame_payload_problem(&VideoFrame {
                width: 2,
                height: 2,
                data: vec![0u8; 15],
                pts_ms: 0.0,
                synthetic: false,
            }),
            Some(FramePayloadProblem::LengthMismatch {
                expected: 16,
                actual: 15
            })
        );
        // Long buffer.
        assert_eq!(
            frame_payload_problem(&VideoFrame {
                width: 2,
                height: 2,
                data: vec![0u8; 17],
                pts_ms: 0.0,
                synthetic: false,
            }),
            Some(FramePayloadProblem::LengthMismatch {
                expected: 16,
                actual: 17
            })
        );
        // Exactly-sized payload is valid whatever the pixels are.
        assert!(is_valid_frame(&VideoFrame {
            width: 2,
            height: 2,
            data: vec![16u8; 16],
            pts_ms: 0.0,
            synthetic: false,
        }));
        assert_eq!(expected_rgba_bytes(1920, 1080), 8_294_400);
    }

    #[test]
    fn preview_cancel_error_survives_context_and_is_detected() {
        // The sentinel is the contract between providers (raise) and the
        // renderer (recognize): it must survive `.context()` wrapping, and
        // genuine failures — including lookalike text — must not match.
        assert!(is_preview_cancel_error(&preview_cancel_error()));
        let wrapped = Err::<(), _>(preview_cancel_error())
            .context("decode rung 2")
            .unwrap_err();
        assert!(
            is_preview_cancel_error(&wrapped),
            "context wrapping must not hide cancellation"
        );
        let genuine =
            anyhow::anyhow!("[DECODE] ffmpeg returned no decodable frame after all strategies");
        assert!(!is_preview_cancel_error(&genuine));
        let lookalike = anyhow::anyhow!("preview generation superseded mid-decode");
        assert!(
            !is_preview_cancel_error(&lookalike),
            "only the full canonical text matches, not fragments"
        );
    }

    #[test]
    fn video_provider_cancel_flag_protocol_installs_and_clears() {
        // Same weak-flag semantics as the streaming wait: install observes a
        // live set flag, clearing (or a dropped flag) decodes normally. Built
        // literally — no probe, no ffmpeg — so the mechanics stay fast and
        // environment-independent.
        let provider = VideoProvider::from_parts(
            2,
            2,
            1000.0,
            30.0,
            PathBuf::from("x.mp4"),
        );
        assert!(!provider.cancel_requested());
        let flag = Arc::new(AtomicBool::new(false));
        provider.set_cancel_flag(Some(flag.clone()));
        assert!(!provider.cancel_requested(), "unset flag waits normally");
        flag.store(true, Ordering::Release);
        assert!(provider.cancel_requested(), "set flag must abort between rungs");
        provider.set_cancel_flag(None);
        assert!(!provider.cancel_requested(), "clearing restores normal decode");
        // A dropped generation: only the weak reference remains, so the
        // upgrade fails and the decode proceeds normally.
        let doomed = Arc::new(AtomicBool::new(true));
        provider.set_cancel_flag(Some(doomed));
        assert!(
            !provider.cancel_requested(),
            "a dead weak flag must never abort"
        );
    }

    #[test]
    fn tail_zone_covers_the_field_log_dead_zone_and_only_it() {
        // Field evidence: ~9.11 s container, last video packet at 9.0757 s,
        // request at 9076.63 ms burned three guaranteed-zero rungs plus the
        // from-zero last resort. At 30 fps the zone must contain it while
        // leaving healthy mid-file timestamps on the full ladder.
        let duration = 9110.0;
        let fps = 30.0;
        assert!(
            is_tail_zone(9076.63, duration, fps),
            "the evidenced failing request must fast-path"
        );
        assert!(
            is_tail_zone(9043.27, duration, fps),
            "the hold-last rescue point is inside the same zone"
        );
        assert!(
            !is_tail_zone(8900.0, duration, fps),
            "mid-file requests keep all three rungs"
        );
        assert!(!is_tail_zone(0.0, duration, fps));
        assert!(
            is_tail_zone(duration + 500.0, duration, fps),
            "past-the-end requests are tail by definition"
        );
        // Degenerate inputs: zero-duration sources clamp everything past the
        // (zero) last frame into the tail rather than laddering.
        assert!(is_tail_zone(100.0, 0.0, 0.0));
        assert!(!is_tail_zone(0.0, 1000.0, 0.0));
    }

    #[test]
    fn one_shot_stall_summary_reports_nothing_until_tail_traffic() {
        use crate::FrameProvider;
        let provider = VideoProvider::from_parts(2, 2, 1000.0, 30.0, PathBuf::from("x.mp4"));
        // No tail traffic yet: `None`, preserving the "no data" contract —
        // never zeroes that read as a healthy stream.
        assert!(provider.stall_summary().is_none());
        provider.tail_requests.fetch_add(3, Ordering::Relaxed);
        provider.tail_resolves.fetch_add(2, Ordering::Relaxed);
        let summary = provider
            .stall_summary()
            .expect("tail traffic must surface EOF status");
        assert_eq!(summary.calls, 3);
        assert_eq!(summary.fallbacks, 2);
        assert_eq!(summary.timeouts, 0);
        assert_eq!(summary.stall_cutoffs, 0);
    }

    #[test]
    fn eos_fast_path_serves_cached_final_frame_without_decode() {
        // Field case: ~9.11 s container, last real frame at 9043.27 ms,
        // request at 9076.63 ms. Once the tail proves dead, every later
        // request at/above the floor must serve the cached final frame with
        // zero ffmpeg spawns — never re-run the recovery ladder.
        let provider = VideoProvider::from_parts(2, 2, 9110.0, 30.0, PathBuf::from("x.mp4"));
        assert!(provider.eos_cached(9076.63).is_none(), "unproven tail must decode");
        let last = VideoFrame {
            width: 2,
            height: 2,
            data: vec![7u8; 16],
            pts_ms: 9043.27,
            synthetic: false,
        };
        provider.note_success(&last, 9076.63);
        assert!(
            provider
                .eos_from_ms
                .lock()
                .unwrap()
                .is_some(),
            "a dead-zone hold must memoize the terminal floor"
        );
        for t in [9076.63, 9090.0, 9110.0, 9200.0] {
            let held = provider
                .eos_cached(t)
                .expect("proven tail must serve the cached final frame");
            assert_eq!(held.pts_ms, 9043.27, "the held frame keeps its true timestamp");
            assert_eq!(held.data, vec![7u8; 16]);
        }
        assert!(
            provider.eos_cached(8000.0).is_none(),
            "mid-file requests must still decode normally"
        );
    }

    #[test]
    fn clamped_rung1_hit_is_not_eos_evidence() {
        // A direct-seek hit AT the clamped timestamp is a real frame there,
        // not proof the tail is dead: clamping alone must never arm the floor.
        let provider = VideoProvider::from_parts(2, 2, 9110.0, 30.0, PathBuf::from("x.mp4"));
        let max_ms = provider.last_decodable_ms();
        let frame = VideoFrame {
            width: 2,
            height: 2,
            data: vec![9u8; 16],
            pts_ms: max_ms,
            synthetic: false,
        };
        provider.note_success(&frame, max_ms);
        assert!(
            provider.eos_from_ms.lock().unwrap().is_none(),
            "a real frame at the clamped timestamp proves nothing dead"
        );
        assert!(
            provider.eos_cached(max_ms + 1.0).is_none(),
            "no floor means the next tail request decodes (once), not holds"
        );
    }

    #[test]
    fn eos_floor_folds_to_the_earliest_evidence() {
        let provider = VideoProvider::from_parts(2, 2, 9110.0, 30.0, PathBuf::from("x.mp4"));
        provider.note_eos(9043.27);
        let floor = provider.eos_from_ms.lock().unwrap().expect("floor set");
        assert!((floor - (9043.27 + 1000.0 / 30.0)).abs() < 0.01);
        drop(floor);
        provider.note_eos(9000.0);
        let shrunk = provider.eos_from_ms.lock().unwrap().expect("floor set");
        assert!((shrunk - (9000.0 + 1000.0 / 30.0)).abs() < 0.01);
        drop(shrunk);
        provider.note_eos(9080.0);
        let kept = provider.eos_from_ms.lock().unwrap().expect("floor set");
        assert!(
            (kept - (9000.0 + 1000.0 / 30.0)).abs() < 0.01,
            "floors only shrink, got {kept}"
        );
    }

    #[test]
    fn hold_ladder_reuses_the_earlier_cache_entry() {
        // Sequential tail playback decoded the rescue target moments
        // earlier: the ladder must reuse those bytes, not re-spawn ffmpeg.
        let provider = VideoProvider::from_parts(2, 2, 9110.0, 30.0, PathBuf::from("x.mp4"));
        assert!(
            provider.cache_probe_at_or_before(9043.33).is_none(),
            "empty cache probes nothing"
        );
        let earlier = VideoFrame {
            width: 2,
            height: 2,
            data: vec![5u8; 16],
            pts_ms: 9010.0,
            synthetic: false,
        };
        let rescue = VideoFrame {
            width: 2,
            height: 2,
            data: vec![6u8; 16],
            pts_ms: 9043.27,
            synthetic: false,
        };
        {
            let mut cache = provider.cache.lock().unwrap();
            cache.insert(270, earlier);
            cache.insert(271, rescue);
        }
        let hit = provider
            .cache_probe_at_or_before(9076.63)
            .expect("the rescue target is cached");
        assert_eq!(hit.pts_ms, 9043.27, "nearest cached frame at/under the retry wins");
        assert!(
            provider.cache_probe_at_or_before(8900.0).is_none(),
            "nothing cached that early"
        );
    }

    #[cfg(windows)]
    #[test]
    fn well_known_dirs_include_c_ffmpeg_root() {
        // N13's "located deterministically" contract includes a fixed set of
        // well-known install locations searched after PATH. The always-present
        // `C:/ffmpeg` root (and its `bin`) must be among them regardless of
        // env vars, so a refactor that drops this step regresses the contract
        // and is caught even on a bare CI machine. `C:/ffmpeg` is hardcoded in
        // `well_known_dirs`, so this assertion is environment-independent.
        let dirs = well_known_dirs();
        let normalized: Vec<String> = dirs
            .iter()
            .map(|p| p.to_string_lossy().replace('\\', "/").to_lowercase())
            .collect();
        assert!(
            normalized.iter().any(|d| d.contains("c:/ffmpeg")),
            "well-known dirs must search C:/ffmpeg (and its bin): {normalized:?}"
        );
    }

    /// A command that sleeps ~30s on any platform, without depending on ffmpeg.
    #[cfg(windows)]
    fn sleep_command() -> StdCommand {
        // `ping -n 30` waits ~29s; `timeout /T` would be the obvious choice
        // but it aborts when stdin is not a console (as in tests/services).
        let mut cmd = StdCommand::new("cmd");
        cmd.arg("/C").arg("ping -n 30 127.0.0.1 > NUL");
        cmd
    }

    /// A command that sleeps ~30s on any platform, without depending on ffmpeg.
    #[cfg(not(windows))]
    fn sleep_command() -> StdCommand {
        let mut cmd = StdCommand::new("sleep");
        cmd.arg("30");
        cmd
    }

    /// A command that exits immediately with success on any platform.
    #[cfg(windows)]
    fn noop_command() -> StdCommand {
        let mut cmd = StdCommand::new("cmd");
        cmd.arg("/C").arg("exit 0");
        cmd
    }

    /// A command that exits immediately with success on any platform.
    #[cfg(not(windows))]
    fn noop_command() -> StdCommand {
        StdCommand::new("true")
    }

    #[test]
    fn bounded_runner_kills_a_hung_child_and_names_the_source() {
        // A hung child must surface as a typed timeout quickly — never hang
        // the caller. The budget here is deliberately tiny so the test stays
        // fast; production uses `FFMPEG_PROBE_TIMEOUT` / `FFMPEG_DECODE_TIMEOUT`.
        let budget = Duration::from_millis(300);
        let path = Path::new("Z:/hung/clip.mp4");
        let t0 = Instant::now();
        let mut cmd = sleep_command();
        let err = run_ffmpeg_bounded(&mut cmd, budget, "probe", path, &|| false)
            .expect_err("a 30s sleep must exceed a 300ms budget");
        let elapsed = t0.elapsed();
        assert!(
            elapsed < Duration::from_secs(10),
            "the runner must return near the budget, took {elapsed:?}"
        );
        let msg = format!("{err:#}");
        assert!(
            msg.contains("timed out") && msg.contains("clip.mp4"),
            "the timeout error must name the op and the source, got: {msg}"
        );
        assert!(
            err.downcast_ref::<FfmpegTimeout>().is_some(),
            "the timeout must be a typed FfmpegTimeout, got: {msg}"
        );
    }

    #[test]
    fn bounded_runner_passes_through_a_fast_child_untouched() {
        // Bounding must not change the success path: exit status and piped
        // stdout/stderr still arrive intact.
        let mut cmd = noop_command();
        let out = run_ffmpeg_bounded(&mut cmd, Duration::from_secs(10), "probe", Path::new("x"), &|| false)
            .expect("a fast child must succeed");
        assert!(out.status.success());
    }

    #[test]
    fn bounded_runner_aborts_a_slow_child_when_superseded() {
        // A newer transport generation must cut a slow decode short: with the
        // flag set 100 ms into a 30 s child on a 15 s budget, the runner must
        // return the canonical cancel sentinel in ~100 ms — not 15 s — and
        // leave no orphan behind (kill + reap happen before return).
        let cancel = Arc::new(AtomicBool::new(false));
        let setter = Arc::clone(&cancel);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            setter.store(true, Ordering::Release);
        });
        let t0 = Instant::now();
        let mut cmd = sleep_command();
        let err = run_ffmpeg_bounded(
            &mut cmd,
            Duration::from_secs(15),
            "decode",
            Path::new("Z:/superseded/clip.mp4"),
            &|| cancel.load(Ordering::Acquire),
        )
        .expect_err("a superseded run must not succeed");
        let elapsed = t0.elapsed();
        assert!(
            is_preview_cancel_error(&err),
            "must be the canonical cancel sentinel, got: {err:#}"
        );
        assert!(
            elapsed < Duration::from_secs(10),
            "cancel must preempt the 15s budget, took {elapsed:?}"
        );
    }

    #[test]
    fn probe_with_zero_budget_fails_fast_without_spawning() {
        // A non-positive remaining budget (snapshot deadline already gone)
        // must surface the typed timeout without spawning a child at all.
        let err = probe_video_sync_with_timeout(Path::new("x.mp4"), Duration::ZERO)
            .expect_err("zero budget must fail");
        assert!(
            err.downcast_ref::<FfmpegTimeout>().is_some(),
            "must be the typed timeout, got: {err:#}"
        );
        let opened = VideoProvider::open_blocking_with_timeout(Path::new("x.mp4"), Duration::ZERO);
        assert!(
            opened.is_err(),
            "the blocking open carries the same fast-fail contract"
        );
    }

    #[test]
    fn ffmpeg_timeout_error_display_names_op_budget_and_source() {
        let err = FfmpegTimeout::TimedOut {
            op: "decode",
            timeout: Duration::from_secs(15),
            path: "C:/media/clip.mp4".to_string(),
        };
        let msg = format!("{err}");
        assert!(msg.contains("decode"), "op named: {msg}");
        assert!(msg.contains("15s"), "budget named: {msg}");
        assert!(msg.contains("clip.mp4"), "source named: {msg}");
    }

    // ── resolve_media_path: one interpretation for every native consumer ──

    fn resolve_fixture_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ner-resolve-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path) {
        std::fs::write(path, b"x").unwrap();
    }

    fn asset_url_for(path: &Path) -> String {
        // Byte-for-byte what Tauri's convertFileSrc / nativeFileUrl produce.
        let encoded: String = path
            .to_string_lossy()
            .bytes()
            .map(|b| {
                let c = b as char;
                if c.is_ascii_alphanumeric() || "-_.!~*'()".contains(c) {
                    c.to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect();
        format!("http://asset.localhost/{encoded}")
    }

    #[test]
    fn asset_protocol_url_round_trips_to_its_file() {
        let dir = resolve_fixture_dir("asset-url");
        let file = dir.join("clip.mp4");
        touch(&file);
        let resolved = resolve_media_path(&asset_url_for(&file), None, Path::new("."))
            .expect("asset URL must resolve");
        assert_eq!(resolved.canonicalize().unwrap(), file.canonicalize().unwrap());
    }

    #[test]
    fn native_path_wins_and_a_dead_one_never_downgrades_to_src() {
        let dir = resolve_fixture_dir("native-path");
        let wav = dir.join("stored.wav");
        touch(&wav);
        // Even with a broken src, the shell's record wins outright.
        let resolved = resolve_media_path(
            "http://asset.localhost/does-not-exist.wav",
            Some(&wav.to_string_lossy()),
            Path::new("Z:/not-the-assets-dir"),
        )
        .expect("nativePath must resolve");
        assert_eq!(resolved.canonicalize().unwrap(), wav.canonicalize().unwrap());

        // A dead nativePath names a moved/deleted file — honestly None, never
        // a silent downgrade to whatever `src` happens to say.
        assert!(
            resolve_media_path("other.wav", Some("Z:/gone/missing.wav"), Path::new("Z:/assets"))
                .is_none()
        );
    }

    #[test]
    fn runtime_hash_resolves_with_extension_probing() {
        let dir = resolve_fixture_dir("runtime");
        touch(&dir.join("abc123.png"));
        let resolved = resolve_media_path("runtime://sha256:abc123", None, &dir)
            .expect("content-addressed asset must resolve");
        assert!(resolved.to_string_lossy().ends_with("abc123.png"));
    }

    #[test]
    fn relative_references_resolve_against_the_assets_dir() {
        let dir = resolve_fixture_dir("relative");
        touch(&dir.join("rel.mp4"));
        let resolved =
            resolve_media_path("rel.mp4", None, &dir).expect("relative ref must resolve");
        assert_eq!(
            resolved.canonicalize().unwrap(),
            dir.join("rel.mp4").canonicalize().unwrap()
        );
    }

    #[test]
    fn basename_rescue_covers_a_mangled_asset_url() {
        let dir = resolve_fixture_dir("basename");
        touch(&dir.join("d99b82c16bf2b468.wav"));
        let resolved = resolve_media_path(
            "http://asset.localhost/some/other/prefix/d99b82c16bf2b468.wav?token=abc",
            None,
            &dir,
        )
        .expect("stored namesake must rescue a mangled URL");
        assert!(resolved.to_string_lossy().ends_with("d99b82c16bf2b468.wav"));
    }

    #[test]
    fn webview_only_and_empty_references_are_unresolvable() {
        let dir = resolve_fixture_dir("unresolvable");
        assert!(resolve_media_path("blob:http://localhost/abc-def", None, &dir).is_none());
        assert!(resolve_media_path("https://example.com/remote.mp4", None, &dir).is_none());
        assert!(resolve_media_path("", None, &dir).is_none());
        assert!(resolve_media_path("definitely/not/here.mp4", None, &dir).is_none());
    }
}