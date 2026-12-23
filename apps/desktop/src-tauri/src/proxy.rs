//! Proxy generation jobs and lifecycle (GAP-03 / E5).
//!
//! The persisted proxy lives on `MediaAsset.proxy` (project truth). This
//! module owns the RUNTIME half: one single-flight encode job per asset,
//! cancellation, temporary-file discipline, atomic publication, and the
//! status-refresh / relink / orphan-cleanup helpers. It never touches the
//! original media and keeps no second long-lived proxy registry - the job
//! table exists only while an encode runs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use octavius_core::model::{MediaAsset, MediaProxy, MediaProxyStatus};
use octavius_media::proxy::{proxy_identity, ProxyMediaRef, ProxyProfile, ProxyStatus};

/// Suffix of an in-flight encode. Any file carrying it was never published
/// under a project name and is safe to delete.
pub const TEMP_SUFFIX: &str = ".proxy-tmp.mp4";

// ---------------------------------------------------------------------------
// Job table (single-flight, cancellable)
// ---------------------------------------------------------------------------

/// Single-flight job table: at most one encode per asset id.
#[derive(Default)]
pub struct ProxyJobs {
    jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl ProxyJobs {
    /// Start a job. `None` means one is already running for this asset:
    /// the duplicate request must not spawn a second encode.
    pub fn try_start(&self, asset_id: &str) -> Option<Arc<AtomicBool>> {
        let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        if jobs.contains_key(asset_id) {
            return None;
        }
        let flag = Arc::new(AtomicBool::new(false));
        jobs.insert(asset_id.to_string(), flag.clone());
        Some(flag)
    }

    /// Remove a finished job; the next generation for the asset may start.
    pub fn finish(&self, asset_id: &str) {
        let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        jobs.remove(asset_id);
    }

    /// Ask the running job (if any) to stop. Returns whether one was asked.
    pub fn cancel(&self, asset_id: &str) -> bool {
        let jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        match jobs.get(asset_id) {
            Some(flag) => {
                flag.store(true, Ordering::SeqCst);
                true
            }
            None => false,
        }
    }

    pub fn is_running(&self, asset_id: &str) -> bool {
        let jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        jobs.contains_key(asset_id)
    }

    pub fn running_count(&self) -> usize {
        let jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        jobs.len()
    }
}

// ---------------------------------------------------------------------------
// Encode request and the process/probe seams
// ---------------------------------------------------------------------------

/// One encode request. Deliberately carries no project or registry handle:
/// generation reads the original file and writes proxy bytes, nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyEncodeRequest {
    pub asset_id: String,
    pub input: PathBuf,
    /// Final published path.
    pub output: PathBuf,
    pub width: u32,
    pub height: u32,
    pub crf: u8,
}

