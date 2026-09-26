use anyhow::{Context, Result};
use ner_protocol::snapshot::ExportSnapshot;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;
use std::process::Stdio;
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

pub mod prefetch;
pub use prefetch::{PrefetchBuffer, PrefetchProvider};
pub mod streaming;
pub use streaming::{
    set_stream_diagnosis, streaming_diagnosis_enabled, StreamOpRecord, StreamingVideoProvider,
};

// ─── Frame data types ────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub pts_ms: f64,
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
fn run_ffmpeg_bounded(
    command: &mut StdCommand,
    timeout: Duration,
    op: &'static str,
    path: &Path,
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

fn detect_file_type(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    use std::io::Read;
    let mut header = [0u8; 16];
    file.read_exact(&mut header).ok()?;

    // PNG: 89 50 4E 47 0D 0A 1A 0A
    if header.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        return Some("png".into());
    }
    // JPEG: FF D8 FF
    if header.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("jpg".into());
    }
    // MP4/QuickTime: ftyp at offset 4
    if &header[4..8] == b"ftyp" {
        return Some("mp4".into());
    }
    // GIF: GIF8
    if header.starts_with(b"GIF8") {
        return Some("gif".into());
    }
    // BMP: BM
    if header.starts_with(b"BM") {
        return Some("bmp".into());
    }
    // WEBP: RIFF....WEBP
    if &header[0..4] == b"RIFF" && &header[8..12] == b"WEBP" {
        return Some("webp".into());
    }
    None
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
    let output = run_ffmpeg_bounded(&mut cmd, timeout.min(FFMPEG_PROBE_TIMEOUT), "probe", path)
        .context("Failed to run ffmpeg")?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_video_info(&stderr)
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
    /// Served through the single-frame fallback path.
    pub fallbacks: u64,
    /// Cumulative `kill_child_tree` wall time.
    pub kill_us: u64,
    /// Cumulative `spawn_stream` wall time.
    pub spawn_us: u64,
    /// Cumulative time parked in the buffer-wait loop.
    pub wait_us: u64,
    /// Worst single `get_frame` wall time observed.
    pub max_total_us: u64,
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
    /// or blocking on stream setup. `None` means "not available right now" —
    /// the caller must hold its last frame and retry on the next tick, never
    /// block the render worker.
    ///
    /// The default has no buffer to peek (an image, a one-shot decoder), so
    /// it honestly answers `None` and the caller falls back to
    /// [`FrameProvider::get_frame`]. Object-safe: no generics, `&self`
    /// receiver, so it dispatches through `Arc<dyn FrameProvider>` with no
    /// downcast. Implementations must return immediately; opening or
    /// repositioning a live stream inside is allowed only when bounded and
    /// non-waiting (spawn, never join-and-wait-for-frames).
    fn try_get_frame(&self, _time_ms: f64) -> Option<VideoFrame> {
        None
    }
}

// ─── ImageProvider ───────────────────────────────────────────────────────────

pub struct ImageProvider {
    frame: VideoFrame,
}

impl ImageProvider {
    pub fn open(path: &Path) -> Result<Self> {
        debug!("Decoding image: {}", path.display());
        let img = if path.extension().is_some() {
            image::open(path)
                .with_context(|| format!("Failed to open image: {}", path.display()))?
        } else {
            // No extension — detect format from file header
            let format = detect_image_format(path)
                .ok_or_else(|| anyhow::anyhow!("Cannot detect image format: {}", path.display()))?;
            let bytes = std::fs::read(path)
                .with_context(|| format!("Failed to read image: {}", path.display()))?;
            image::load_from_memory_with_format(&bytes, format)
                .with_context(|| format!("Failed to decode image: {}", path.display()))?
        };
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        Ok(Self {
            frame: VideoFrame {
                width: w,
                height: h,
                data: rgba.into_raw(),
                pts_ms: 0.0,
            },
        })
    }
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
}

impl VideoProvider {
    const DEFAULT_CACHE_SIZE: usize = 32;

