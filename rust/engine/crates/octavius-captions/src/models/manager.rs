//! Model Manager: explicit install, SHA-256 verification before publish,
//! local import for air-gapped installs, no silent downgrade (D-03/D-07).

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::config::PipelineConfig;
use crate::error::{CaptionError, ErrorCode};
use crate::models::manifest::{entry, ModelEntry, ModelRole, ProfileEntry};
use crate::types::Profile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelState {
    NotInstalled,
    Downloading,
    ImportingLocal,
    Verifying,
    Installed,
    Loaded,
    Failed,
}

impl ModelState {
    pub fn as_str(self) -> &'static str {
        match self {
            ModelState::NotInstalled => "NotInstalled",
            ModelState::Downloading => "Downloading",
            ModelState::ImportingLocal => "ImportingLocal",
            ModelState::Verifying => "Verifying",
            ModelState::Installed => "Installed",
            ModelState::Loaded => "Loaded",
            ModelState::Failed => "Failed",
        }
    }

    pub fn can_transition(self, next: ModelState) -> bool {
        use ModelState::*;
        matches!(
            (self, next),
            (NotInstalled, Downloading) | (NotInstalled, ImportingLocal)
                | (Downloading, Verifying) | (ImportingLocal, Verifying)
                | (Verifying, Installed) | (Installed, Loaded) | (Loaded, Installed)
                | (Failed, NotInstalled) | (Failed, Downloading) | (Failed, ImportingLocal)
                | (Verifying, Failed) | (Downloading, Failed) | (ImportingLocal, Failed)
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct InstalledModels {
    pub profile: Profile,
    pub paths: BTreeMap<String, PathBuf>,
}

impl InstalledModels {
    pub fn path(&self, role: ModelRole) -> Option<&Path> {
        self.paths.get(role.as_str()).map(PathBuf::as_path)
    }
}

pub fn models_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("models")
}

pub fn destination(data_dir: &Path, model: &ModelEntry) -> PathBuf {
    models_dir(data_dir).join(&model.filename)
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

pub fn sha256_file(path: &Path) -> Result<String, CaptionError> {
    let mut file = std::fs::File::open(path).map_err(|e| {
        CaptionError::new(ErrorCode::IoError, "verify", e.to_string())
    })?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| {
            CaptionError::new(ErrorCode::IoError, "verify", e.to_string())
        })?;
        if n == 0 { break; }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

/// Verify bytes then publish atomically. A failed hash never touches `dest`.
pub fn verify_and_publish(
    bytes: &[u8],
    expected_sha256: &str,
    dest: &Path,
) -> Result<(), CaptionError> {
    let actual = sha256_bytes(bytes);
    if actual != expected_sha256 {
        return Err(CaptionError::new(
            ErrorCode::ModelChecksumMismatch, "verify",
            format!("expected {expected_sha256}, got {actual}"),
        ));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = dest.with_extension("part");
    std::fs::write(&temp, bytes)?;
    std::fs::rename(&temp, dest)?;
    Ok(())
}

/// Check installed files against the manifest. Missing model => typed error;
/// never substitute a different profile (D-07).
pub fn ensure_installed(
    profile: Profile,
    data_dir: &Path,
    _cfg: &PipelineConfig,
) -> Result<InstalledModels, CaptionError> {
    let mut paths = BTreeMap::new();
    for role in ModelRole::both() {
        let model = entry(profile, role);
        if !model.has_real_hash() {
            return Err(CaptionError::new(
                ErrorCode::ModelNotInstalled, "models",
                "manifest hash is an unverified placeholder (O-01); import a local model with an explicit SHA-256",
            ));
        }
        let path = destination(data_dir, &model);
        if !path.exists() {
            return Err(CaptionError::new(
                ErrorCode::ModelNotInstalled, "models",
                format!("{} is not installed for profile {}", model.filename, profile.as_str()),
            ));
        }
        let actual = sha256_file(&path)?;
        if actual != model.sha256 {
            return Err(CaptionError::new(
                ErrorCode::ModelChecksumMismatch, "verify", model.filename.clone(),
            ));
        }
        paths.insert(role.as_str().to_string(), path);
    }
    Ok(InstalledModels { profile, paths })
}

/// Air-gapped install. With placeholder manifest hashes the caller must supply
/// the expected hash explicitly; otherwise the source file's hash is recorded
/// after verification against the caller's value.
pub fn import_local(
    source: &Path,
    role: ModelRole,
    profile: Profile,
    expected_sha256: Option<&str>,
    data_dir: &Path,
) -> Result<InstalledModels, CaptionError> {
    let model = entry(profile, role);
    let expected = expected_sha256.unwrap_or(&model.sha256);
    if !model.has_real_hash() && expected_sha256.is_none() {
        return Err(CaptionError::new(
            ErrorCode::InvalidOptions, "import",
            "O-01: manifest hash is a placeholder; provide expected_sha256 for local import",
        ));
    }
    let bytes = std::fs::read(source).map_err(|e| {
        CaptionError::new(ErrorCode::IoError, "import", e.to_string())
    })?;
    let dest = destination(data_dir, &model);
    verify_and_publish(&bytes, expected, &dest)?;
    let mut paths = BTreeMap::new();
    paths.insert(role.as_str().to_string(), dest);
    Ok(InstalledModels { profile, paths })
}

/// Reported state of every role for a profile.
pub fn list_installed(profile: Profile, data_dir: &Path) -> BTreeMap<String, ModelState> {
    let mut out = BTreeMap::new();
    for role in ModelRole::both() {
        let model = entry(profile, role);
        let path = destination(data_dir, &model);
        let state = if !path.exists() {
            ModelState::NotInstalled
        } else {
            match sha256_file(&path) {
                Ok(h) if h == model.sha256 => ModelState::Installed,
                _ => ModelState::Failed,
            }
        };
        out.insert(role.as_str().to_string(), state);
    }
    out
}

/// Resume offset for a partially downloaded file (T-138).
pub fn resume_offset(partial: &Path, remote_bytes: u64) -> u64 {
    std::fs::metadata(partial).map(|m| m.len()).unwrap_or(0).min(remote_bytes)
}

/// Manifest summary used by the editor UI (never performs a download).
pub fn profile_summary(profile: Profile) -> ProfileEntry {
    let v = crate::models::manifest::manifest();
    serde_json::from_value(v["profiles"][profile.as_str()].clone()).expect("profile entry")
}

#[cfg(feature = "model-download")]
pub fn download_model(
    profile: Profile,
    role: ModelRole,
    data_dir: &Path,
    progress: impl Fn(u64, u64),
    cancel: impl Fn() -> bool,
) -> Result<PathBuf, CaptionError> {
    let model = entry(profile, role);
    let dest = destination(data_dir, &model);
    let partial = dest.with_extension("part");
    let offset = resume_offset(&partial, model.approx_bytes);
    let mut req = reqwest::blocking::Client::new()
        .get(&model.url);
    if offset > 0 {
        req = req.header("Range", format!("bytes={offset}-"));
    }
    let mut response = req.send().map_err(|e| {
        CaptionError::new(ErrorCode::IoError, "download", e.to_string())
    })?;
    if !response.status().is_success() {
        return Err(CaptionError::new(
            ErrorCode::IoError, "download", format!("HTTP {}", response.status()),
        ));
    }
    let total = response.content_length().unwrap_or(model.approx_bytes) + offset;
    let mut bytes = Vec::new();
    if offset > 0 {
        if let Ok(existing) = std::fs::read(&partial) { bytes.extend_from_slice(&existing); }
    }
    let mut buf = [0u8; 64 * 1024];
    loop {
        if cancel() {
            let _ = std::fs::write(&partial, &bytes);
            return Err(CaptionError::new(ErrorCode::Cancelled, "download", "cancelled by user"));
        }
        let n = response.read(&mut buf).map_err(|e| {
            CaptionError::new(ErrorCode::IoError, "download", e.to_string())
        })?;
        if n == 0 { break; }
        bytes.extend_from_slice(&buf[..n]);
        progress(bytes.len() as u64, total);
    }
    verify_and_publish(&bytes, &model.sha256, &dest)?;
    let _ = std::fs::remove_file(&partial);
    Ok(dest)
}