impl ProxyEncodeRequest {
    /// Build from an asset and a profile, applying the no-upscale / even rules.
    ///
    /// `original_identity` is the content hash when known, else the asset id -
    /// it is what makes the proxy identity stable. `None` when the asset has
    /// no usable absolute path or dimensions.
    pub fn for_asset(
        asset: &MediaAsset,
        original_identity: &str,
        original_dimensions: (u32, u32),
        proxy_dir: &Path,
        profile: &ProxyProfile,
    ) -> Option<Self> {
        let input = PathBuf::from(asset.native_path.as_deref()?);
        if !input.is_absolute() {
            return None;
        }
        let (width, height) = profile.dimensions(original_dimensions.0, original_dimensions.1);
        if width == 0 || height == 0 {
            return None;
        }
        let identity = proxy_identity(original_identity, &profile.id, profile.generator_version);
        let output = proxy_dir.join(format!("{identity}.mp4"));
        Some(Self {
            asset_id: asset.id.clone(),
            input,
            output,
            width,
            height,
            crf: profile.crf,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodeOutcome {
    Succeeded,
    Cancelled,
    Failed(String),
}

/// The process seam. Production spawns ffmpeg; tests inject a deterministic
/// fake so cancellation, failure and atomic publication are provable without
/// media files.
pub trait ProxyEncoder {
    fn encode(&self, req: &ProxyEncodeRequest, temp: &Path, cancel: &AtomicBool) -> EncodeOutcome;
}

/// The probe/hash seam. Production runs ffprobe + SHA-256; tests inject.
pub trait ProxyValidator {
    /// `(width, height, blob_hash)` of a completed encode.
    fn validate(&self, path: &Path) -> Result<(u32, u32, String), String>;
}

/// The single place the encode parameters live: all-intra H.264, no audio
/// (audio stays on the original path), even yuv420p output.
pub fn ffmpeg_args(req: &ProxyEncodeRequest, temp: &Path) -> Vec<String> {
    vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
        "-i".into(),
        req.input.to_string_lossy().into_owned(),
        "-vf".into(),
        format!("scale={}:{}:flags=lanczos", req.width, req.height),
        "-c:v".into(),
        "libx264".into(),
        "-preset".into(),
        "veryfast".into(),
        "-crf".into(),
        req.crf.to_string(),
        "-g".into(),
        "1".into(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-an".into(),
        "-sn".into(),
        "-dn".into(),
        temp.to_string_lossy().into_owned(),
    ]
}

/// Temporary path for an in-flight encode: same directory as the final file,
/// so publication is a same-volume atomic rename.
pub fn temp_path(output: &Path) -> PathBuf {
    PathBuf::from(format!("{}{TEMP_SUFFIX}", output.to_string_lossy()))
}

// ---------------------------------------------------------------------------
// Generation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyGenerationError {
    Cancelled,
    Failed(String),
}

/// Run one generation to completion.
///
/// Contract, all enforced here:
/// - encodes into [`TEMP_SUFFIX`] next to the final path,
/// - validates the temp file BEFORE publishing,
/// - publishes with an atomic rename,
/// - removes the temp file on cancel or failure (never leaves partials),
/// - never mutates the original file or the asset it was built from.
#[allow(clippy::too_many_arguments)]
pub fn generate_proxy(
    encoder: &dyn ProxyEncoder,
    validator: &dyn ProxyValidator,
    req: &ProxyEncodeRequest,
    original_identity: &str,
    profile: &ProxyProfile,
    source_content_hash: Option<String>,
    cancel: &AtomicBool,
) -> Result<MediaProxy, ProxyGenerationError> {
    let temp = temp_path(&req.output);
    if let Some(parent) = req.output.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ProxyGenerationError::Failed(format!("create proxy dir: {e}")))?;
    }
    // A stale temp from a previous crash must not be mistaken for progress.
    let _ = std::fs::remove_file(&temp);

    match encoder.encode(req, &temp, cancel) {
        EncodeOutcome::Cancelled => {
            let _ = std::fs::remove_file(&temp);
            return Err(ProxyGenerationError::Cancelled);
        }
        EncodeOutcome::Failed(reason) => {
            let _ = std::fs::remove_file(&temp);
            return Err(ProxyGenerationError::Failed(reason));
        }
        EncodeOutcome::Succeeded => {
            if cancel.load(Ordering::SeqCst) {
                let _ = std::fs::remove_file(&temp);
                return Err(ProxyGenerationError::Cancelled);
            }
        }
    }

    let (width, height, blob_hash) = match validator.validate(&temp) {
        Ok(valid) => valid,
        Err(reason) => {
            let _ = std::fs::remove_file(&temp);
            return Err(ProxyGenerationError::Failed(reason));
        }
    };
    if let Err(e) = std::fs::rename(&temp, &req.output) {
        let _ = std::fs::remove_file(&temp);
        return Err(ProxyGenerationError::Failed(format!("publish proxy: {e}")));
    }
    Ok(MediaProxy {
        proxy_asset_id: proxy_identity(original_identity, &profile.id, profile.generator_version),
        blob_hash,
        path: req.output.to_string_lossy().into_owned(),
        width,
        height,
        profile_id: profile.id.clone(),
        generator_version: profile.generator_version,
        source_content_hash,
        active: false,
        status: MediaProxyStatus::Ready,
    })
}

// ---------------------------------------------------------------------------
// Lifecycle helpers
// ---------------------------------------------------------------------------

/// The runtime policy type for a persisted proxy (one source of the rules).
pub fn to_media_ref(proxy: &MediaProxy) -> ProxyMediaRef {
    ProxyMediaRef {
        proxy_asset_id: proxy.proxy_asset_id.clone(),
        blob_hash: proxy.blob_hash.clone(),
        path: proxy.path.clone(),
        width: proxy.width,
        height: proxy.height,
        profile_id: proxy.profile_id.clone(),
        generator_version: proxy.generator_version,
        source_content_hash: proxy.source_content_hash.clone(),
        active: proxy.active,
        status: match &proxy.status {
            MediaProxyStatus::Ready => ProxyStatus::Ready,
            MediaProxyStatus::Missing { checked_at_ms } => ProxyStatus::Missing {
                checked_at_ms: *checked_at_ms,
            },
            MediaProxyStatus::Stale { reason } => ProxyStatus::Stale {
                reason: reason.clone(),
            },
            MediaProxyStatus::Failed { reason } => ProxyStatus::Failed {
                reason: reason.clone(),
            },
        },
    }
}

pub fn from_media_status(status: ProxyStatus) -> MediaProxyStatus {
    match status {
        ProxyStatus::Ready => MediaProxyStatus::Ready,
        ProxyStatus::Missing { checked_at_ms } => MediaProxyStatus::Missing { checked_at_ms },
        ProxyStatus::Stale { reason } => MediaProxyStatus::Stale { reason },
        ProxyStatus::Failed { reason } => MediaProxyStatus::Failed { reason },
    }
}

/// Refresh one asset's persisted status from observable facts. Returns
/// whether the asset changed (callers persist it through a command).
pub fn refresh_asset_proxy(
    asset: &mut MediaAsset,
    current_source_hash: Option<&str>,
    now_ms: u64,
) -> bool {
    let Some(proxy) = asset.proxy.as_mut() else {
        return false;
    };
    let exists = Path::new(&proxy.path).is_file();
    let next = from_media_status(octavius_media::proxy::refreshed_status(
        &to_media_ref(proxy),
        exists,
        current_source_hash,
        now_ms,
    ));
    if proxy.status == next {
        return false;
    }
    proxy.status = next;
    true
}

/// Relink a moved proxy. Identity is content-based, so only the path is
/// repaired - and only when the bytes actually match the recorded hash.
pub fn relink_proxy_path(proxy: &mut MediaProxy, new_path: &Path, actual_blob_hash: &str) -> bool {
    if !new_path.is_file() || actual_blob_hash != proxy.blob_hash {
        return false;
    }
    let path = new_path.to_string_lossy().into_owned();
    if proxy.path == path {
        return false;
    }
    proxy.path = path;
    proxy.status = MediaProxyStatus::Ready;
    true
}

/// Temporary files left behind by an interrupted generation.
pub fn orphan_temp_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.to_string_lossy().ends_with(TEMP_SUFFIX))
        .collect();
    found.sort();
    found
}