    pub async fn open(path: &Path) -> Result<Self> {
        let info = probe_video(path).await?;
        info!(
            "Video: {}x{} @ {:.2}fps, {:.1}s",
            info.width,
            info.height,
            info.fps,
            info.duration_ms / 1000.0
        );
        Ok(Self {
            width: info.width,
            height: info.height,
            duration_ms: info.duration_ms,
            fps: info.fps,
            path: path.to_path_buf(),
            cache: std::sync::Mutex::new(HashMap::new()),
            cache_size: Self::DEFAULT_CACHE_SIZE,
        })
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
        Ok(Self {
            width: info.width,
            height: info.height,
            duration_ms: info.duration_ms,
            fps: info.fps,
            path: path.to_path_buf(),
            cache: std::sync::Mutex::new(HashMap::new()),
            cache_size: Self::DEFAULT_CACHE_SIZE,
        })
    }

    pub fn with_cache_size(mut self, size: usize) -> Self {
        self.cache_size = size;
        self
    }

    fn decode_frame_sync(&self, target_ms: f64) -> Result<VideoFrame> {
        self.decode_frame_sync_with_timeout(target_ms, FFMPEG_DECODE_TIMEOUT)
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
        let near_end_threshold_ms = frame_duration_ms * 3.0;
        let near_end = target_ms >= (self.duration_ms - near_end_threshold_ms).max(0.0);

        // Clamp target_ms to the last decodable frame BEFORE any ffmpeg
        // invocation. Without this, ffmpeg's -ss receives a timestamp beyond
        // the source duration and returns black frames instead of the last
        // real frame.
        let max_ms = (self.duration_ms - frame_duration_ms).max(0.0);
        let original_target_ms = target_ms;
        let target_ms = target_ms.min(max_ms);

        let time_sec = target_ms / 1000.0;

        // Attempt 1: direct input seek (fast, works for most keyframe-aligned seeks)
        // Attempt 2: two-stage seek (0.5s earlier input + output seek forward)
        // Attempt 3: two-stage seek (2.0s earlier input + output seek forward)
        let offsets = [0.0_f64, 0.5, 2.0];

        for (attempt, offset) in offsets.iter().enumerate() {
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
            let output = run_ffmpeg_bounded(&mut cmd, attempt_budget, "decode", &self.path)
                .context("ffmpeg decode failed")?;
            let attempt_elapsed_us = attempt_t0.elapsed().as_micros() as u64;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                warn!(
                    "[DECODE] attempt={}/3 path={} target_ms={:.2} FAILED: {}",
                    attempt + 1,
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
                return Ok(VideoFrame {
                    width: self.width,
                    height: self.height,
                    data: frame_data,
                    pts_ms: target_ms,
                });
            }

            if data.len() < expected {
                warn!(
                    "[DECODE] attempt={}/3 path={} target_ms={:.2} frame_too_small: {} bytes (expected {})",
                    attempt + 1, self.path.display(), target_ms, data.len(), expected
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
            return Ok(VideoFrame {
                width: self.width,
                height: self.height,
                data: data[..expected].to_vec(),
                pts_ms: target_ms,
            });
        }

        // All three seek strategies exhausted — try the last decodable frame
        // as a hold-last-frame fallback (mirrors the preview's HTMLVideoElement
        // clamp / clip_eval trim clamp, and avoids returning near-black for
        // the outgoing tail of BETWEEN transitions on butt-joined clips).
        if near_end || original_target_ms > max_ms {
            let last_frame_ms = max_ms;
            if (last_frame_ms - target_ms).abs() > 0.5 {
                warn!(
                    "[DECODE] path={} target_ms={:.2} near_end={} — all 3 attempts failed, retrying last-frame at {:.2}",
                    self.path.display(), target_ms, near_end, last_frame_ms,
                );
                let time_sec = last_frame_ms / 1000.0;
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
                let out = run_ffmpeg_bounded(&mut cmd, attempt_budget, "decode", &self.path);
                if let Ok(output) = out {
                    if output.status.success() && output.stdout.len() == expected {
                        warn!(
                            "[DECODE] path={} last-frame retry at {:.2}ms SUCCEEDED — holding last frame",
                            self.path.display(), last_frame_ms,
                        );
                        // Phase 0 frame-identity trace (diagnostic only).
                        // Note `pts_ms` carries `target_ms` (existing
                        // behavior, unchanged) while the pixels are the last
                        // frame — the pair exposes hold-last-frame in the
                        // trace instead of hiding it.
                        debug!(
                            target: "native_preview",
                            requested_source_ms = original_target_ms,
                            decoded_pts_ms = target_ms,
                            last_frame_ms = last_frame_ms,
                            "video.decode-last-frame",
                        );
                        return Ok(VideoFrame {
                            width: self.width,
                            height: self.height,
                            data: output.stdout[..expected].to_vec(),
                            pts_ms: target_ms,
                        });
                    }
                }
            }
        }

        // All retries exhausted — still log loudly (was warn, now error so
        // transition-window failures are visible; previously silent after frame 0).
        tracing::error!(
            "[DECODE] path={} target_ms={:.2} (duration={:.2}s) — all 3 attempts failed, returning gray fallback (will appear near-black)",
            self.path.display(), target_ms, duration_sec,
        );
        Ok(VideoFrame {
            width: self.width,
            height: self.height,
            data: vec![16u8; expected], // distinguishable gray fallback
            pts_ms: target_ms,
        })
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

// ─── AudioProvider (symphonia) ───────────────────────────────────────────────

pub struct AudioProvider {
    decoded: DecodedAudio,
}

impl AudioProvider {
    pub fn open(path: &Path) -> Result<Self> {
        info!("Decoding audio: {}", path.display());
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
        if let Some(hash) = src.strip_prefix("runtime://sha256:") {
            let p = self.assets_dir.join(hash);
            if p.exists() {
                return Some(p);
            }
            // Try common extensions if bare file not found
            for ext in &["png", "jpg", "jpeg", "mp4", "mov", "avi", "mkv", "webm"] {
                let p_ext = self.assets_dir.join(format!("{}.{}", hash, ext));
                if p_ext.exists() {
                    return Some(p_ext);
                }
            }
        }
        let p = PathBuf::from(src);
        if p.exists() {
            Some(p)
        } else {
            None
        }
    }

    pub async fn get_provider(&mut self, src: &str) -> Result<Arc<dyn FrameProvider>> {
        if let Some(p) = self.providers.get(src) {
            tracing::info!("[ASSET_PROVIDER] uri={} lookup=true cached=true", src);
            return Ok(p.clone());
        }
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
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let provider: Arc<dyn FrameProvider> = match ext.as_str() {
            "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" | "tiff" | "tif" => {
                Arc::new(ImageProvider::open(&path)?)
            }
            "mp4" | "mov" | "avi" | "mkv" | "webm" | "mpg" | "mpeg" => {
                Arc::new(VideoProvider::open(&path).await?)
            }
            _ => {
                // Try to detect type from file header (for extensionless assets)
                let detected = detect_file_type(&path);
                match detected.as_deref() {
                    Some("png") | Some("jpg") => Arc::new(ImageProvider::open(&path)?),
                    Some("mp4") => Arc::new(VideoProvider::open(&path).await?),
                    _ => anyhow::bail!("Unsupported asset: {} ({})", ext, path.display()),
                }
            }
        };
        tracing::info!(
            "[ASSET_PROVIDER] uri={} provider_created=true type={}",
            src,
            ext
        );
        self.providers.insert(src.to_string(), provider.clone());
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
            if let Some(src) = clip.details.get("src") {
                if let Some(s) = src.as_str() {
                    if let Some(p) = self.resolve_path(s) {
                        self.resolved_paths.insert(s.to_string(), p);
                    }
                }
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
        let err = run_ffmpeg_bounded(&mut cmd, budget, "probe", path)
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
        let out = run_ffmpeg_bounded(&mut cmd, Duration::from_secs(10), "probe", Path::new("x"))
            .expect("a fast child must succeed");
        assert!(out.status.success());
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
}