/// Remove interrupted-generation temp files. Never touches published proxies
/// or anything else in the directory. Returns how many were removed.
pub fn clean_orphan_temp_files(dir: &Path) -> usize {
    orphan_temp_files(dir)
        .iter()
        .filter(|p| std::fs::remove_file(p).is_ok())
        .count()
}

// ---------------------------------------------------------------------------
// Production adapters
// ---------------------------------------------------------------------------

/// Production encoder: spawns the bundled ffmpeg and polls the cancel flag.
/// Stderr is drained on its own thread so a verbose ffmpeg cannot deadlock on
/// a full pipe.
pub struct FfmpegProxyEncoder;

impl ProxyEncoder for FfmpegProxyEncoder {
    fn encode(&self, req: &ProxyEncodeRequest, temp: &Path, cancel: &AtomicBool) -> EncodeOutcome {
        let ffmpeg = match ner_decoder::find_ffmpeg() {
            Ok(path) => path,
            Err(e) => return EncodeOutcome::Failed(format!("ffmpeg not found: {e:#}")),
        };
        let mut child = match std::process::Command::new(&ffmpeg)
            .args(ffmpeg_args(req, temp))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(e) => return EncodeOutcome::Failed(format!("spawn ffmpeg: {e}")),
        };
        let mut stderr_tail = child.stderr.take().map(|mut pipe| {
            std::thread::spawn(move || {
                use std::io::Read;
                let mut text = String::new();
                let _ = pipe.read_to_string(&mut text);
                let tail: Vec<&str> = text.lines().rev().take(3).collect();
                tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
            })
        });
        let outcome = loop {
            if cancel.load(Ordering::SeqCst) {
                let _ = child.kill();
                let _ = child.wait();
                break EncodeOutcome::Cancelled;
            }
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break EncodeOutcome::Succeeded,
                Ok(Some(status)) => {
                    let tail = stderr_tail
                        .take()
                        .and_then(|h| h.join().ok())
                        .unwrap_or_default();
                    break EncodeOutcome::Failed(format!("ffmpeg exited with {status}: {tail}"));
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
                Err(e) => {
                    // Polling itself failed: the child may still be
                    // running. Kill and reap before reporting, or the
                    // encode outlives its job (Increment G2).
                    let _ = child.kill();
                    let _ = child.wait();
                    break EncodeOutcome::Failed(format!("wait for ffmpeg: {e}"));
                }
            }
        };
        // Join on every outcome: on the cancelled path the kill above
        // closes the pipe, so the drain thread ends promptly; leaving
        // it detached leaked a thread per cancelled encode.
        if let Some(handle) = stderr_tail {
            let _ = handle.join();
        }
        outcome
    }
}

/// Production validator: ffprobe for the real dimensions, SHA-256 for the blob
/// identity. The proxy must be a non-empty video with even dimensions.
pub struct FfprobeProxyValidator;

impl ProxyValidator for FfprobeProxyValidator {
    fn validate(&self, path: &Path) -> Result<(u32, u32, String), String> {
        let meta = std::fs::metadata(path).map_err(|e| format!("stat proxy: {e}"))?;
        if !meta.is_file() || meta.len() == 0 {
            return Err("proxy is empty or not a file".to_string());
        }
        let ffprobe = ner_decoder::find_ffprobe().map_err(|e| format!("ffprobe not found: {e:#}"))?;
        let output = std::process::Command::new(ffprobe)
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=width,height",
                "-of",
                "json",
            ])
            .arg(path)
            .output()
            .map_err(|e| format!("run ffprobe: {e}"))?;
        if !output.status.success() {
            return Err(format!("ffprobe failed: {}", output.status));
        }
        let parsed: serde_json::Value =
            serde_json::from_slice(&output.stdout).map_err(|e| format!("ffprobe json: {e}"))?;
        let stream = parsed
            .get("streams")
            .and_then(|s| s.get(0))
            .ok_or("proxy has no video stream")?;
        let width = stream.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let height = stream.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        if width == 0 || height == 0 || width % 2 != 0 || height % 2 != 0 {
            return Err(format!("proxy dimensions invalid: {width}x{height}"));
        }
        let blob_hash = octavius_media::media_hash::sha256_of_file(path)
            .map_err(|e| format!("hash proxy: {e:#}"))?;
        Ok((width, height, blob_hash))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "octavius-proxy-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    struct FakeEncoder {
        outcome: EncodeOutcome,
        write_bytes: bool,
    }

    impl ProxyEncoder for FakeEncoder {
        fn encode(
            &self,
            _req: &ProxyEncodeRequest,
            temp: &Path,
            _cancel: &AtomicBool,
        ) -> EncodeOutcome {
            if self.write_bytes {
                if let Some(parent) = temp.parent() {
                    std::fs::create_dir_all(parent).unwrap();
                }
                std::fs::write(temp, b"proxy-bytes").unwrap();
            }
            self.outcome.clone()
        }
    }

    struct FakeValidator {
        dims: (u32, u32),
        hash: String,
        fail: Option<String>,
    }

    impl ProxyValidator for FakeValidator {
        fn validate(&self, _path: &Path) -> Result<(u32, u32, String), String> {
            match &self.fail {
                Some(reason) => Err(reason.clone()),
                None => Ok((self.dims.0, self.dims.1, self.hash.clone())),
            }
        }
    }

    fn request(dir: &Path) -> ProxyEncodeRequest {
        ProxyEncodeRequest {
            asset_id: "a1".into(),
            input: dir.join("orig.mp4"),
            output: dir.join("proxies").join("a1.mp4"),
            width: 1280,
            height: 720,
            crf: 20,
        }
    }

    #[test]
    fn duplicate_job_is_rejected_and_cancel_reaches_the_running_job() {
        let jobs = ProxyJobs::default();
        let flag = jobs.try_start("a1").expect("first job starts");
        assert!(jobs.try_start("a1").is_none(), "duplicate must be rejected");
        assert_eq!(jobs.running_count(), 1);
        assert!(jobs.cancel("a1"));
        assert!(flag.load(Ordering::SeqCst), "cancel must reach the running job");
        assert!(!jobs.cancel("missing"));
        jobs.finish("a1");
        assert!(!jobs.is_running("a1"));
        assert!(jobs.try_start("a1").is_some(), "a finished job may be restarted");
    }

    #[test]
    fn ffmpeg_args_pin_the_proxy_encode_contract() {
        let dir = scratch("args");
        let req = request(&dir);
        let temp = temp_path(&req.output);
        let args = ffmpeg_args(&req, &temp);
        let joined = args.join(" ");
        assert!(joined.contains("scale=1280:720:flags=lanczos"));
        assert!(joined.contains("-c:v libx264"));
        assert!(joined.contains("-crf 20"));
        assert!(joined.contains("-g 1"), "all-intra for seek-exact preview");
        assert!(joined.contains("-pix_fmt yuv420p"));
        assert!(joined.contains("-an"), "audio stays on the original path");
        assert_eq!(args.last().unwrap(), &temp.to_string_lossy());
        // The original is an input only - never the output target.
        assert!(!args.iter().any(|a| a == &req.input.to_string_lossy() && args.last() == Some(a)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn successful_generation_publishes_atomically_with_ready_metadata() {
        let dir = scratch("ok");
        let req = request(&dir);
        let profile = ProxyProfile::v1();
        let encoder = FakeEncoder {
            outcome: EncodeOutcome::Succeeded,
            write_bytes: true,
        };
        let validator = FakeValidator {
            dims: (1280, 720),
            hash: "a".repeat(64),
            fail: None,
        };
        let cancel = AtomicBool::new(false);
        let proxy = generate_proxy(
            &encoder,
            &validator,
            &req,
            "orig-identity",
            &profile,
            Some("orig-hash".into()),
            &cancel,
        )
        .expect("generation succeeds");

        assert_eq!(proxy.status, MediaProxyStatus::Ready);
        assert!(!proxy.active, "a new proxy is not active until the user asks");
        assert_eq!((proxy.width, proxy.height), (1280, 720));
        assert_eq!(proxy.path, req.output.to_string_lossy());
        assert_eq!(proxy.blob_hash, "a".repeat(64));
        assert_eq!(proxy.source_content_hash.as_deref(), Some("orig-hash"));
        assert_eq!(
            proxy.proxy_asset_id,
            proxy_identity("orig-identity", &profile.id, profile.generator_version)
        );
        assert!(req.output.is_file(), "published file exists");
        assert!(!temp_path(&req.output).exists(), "no temp left after publish");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelled_generation_leaves_no_temp_and_no_output() {
        let dir = scratch("cancel");
        let req = request(&dir);
        let encoder = FakeEncoder {
            outcome: EncodeOutcome::Cancelled,
            write_bytes: true,
        };
        let validator = FakeValidator {
            dims: (1280, 720),
            hash: "a".repeat(64),
            fail: None,
        };
        let cancel = AtomicBool::new(false);
        let result = generate_proxy(
            &encoder,
            &validator,
            &req,
            "id",
            &ProxyProfile::v1(),
            None,
            &cancel,
        );
        assert_eq!(result, Err(ProxyGenerationError::Cancelled));
        assert!(!temp_path(&req.output).exists(), "partial temp removed");
        assert!(!req.output.exists(), "nothing published");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_validation_leaves_no_temp_and_no_output() {
        let dir = scratch("invalid");
        let req = request(&dir);
        let encoder = FakeEncoder {
            outcome: EncodeOutcome::Succeeded,
            write_bytes: true,
        };
        let validator = FakeValidator {
            dims: (0, 0),
            hash: String::new(),
            fail: Some("bad dimensions".into()),
        };
        let cancel = AtomicBool::new(false);
        let result = generate_proxy(
            &encoder,
            &validator,
            &req,
            "id",
            &ProxyProfile::v1(),
            None,
            &cancel,
        );
        assert_eq!(
            result,
            Err(ProxyGenerationError::Failed("bad dimensions".into()))
        );
        assert!(!temp_path(&req.output).exists());
        assert!(!req.output.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refresh_asset_proxy_marks_ready_missing_and_stale() {
        let dir = scratch("refresh");
        let proxied = dir.join("a1.mp4");
        std::fs::write(&proxied, b"x").unwrap();
        let mut asset: MediaAsset = serde_json::from_value(serde_json::json!({
            "id": "a1", "name": "a.mp4", "kind": "video",
            "nativePath": "C:/media/a.mp4",
        }))
        .unwrap();
        asset.proxy = Some(MediaProxy {
            proxy_asset_id: "p".into(),
            blob_hash: "a".repeat(64),
            path: proxied.to_string_lossy().into_owned(),
            width: 1280,
            height: 720,
            profile_id: "prof".into(),
            generator_version: 1,
            source_content_hash: Some("orig".into()),
            active: true,
            status: MediaProxyStatus::Ready,
        });
        // Present + same hash: unchanged.
        assert!(!refresh_asset_proxy(&mut asset, Some("orig"), 1));
        // Original changed: Stale.
        assert!(refresh_asset_proxy(&mut asset, Some("changed"), 2));
        assert!(matches!(asset.proxy.as_ref().unwrap().status, MediaProxyStatus::Stale { .. }));
        // File gone: Missing (after the hash is consistent again).
        std::fs::remove_file(&proxied).unwrap();
        assert!(refresh_asset_proxy(&mut asset, Some("orig"), 3));
        assert_eq!(
            asset.proxy.as_ref().unwrap().status,
            MediaProxyStatus::Missing { checked_at_ms: 3 }
        );
        // No proxy at all: nothing to refresh.
        let mut bare: MediaAsset = serde_json::from_value(serde_json::json!({
            "id": "a2", "name": "b.mp4", "kind": "video",
        }))
        .unwrap();
        assert!(!refresh_asset_proxy(&mut bare, None, 4));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn relink_repairs_only_with_matching_bytes() {
        let dir = scratch("relink");
        let moved = dir.join("moved.mp4");
        std::fs::write(&moved, b"x").unwrap();
        let mut proxy = MediaProxy {
            proxy_asset_id: "p".into(),
            blob_hash: "a".repeat(64),
            path: dir.join("old.mp4").to_string_lossy().into_owned(),
            width: 1280,
            height: 720,
            profile_id: "prof".into(),
            generator_version: 1,
            source_content_hash: None,
            active: false,
            status: MediaProxyStatus::Missing { checked_at_ms: 1 },
        };
        // Wrong bytes: refused, old path kept.
        assert!(!relink_proxy_path(&mut proxy, &moved, &"b".repeat(64)));
        assert!(proxy.path.ends_with("old.mp4"));
        // Right bytes: path repaired and status Ready.
        assert!(relink_proxy_path(&mut proxy, &moved, &"a".repeat(64)));
        assert_eq!(proxy.path, moved.to_string_lossy());
        assert_eq!(proxy.status, MediaProxyStatus::Ready);
        // Idempotent.
        assert!(!relink_proxy_path(&mut proxy, &moved, &"a".repeat(64)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn orphan_temp_cleanup_removes_only_interrupted_encodes() {
        let dir = scratch("orphan");
        let temp = dir.join(format!("a1.mp4{TEMP_SUFFIX}"));
        let published = dir.join("a1.mp4");
        std::fs::write(&temp, b"partial").unwrap();
        std::fs::write(&published, b"final").unwrap();
        assert_eq!(orphan_temp_files(&dir), vec![temp.clone()]);
        assert_eq!(clean_orphan_temp_files(&dir), 1);
        assert!(!temp.exists());
        assert!(published.exists(), "published proxies are never touched");
        assert_eq!(clean_orphan_temp_files(&dir), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The integrated E5 acceptance: generation -> persistence -> reload ->    /// preview selection -> original fallback -> export-original.
    #[test]
    fn integrated_generation_persistence_reload_selection_and_export() {
        use crate::media_providers::resolution::{
            resolve_clip_asset_for_selection, SourceSelection,
        };
        use octavius_app::dispatch::Store;
        use octavius_app::persistence_ops::{load_project_from_file, save_project_to_file};
        use octavius_core::model::Project;

        let dir = scratch("integrated");
        let original = dir.join("original.mp4");
        std::fs::write(&original, b"original-bytes").unwrap();
        let assets_dir = dir.join("assets");
        std::fs::create_dir_all(&assets_dir).unwrap();
        let proxy_dir = dir.join("proxies");

        // A project with one video clip referencing one registered asset.
        let mut store = Store::new("integrated");
        let track_id = store
            .project
            .tracks
            .values()
            .find(|t| t.track_type == octavius_core::model::TrackType::Video)
            .map(|t| t.id.clone())
            .expect("default video track");
        let asset: MediaAsset = serde_json::from_value(serde_json::json!({
            "id": "asset-1",
            "name": "original.mp4",
            "kind": "video",
            "nativePath": original.to_string_lossy(),
        }))
        .unwrap();
        assert!(store.dispatch(octavius_core::commands::add_media_asset(asset)));
        let clip: octavius_core::model::Clip = serde_json::from_value(serde_json::json!({
            "id": "clip-1",
            "type": "video",
            "trackId": track_id,
            "assetId": "asset-1",
            "name": "original.mp4",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
        }))
        .unwrap();
        assert!(store.dispatch(octavius_core::commands::add_clip(
            clip,
            Some(track_id.clone())
        )));

        // 1. GENERATE through the real job orchestration with injected seams.
        let profile = ProxyProfile::v1();
        let source_asset = store
            .project
            .media_assets
            .iter()
            .find(|a| a.id == "asset-1")
            .unwrap();
        let req = ProxyEncodeRequest::for_asset(
            source_asset,
            "original-identity",
            (1920, 1080),
            &proxy_dir,
            &profile,
        )
        .expect("usable asset");
        assert_eq!((req.width, req.height), (1280, 720));
        let encoder = FakeEncoder {
            outcome: EncodeOutcome::Succeeded,
            write_bytes: true,
        };
        let validator = FakeValidator {
            dims: (1280, 720),
            hash: "a".repeat(64),
            fail: None,
        };
        let cancel = AtomicBool::new(false);
        let generated = generate_proxy(
            &encoder,
            &validator,
            &req,
            "original-identity",
            &profile,
            None,
            &cancel,
        )
        .expect("generation succeeds");
        assert!(req.output.is_file(), "proxy published");
        assert!(!temp_path(&req.output).exists(), "no temp left");

        // 2. PERSIST through the real reducer, then activate.
        assert!(store.dispatch(octavius_core::commands::attach_proxy(
            "asset-1",
            generated
        )));
        assert!(store.dispatch(octavius_core::commands::set_proxy_active(
            "asset-1", true
        )));

        // 3. SAVE + RELOAD.
        let file = dir.join("project.octavius");
        save_project_to_file(&store.project, &file).expect("save");
        let (mut reloaded, _) = load_project_from_file(&file).expect("reload");

        // 4. SELECTION: preview follows the persisted proxy; export never.
        let resolve = |p: &Project, sel: SourceSelection| {
            resolve_clip_asset_for_selection(p, &p.clips["clip-1"], &assets_dir, sel, None)
        };
        assert_eq!(resolve(&reloaded, SourceSelection::Preview).unwrap(), req.output);
        assert_eq!(resolve(&reloaded, SourceSelection::Export).unwrap(), original);

        // 5. FALLBACK: inactive and stale return the original; missing errors.
        reloaded.media_assets[0].proxy.as_mut().unwrap().active = false;
        assert_eq!(resolve(&reloaded, SourceSelection::Preview).unwrap(), original);
        reloaded.media_assets[0].proxy.as_mut().unwrap().active = true;
        reloaded.media_assets[0].proxy.as_mut().unwrap().status = MediaProxyStatus::Stale {
            reason: "original changed".into(),
        };
        assert_eq!(resolve(&reloaded, SourceSelection::Preview).unwrap(), original);
        reloaded.media_assets[0].proxy.as_mut().unwrap().status =
            MediaProxyStatus::Missing { checked_at_ms: 9 };
        assert!(resolve(&reloaded, SourceSelection::Preview).is_err());
        assert_eq!(
            resolve(&reloaded, SourceSelection::Export).unwrap(),
            original,
            "export resolves the original in every proxy state"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// REAL encode through the production adapters (needs ffmpeg/ffprobe).
    /// Skipped, loudly, only when the toolchain is absent - never faked.
    #[test]
    fn real_ffmpeg_encode_produces_a_validated_proxy_and_preserves_the_original() {
        let Ok(ffmpeg) = ner_decoder::find_ffmpeg() else {
            eprintln!("skipping real encode: ffmpeg not found");
            return;
        };
        let dir = scratch("real-encode");
        let source = dir.join("source.mp4");
        let status = std::process::Command::new(ffmpeg)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc=duration=1:size=320x240:rate=30",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&source)
            .status()
            .expect("run ffmpeg");
        assert!(status.success(), "fixture encode must succeed");
        let original_hash = octavius_media::media_hash::sha256_of_file(&source).unwrap();

        let profile = ProxyProfile::v1();
        let req = ProxyEncodeRequest {
            asset_id: "a1".into(),
            input: source.clone(),
            output: dir.join("proxies").join("a1.mp4"),
            width: 160,
            height: 120,
            crf: 23,
        };
        let cancel = AtomicBool::new(false);
        let proxy = generate_proxy(
            &FfmpegProxyEncoder,
            &FfprobeProxyValidator,
            &req,
            "orig-identity",
            &profile,
            Some(original_hash.clone()),
            &cancel,
        )
        .expect("real encode succeeds");

        assert_eq!((proxy.width, proxy.height), (160, 120), "ffprobe confirms the real size");
        assert!(req.output.is_file(), "proxy published");
        assert!(!temp_path(&req.output).exists(), "no temp left");
        assert_eq!(proxy.blob_hash.len(), 64, "sha256 of the proxy bytes");
        assert_eq!(
            octavius_media::media_hash::sha256_of_file(&source).unwrap(),
            original_hash,
            "the original is untouched byte-for-byte"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// REAL cancel through the production encoder: a cancelled encode is
    /// killed, leaves no temp and publishes nothing.
    #[test]
    fn real_ffmpeg_encode_cancel_leaves_no_temp_and_no_output() {
        let Ok(ffmpeg) = ner_decoder::find_ffmpeg() else {
            eprintln!("skipping real cancel: ffmpeg not found");
            return;
        };
        let dir = scratch("real-cancel");
        let source = dir.join("source.mp4");
        let status = std::process::Command::new(ffmpeg)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc=duration=2:size=320x240:rate=30",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&source)
            .status()
            .expect("run ffmpeg");
        assert!(status.success(), "fixture encode must succeed");

        let req = ProxyEncodeRequest {
            asset_id: "a1".into(),
            input: source,
            output: dir.join("proxies").join("a1.mp4"),
            width: 160,
            height: 120,
            crf: 23,
        };
        let cancel = AtomicBool::new(true); // pre-cancelled
        let result = generate_proxy(
            &FfmpegProxyEncoder,
            &FfprobeProxyValidator,
            &req,
            "orig-identity",
            &ProxyProfile::v1(),
            None,
            &cancel,
        );
        assert_eq!(result, Err(ProxyGenerationError::Cancelled));
        assert!(!temp_path(&req.output).exists(), "partial temp removed");
        assert!(!req.output.exists(), "nothing published");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
